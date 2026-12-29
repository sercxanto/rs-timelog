# Testing

[Contributor guide](../CONTRIBUTING.md) · [Development](development.md) · [Packages and releases](releases.md)

## Build, test and lint

For individual checks, the commands below assume a mise-activated shell (or use `mise exec`).
Run Cargo commands from the repository root and npm commands from `app`, unless a task sets the
working directory. Install the npm packages first and build the interface, which the app embeds:

```sh
mise run setup
mise run build:frontend
```

Rust:

```sh
cargo build --locked --workspace
cargo test --locked --workspace
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
```

User interface:

```sh
mise run check:frontend
```

To format:

```sh
cargo fmt
mise -C app exec -- npx prettier --write .
```

All of these must pass, and test output must be free of warnings. Git checks out every file with LF
line endings (see `.gitattributes`); the log files in `tests/compat/fixtures` keep their exact
bytes.

## Compatibility test

```sh
cargo build --locked -p timelog-cli
tests/compat/run.sh "${CARGO_TARGET_DIR:-target}/debug/rs-timelog-cli"
```

It needs Bash and system Python 3. The first run needs network access to files.pythonhosted.org;
CI runs it on Linux. The harness has these policies:

- **Pinned reference.** `tests/compat/fetch_gtimelog.py` holds the file name, URL and SHA-256 of the
  gtimelog 0.12.0 wheel. Only bytes with that checksum are used, and a checksum mismatch fails at
  once and is not tried again. The wheel is cached in the git-ignored `tests/compat/.cache/`; a
  cached wheel with the right checksum needs no network at all. `timelog.py` is taken from it. To
  move to another release, take the three values from its file list on PyPI, check them against
  `https://pypi.org/pypi/gtimelog/<version>/json` and update `VERSION` too.
- **Network failures.** A download is tried three times, pausing 2 and then 4 seconds, after a
  connection error, a timeout, a short read, a 5xx or a 429. Any other HTTP status fails at once.
  Failure ends with a short message and exit code 1, not a traceback.
- **The program under test** is given as a path with a directory part, for example
  `target/debug/rs-timelog-cli` or `./rs-timelog-cli`. A bare name is refused, because it would be
  searched in `PATH` (on Windows also in the current directory), and so is a file that cannot run.
  The path is made absolute before use.
- **What is compared.** For the log files in `tests/compat/fixtures` it compares the day, week and
  month totals of both programs, and checks what gtimelog reads after `rs-timelog-cli` has appended
  entries. This includes days without entries: every gap in a log and days 1, 8, 40 and 400 days
  before and after it, so that empty days, weeks and months must come out as zero in both. The run
  fails if no empty window of one of the three kinds was compared. It also compares time corrections
  byte for byte with gtimelog (the correction cases in `tests/compat/compare.py`), for each virtual
  midnight.

`tests/compat/run.sh` first runs `tests/compat/test_harness.py`, unit tests of these policies that
need no network. Run the compatibility test after any change to parsing, totals, time corrections or
appending. The test passes the text to `rs-timelog-cli append` after `--`, which a text that starts
with `-` (a correction like `-15 Mail`) needs.

## End-to-end tests

The tests in `app/e2e` start the built app and drive it with
[WebdriverIO](https://webdriver.io/) through `tauri-driver`. They need:

- the WebDriver of the system: `webkit2gtk-driver` (apt) on Linux; on Windows `msedgedriver.exe`
  that fits the installed WebView2 (the CI downloads it)
- `tauri-driver`: `mise -E e2e install --locked` installs the pinned driver on Linux and Windows.
  The container loads the `e2e` profile automatically and includes `webkit2gtk-driver`.
- The Node.js version provided by mise, which meets WebdriverIO's requirements.
- free ports 4444 and 4445. The run refuses to start if something listens on them.

Build the app with the configuration in `app/e2e/tauri.e2e.json` added. On Windows it opens the
debugging port of WebView2 through the configuration: when the app runs with admin rights, as on
GitHub's runners, WebView2 ignores the arguments `msedgedriver` sets in the environment. Other
systems ignore it. On Linux, run the tests under a session bus, which the single instance needs:

```sh
mise -C app -E e2e exec -- npm run tauri build -- --debug --no-bundle --config e2e/tauri.e2e.json -- --locked
mise -C app -E e2e exec -- dbus-run-session -- npm run e2e
```

The configuration lists the window again, because Tauri replaces lists when it merges. Keep it in
line with `app/src-tauri/tauri.conf.json`.

Without a display, put `xvfb-run -a` in front of `npm run e2e`, as the CI does. On Linux the tests
use a temporary home folder. The tests seed two synthetic logs and an English Stage 3-style TOML
file, then check switching logs, English and German report previews, and settings persistence
across a restart.

**Windows:** the tests write to the real settings below `%APPDATA%`, because Windows does not let
the known folders be redirected. They run only with the environment variable `CI=true`. An existing
`settings.toml` is backed up as `settings.toml.e2e-backup` and put back afterwards. If a crashed
run left that backup behind, the next run refuses to start: move it back to `settings.toml`, or
delete it, first. On a Windows test runner, use the same build command and run
`mise -C app -E e2e exec -- npm run e2e` directly, without `dbus-run-session`.

**macOS** is not supported: there is no WebDriver for WKWebView.

## Package smoke tests

[Stage 4's plan](superpowers/plans/2026-11-30-etappe-4-desktop-und-einstellungen.md)
describes the desktop acceptance checks. The [CI workflow](../.github/workflows/ci.yml) runs the
[scripts](../.github/scripts) against the packages it builds.

| Job | Desktop artifact |
| --- | --- |
| Linux checks and packages | `rs-timelog-ubuntu-22.04` |
| Windows checks and packages | `rs-timelog-windows-latest` |
| macOS checks and packages | `rs-timelog-macos-latest` |

Open the run in **Actions** to download the packages. Read the Windows and macOS package smoke
results in their platform job logs. Packages are uploaded before smoke tests so they are available
for diagnosis. A smoke failure blocks a tagged release. Read the warnings for native assertions
that the runner had to skip. For macOS on a pull request, see
[Request a macOS run](releases.md#request-a-macos-run).

The **Linux package smoke tests** job downloads only the Linux artifact onto a fresh Ubuntu 22.04
runner. It installs the .deb before adding its test tools and runs the first-start AppImage
check before installing the gtimelog schema. For reproduction, use the same commands and packages
on disposable runners or VMs with their own desktop sessions.

- On Linux, install the `.deb` and run `.github/scripts/smoke-linux.sh deb /path/to/rs-timelog.deb`.
  It launches the installed desktop entry by ID and checks the renderer environment, painted web
  content, host editor, closing, reopening and keyboard focus in a private D-Bus/Xvfb/Openbox
  session. Install the smoke-test dependencies listed in the CI workflow.
- Run `.github/scripts/smoke-linux.sh appimage-first-start /path/to/rs-timelog.AppImage` on a
  runner without the gtimelog schema. It checks that the unseeded AppImage paints its welcome
  heading in Xfce and creates an empty log only after Continue.
- Run `mise -E e2e exec -- .github/scripts/smoke-linux.sh appimage /path/to/rs-timelog.AppImage`
  for AppImage startup, GSettings import, the host Mousepad editor and one English report export.
  It compares both the clipboard and the file written through the native save dialog with the
  preview, and checks that the log stays unchanged. This mode starts a full Xfce desktop in a
  new D-Bus/Xvfb session and needs the installed gtimelog schema. Run the same command with
  `appimage-rollover` instead of `appimage` to check the
  visible virtual-day change in a separate Openbox session with `libfaketime`.
- The Windows script installs NSIS silently and launches the installed and portable programs in
  turn. It uses the runner's settings directory with backup and restore, and refuses to run
  without `CI=true`.
- The macOS script verifies both universal architectures and the ad-hoc signature in the
  mounted DMG and the extracted ZIP. On the Intel runner it launches the `x86_64` slice of
  each app and checks both windows in a graphical login session.
  With macOS Accessibility and keyboard automation available, it also checks Cmd+W, reopening
  through the native Window menu and Control+0, and Cmd+Q with the window hidden. It tests English
  in the DMG and German in the ZIP and reports which checks the runner could not exercise.

## Windows cross-check

Run all commands below, including `mise run setup:windows`, from the repository root in a
terminal **inside the running Linux Dev Container**. If VS Code is already connected to the
Dev Container, use its integrated terminal.

These commands compile for Windows x86_64 with
[cargo-xwin](https://github.com/rust-cross/cargo-xwin). Run the resulting programs on Windows.
cargo-xwin downloads Microsoft's CRT and Windows SDK. Run the cross-build only if you accept
their license terms.
See [development setup](development.md#development-environment) for when to repeat the
Windows tool installation.

The container starts with mise's `e2e` profile. The separate mise profile named `devcontainer`
provides cargo-xwin. The `setup:windows` task selects that profile internally to install the tool,
and `build:frontend` uses Node.js from the base configuration. For each cross-build command,
`-E devcontainer` selects the cargo-xwin profile and `exec --` runs the following command
in that mise environment.

```sh
mise run setup:windows
mise run build:frontend
mise -E devcontainer exec -- cargo xwin clippy --locked --workspace --all-targets --target x86_64-pc-windows-msvc -- -D warnings
mise -E devcontainer exec -- cargo xwin test --locked --workspace --no-run --target x86_64-pc-windows-msvc
mise -C app -E devcontainer exec -- npm run tauri build -- --runner cargo-xwin --target x86_64-pc-windows-msvc -- --locked
```

The last command builds the NSIS installer and the `.exe`. Linker warnings `LNK4099` about missing
debug files come from the downloaded SDK. Keep the manifest that `app/src-tauri/build.rs` embeds in
the app and its test programs: without it they do not start on Windows.
