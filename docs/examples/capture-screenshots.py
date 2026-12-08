"""Capture the real Linux app using only synthetic data and a private desktop.

Run through mise from the repository root, passing the built app's absolute path.
The helper reexecutes itself under a new D-Bus/Xvfb session. It needs the existing
Linux E2E tools, not an installed desktop package or a production log.
"""

from datetime import date
import hashlib
import json
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import tempfile
import time
from urllib.request import ProxyHandler, Request, build_opener

ROOT = Path(__file__).resolve().parents[2]
PORT, NATIVE_PORT = 4544, 4545
LOCAL_HTTP = build_opener(ProxyHandler({}))


def wait_for(check, description):
    deadline = time.monotonic() + 30
    while time.monotonic() < deadline:
        value = check()
        if value:
            return value
        time.sleep(0.1)
    raise RuntimeError(f"Timed out waiting for {description}.")


def request(method, endpoint, body=None):
    req = Request(
        f"http://127.0.0.1:{PORT}/{endpoint}",
        data=None if body is None else json.dumps(body).encode(),
        headers={"Content-Type": "application/json"}, method=method,
    )
    with LOCAL_HTTP.open(req, timeout=30) as response:
        return json.load(response)["value"]


def capture(application):
    # Never attach to a driver that might use a real profile or another session.
    for port in (PORT, NATIVE_PORT):
        with socket.socket() as sock:
            sock.settimeout(0.5)
            if sock.connect_ex(("127.0.0.1", port)) == 0:
                raise RuntimeError(f"Capture port {port} already has a listener.")
    with tempfile.TemporaryDirectory(prefix="rs-timelog-screenshots-") as profile:
        folder = Path(profile)
        log = folder / "timelog.txt"
        shutil.copyfile(ROOT / "docs/examples/screenshot-timelog.txt", log)
        original = hashlib.sha256(log.read_bytes()).digest()
        config = folder / "config/io.github.sercxanto.rs-timelog"
        config.mkdir(parents=True)
        template = (ROOT / "docs/examples/screenshot-settings.toml").read_text()
        (config / "settings.toml").write_text(template.replace("@LOG_FILE@", str(log)))
        env = dict(os.environ, HOME=profile, XDG_CONFIG_HOME=str(folder / "config"),
                   XDG_DATA_HOME=str(folder / "data"), XDG_CACHE_HOME=str(folder / "cache"),
                   LC_ALL="C.UTF-8", TZ="UTC", WEBKIT_DISABLE_COMPOSITING_MODE="1")
        env.pop("GTIMELOG_HOME", None)
        driver = subprocess.Popen(
            ["tauri-driver", "--port", str(PORT), "--native-port", str(NATIVE_PORT),
             "--native-driver", shutil.which("WebKitWebDriver")], env=env,
        )
        session = None
        try:
            def ready():
                if driver.poll() is not None:
                    raise RuntimeError("The capture driver exited before startup.")
                try:
                    return request("GET", "status").get("ready")
                except OSError:
                    return False
            wait_for(ready, "the capture driver")
            session = request("POST", "session", {"capabilities": {"alwaysMatch": {
                "tauri:options": {"application": str(application)}
            }}})["sessionId"]

            def execute(script, *args):
                return request("POST", f"session/{session}/execute/sync",
                               {"script": script, "args": args})

            wait_for(lambda: execute("return !!document.querySelector('table[aria-label=Entries]')"),
                     "the entry table")
            request("POST", f"session/{session}/window/rect", {"width": 1000, "height": 600})
            view_script = """return window.__TAURI_INTERNALS__.invoke('get_log_view', {request:
                {date: arguments[0], period: 'day', detail: 'chronological', query: '', refresh: false}})"""
            sample = date.fromisoformat(log.read_text().split()[0])
            current = date.fromisoformat(execute(view_script, None)["anchorDate"])
            offset = (current - sample).days
            if abs(offset) > 31:
                raise RuntimeError("Sample date is over a month away; update the fixture to a recent fixed day.")
            direction = "Previous day" if offset > 0 else "Next day"
            for _ in range(abs(offset)):
                heading = execute("return document.querySelector('h1').textContent")
                execute("document.querySelector('button[aria-label=\"' + arguments[0] + '\"]').click()", direction)
                wait_for(lambda: execute("return document.querySelector('h1').textContent") != heading,
                         "the selected day")
            view = execute(view_script, sample.isoformat())
            assert view["logPath"] == str(log), "The app selected an unexpected log."
            assert view["totals"] == {"workMinutes": 285, "slackMinutes": 45}, view["totals"]
            assert execute("return document.querySelector('h1').textContent") == view["periodLabel"], "The displayed day differs from the sample day."
            wait_for(lambda: execute("return document.querySelector('table').textContent.includes('Coffee **')"),
                     "sample activities")
            images = ROOT / "docs/images"
            staged = folder / "images"
            staged.mkdir()

            def screenshot(name):
                # WebKit's WebDriver screenshot can hang with an HTML modal open.
                # Read native window pixels instead, as the package smoke tests do.
                import gi
                gi.require_version("Gdk", "3.0")
                from gi.repository import Gdk
                time.sleep(0.4)  # Let the native WebKit frame paint after layout changes.
                windows = subprocess.check_output(
                    ["xdotool", "search", "--onlyvisible", "--name", "^rs-timelog$"], text=True,
                ).splitlines()
                assert len(windows) == 1, "Expected one app window on the private display."
                # Ask X11 for fresh geometry; GDK can cache the old size after resize.
                geometry = dict(line.split("=", 1) for line in subprocess.check_output(
                    ["xdotool", "getwindowgeometry", "--shell", windows[0]], text=True,
                ).splitlines())
                pixels = Gdk.pixbuf_get_from_window(
                    Gdk.get_default_root_window(), int(geometry["X"]), int(geometry["Y"]),
                    int(geometry["WIDTH"]), int(geometry["HEIGHT"]),
                )
                assert pixels is not None, "The native app window has no pixels."
                pixels.savev(str(staged / name), "png", [], [])
                print(f"Captured {name} from the native window.", flush=True)

            screenshot("main-window.png")
            request("POST", f"session/{session}/window/rect", {"width": 1000, "height": 700})
            execute("document.querySelector('button[aria-label=\"Menu\"]').click()")
            wait_for(lambda: execute("return !!document.querySelector('[data-menu-action=reports]')"),
                     "the header menu")
            execute("document.querySelector('[data-menu-action=reports]').click()")
            preview = "document.querySelector('textarea[aria-label=\"Report preview\"]')?.value || ''"
            wait_for(lambda: "Mail" in execute("return " + preview), "the report preview")
            controls = execute("return [...document.querySelectorAll('dialog select')].map(select => select.value)")
            assert controls == ["day", "categorized"], f"Unexpected report period/style: {controls}"
            report_text = execute("return " + preview)
            assert report_text.startswith(f"Daily report ({sample})"), "The report date differs from the sample."
            assert "Project Atlas" in report_text
            screenshot("report.png")
            assert hashlib.sha256(log.read_bytes()).digest() == original, "Capture changed the sample log."
            # Publish neither image until both captures and every check have passed.
            # Keep copies so a filesystem error during replacement can restore the pair.
            images.mkdir(exist_ok=True)
            previous = {name: (images / name).read_bytes() if (images / name).exists() else None
                        for name in ("main-window.png", "report.png")}
            try:
                for name in previous:
                    shutil.copyfile(staged / name, images / name)
            except OSError:
                for name, content in previous.items():
                    if content is None:
                        (images / name).unlink(missing_ok=True)
                    else:
                        (images / name).write_bytes(content)
                raise
            print(f"Captured both native screenshots; sample log unchanged ({sample}).")
        finally:
            try:
                if session:
                    request("DELETE", f"session/{session}")
            finally:
                driver.terminate()
                try:
                    driver.wait(timeout=10)
                except subprocess.TimeoutExpired:
                    driver.kill()
                    driver.wait()


if __name__ == "__main__":
    if sys.platform != "linux" or len(sys.argv) not in (2, 3):
        sys.exit("Usage on Linux: mise exec -- python3 docs/examples/capture-screenshots.py /absolute/path/to/rs-timelog")
    application = Path(sys.argv[1]).resolve(strict=True)
    if len(sys.argv) == 2:
        subprocess.run(["dbus-run-session", "--", "xvfb-run", "-a", "-s", "-screen 0 1280x900x24",
                        sys.executable, str(Path(__file__).resolve()), str(application), "--isolated"], check=True)
    elif sys.argv[2] == "--isolated":
        capture(application)
    else:
        sys.exit("Unknown capture option.")
