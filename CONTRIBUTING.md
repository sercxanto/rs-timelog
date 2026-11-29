# Contributing to rs-timelog

This is the contributor guide, for people and for coding agents. What the program does for its
users is described in the [README](README.md).

## Design documents

They are written in German.

- [Design of version 1](docs/superpowers/specs/2026-11-26-rs-timelog-design.md): binding. Section
  12 lists the four stages.
- [Briefing](rs-timelog-briefing.md): part of the design. Its section "Fakten zu gtimelog" is the
  binding description of the behaviour to reproduce. Where the two differ, the design wins.
- [Plan of stage 1](docs/superpowers/plans/2026-11-26-etappe-1-fundament.md) and
  [plan of stage 2](docs/superpowers/plans/2026-11-28-etappe-2-eingabe.md). Each stage gets its own
  plan.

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

The dev container in `.devcontainer/` has everything needed to build for Linux and to cross-check
Windows. Its build output goes to `$CARGO_TARGET_DIR`, not to `./target`.

Without it you need:

- Rust 1.91 or newer, with `rustfmt` and `clippy`
- Node.js `^22.22.2`, `^24.15.0` or 26 and newer; the [end-to-end tests](#end-to-end-tests) need
  more recent ones
- the [system libraries Tauri needs](https://v2.tauri.app/start/prerequisites/); the CI installs
  those listed as `LINUX_PACKAGES` in [ci.yml](.github/workflows/ci.yml) on Ubuntu
- Python 3 for the compatibility test

macOS packages cannot be built in the dev container; use the CI or a Mac.

## Build, test and lint

Commands are run from the repository root unless they change the folder themselves. Install the
npm packages first and build the interface, which the app embeds:

```sh
(cd app && npm ci && npm run build)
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
(cd app && npm run lint)
(cd app && npm run format:check)
(cd app && npm run typecheck)
(cd app && npm test)
```

To format:

```sh
cargo fmt
(cd app && npx prettier --write .)
```

All of these must pass, and test output must be free of warnings. Git checks out every file with LF
line endings (see `.gitattributes`); the log files in `tests/compat/fixtures` keep their exact
bytes.

The Tauri crates and the npm packages belonging to them have to be on the same minor version:
`tauri` and `@tauri-apps/api`, and each `tauri-plugin-*` and its `@tauri-apps/plugin-*`.
`tauri build` fails otherwise. Dependabot opens separate pull requests for Cargo and npm, so bump
both sides together in one change.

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

It needs network access to pypi.org and files.pythonhosted.org. It downloads gtimelog 0.12.0,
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
- `tauri-driver`: `cargo install tauri-driver --locked`. The CI and the Dockerfile pin version
  2.2.0. The dev container image has both once it is rebuilt; until then install them by hand,
  once.
- Node.js `>=22.23.4 <23`, `>=24.22.1 <25` or `>=26.12.1`, which the WebdriverIO packages require.
  That is newer than the general line above.
- free ports 4444 and 4445. The run refuses to start if something listens on them.

Build the app with the configuration in `app/e2e/tauri.e2e.json` added. On Windows it opens the
debugging port of WebView2 through the configuration: when the app runs with admin rights, as on
GitHub's runners, WebView2 ignores the arguments `msedgedriver` sets in the environment. Other
systems ignore it. On Linux, run the tests under a session bus, which the single instance needs:

```sh
(cd app && npm run tauri build -- --debug --no-bundle --config e2e/tauri.e2e.json && dbus-run-session -- npm run e2e)
```

The configuration lists the window again, because Tauri replaces lists when it merges. Keep it in
line with `app/src-tauri/tauri.conf.json`.

Without a display, put `xvfb-run -a` in front of `npm run e2e`, as the CI does. On Linux the tests
use a temporary home folder and do not touch your settings.

**Windows:** the tests write to the real settings below `%APPDATA%`, because Windows does not let
the known folders be redirected. They run only with the environment variable `CI=true`. An existing
`settings.toml` is backed up as `settings.toml.e2e-backup` and put back afterwards. If a crashed
run left that backup behind, the next run refuses to start: move it back to `settings.toml`, or
delete it, first.

**macOS** is not supported: there is no WebDriver for WKWebView.

## Running the app

The app uses the settings and the log file of the user who runs it. To try changes without
touching real data, give it a temporary home folder. In the dev container:

```sh
(
  sandbox=$(mktemp -d)
  env -u GTIMELOG_HOME HOME="$sandbox" XDG_CONFIG_HOME="$sandbox/config" \
    XDG_DATA_HOME="$sandbox/data" cargo tauri dev
)
```

The window appears on the container's desktop: open <http://localhost:6080> (noVNC, password
`vscode`). Stop the app with Ctrl+C. Plain `cargo tauri dev` runs it with the container user's
files. Both need the npm packages installed.

The app runs only once per session (the single instance plugin, keyed by the app identifier). If
your installed rs-timelog is running, the sandboxed app exits at once and only brings that one
forward, and that one writes to your real log. Quit it first. On Linux, you can also put
`dbus-run-session --` in front of `cargo tauri dev`, which gives the sandbox a session bus of its
own.

Outside the dev container, `(cd app && npm run tauri dev)` starts it with your own files. The
temporary home above is not meant for that case: rustup, for example, looks for its toolchains
below `HOME`.

## Packages

In the dev container, this builds the `.deb` and the AppImage for the architecture of the machine
into `$CARGO_TARGET_DIR/release/bundle/`:

```sh
cargo tauri build
```

Local packages are for testing. Official ones come from the CI only.

## Windows cross-check

The dev container can compile for Windows x86_64 with
[cargo-xwin](https://github.com/rust-cross/cargo-xwin), but cannot run the result. cargo-xwin
downloads Microsoft's CRT and Windows SDK, which means accepting their license terms.

```sh
cargo xwin clippy --workspace --all-targets --target x86_64-pc-windows-msvc -- -D warnings
cargo xwin test --workspace --no-run --target x86_64-pc-windows-msvc
cargo tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc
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
weekly.

Pushes and pull requests that change nothing but documentation (Markdown files, `docs/`,
`LICENSE`) start no run; tags always do. A branch pushed without a pull request is not tested: open
a draft pull request for that.

A release is made by a tag:

1. Set `version` under `[workspace.package]` in the root `Cargo.toml`, the only place where it is
   written. Then update `Cargo.lock`:

   ```sh
   cargo update --workspace
   ```

2. Commit both files and get the commit into `main`.
3. Tag that commit `v<version>`, for example `v1.2.3` for version `1.2.3`, and push the tag.

The workflow then builds the packages and creates a GitHub release with generated notes and the
files listed in the [README](README.md#installation), without the command line tool. It fails if
tag and version differ, or if one of the files is missing. The names of these files and of those of
the command line tool are written out in the workflow, so change them there and in the README
together.
