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
$config = Join-Path $env:APPDATA 'io.github.sercxanto.rs-timelog'
$settings = Join-Path $config 'settings.toml'
$backup = "$settings.bundle-backup"
$previousGtimelogHome = $env:GTIMELOG_HOME
$wroteSettings = $false
$movedSettings = $false

function Verify-Window([string]$Executable, [string]$PackageType) {
    $app = Start-Process -FilePath $Executable -PassThru
    try {
        $wait = [Diagnostics.Stopwatch]::StartNew()
        while ($wait.Elapsed.TotalSeconds -lt 45) {
            $app.Refresh()
            if ($app.HasExited) { throw "$PackageType exited before opening a window ($($app.ExitCode))." }
            if ($app.MainWindowHandle -ne [IntPtr]::Zero -and $app.MainWindowTitle -eq 'rs-timelog') {
                Write-Output "$PackageType opened a visible main window (PID $($app.Id))."
                return
            }
            Start-Sleep -Milliseconds 250
        }
        throw "$PackageType did not display the rs-timelog main window within 45 seconds."
    } finally {
        if (-not $app.HasExited) {
            [void]$app.CloseMainWindow()
            if (-not $app.WaitForExit(5000)) { $app.Kill(); $app.WaitForExit() }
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
    $env:GTIMELOG_HOME = $profile.FullName
    $log = Join-Path $profile.FullName 'timelog.txt'
    "$(Get-Date -Format 'yyyy-MM-dd HH:mm'): Synthetic package check" | Set-Content -Encoding utf8 -LiteralPath $log
    $wroteSettings = $true
    "log-file = '$log'`nlanguage = 'en'" | Set-Content -Encoding utf8 -LiteralPath $settings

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
} finally {
    $env:GTIMELOG_HOME = $previousGtimelogHome
    if ($wroteSettings) { Remove-Item -LiteralPath $settings -Force -ErrorAction SilentlyContinue }
    if ($movedSettings) { Move-Item -LiteralPath $backup -Destination $settings }
    Remove-Item -LiteralPath $profile.FullName -Recurse -Force
}
