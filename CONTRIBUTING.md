# Contributing to rs-timelog

This is the contributor guide, for people and for coding agents. What the program does for its
users is described in the [README](README.md).

## Design documents

Write design documents and implementation plans in English, regardless of the language used in
discussion. Use the actual localized UI text when documenting or testing a translation.

- [Design of version 1](docs/superpowers/specs/2026-11-26-rs-timelog-design.md): binding. Section
  12 lists the four stages.
- [Briefing](rs-timelog-briefing.md): part of the design. Its section "Fakten zu gtimelog" is the
  binding description of the behaviour to reproduce. Where the two differ, the design wins.
- [Plan of stage 1](docs/superpowers/plans/2026-11-26-etappe-1-fundament.md) and
  [plan of stage 2](docs/superpowers/plans/2026-11-28-etappe-2-eingabe.md), and
  [plan of stage 3](docs/superpowers/plans/2026-11-29-etappe-3-ansichten-und-berichte.md).

[Open points](docs/open-points.md) lists what reviews have left open. Check it when planning a
stage, and delete entries that are done.

## Ground rules

- **When in doubt, behave like gtimelog 0.12.** Deviate only where the design says so.
- **Clean room.** gtimelog is licensed under the GPL-2, rs-timelog under the Apache License 2.0.
  Never copy code or test data from gtimelog into this repository. You may read its
  `src/gtimelog/timelog.py` to learn how it behaves, then implement that behaviour in your own
  words. Write test fixtures yourself. The compatibility test downloads gtimelog at run time as a
  reference; the download is never committed or shipped.
- The user interface only displays. Totals, durations, dates and everything else it shows are
  computed in Rust. It does no date arithmetic; formatting minutes as `H:MM` is fine.
- Code, identifiers, comments and new documentation are in English. Commit messages are in English
  too and follow [Conventional Commits](https://www.conventionalcommits.org/).

## Rules for the log file

gtimelog must always be able to read the file, and nothing may be lost unnoticed. A change that
breaks one of these rules is a bug.

- **Append only.** The file is changed by writing at its end, and in no other way: no truncating,
  rewriting or replacing, not even to repair something.
- **Read it afresh** directly before every append, because other programs change it too. What gets
  appended is computed from that state.
- **Never guess the file.** If an unusable settings file may name a log file that cannot be told
  from it, the app refuses to append anywhere.
- Append in append mode, as one buffer in one `write_all`. If the last line has no terminator, add
  one first. A blank line comes before the first entry of a new virtual day.
- **Keep the line endings** of the file (those of its first terminated line). A file without any
  gets the platform's: CRLF on Windows, LF elsewhere.
- Write UTF-8 without a byte order mark. A file starting with a UTF-16 byte order mark is not
  appended to.
- **Tolerate** a byte order mark, invalid UTF-8 (shown with replacement characters) and mixed line
  endings when reading.
- **Report, do not hide.** Invalid lines do not count, as in gtimelog, and unsorted entries are
  sorted by time. Both become diagnostics with line numbers, as do invalid UTF-8 and a byte order
  mark. Blank lines and `#` comments are not invalid.
- No new syntax in the file. Timestamps are local time as `YYYY-MM-DD HH:MM`, without seconds or
  time zone.

All access to the contents of the log file goes through `timelog-file`. The app keeps what it read
of the log in a cache. It is for display only (suggestions, history, footer) and is never used for
appending.

## Repository layout

| Path | Content |
| --- | --- |
| `crates/timelog-core` | Domain logic: parsing and diagnostics, virtual midnight, durations and totals, the text to append, gtimelog's paths, the settings format, the import of gtimelog's settings. No Tauri and no I/O; the current time, the environment and file contents are passed in. |
| `crates/timelog-file` | Reads the log file, appends to it and creates it. |
| `crates/timelog-cli` | `rs-timelog-cli`: prints totals and appends entries. Used to compare with gtimelog. |
| `app/src-tauri` | The Tauri shell, crate `rs-timelog`: commands, the data sent to the interface, settings file, first start, `gsettings` calls, file watching, opening the editor. |
| `app/src` | The user interface, React and TypeScript, built with Vite. |
| `app/src/bindings` | TypeScript types generated from Rust. Do not edit. |
| `app/e2e` | End-to-end tests (WebdriverIO and `tauri-driver`). |
| `tests/compat` | Compatibility test against gtimelog. |
| `.devcontainer` | Development container. |
| `.github` | CI workflow and Dependabot configuration. |

## Development environment

Use [mise](https://mise.jdx.dev/getting-started.html) 2026.11.14 or newer. It installs the Node.js
version from `mise.toml` and uses rustup to install the compiler and components in
`rust-toolchain.toml`. It can reuse an existing rustup or install it if needed. `mise.lock` and the
profile lockfiles are shared with CI.

For native development, install the [Tauri system prerequisites](https://v2.tauri.app/start/prerequisites/):

- **Linux:** a native compiler, `pkg-config` and the system libraries. See `LINUX_PACKAGES` in
  [ci.yml](.github/workflows/ci.yml) for the Ubuntu packages.
- **macOS:** Xcode or the Xcode Command Line Tools for native development.
- **Windows:** Microsoft C++ Build Tools with the Windows SDK, and WebView2. The common commands
  work in native PowerShell; Bash and WSL are not needed.

Review the project configuration, then run `mise trust` and `mise install --locked` from the
repository root. Alternatively, open the repository in the **Dev Container**: it installs the
system packages in the image and runs the locked tool installation on creation, as `vscode`.
The `rs-timelog-tools` Docker volume keeps mise's tools, the rustup toolchains and Cargo's home
across rebuilds. The container also keeps its own `app/node_modules` volume so switching between
the host and container does not reuse platform-specific npm binaries. Build output is in
`$CARGO_TARGET_DIR` (`/var/cache/cargo-target`), not `./target`.

Use the same commands in both environments:

```sh
mise run setup    # Install frontend dependencies; repeat after package-lock.json changes.
mise run dev      # Start the app with your own settings and log.
mise run build    # Build the frontend and Rust workspace.
mise run check    # Run Rust and frontend tests, lint, formatting and type checks.
```

Use `mise exec -- <command>` for individual commands without activating a shell. For VS Code,
make the [mise shims visible to the editor](https://mise.jdx.dev/ide-integration.html) and restart
the editor after a PATH change. On Windows, add `%LOCALAPPDATA%\mise\shims` to your user Path.
The dev container already exposes its shims to VS Code. If rust-analyzer sees the wrong toolchain,
compare its logs with `mise exec -- rustup show active-toolchain` and
`mise exec -- rustc --print sysroot` from the workspace.

macOS packages cannot be built in the dev container; use the CI or a Mac.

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
cargo build --workspace
cargo test --workspace
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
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

The Tauri crates and the npm packages belonging to them have to be on the same minor version:
`tauri` and `@tauri-apps/api`, and each `tauri-plugin-*` and its `@tauri-apps/plugin-*`.
`tauri build` fails otherwise. Dependabot opens separate pull requests for Cargo and npm, so bump
both sides together in one change.

### Build cache cleanup

After completing a feature, run the cleanup below once after the final build and test checks,
before handing the work back. This also applies when finishing a Superpowers workflow. This is
a manual finishing step; no cron job or compiler wrapper is required.

Use [cargo-autoprune](https://github.com/s00d/cargo-autoprune) 0.1.2. If it is missing, install it
once:

```sh
mise exec -- cargo install --locked --version 0.1.2 cargo-autoprune
```

From the repository root:

```sh
mise exec -- cargo autoprune status
mise exec -- cargo autoprune --max-size 10G
mise exec -- cargo autoprune status
```

The commands use `CARGO_TARGET_DIR` when set (`/var/cache/cargo-target` in the dev container),
otherwise `./target`. Cleanup covers all projects sharing that directory. The budget is **10 GiB
per profile directory**, including each cross-compilation profile, not 10 GiB for the whole
cache. Keep the default 600-second grace period. Add `--dry-run` to the cleanup command to
preview deletions.

The tool removes superseded artifacts and, when needed, the oldest remaining intermediate
artifacts to meet the budget. It takes Cargo's locks before deleting. Finish the current task's
checks first; other sessions sharing the cache may make cleanup wait. Needed artifacts are
rebuilt on the next build. Final programs and packages are retained, so the complete cache may
exceed the budget. Report the cleanup result, or why it could not run, in the handoff.

## TypeScript bindings

The types in `app/src-tauri/src/dto.rs` are exported to `app/src/bindings` by
[ts-rs](https://github.com/Aleph-Alpha/ts-rs) when the tests run. The export is configured in
`.cargo/config.toml`, so run cargo inside the repository. Commit the result with the change that
caused it; the CI fails if the committed files are out of date.

After removing or renaming a type, regenerate from scratch so that no stale file stays behind:

```sh
rm -r app/src/bindings
cargo test -p rs-timelog
```

## Compatibility test

```sh
cargo build -p timelog-cli
tests/compat/run.sh "${CARGO_TARGET_DIR:-target}/debug/rs-timelog-cli"
```

It needs Bash, system Python 3 and network access to pypi.org and files.pythonhosted.org. CI runs
it on Linux. It downloads gtimelog 0.12.0,
checks it against the checksum PyPI publishes and puts `timelog.py` into the git-ignored
`tests/compat/.cache/`. For the log files in `tests/compat/fixtures` it compares the day, week and
month totals of both programs, and checks what gtimelog reads after `rs-timelog-cli` has appended
entries. It also compares time corrections byte for byte with gtimelog (the correction cases in
`tests/compat/compare.py`), for each virtual midnight. Run it after any change to parsing, totals,
time corrections or appending. The test passes the text to `rs-timelog-cli append` after `--`, which
a text that starts with `-` (a correction like `-15 Mail`) needs.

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
file, then check switching logs, German settings and reports, and persistence across a restart.

**Windows:** the tests write to the real settings below `%APPDATA%`, because Windows does not let
the known folders be redirected. They run only with the environment variable `CI=true`. An existing
`settings.toml` is backed up as `settings.toml.e2e-backup` and put back afterwards. If a crashed
run left that backup behind, the next run refuses to start: move it back to `settings.toml`, or
delete it, first. On a Windows test runner, use the same build command and run
`mise -C app -E e2e exec -- npm run e2e` directly, without `dbus-run-session`.

**macOS** is not supported: there is no WebDriver for WKWebView.

## Running the app

The app uses the settings and the log file of the user who runs it. To try changes without
touching real data, give it a temporary home folder. In the dev container:

```sh
mise -C app exec -- bash -c '
  set -e
  sandbox=$(mktemp -d)
  cleanup() { rm -rf -- "$sandbox"; }
  trap cleanup EXIT
  env -u GTIMELOG_HOME HOME="$sandbox" XDG_CONFIG_HOME="$sandbox/config" \
    XDG_DATA_HOME="$sandbox/data" npm run tauri dev
'
```

The window appears on the container's desktop: open <http://localhost:6080> (noVNC, password
`vscode`). Stop the app with Ctrl+C. Plain `mise run dev` runs it with the container user's
files. Both need the npm packages installed.

The app runs only once per session (the single instance plugin, keyed by the app identifier). If
your installed rs-timelog is running, the sandboxed app exits at once and only brings that one
forward, and that one writes to your real log. Quit it first. On Linux, you can also put
`dbus-run-session --` in front of `npm run tauri dev`, which gives the sandbox a session bus of its
own.

Outside the dev container, `mise run dev` starts it with your own files. The temporary home above
relies on the container's fixed tool directories; on a native setup rustup can look for its
toolchains below `HOME`.

## Packages

In the dev container, this builds the `.deb` and the AppImage for the architecture of the machine
into `$CARGO_TARGET_DIR/release/bundle/`:

```sh
mise -C app exec -- npm run tauri build -- --locked
```

Local packages are for testing. Official ones come from the CI only.

### Package smoke tests

[Stage 4's plan](docs/superpowers/plans/2026-11-30-etappe-4-desktop-und-einstellungen.md)
describes the desktop acceptance checks. The [CI workflow](.github/workflows/ci.yml) runs the
[scripts](.github/scripts) against the packages it builds. The Linux smoke job downloads the Linux
artifact onto a fresh runner and installs the .deb before adding its test tools. For reproduction,
use the same commands and packages on disposable runners or VMs with their own desktop sessions.

- On Linux, install the `.deb` and run `.github/scripts/smoke-linux.sh deb /path/to/rs-timelog.deb`.
  It launches the installed desktop entry by ID and checks the renderer environment, painted web
  content, host editor, closing, reopening and keyboard focus in a private D-Bus/Xvfb/Openbox
  session. Install the smoke-test dependencies listed in the CI workflow.
- Run `.github/scripts/smoke-linux.sh appimage-first-start /path/to/rs-timelog.AppImage` on a
  runner without the gtimelog schema. It checks that the unseeded AppImage paints its welcome
  heading in Xfce and creates an empty log only after Continue.
- Run `mise -E e2e exec -- .github/scripts/smoke-linux.sh appimage /path/to/rs-timelog.AppImage`
  for AppImage startup, GSettings import, the host Mousepad editor and English and German report
  exports. This mode starts a full Xfce desktop in a new D-Bus/Xvfb session and needs the installed
  gtimelog schema. Run the same command with `appimage-rollover` instead of `appimage` to check the
  visible virtual-day change in a separate Openbox session with `libfaketime`.
- The Windows script installs NSIS silently and launches the installed and portable programs in
  turn. It uses the runner's settings directory with backup and restore, and refuses to run
  without `CI=true`.
- The macOS script verifies both universal architectures and the ad-hoc signature in the
  mounted DMG and the extracted ZIP. It checks both app windows in a graphical login session.
  With macOS Accessibility and keyboard automation available, it also checks Cmd+W, reopening
  through the native Window menu and Control+0, and Cmd+Q with the window hidden. It tests English
  in the DMG and German in the ZIP and reports which checks the runner could not exercise.

## Windows cross-check

The dev container can compile for Windows x86_64 with
[cargo-xwin](https://github.com/rust-cross/cargo-xwin), but cannot run the result. cargo-xwin
downloads Microsoft's CRT and Windows SDK, which means accepting their license terms.

```sh
mise run build:frontend
mise exec -- cargo xwin clippy --locked --workspace --all-targets --target x86_64-pc-windows-msvc -- -D warnings
mise exec -- cargo xwin test --locked --workspace --no-run --target x86_64-pc-windows-msvc
mise -C app exec -- npm run tauri build -- --runner cargo-xwin --target x86_64-pc-windows-msvc -- --locked
```

The last command builds the NSIS installer and the `.exe`. Linker warnings `LNK4099` about missing
debug files come from the downloaded SDK. Keep the manifest that `app/src-tauri/build.rs` embeds in
the app and its test programs: without it they do not start on Windows.

## CI and releases

The [workflow](.github/workflows/ci.yml) runs on pull requests, on pushes to `main` and on
version tags: formatting, Clippy and the Rust tests on Linux, Windows and macOS, the checks of the
user interface, the compatibility test, and then the packages for all three systems, uploaded as
artifacts of the run. `rs-timelog-cli` is built there too and uploaded as separate artifacts,
`rs-timelog-cli-<runner>`. Cargo runs with `--locked`, so commit `Cargo.lock` along with every
change of dependencies. Dependabot proposes updates of Cargo and npm packages and of the actions
weekly. Pin every external action to a full commit SHA and keep its release version in an
inline comment, so reviews and Dependabot updates remain readable.

Update tool pins in `mise.toml`, `rust-toolchain.toml` or the relevant `mise.<profile>.toml` in
a pull request. Regenerate the locks with `mise -E e2e,devcontainer lock` and `mise lock rust`
(select Rust explicitly because it is declared in `rust-toolchain.toml`). Verify with
`mise -E e2e,devcontainer lock --check`, and commit the updated locks with the config. If updating
the mise bootstrap version, also update the container download and CI pin.

Pushes and pull requests that change nothing but documentation (Markdown files, `docs/`,
`LICENSE`) start no run; tags always do. A branch pushed without a pull request is not tested: open
a draft pull request for that.

Releases stay in the `0.x` series for now. A release is made by a tag:

1. Set `version` under `[workspace.package]` in the root `Cargo.toml`, the only place where it is
   written. Then update `Cargo.lock`:

   ```sh
   cargo update --workspace
   ```

2. Commit both files and get the commit into `main`.
3. Tag that commit `v<version>`, for example `v0.2.0` for version `0.2.0`, and push the tag.

The workflow then builds the packages and creates a GitHub release with generated notes and the
files listed in the [README](README.md#installation), without the command line tool. It fails if
tag and version differ, or if one of the files is missing. The names of these files and of those of
the command line tool are written out in the workflow, so change them there and in the README
together.
