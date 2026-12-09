"""Exercise the actual Linux packages in the throwaway X11 session."""
from contextlib import contextmanager
import datetime
import json
import os
import re
import select
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import time
from urllib.request import Request, urlopen

import gi
gi.require_version("Atspi", "2.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Atspi, Gdk, Gio, GLib

mode, package = sys.argv[1:]
profile = Path(os.environ["HOME"])
gtimelog_home = os.environ.get("GTIMELOG_HOME")
log = (Path(gtimelog_home) if gtimelog_home else Path(os.environ["XDG_DATA_HOME"]) / "gtimelog") / "timelog.txt"
settings = Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.sercxanto.rs-timelog" / "settings.toml"
schema = "org.gtimelog"
driver_port = 4544
native_port = 4545


def run(*args, **kwargs):
    return subprocess.run(args, check=True, timeout=15, **kwargs)


def output(*args):
    return run(*args, capture_output=True, text=True).stdout.strip()


def wait_for(description, check, timeout=30):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        value = check()
        if value:
            return value
        time.sleep(0.15)
    raise RuntimeError(f"Timed out waiting for {description}.")


def window(pattern, property_option="--name"):
    result = subprocess.run(
        ("xdotool", "search", "--onlyvisible", property_option, pattern),
        capture_output=True, text=True, timeout=5,
    )
    return next(iter(result.stdout.splitlines()), None)


def wait_for_desktop(session):
    def manager_window():
        if session.poll() is not None:
            raise RuntimeError(f"Desktop session exited with status {session.returncode}.")
        return re.search(r"window id # (0x[0-9a-f]+)", output("xprop", "-root", "_NET_SUPPORTING_WM_CHECK"))

    manager = wait_for("the X11 window manager", manager_window)
    if mode not in ("appimage", "appimage-first-start"):
        return

    assert '"Xfwm4"' in output("xprop", "-id", manager[1], "_NET_WM_NAME")
    for service in ("org.xfce.SessionManager", "org.xfce.SettingsDaemon"):
        wait_for(service, lambda: output(
            "gdbus", "call", "--session", "--dest", "org.freedesktop.DBus", "--object-path",
            "/org/freedesktop/DBus", "--method", "org.freedesktop.DBus.NameHasOwner", service
        ) == "(true,)")
    for component in ("xfdesktop", "xfce4-panel"):
        wait_for(f"a visible {component} window", lambda: window(f"^{component}$", "--class"))
    print("Xfce session: Xfwm4, the session manager, settings daemon, desktop and panel are ready.", flush=True)


def stop(process):
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=5)


def accessibility_nodes(parent):
    yield parent
    for index in range(parent.get_child_count()):
        child = parent.get_child_at_index(index)
        if child:
            yield from accessibility_nodes(child)


def app_nodes(pid):
    desktop = Atspi.get_desktop(0)
    for index in range(desktop.get_child_count()):
        app = desktop.get_child_at_index(index)
        if app and app.get_process_id() == pid:
            yield from accessibility_nodes(app)


def find_node(pid, name, roles=()):
    try:
        for role in roles or (None,):
            node = next((item for item in app_nodes(pid)
                         if (role is None or item.get_role_name() == role) and item.get_name() == name), None)
            if node is not None:
                return node
    except GLib.Error as error:
        # A WebKit node can disappear during a view transition.
        if error.domain != "atspi_error" or not re.search(
            r"as object /org/a11y/atspi/accessible/\d+ does not exist\b", error.message
        ):
            raise
    return None


def focused_entry(pid):
    return any(item.get_name() == "New entry" and item.get_state_set().contains(Atspi.StateType.FOCUSED)
               for item in app_nodes(pid))


def process_environment(pid):
    return Path(f"/proc/{pid}/environ").read_bytes().split(b"\0")


def verify_compositing(pid, package_name):
    disable = b"WEBKIT_DISABLE_COMPOSITING_MODE"
    force = b"WEBKIT_FORCE_COMPOSITING_MODE"
    expected = {name + b"=" + os.environb[name] for name in (disable, force) if name in os.environb}
    if not expected:
        expected = {disable + b"=1"}
    actual = {entry for entry in process_environment(pid) if entry.startswith((disable + b"=", force + b"="))}
    assert actual == expected, f"{package_name} compositing environment: expected {expected}, got {actual}"


def paint_sample(node):
    if node is None:
        return False, "node missing from the accessibility tree"
    rect = node.get_extents(Atspi.CoordType.SCREEN)
    status = f"rectangle: {rect.x},{rect.y} {rect.width}x{rect.height}"
    if rect.width < 1 or rect.height < 1:
        return False, status
    # WebKit can expose the DOM and accessibility tree while painting a blank area.
    image = Gdk.pixbuf_get_from_window(Gdk.get_default_root_window(), rect.x, rect.y, rect.width, rect.height)
    if image is None:
        return False, status
    # Compare one color channel per pixel, excluding row padding.
    pixels = image.get_pixels()
    stride = image.get_rowstride()
    channels = image.get_n_channels()
    green = b"".join(pixels[y * stride + 1:y * stride + rect.width * channels:channels] for y in range(rect.height))
    darkest, brightest = min(green), max(green)
    return brightest - darkest >= 128, f"{status}, green channel range: {darkest} to {brightest}"


def wait_for_paint(pid, window_id, name, roles=()):
    status = "node missing from the accessibility tree"

    def painted():
        nonlocal status
        found, status = paint_sample(find_node(pid, name, roles))
        return found

    try:
        wait_for(f"the painted {name!r} WebKit control", painted)
    except RuntimeError:
        print(f"Paint diagnostics for {name!r}: {status}", flush=True)
        print(output("xdotool", "getwindowgeometry", "--shell", window_id), flush=True)
        dump_nodes(pid)
        raise


def dump_nodes(pid):
    try:
        for item in app_nodes(pid):
            print(f"  {item.get_role_name()}: {item.get_name()!r}", flush=True)
    except GLib.Error as error:
        print(f"Could not complete the accessibility tree dump: {error}", flush=True)


def wait_for_node(pid, name, roles=()):
    try:
        return wait_for(f"the {name!r} control", lambda: find_node(pid, name, roles))
    except RuntimeError:
        print(f"Accessibility tree while waiting for {name!r}:", flush=True)
        dump_nodes(pid)
        raise


def verify_deb_editor(pid):
    applications = Path(os.environ["XDG_DATA_HOME"]) / "applications"
    applications.mkdir()
    record = profile / "editor.json"
    editor = profile / "editor.py"
    editor.write_text(
        "import json, os, sys\n"
        "from pathlib import Path\n"
        f"record = Path({str(record)!r})\n"
        "temporary = record.with_suffix('.tmp')\n"
        "temporary.write_text(json.dumps([sys.argv[1:], {name: value for name, value in os.environ.items() "
        "if name.startswith(('WEBKIT_', 'RS_TIMELOG_WEBKIT_'))}]))\n"
        "temporary.rename(record)\n",
        encoding="utf-8",
    )
    desktop_id = "rs-timelog-smoke-editor.desktop"
    (applications / desktop_id).write_text(
        "[Desktop Entry]\nType=Application\nName=Smoke test editor\nMimeType=text/plain;\n"
        f"Exec={sys.executable} {editor} %f\n",
        encoding="utf-8",
    )
    run("gio", "mime", "text/plain", desktop_id)
    # WebKit may expose a button that opens a menu with a role other than "push button".
    menu = wait_for_node(pid, "Menu")
    assert menu.do_action(0)
    item = wait_for_node(pid, "Open in editor")
    assert item.do_action(0)
    wait_for("the host editor to receive the synthetic file", record.is_file)
    args, environment = json.loads(record.read_text(encoding="utf-8"))
    assert args == [str(log)], args
    expected = {name: value for name, value in os.environ.items() if name.startswith("WEBKIT_")}
    assert environment == expected, (expected, environment)
    print(".deb: the registered editor received the synthetic file and the caller's WebKit environment.", flush=True)


def verify_deb():
    launcher = "/usr/share/applications/rs-timelog.desktop"
    executable = "/usr/bin/rs-timelog"
    installed = output("dpkg-query", "-L", "rs-timelog").splitlines()
    assert launcher in installed and executable in installed, installed
    assert output("dpkg-query", "-W", "-f=${Version}", "rs-timelog") == output(
        "dpkg-deb", "-f", package, "Version"
    )

    depends = {term.strip().split()[0] for term in output("dpkg-deb", "-f", package, "Depends").split(",")}
    expected = {"libayatana-appindicator3-1", "libgtk-3-0", "libwebkit2gtk-4.1-0", "xdg-utils"}
    assert expected <= depends, f"Missing .deb runtime dependencies: {expected - depends}"

    desktop_entry = Gio.DesktopAppInfo.new("rs-timelog.desktop")
    assert desktop_entry and desktop_entry.get_filename() == launcher

    def launch():
        assert desktop_entry.launch([], None)
        visible = wait_for("the installed .deb main window", lambda: window("^rs-timelog$"))
        pid = int(output("xdotool", "getwindowpid", visible))
        assert os.readlink(f"/proc/{pid}/exe") == executable
        wait_for("the app to be the active window", lambda: output("xdotool", "getactivewindow") == visible)
        print(f".deb: {launcher} opened a visible main window (PID {pid}).", flush=True)
        return visible, pid

    def running(pid):
        try:
            return os.readlink(f"/proc/{pid}/exe") == executable
        except FileNotFoundError:
            return False

    visible, pid = launch()
    try:
        verify_compositing(pid, ".deb")
        wait_for_paint(pid, visible, "Add", ("push button",))
        print(".deb: the configured renderer painted the main WebKit view.", flush=True)
        verify_deb_editor(pid)
        run("xdotool", "windowmove", "--sync", visible, "120", "100")
        run("xdotool", "windowsize", "--sync", visible, "860", "600")
        geometry = output("xdotool", "getwindowgeometry", "--shell", visible).splitlines()[1:5]
        # Ask Openbox to close this window directly. Synthetic shortcuts can be dropped.
        run("wmctrl", "-i", "-c", visible)
        wait_for("the default window close to exit", lambda: not running(pid))
        print(".deb: the window manager's close command exited the app with its default setting.", flush=True)
    finally:
        if running(pid):
            os.kill(pid, signal.SIGTERM)

    with settings.open("a", encoding="utf-8") as file:
        file.write("close-to-tray = true\n")
    visible, pid = launch()
    try:
        wait_for("the saved window size and position after relaunch", lambda:
                 output("xdotool", "getwindowgeometry", "--shell", visible).splitlines()[1:5] == geometry)
        print(".deb: a fresh launch restored the saved window size and position.", flush=True)
        wait_for("the packaged app's entry field to be rendered and focused", lambda: focused_entry(pid))
        run("xdotool", "key", "Tab")
        wait_for("focus to leave the entry field", lambda: not focused_entry(pid))
        run("wmctrl", "-i", "-c", visible)
        wait_for("the main window to be hidden", lambda: window("^rs-timelog$") is None)
        assert running(pid), "Closing with close-to-tray enabled exited the installed app."
        assert desktop_entry.launch([], None)
        wait_for("the active window after the second launch", lambda:
                 window("^rs-timelog$") == visible and output("xdotool", "getactivewindow") == visible)
        restored_size = output("xdotool", "getwindowgeometry", "--shell", visible).splitlines()[3:5]
        assert restored_size == geometry[2:], (geometry[2:], restored_size)
        assert running(pid), "The original installed process did not survive the second launch."
        wait_for("entry focus restored by the second launch", lambda: focused_entry(pid))
        before = log.read_bytes()
        entry = "Typed directly after reopening"
        run("xdotool", "type", "--clearmodifiers", entry)
        run("xdotool", "key", "Return")
        wait_for("the entry typed into the reopened window to be saved", lambda:
                 log.read_bytes().startswith(before) and log.read_bytes()[len(before):].endswith(f": {entry}\n".encode()))
        print(".deb: close-to-tray hid the window. A second launch exited and restored the original "
              "active window with its saved size. Typing immediately appended the synthetic entry.", flush=True)
    finally:
        if running(pid):
            os.kill(pid, signal.SIGTERM)


def webdriver(method, endpoint, body=None):
    request = Request(
        f"http://127.0.0.1:{driver_port}/{endpoint}",
        data=None if body is None else json.dumps(body).encode(),
        headers={"Content-Type": "application/json"},
        method=method,
    )
    with urlopen(request, timeout=55) as response:
        return json.load(response)["value"]


def listeners(port):
    return output("ss", "-H", "-ltnp", f"sport = :{port}")


def driver_owns_ports(pid):
    proxy_pids = re.findall(r"pid=(\d+)", listeners(driver_port))
    if str(pid) not in proxy_pids:
        return False
    for native_pid in re.findall(r"pid=(\d+)", listeners(native_port)):
        try:
            status = Path(f"/proc/{native_pid}/status").read_text()
        except FileNotFoundError:
            continue
        if re.search(rf"^PPid:\s+{pid}$", status, re.MULTILINE):
            return True
    return False


def appimage_launch_mode(pid, artifact):
    process = Path(f"/proc/{pid}")
    executable = Path(os.readlink(process / "exe"))
    environment = dict(
        os.fsdecode(pair).split("=", 1)
        for pair in (process / "environ").read_bytes().split(b"\0")
        if pair.startswith((b"APPIMAGE=", b"APPDIR="))
    )
    assert environment.get("APPIMAGE") == str(artifact), executable
    appdir = Path(environment["APPDIR"])
    assert executable.is_relative_to(appdir), executable
    for mount in (process / "mountinfo").read_text().splitlines():
        details, filesystem = mount.split(" - ", 1)
        mountpoint = re.sub(r"\\([0-7]{3})", lambda match: chr(int(match[1], 8)), details.split()[4])
        if filesystem.startswith("fuse") and Path(mountpoint) == appdir:
            return "FUSE mount"
    return "extract-and-run"


@contextmanager
def appimage_session(artifact, env=None):
    for port in (driver_port, native_port):
        if listeners(port):
            raise RuntimeError(f"WebDriver port {port} is already in use.")
    driver = subprocess.Popen(
        ("tauri-driver", "--port", str(driver_port), "--native-port", str(native_port),
         "--native-driver", shutil.which("WebKitWebDriver")),
        env=env,
    )
    session = None
    app_fd = None
    try:
        def ready():
            if driver.poll() is not None:
                raise RuntimeError(f"tauri-driver exited with status {driver.returncode}.")
            return driver_owns_ports(driver.pid) and webdriver("GET", "status").get("ready")

        wait_for("the new tauri-driver and its native WebDriver", ready)
        session = webdriver("POST", "session", {"capabilities": {"alwaysMatch": {
            "tauri:options": {"application": str(artifact)}
        }}})["sessionId"]

        def execute(script, *args):
            return webdriver("POST", f"session/{session}/execute/sync", {"script": script, "args": args})

        def click(text):
            # By its text or its name: the text of a menu item also holds its shortcut.
            assert execute("""
                const button = [...document.querySelectorAll('button')]
                    .find(button => !button.disabled && (button.textContent.trim() === arguments[0]
                        || button.getAttribute('aria-label') === arguments[0]));
                if (!button) return false;
                button.click();
                return true;
            """, text), text

        def choose(text, menu="Menu"):
            # The header's menu button opens an HTML menu; its items are buttons too.
            assert execute("""
                const button = document.querySelector(`button[aria-label="${arguments[0]}"]`);
                if (!button) return false;
                button.click();
                return true;
            """, menu), menu
            click(text)

        visible = wait_for("the AppImage main window", lambda: window("^rs-timelog$"))
        pid = int(output("xdotool", "getwindowpid", visible))
        os.kill(pid, 0)
        launch_mode = appimage_launch_mode(pid, artifact)
        app_fd = os.pidfd_open(pid)
        print(f"AppImage start: visible main window via {launch_mode} (PID {pid}).", flush=True)
        yield execute, click, choose, visible, pid
    finally:
        try:
            if session:
                webdriver("DELETE", f"session/{session}")
        finally:
            stop(driver)
            if app_fd is not None:
                # Extract-and-run can outlive the WebDriver session.
                try:
                    signal.pidfd_send_signal(app_fd, signal.SIGTERM)
                except ProcessLookupError:
                    pass
                finally:
                    exited, _, _ = select.select([app_fd], [], [], 5)
                    os.close(app_fd)
                assert exited, "The AppImage process survived WebDriver cleanup."


def prepare_appimage():
    artifact = profile / Path(package).name
    shutil.copy2(package, artifact)
    artifact.chmod(0o755)
    if not os.access("/dev/fuse", os.R_OK | os.W_OK):
        os.environ["APPIMAGE_EXTRACT_AND_RUN"] = "1"
    return artifact


def verify_first_start(artifact):
    assert schema not in output("gsettings", "list-schemas").splitlines()
    assert not gtimelog_home and not log.exists() and not settings.exists()
    process = subprocess.Popen((str(artifact),), cwd=profile)
    app_fd = None
    try:
        visible = wait_for("the AppImage main window", lambda: window("^rs-timelog$"))
        pid = int(output("xdotool", "getwindowpid", visible))
        launch_mode = appimage_launch_mode(pid, artifact)
        app_fd = os.pidfd_open(pid)
        verify_compositing(pid, "AppImage")
        wait_for("the active AppImage window", lambda: output("xdotool", "getactivewindow") == visible)
        # The bundled WebKitGTK exposes HTML headings as document frames on Jammy.
        wait_for_paint(pid, visible, "Welcome to rs-timelog", ("heading", "document frame"))

        def find(role, name):
            return find_node(pid, name, (role,) if role else ())

        create = wait_for("the default log choice", lambda: find("radio button", f"Create new file at {log}"))
        assert create.get_state_set().contains(Atspi.StateType.CHECKED)
        assert not log.exists() and not settings.exists()
        button = wait_for("the Continue button", lambda: find("push button", "Continue"))
        assert button.do_action(0)
        wait_for("the main entry field", lambda: find(None, "New entry"))
        assert settings.is_file() and log.is_file() and log.stat().st_size == 0
        print(f"AppImage first start ({launch_mode}): the unseeded profile painted the welcome heading, "
              "and Continue created the empty default log and opened the entry view.", flush=True)
        run("wmctrl", "-i", "-c", visible)
        assert process.wait(timeout=15) == 0
        assert select.select([app_fd], [], [], 5)[0], "The AppImage process survived the window close."
    finally:
        if app_fd is not None:
            try:
                signal.pidfd_send_signal(app_fd, signal.SIGTERM)
            except ProcessLookupError:
                pass
            finally:
                os.close(app_fd)
        stop(process)


def verify_appimage(artifact):
    run("gsettings", "set", schema, "settings-migrated", "true")
    run("gsettings", "set", schema, "hours", "6.5")
    run("gsettings", "set", schema, "virtual-midnight", "(0, 0)")
    assert output("gsettings", "get", schema, "hours") == "6.5"
    run("xdg-mime", "default", "org.xfce.mousepad.desktop", "text/plain")
    assert output("xdg-mime", "query", "default", "text/plain") == "org.xfce.mousepad.desktop"

    with appimage_session(artifact) as (execute, click, choose, visible, _):
        summary = wait_for("the visible first-start import summary", lambda: execute("""
            const main = document.querySelector('.first-start');
            return main?.getBoundingClientRect().height > 0 && main.innerText;
        """))
        assert "gtimelog (GSettings)" in summary and "Work per day: 6.5 h" in summary, summary
        print("AppImage GSettings: first-start window shows GSettings and Work per day: 6.5 h.", flush=True)
        click("Continue")
        wait_for("the main view to load the synthetic log", lambda: execute(
            "return document.querySelector('table')?.innerText.includes('Synthetic start')"
        ))
        choose("Open in editor")
        editor = wait_for("Mousepad showing the synthetic log", lambda: window("timelog.txt.*Mousepad"))
        assert '"Mousepad"' in output("xprop", "-id", editor, "WM_CLASS")
        editor_pid = int(output("xdotool", "getwindowpid", editor))
        assert Path(f"/proc/{editor_pid}/exe").resolve() == Path(shutil.which("mousepad")).resolve()
        editor_environment = process_environment(editor_pid)
        assert b"RS_TIMELOG_WEBKIT_COMPOSITING_DEFAULT=1" not in editor_environment
        if "WEBKIT_DISABLE_COMPOSITING_MODE" not in os.environ:
            assert not any(entry.startswith(b"WEBKIT_DISABLE_COMPOSITING_MODE=") for entry in editor_environment)
        run("xdotool", "windowactivate", "--sync", editor)
        run("xdotool", "key", "ctrl+End")
        line = f"{datetime.datetime.now():%Y-%m-%d %H:%M}: edited in Mousepad"
        run("xdotool", "type", "--clearmodifiers", line)
        run("xdotool", "key", "Return", "ctrl+s")
        wait_for("Mousepad to save the synthetic entry", lambda: line in log.read_text())
        run("xdotool", "windowactivate", "--sync", visible)
        wait_for("the edited line to appear in rs-timelog", lambda: execute(
            "return document.querySelector('table')?.innerText.includes('edited in Mousepad')"
        ))
        print("AppImage editor: Mousepad opened, saved a synthetic line, and rs-timelog displayed it.",
              flush=True)
        verify_reports(execute, click, choose)


def verify_day_rollover(artifact):
    clock_library = os.environ.get("RS_TIMELOG_FAKETIME_LIBRARY") or next(
        name for name in output("dpkg-query", "-L", "libfaketime").splitlines()
        if name.endswith("/libfaketimeMT.so.1")
    )
    clock = profile / "clock"

    def set_clock(time_of_day):
        update = clock.with_suffix(".new")
        update.write_text(f"2026-01-15 {time_of_day}\n", encoding="utf-8")
        update.replace(clock)

    log.write_text("2026-01-15 11:59: Before midnight\n\n2026-01-15 12:00: After midnight\n", encoding="utf-8")
    settings.parent.mkdir()
    settings.write_text(f"log-file = '{log}'\nvirtual-midnight = '12:00'\nlanguage = 'en'\n", encoding="utf-8")
    set_clock("11:59:30")
    env = os.environ | {
        "LD_PRELOAD": clock_library,
        "FAKETIME_TIMESTAMP_FILE": str(clock),
        "FAKETIME_NO_CACHE": "1",
        "FAKETIME_DONT_FAKE_MONOTONIC": "1",
        "TZ": "UTC",
    }
    env.pop("FAKETIME", None)
    with appimage_session(artifact, env) as (execute, click, choose, visible, pid):
        def shown(entry):
            return execute("return document.querySelector('table')?.innerText.includes(arguments[0])", entry)

        wait_for("the old virtual day on screen", lambda: shown("Before midnight"))
        execute("document.querySelector('button[aria-label=\"Today\"]').click()")
        assert not shown("After midnight")
        set_clock("12:00:30")
        wait_for("the new virtual day on screen without user interaction", lambda: shown("After midnight"))
        assert not shown("Before midnight")
        assert window("^rs-timelog$") == visible and int(output("xdotool", "getwindowpid", visible)) == pid
        print("AppImage day rollover: Today advanced across a one-minute injected wall-clock change "
              "in the same visible window and process.", flush=True)


def verify_reports(execute, click, choose):
    def report(language, menu, open_button, copy_button, save_button, close_button, title, heading, totals):
        choose(open_button, menu)
        preview = wait_for("report preview", lambda: execute(
            "return document.querySelector('dialog[open] .report-preview')?.value"
        ))
        assert preview.startswith(heading) and all(total in preview for total in totals), preview
        assert "Project: Review" in preview and "team" in preview, preview
        click(copy_button)
        wait_for("the copy confirmation", lambda: execute(
            "return document.querySelector('dialog[open] [role=status]')?.innerText"
        ))
        assert run("xclip", "-selection", "clipboard", "-out", capture_output=True).stdout == preview.encode()
        click(save_button)
        chooser = wait_for("the native save dialog", lambda: next((
            item for item in accessibility_nodes(Atspi.get_desktop(0))
            if item.get_role_name() in ("file chooser", "dialog") and item.get_name() == title
        ), None))
        name = next(item for item in accessibility_nodes(chooser) if item.get_editable_text_iface())
        destination = profile / f"report-{language}.txt"
        assert name.set_text_contents(str(destination))
        save = next(item for item in accessibility_nodes(chooser) if item.get_role_name() == "push button"
                    and item.get_name().lstrip("_") == "Save")
        assert save.do_action(0)
        wait_for("the complete exported report", lambda:
                 destination.exists() and destination.read_bytes() == preview.encode())
        click(close_button)
        print(f"{language} report: 30 minutes work, 15 minutes break, title and tag, "
              "clipboard and new UTF-8 file match the preview.", flush=True)

    before = log.read_bytes()
    execute("document.querySelector('button[aria-label=\"Previous day\"]').click()")
    wait_for("yesterday's sample", lambda: execute(
        "return document.querySelector('table')?.innerText.includes('Project: Review')"
    ))
    report("en", "Menu", "Reports…", "Copy", "Save…", "Close", "Save report", "Daily report",
           ("Total work done: 30 min", "Time spent slacking: 15 min"))
    choose("Settings…")
    wait_for("the language setting", lambda: execute("""
        const select = document.querySelector('.settings-language select');
        if (!select) return false;
        select.value = 'de';
        select.dispatchEvent(new Event('change', {bubbles: true}));
        return true;
    """))
    click("Save")
    wait_for("the German interface", lambda: execute("return document.documentElement.lang === 'de'"))
    wait_for("the German main view", lambda: execute(
        "return !!document.querySelector('button[aria-label=\"Vorheriger Tag\"]')"
    ))
    execute("document.querySelector('button[aria-label=\"Vorheriger Tag\"]').click()")
    wait_for("yesterday's sample in German", lambda: execute(
        "return document.querySelector('table')?.innerText.includes('Project: Review')"
    ))
    report("de", "Menü", "Berichte…", "Kopieren", "Speichern…", "Schließen", "Bericht speichern", "Tagesbericht",
           ("Arbeitszeit insgesamt: 30 min", "Pausenzeit: 15 min"))
    assert log.read_bytes() == before


if __name__ == "__main__":
    if mode in ("deb", "appimage"):
        yesterday = datetime.date.today() - datetime.timedelta(days=1)
        now = datetime.datetime.now()
        # The first-start chooser recognizes the canonical name in GTIMELOG_HOME.
        log.write_text(
            f"{yesterday} 08:00: arrived\n{yesterday} 08:30: Project: Review -- team\n"
            f"{yesterday} 08:45: Coffee **\n\n{now:%Y-%m-%d %H:%M}: Synthetic start\n",
            encoding="utf-8",
        )
    run("dbus-update-activation-environment", "DISPLAY", "XAUTHORITY", "HOME", "XDG_CONFIG_HOME",
        "XDG_DATA_HOME", "XDG_RUNTIME_DIR", "XDG_CACHE_HOME", "XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE")
    session_program = "xfce4-session" if mode in ("appimage", "appimage-first-start") else "openbox"
    session = subprocess.Popen((session_program,))
    try:
        wait_for_desktop(session)
        if mode == "deb":
            settings.parent.mkdir()
            settings.write_text(f"log-file = '{log}'\nlanguage = 'en'\n", encoding="utf-8")
            verify_deb()
        elif mode == "appimage-first-start":
            verify_first_start(prepare_appimage())
        elif mode == "appimage":
            verify_appimage(prepare_appimage())
        elif mode == "appimage-rollover":
            verify_day_rollover(prepare_appimage())
        else:
            raise ValueError(f"Unknown Linux package test: {mode}")
    finally:
        stop(session)
