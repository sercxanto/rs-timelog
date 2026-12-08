param(
    [Parameter(Mandatory)][string]$Installer,
    [Parameter(Mandatory)][string]$Portable
)

$ErrorActionPreference = 'Stop'
if ($env:CI -ne 'true') { throw 'Run this package test on a disposable CI runner.' }
if ([System.Diagnostics.Process]::GetCurrentProcess().SessionId -eq 0) {
    throw 'The Windows package smoke test needs an interactive desktop session.'
}
$installerPath = (Resolve-Path -LiteralPath $Installer).Path
$portablePath = (Resolve-Path -LiteralPath $Portable).Path
$profile = New-Item -ItemType Directory -Path (Join-Path $env:RUNNER_TEMP "rs-timelog-bundle-$([guid]::NewGuid())")
$install = Join-Path $profile.FullName 'Installed rs-timelog'
$appData = [Environment]::GetFolderPath([Environment+SpecialFolder]::ApplicationData)
$config = Join-Path $appData 'io.github.sercxanto.rs-timelog'
$settings = Join-Path $config 'settings.toml'
$backup = "$settings.bundle-backup"
$previousGtimelogHome = $env:GTIMELOG_HOME
$wroteSettings = $false
$movedSettings = $false
$utf8 = [System.Text.UTF8Encoding]::new($false)

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class PackageSmokeWindows {
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern IntPtr FindWindow(string className, string title);

    [StructLayout(LayoutKind.Sequential)]
    private struct Point {
        public int X;
        public int Y;
    }

    [DllImport("user32.dll")]
    private static extern IntPtr WindowFromPoint(Point point);
    [DllImport("user32.dll")]
    private static extern IntPtr GetAncestor(IntPtr window, uint flags);
    [DllImport("user32.dll")]
    private static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")]
    private static extern void mouse_event(uint flags, uint dx, uint dy, uint data, UIntPtr extraInfo);
    [DllImport("user32.dll")]
    public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")]
    public static extern bool IsWindow(IntPtr window);
    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")]
    private static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetWindowText(IntPtr window, StringBuilder text, int length);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetClassName(IntPtr window, StringBuilder name, int length);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern bool PostMessage(IntPtr window, uint message, IntPtr wParam, IntPtr lParam);
    [DllImport("user32.dll")]
    private static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extraInfo);

    public static uint WindowOwner(IntPtr window) {
        uint pid;
        return GetWindowThreadProcessId(window, out pid) == 0 ? 0U : pid;
    }

    public static string WindowTitle(IntPtr window) {
        var title = new StringBuilder(512);
        GetWindowText(window, title, title.Capacity);
        return title.ToString();
    }

    public static string DescribeWindow(IntPtr window) {
        var name = new StringBuilder(256);
        GetClassName(window, name, name.Capacity);
        return String.Format("HWND={0} PID={1} class={2} title=\"{3}\" exists={4} visible={5} foreground={6}",
            window, WindowOwner(window), name, WindowTitle(window), IsWindow(window),
            IsWindowVisible(window), GetForegroundWindow() == window);
    }

    public static bool CloseAppWindow(IntPtr window, uint pid) {
        const uint closeMessage = 0x0010;
        return WindowOwner(window) == pid && PostMessage(window, closeMessage, IntPtr.Zero, IntPtr.Zero);
    }

    public static bool SendEscapeToAppWindow(IntPtr window) {
        const byte escape = 0x1B;
        const uint keyUp = 0x0002;
        if (GetForegroundWindow() != window) {
            return false;
        }
        keybd_event(escape, 0, 0, UIntPtr.Zero);
        keybd_event(escape, 0, keyUp, UIntPtr.Zero);
        return true;
    }

    public static bool ClickAppWindow(IntPtr window, int x, int y) {
        const uint rootWindow = 2;
        const uint leftDown = 0x0002;
        const uint leftUp = 0x0004;
        if (GetAncestor(WindowFromPoint(new Point { X = x, Y = y }), rootWindow) != window || !SetCursorPos(x, y)) {
            return false;
        }
        mouse_event(leftDown, 0, 0, 0, UIntPtr.Zero);
        mouse_event(leftUp, 0, 0, 0, UIntPtr.Zero);
        return true;
    }

    public static IntPtr FindExplorerTaskbar() {
        return FindWindow("Shell_TrayWnd", null);
    }
}
'@

function Wait-ForControl {
    param(
        [IntPtr]$Window,
        [string]$Name,
        [System.Windows.Automation.ControlType[]]$Types,
        [System.Windows.Automation.AutomationPattern]$Pattern,
        [switch]$AllowOffscreen,
        [switch]$Focused
    )
    $property = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty, $Name)
    $wait = [Diagnostics.Stopwatch]::StartNew()
    $candidates = @()
    while ($wait.Elapsed.TotalSeconds -lt 20) {
        try {
            $root = [System.Windows.Automation.AutomationElement]::FromHandle($Window)
            $namedControls = $root.FindAll([System.Windows.Automation.TreeScope]::Descendants, $property)
            $candidates = @()
            foreach ($control in $namedControls) {
                $current = $control.Current
                $typeMatches = -not $Types -or $current.ControlType -in $Types
                $patternObject = $null
                $patternMatches = -not $Pattern -or $control.TryGetCurrentPattern($Pattern, [ref]$patternObject)
                if ($typeMatches -and $patternMatches -and ($AllowOffscreen -or -not $current.IsOffscreen) -and
                    (-not $Focused -or $current.HasKeyboardFocus)) {
                    return @{ Element = $control; Pattern = $patternObject }
                }
                $supported = ($control.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName }) -join ', '
                $candidates += "type=$($current.ControlType.ProgrammaticName), focus=$($current.HasKeyboardFocus), offscreen=$($current.IsOffscreen), patterns=[$supported]"
            }
        } catch [System.Windows.Automation.ElementNotAvailableException] {
            # The WebView accessibility tree can be replaced during startup.
        }
        Start-Sleep -Milliseconds 250
    }
    $requiredTypes = ($Types | ForEach-Object { $_.ProgrammaticName }) -join ', '
    throw "The package window did not expose '$Name' with types [$requiredTypes], pattern '$($Pattern.ProgrammaticName)' and require focus $Focused. Matches: $($candidates -join '; ')"
}

function Wait-ForEntryFocus([IntPtr]$Window) {
    $entryTypes = @([System.Windows.Automation.ControlType]::ComboBox, [System.Windows.Automation.ControlType]::Edit)
    $null = Wait-ForControl $Window 'New entry' -Types $entryTypes -Focused
}

function Click-Button(
    [IntPtr]$Window,
    [string]$Name,
    [System.Windows.Automation.ControlType]$Type = [System.Windows.Automation.ControlType]::Button
) {
    $button = Wait-ForControl $Window $Name -Types $Type
    $bounds = $button.Element.Current.BoundingRectangle
    $x = [int]($bounds.Left + $bounds.Width / 2)
    $y = [int]($bounds.Top + $bounds.Height / 2)
    if (-not [PackageSmokeWindows]::ClickAppWindow($Window, $x, $y)) {
        throw "The visible '$Name' button at ($x, $y) could not be clicked inside the packaged app window."
    }
}

function Assert-CloseToTrayEnabled([IntPtr]$Window) {
    $null = Wait-ForControl $Window 'Synthetic package check'
    Write-Output 'The packaged app displayed the synthetic log from its settings file.'
    # Settings is an entry of the header's menu. Keep the script ASCII-only: Windows PowerShell
    # reads a file without a byte order mark in the ANSI code page.
    Click-Button $Window 'Menu'
    Click-Button $Window "Settings$([char]0x2026)" ([System.Windows.Automation.ControlType]::MenuItem)
    $optionName = 'Keep running in the system tray when the window closes'
    # The dialog scrolls, and only the checked state is needed here.
    $option = Wait-ForControl $Window $optionName -AllowOffscreen `
        -Types ([System.Windows.Automation.ControlType]::CheckBox) `
        -Pattern ([System.Windows.Automation.TogglePattern]::Pattern)
    if ($option.Pattern.Current.ToggleState -ne [System.Windows.Automation.ToggleState]::On) {
        throw 'The packaged app did not load close-to-tray = true from its synthetic settings.'
    }
    Write-Output 'The packaged app displayed the enabled close-to-tray option.'
    if (-not [PackageSmokeWindows]::SendEscapeToAppWindow($Window)) {
        throw 'The packaged app lost foreground focus while its settings dialog was open.'
    }
    $null = Wait-ForControl $Window 'Menu' -Types ([System.Windows.Automation.ControlType]::Button) -Focused
    $root = [System.Windows.Automation.AutomationElement]::FromHandle($Window)
    $optionCondition = [System.Windows.Automation.PropertyCondition]::new(
        [System.Windows.Automation.AutomationElement]::NameProperty, $optionName)
    if ($root.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $optionCondition)) {
        throw 'The settings dialog remained open after Escape.'
    }
    Write-Output 'Escape dismissed the dialog and returned focus to the menu button.'
}

function Wait-ForWindow([Diagnostics.Process]$App, [string]$PackageType) {
    $wait = [Diagnostics.Stopwatch]::StartNew()
    while ($wait.Elapsed.TotalSeconds -lt 45) {
        $App.Refresh()
        if ($App.HasExited) { throw "$PackageType exited before opening a window ($($App.ExitCode))." }
        $window = $App.MainWindowHandle
        if ($window -ne [IntPtr]::Zero -and [PackageSmokeWindows]::IsWindowVisible($window) -and
            [PackageSmokeWindows]::WindowOwner($window) -eq $App.Id -and
            [PackageSmokeWindows]::WindowTitle($window) -eq 'rs-timelog') {
            return $window
        }
        Start-Sleep -Milliseconds 250
    }
    throw "$PackageType did not display the rs-timelog main window within 45 seconds."
}

function Verify-Window([string]$Executable, [string]$PackageType, [switch]$CloseToTray) {
    $app = Start-Process -FilePath $Executable -PassThru
    try {
        $window = Wait-ForWindow $app $PackageType
        Write-Output "$PackageType opened a visible main window. $([PackageSmokeWindows]::DescribeWindow($window))"
        if ($CloseToTray) { Assert-CloseToTrayEnabled $window }
        if (-not [PackageSmokeWindows]::CloseAppWindow($window, $app.Id)) {
            throw "Could not post WM_CLOSE to the $PackageType main window. $([PackageSmokeWindows]::DescribeWindow($window))"
        }
        if (-not $CloseToTray) {
            if (-not $app.WaitForExit(10000) -or $app.ExitCode -ne 0) {
                throw "$PackageType did not exit cleanly when its window closed with the default setting."
            }
            Write-Output "$PackageType exited cleanly on window close with the default setting."
            return
        }

        $wait = [Diagnostics.Stopwatch]::StartNew()
        do {
            Start-Sleep -Milliseconds 250
            $app.Refresh()
            if ($app.HasExited) { throw "$PackageType exited with close-to-tray enabled ($($app.ExitCode))." }
        } while ([PackageSmokeWindows]::IsWindowVisible($window) -and $wait.Elapsed.TotalSeconds -lt 10)
        $hiddenWindow = [PackageSmokeWindows]::DescribeWindow($window)
        if (-not [PackageSmokeWindows]::IsWindow($window) -or
            [PackageSmokeWindows]::WindowOwner($window) -ne $app.Id -or
            [PackageSmokeWindows]::IsWindowVisible($window)) {
            $reportedMain = [PackageSmokeWindows]::DescribeWindow($app.MainWindowHandle)
            throw "$PackageType did not hide the original window. Captured window $hiddenWindow. Process main window $reportedMain. Explorer taskbar $([PackageSmokeWindows]::FindExplorerTaskbar())."
        }
        Write-Output "$PackageType hid on window close while the original process remained running. $hiddenWindow"

        $second = Start-Process -FilePath $Executable -PassThru
        try {
            if (-not $second.WaitForExit(10000) -or $second.ExitCode -ne 0) {
                throw "The second $PackageType launch did not exit cleanly."
            }
        } finally {
            if (-not $second.HasExited) { $second.Kill(); $second.WaitForExit() }
            $second.Dispose()
        }
        $wait.Restart()
        do {
            Start-Sleep -Milliseconds 250
            $app.Refresh()
            if ($app.HasExited) { throw "$PackageType exited after the second launch ($($app.ExitCode))." }
            $restored = [PackageSmokeWindows]::WindowOwner($window) -eq $app.Id -and
                [PackageSmokeWindows]::IsWindowVisible($window) -and
                [PackageSmokeWindows]::WindowTitle($window) -eq 'rs-timelog' -and
                [PackageSmokeWindows]::GetForegroundWindow() -eq $window
        } while (-not $restored -and $wait.Elapsed.TotalSeconds -lt 15)
        $restoredWindow = [PackageSmokeWindows]::DescribeWindow($window)
        if (-not $restored) {
            throw "The second $PackageType launch did not restore the original window to the foreground. $restoredWindow"
        }
        Write-Output "$PackageType second launch exited and restored the original visible window and process. $restoredWindow"
        Wait-ForEntryFocus $window
        Write-Output "$PackageType second launch restored focus in New entry."
    } finally {
        if (-not $app.HasExited) {
            $app.Kill()
            $app.WaitForExit()
        }
        $app.Dispose()
    }
}

try {
    if (Test-Path -LiteralPath $backup) { throw "Restore the settings backup at $backup first." }
    New-Item -ItemType Directory -Force -Path $config | Out-Null
    if (Test-Path -LiteralPath $settings) {
        Move-Item -LiteralPath $settings -Destination $backup
        $movedSettings = $true
    }
    $env:GTIMELOG_HOME = (New-Item -ItemType Directory -Path (Join-Path $profile.FullName 'fallback')).FullName
    $log = Join-Path $profile.FullName 'timelog.txt'
    [IO.File]::WriteAllText($log, "$(Get-Date -Format 'yyyy-MM-dd HH:mm'): Synthetic package check`r`n", $utf8)
    $wroteSettings = $true
    $syntheticSettings = "log-file = '$log'`nlanguage = 'en'`nvirtual-midnight = '00:00'`n"
    [IO.File]::WriteAllText($settings, $syntheticSettings, $utf8)

    # NSIS requires the /D switch last and the installation path unquoted.
    $setup = Start-Process -FilePath $installerPath -ArgumentList "/S /D=$install" -PassThru
    try {
        if (-not $setup.WaitForExit(120000)) { throw 'NSIS did not finish within 120 seconds.' }
        if ($setup.ExitCode -ne 0) { throw "NSIS exited with status $($setup.ExitCode)." }
    } finally {
        if (-not $setup.HasExited) { $setup.Kill(); $setup.WaitForExit() }
        $setup.Dispose()
    }
    Verify-Window (Join-Path $install 'rs-timelog.exe') 'NSIS-installed executable'
    Verify-Window $portablePath 'Portable executable'
    $taskbar = [PackageSmokeWindows]::FindExplorerTaskbar()
    if ($taskbar -eq [IntPtr]::Zero) {
        Write-Output '::warning::This Windows session has no Shell_TrayWnd. Close-to-tray, second launch and entry focus remain open.'
    } else {
        Write-Output "The Windows session has an Explorer taskbar (HWND $taskbar)."
        [IO.File]::WriteAllText($settings, "$syntheticSettings" + "close-to-tray = true`n", $utf8)
        Verify-Window (Join-Path $install 'rs-timelog.exe') 'NSIS-installed executable' -CloseToTray
    }
} finally {
    $env:GTIMELOG_HOME = $previousGtimelogHome
    if ($wroteSettings) { Remove-Item -LiteralPath $settings -Force -ErrorAction SilentlyContinue }
    if ($movedSettings) { Move-Item -LiteralPath $backup -Destination $settings }
    Remove-Item -LiteralPath $profile.FullName -Recurse -Force
}
