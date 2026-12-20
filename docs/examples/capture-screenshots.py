"""Capture the real Linux app using only synthetic data and a private desktop.

Run through mise from the repository root, passing the built app's absolute path.
The helper reexecutes itself under a new D-Bus/Xvfb session. It needs the existing
Linux E2E tools, not an installed desktop package or a production log.

With `--review <absolute output directory>` it publishes nothing to docs/images and
instead writes captures of every dialog, in light and dark, for visual review.
"""

from contextlib import contextmanager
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


class ThemeNotApplied(RuntimeError):
    pass


@contextmanager
def app_session(application, gtk_theme=None, expect_dark=None, review=False):
    """Start the app on the sample log, select the sample day and yield the helpers.

    In review mode the temporary copies also enable archiving and start with old entries,
    so that the archive dialog has something to offer. The shipped fixtures stay as they are.
    """
    # Never attach to a driver that might use a real profile or another session.
    for port in (PORT, NATIVE_PORT):
        with socket.socket() as sock:
            sock.settimeout(0.5)
            if sock.connect_ex(("127.0.0.1", port)) == 0:
                raise RuntimeError(f"Capture port {port} already has a listener.")
    with tempfile.TemporaryDirectory(prefix="rs-timelog-screenshots-") as profile:
        folder = Path(profile)
        log = folder / "timelog.txt"
        fixture = (ROOT / "docs/examples/screenshot-timelog.txt").read_text()
        sample = date.fromisoformat(fixture.split()[0])
        old_entries = ""
        if review:
            old_entries = ("2026-08-10 09:00: arrived\n2026-08-10 10:30: Project Atlas: Early work\n"
                           "2026-08-10 12:00: Lunch **\n\n")
        log.write_text(old_entries + fixture)
        original = hashlib.sha256(log.read_bytes()).digest()
        config = folder / "config/io.github.sercxanto.rs-timelog"
        config.mkdir(parents=True)
        template = (ROOT / "docs/examples/screenshot-settings.toml").read_text()
        settings = template.replace("@LOG_FILE@", str(log))
        if review:
            settings += "archive = true\narchive-months = 2\n"
        (config / "settings.toml").write_text(settings)
        env = dict(os.environ, HOME=profile, XDG_CONFIG_HOME=str(folder / "config"),
                   XDG_DATA_HOME=str(folder / "data"), XDG_CACHE_HOME=str(folder / "cache"),
                   LC_ALL="C.UTF-8", TZ="UTC", WEBKIT_DISABLE_COMPOSITING_MODE="1")
        env.pop("GTIMELOG_HOME", None)
        if gtk_theme:
            env["GTK_THEME"] = gtk_theme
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

            def resize(width, height):
                request("POST", f"session/{session}/window/rect", {"width": width, "height": height})

            wait_for(lambda: execute("return !!document.querySelector('table[aria-label=Entries]')"),
                     "the entry table")
            if expect_dark is not None:
                dark = execute("return matchMedia('(prefers-color-scheme: dark)').matches")
                if dark != expect_dark:
                    raise ThemeNotApplied(
                        f"The webview reports prefers-color-scheme dark={dark}, expected {expect_dark}"
                        f" (GTK_THEME={gtk_theme}).")
            resize(1000, 600)
            view_script = """return window.__TAURI_INTERNALS__.invoke('get_log_view', {request:
                {date: arguments[0], period: 'day', detail: 'chronological', query: '', refresh: false}})"""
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

            def log_unchanged():
                assert hashlib.sha256(log.read_bytes()).digest() == original, "Capture changed the sample log."

            yield dict(execute=execute, request=lambda *a: request(*a), session=session, resize=resize,
                       screenshot=screenshot, staged=staged, log_unchanged=log_unchanged, sample=sample)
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


def open_report(app):
    execute = app["execute"]
    execute("document.querySelector('button[aria-label=\"Menu\"]').click()")
    wait_for(lambda: execute("return !!document.querySelector('[data-menu-action=reports]')"),
             "the header menu")
    execute("document.querySelector('[data-menu-action=reports]').click()")
    preview = "document.querySelector('textarea[aria-label=\"Report preview\"]')?.value || ''"
    wait_for(lambda: "Mail" in execute("return " + preview), "the report preview")
    controls = execute("return [...document.querySelectorAll('dialog select')].map(select => select.value)")
    assert controls == ["day", "categorized"], f"Unexpected report period/style: {controls}"
    report_text = execute("return " + preview)
    assert report_text.startswith(f"Daily report ({app['sample']})"), "The report date differs from the sample."
    assert "Project Atlas" in report_text


def capture(application):
    with app_session(application) as app:
        execute = app["execute"]
        app["screenshot"]("main-window.png")
        app["resize"](1000, 700)
        open_report(app)
        app["screenshot"]("report.png")
        app["log_unchanged"]()
        # Publish neither image until both captures and every check have passed.
        # Keep copies so a filesystem error during replacement can restore the pair.
        images = ROOT / "docs/images"
        images.mkdir(exist_ok=True)
        previous = {name: (images / name).read_bytes() if (images / name).exists() else None
                    for name in ("main-window.png", "report.png")}
        try:
            for name in previous:
                shutil.copyfile(app["staged"] / name, images / name)
        except OSError:
            for name, content in previous.items():
                if content is None:
                    (images / name).unlink(missing_ok=True)
                else:
                    (images / name).write_bytes(content)
            raise
        print(f"Captured both native screenshots; sample log unchanged ({app['sample']}).")


def press_escape(app):
    key = ""
    app["request"]("POST", f"session/{app['session']}/actions", {"actions": [{
        "type": "key", "id": "keyboard",
        "actions": [{"type": "keyDown", "value": key}, {"type": "keyUp", "value": key}],
    }]})


def open_from_menu(app, action):
    execute = app["execute"]
    wait_for(lambda: not execute("return !!document.querySelector('dialog[open]')"), "no open dialog")
    execute("document.querySelector('button[aria-label=\"Menu\"]').click()")
    wait_for(lambda: execute("return !!document.querySelector('[data-menu-action=' + arguments[0] + ']')", action),
             "the header menu")
    execute("document.querySelector('[data-menu-action=' + arguments[0] + ']').click()", action)
    wait_for(lambda: execute("return !!document.querySelector('dialog[open] h2')"), f"the {action} dialog")


def capture_dialog(app, name, action, ready):
    """Open one dialog from the menu, wait for its content, capture it and close it with Esc."""
    open_from_menu(app, action)
    wait_for(lambda: app["execute"]("return " + ready), f"the content of the {action} dialog")
    app["screenshot"](name)
    press_escape(app)
    wait_for(lambda: not app["execute"]("return !!document.querySelector('dialog[open]')"),
             f"the {action} dialog to close")


DIALOGS = (
    ("reports", "reports", "(document.querySelector('dialog[open] textarea')?.value || '').includes('Mail')"),
    ("settings", "settings", "!!document.querySelector('dialog[open] input[type=number]')"),
    ("shortcuts", "shortcuts", "!!document.querySelector('dialog[open] kbd, dialog[open] table, dialog[open] dl')"),
    ("about", "about", "document.querySelectorAll('dialog[open] p').length >= 4"),
    ("archive", "archive", "!document.querySelector('dialog[open] [role=status]')"),
)


def review_theme(application, theme, output, gtk_theme):
    with app_session(application, gtk_theme, expect_dark=(theme == "dark"), review=True) as app:
        execute = app["execute"]
        assert execute("return document.querySelector('button:disabled') !== null"), \
            "The main window shows no disabled button to review."
        app["screenshot"](f"{theme}-main.png")
        app["resize"](1000, 700)
        execute("document.querySelector('button[aria-label=\"Menu\"]').click()")
        wait_for(lambda: execute("return !!document.querySelector('[data-menu-action=reports]')"),
                 "the header menu")
        app["screenshot"](f"{theme}-menu.png")
        press_escape(app)
        wait_for(lambda: not execute("return !!document.querySelector('[data-menu-action=reports]')"),
                 "the header menu to close")
        for file_name, action, ready in DIALOGS:
            capture_dialog(app, f"{theme}-{file_name}.png", action, ready)
        app["resize"](400, 700)
        capture_dialog(app, f"{theme}-settings-narrow.png", "settings", DIALOGS[1][2])
        # The archive dialog was only looked at, never confirmed.
        app["log_unchanged"]()
        for image in sorted(app["staged"].iterdir()):
            shutil.copyfile(image, output / image.name)


def review(application, output):
    output.mkdir(parents=True, exist_ok=True)
    review_theme(application, "light", output, None)
    failures = []
    for gtk_theme in ("Adwaita:dark", "Adwaita-dark"):
        try:
            review_theme(application, "dark", output, gtk_theme)
            break
        except ThemeNotApplied as failure:
            failures.append(str(failure))
    else:
        raise RuntimeError("Dark mode cannot be forced: " + " ".join(failures))
    print(f"Wrote the review captures to {output}.")


def usage():
    sys.exit("Usage on Linux: mise exec -- python3 docs/examples/capture-screenshots.py "
             "/absolute/path/to/rs-timelog [--review /absolute/output/directory]")


if __name__ == "__main__":
    args = sys.argv[1:]
    if sys.platform != "linux" or not args:
        usage()
    isolated = args[-1] == "--isolated"
    if isolated:
        args.pop()
    review_dir = None
    if len(args) == 3 and args[1] == "--review":
        review_dir = Path(args[2])
        if not review_dir.is_absolute():
            sys.exit("The --review directory must be an absolute path.")
    elif len(args) != 1:
        usage()
    application = Path(args[0]).resolve(strict=True)
    if not isolated:
        subprocess.run(["dbus-run-session", "--", "xvfb-run", "-a", "-s", "-screen 0 1280x900x24",
                        sys.executable, str(Path(__file__).resolve()), *sys.argv[1:], "--isolated"], check=True)
    elif review_dir:
        review(application, review_dir)
    else:
        capture(application)
