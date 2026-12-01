"""Exercise the actual Linux packages in the throwaway X11 session."""
import datetime
import json
import os
import re
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import time
from urllib.request import Request, urlopen

mode, package = sys.argv[1:]
profile = Path(os.environ["HOME"])
log = Path(os.environ["GTIMELOG_HOME"]) / "timelog.txt"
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


def window(title):
    result = subprocess.run(
        ("xdotool", "search", "--onlyvisible", "--name", title),
        capture_output=True, text=True, timeout=5,
    )
    return next(iter(result.stdout.splitlines()), None)


def stop(process):
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=5)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait(timeout=5)


def verify_deb():
    launcher = "/usr/share/applications/rs-timelog.desktop"
    installed = output("dpkg-query", "-L", "rs-timelog").splitlines()
    assert launcher in installed and "/usr/bin/rs-timelog" in installed, installed
    assert output("dpkg-query", "-W", "-f=${Version}", "rs-timelog") == output(
        "dpkg-deb", "-f", package, "Version"
    )
    run("gio", "launch", launcher)
    visible = wait_for("the installed .deb main window", lambda: window("^rs-timelog$"))
    pid = int(output("xdotool", "getwindowpid", visible))
    assert os.readlink(f"/proc/{pid}/exe") == "/usr/bin/rs-timelog"
    print(f".deb: {launcher} opened a visible main window (PID {pid}).", flush=True)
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


def verify_appimage():
    for port in (driver_port, native_port):
        if listeners(port):
            raise RuntimeError(f"WebDriver port {port} is already in use.")
    run("gsettings", "set", schema, "settings-migrated", "true")
    run("gsettings", "set", schema, "hours", "6.5")
    run("gsettings", "set", schema, "virtual-midnight", "(0, 0)")
    assert output("gsettings", "get", schema, "hours") == "6.5"
    run("xdg-mime", "default", "org.xfce.mousepad.desktop", "text/plain")
    assert output("xdg-mime", "query", "default", "text/plain") == "org.xfce.mousepad.desktop"

    artifact = profile / Path(package).name
    shutil.copy2(package, artifact)
    artifact.chmod(0o755)
    if not os.access("/dev/fuse", os.R_OK | os.W_OK):
        os.environ["APPIMAGE_EXTRACT_AND_RUN"] = "1"

    driver = subprocess.Popen(
        ("tauri-driver", "--port", str(driver_port), "--native-port", str(native_port),
         "--native-driver", shutil.which("WebKitWebDriver")),
    )
    session = None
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
            assert execute("""
                const button = [...document.querySelectorAll('button')]
                    .find(button => !button.disabled && button.textContent.trim() === arguments[0]);
                if (!button) return false;
                button.click();
                return true;
            """, text), text

        visible = wait_for("the AppImage main window", lambda: window("^rs-timelog$"))
        pid = int(output("xdotool", "getwindowpid", visible))
        os.kill(pid, 0)
        launch_mode = appimage_launch_mode(pid, artifact)
        print(f"AppImage start: visible main window via {launch_mode} (PID {pid}).", flush=True)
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
        click("Open in editor")
        editor = wait_for("Mousepad showing the synthetic log", lambda: window("timelog.txt.*Mousepad"))
        assert '"Mousepad"' in output("xprop", "-id", editor, "WM_CLASS")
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
        verify_reports(execute, click)
    finally:
        try:
            if session:
                webdriver("DELETE", f"session/{session}")
        finally:
            stop(driver)


def verify_reports(execute, click):
    import gi
    gi.require_version("Atspi", "2.0")
    from gi.repository import Atspi

    def nodes(parent):
        yield parent
        for index in range(parent.get_child_count()):
            child = parent.get_child_at_index(index)
            if child:
                yield from nodes(child)

    def report(language, open_button, copy_button, save_button, close_button, title, heading, totals):
        click(open_button)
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
            item for item in nodes(Atspi.get_desktop(0))
            if item.get_role_name() in ("file chooser", "dialog") and item.get_name() == title
        ), None))
        name = next(item for item in nodes(chooser) if item.get_editable_text_iface())
        destination = profile / f"report-{language}.txt"
        assert name.set_text_contents(str(destination))
        save = next(item for item in nodes(chooser) if item.get_role_name() == "push button"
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
    report("en", "Reports…", "Copy", "Save…", "Close", "Save report", "Daily report",
           ("Total work done: 30 min", "Time spent slacking: 15 min"))
    click("Settings")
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
    report("de", "Berichte…", "Kopieren", "Speichern…", "Schließen", "Bericht speichern", "Tagesbericht",
           ("Arbeitszeit insgesamt: 30 min", "Pausenzeit: 15 min"))
    assert log.read_bytes() == before


if __name__ == "__main__":
    yesterday = datetime.date.today() - datetime.timedelta(days=1)
    now = datetime.datetime.now()
    # The first-start chooser recognizes the canonical name in GTIMELOG_HOME.
    log.write_text(
        f"{yesterday} 08:00: arrived\n{yesterday} 08:30: Project: Review -- team\n"
        f"{yesterday} 08:45: Coffee **\n\n{now:%Y-%m-%d %H:%M}: Synthetic start\n",
        encoding="utf-8",
    )
    run("dbus-update-activation-environment", "DISPLAY", "XAUTHORITY", "HOME", "XDG_CONFIG_HOME",
        "XDG_DATA_HOME", "XDG_RUNTIME_DIR")
    wm = subprocess.Popen(("openbox",))
    try:
        wait_for("the X11 window manager", lambda:
                 "window id #" in output("xprop", "-root", "_NET_SUPPORTING_WM_CHECK"))
        if mode == "deb":
            settings = Path(os.environ["XDG_CONFIG_HOME"]) / "io.github.sercxanto.rs-timelog" / "settings.toml"
            settings.parent.mkdir()
            settings.write_text(f"log-file = '{log}'\nlanguage = 'en'\n", encoding="utf-8")
            verify_deb()
        elif mode == "appimage":
            verify_appimage()
        else:
            raise ValueError(f"Unknown Linux package type: {mode}")
    finally:
        stop(wm)
