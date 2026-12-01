# Open points

What the reviews and package checks have left open. Remove entries when their checks pass.
"Design" means the [design of version 1](superpowers/specs/2026-11-26-rs-timelog-design.md).

## Stage 1 is merged but not finished

By design section 12 a stage ends with installable test builds from the CI for all three systems.
The [first CI run](https://github.com/sercxanto/rs-timelog/actions/runs/46171942458) (commit
`dca8e0f`) built them, with all its jobs green. The real-log comparison for success criterion 2
in design section 2 passed with the stage 3 build, as recorded below. A trial tag `v0.1.0` still
needs its own approval.

## Stage 3 package and desktop checks

[CI run 46284654270](https://github.com/sercxanto/rs-timelog/actions/runs/46284654270) passed
and produced Linux, Windows and macOS test packages for commit `172e3eb`.

- The owner tested the downloaded build on macOS 26.7.3 (Apple Silicon) with a synthetic log.
  Weekly navigation and search, both report styles, a custom date range, clipboard, and native
  saving passed. Cancelling the save dialog and protecting the test log also worked as expected.
- The Windows acceptance passed on Windows 25H2 (build 26200.9974), as reported on 2026-11-30.
  The test used a synthetic log and covered weekly navigation and search, report preview,
  clipboard, native saving, cancellation, and protection of the test log. The portable and
  installed apps started successfully.
- The Linux debug build passed both export checks on an isolated X11 desktop with a synthetic log.
  The test compared the clipboard and the saved file to the preview, and confirmed that the log
  bytes stayed the same.
- On 2026-11-30, a local real-log comparison against gtimelog 0.12.0 found matching work and
  slacking totals for day, week, and month at virtual midnights of 02:00 and 00:00.

## Not verified yet

| What | How to find out |
| --- | --- |
| macOS: dropping text on the input field. On the owner's Mac (2026-11-28) the app was built and ran, picked up changes made in an editor, refused pasted text of two lines, its file dialog worked, the totals of a sample log were right and the Rust tests passed. | a Mac |
| Windows: `rs-timelog-cli` starts on a desktop | Windows |
| Windows: dropping text on the input field probably does nothing, because Tauri's `dragDropEnabled` is on by default | Windows |
| Windows and macOS: the README steps for `rs-timelog-cli` | those systems |
| CI: the release job, which downloads the artifacts and publishes them, only runs for a tag | the trial tag |
| Linux with Wayland and NVIDIA: WebKitGTK may show a blank window (`WEBKIT_DISABLE_DMABUF_RENDERER`) | only if it happens |

## Decisions for the owner

- The runner `ubuntu-22.04` is announced to be removed on 2027-04-17. It determines the oldest
  distribution the Linux packages run on, so a successor has to be chosen before then.
- The `.deb` names `github` as maintainer, because `bundle.publisher` is not set.
- CodeQL code scanning is not enabled. It is free for public repositories, but someone has to look
  at its findings.

## Known vulnerability

[GHSA-wrw7-89jp-8q8g](https://github.com/advisories/GHSA-wrw7-89jp-8q8g), medium:
`glib::VariantStrIter` is unsound in `glib` before 0.20. The Linux build gets `glib` 0.18 through
Tauri's GTK 3 libraries, which require that version; the Windows and macOS builds do not contain
it. rs-timelog does not use `glib` itself. Whether Tauri calls the affected iterator has not been
checked. The Dependabot alert stays open until Tauri moves to a fixed version.

## Left from stage 2

- Stage 3 implements Alt+Left, Alt+Right and Alt+Home. The remaining gtimelog shortcuts are open.
- Time corrections accept ASCII digits only and white space as Rust counts it, not any Unicode
  digit and Python's white space (U+001C to U+001F as well). Chosen on purpose (it matches the
  deviations for the timestamp below), but not gtimelog's behaviour. See the README, "Differences
  from gtimelog".
- A second start while a D-Bus session bus exists exits with status 0 and leaves the first
  instance running (checked on Linux). Without a session bus
  (`env -u DBUS_SESSION_BUS_ADDRESS`) the app starts, but a second start is not prevented: two
  instances run side by side, because `tauri-plugin-single-instance` falls back silently.
  See the stage 4 package results for window recovery and focus.
- The end-to-end tests on Windows run only in the CI, because they write to the real
  `%APPDATA%` settings and need `CI=true` (CONTRIBUTING). Locally they have not run on Windows.
- The first CI runs (2026-11-29) showed that the debug build of the app starts on Windows. They
  also showed that WebView2 150 and newer ignore `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` in a
  process with admin rights, which GitHub's Windows runners have. `msedgedriver` relies on it,
  so the e2e build gets the debugging arguments from `app/e2e/tauri.e2e.json` instead
  (CONTRIBUTING). Microsoft calls this behaviour intended
  ([WebView2Feedback#5645](https://github.com/MicrosoftEdge/WebView2Feedback/issues/5645)).
- `npm audit` reports 14 moderate advisories in transitive development dependencies of WebdriverIO
  (`app/e2e`), and `npm ci` warns that `whatwg-encoding` is deprecated. Both come from upstream.
  Nothing of it is shipped.

## Before the first release

- CI: `gh release create` without `--verify-tag`; no `concurrency` or `timeout-minutes`; builds for
  a tag use a restored cache; actions are pinned to tags, not to commits.

## Stage 4 package checks

CI built and exercised all six package files for commit `887ec497fd3525f76cad8b72979971596baf4f63`.
GitHub checked out PR merge commit `b582e8421cbdee63fdbba699bd43200b2ef64b61`, which has the same
tree `33a9c5e1b2156e68228b281824c8acc892ff43ea` as the tested PR head.
[CI run 46752270497](https://github.com/sercxanto/rs-timelog/actions/runs/46752270497)

| CI artifact | Package files | Runner |
| --- | --- | --- |
| `rs-timelog-ubuntu-22.04` | `rs-timelog_0.1.0_amd64.deb`, `rs-timelog_0.1.0_amd64.AppImage` | Ubuntu 22.04.5 LTS, x86_64, Openbox/X11 |
| `rs-timelog-macos-latest` | `rs-timelog_0.1.0_universal.dmg`, `rs-timelog_0.1.0_universal.app.zip` | macOS 26.7.2 (25G332), Apple Silicon |
| `rs-timelog-windows-latest` | `rs-timelog_0.1.0_x64-setup.exe`, `rs-timelog_0.1.0_x64-portable.exe` | Windows Server 2025 Datacenter (10.0.26100), x64 |

- **Ubuntu .deb.** Apt installed the downloaded package on a fresh runner. Its installed desktop
  file launched `/usr/bin/rs-timelog`. The native close command exited the process with default
  settings. A fresh launch restored the saved size and position. With `close-to-tray = true`, closing
  hid the window. A second launch restored the original active window and its size. Typing
  immediately appended the synthetic entry. [Linux package job](https://github.com/sercxanto/rs-timelog/actions/runs/46752270497/job/143026035725)
- **Ubuntu AppImage.** The artifact in a fixed directory opened a visible window via FUSE.
  First start displayed the GSettings source and the 6.5-hour work goal. Mousepad saved a synthetic
  entry which appeared in rs-timelog. In a separate session, the visible **Today** view advanced in
  the same window and process after the injected clock moved from 11:59:30 to 12:00:30. The build
  checked the downloaded and embedded launcher against the pinned upstream SHA-256 digest.
  [Linux package job](https://github.com/sercxanto/rs-timelog/actions/runs/46752270497/job/143026035725), [Linux build job](https://github.com/sercxanto/rs-timelog/actions/runs/46752270497/job/143023341956)
- **macOS DMG and ZIP.** Both bundles contained arm64 and x86_64 slices, passed ad-hoc signature
  verification and opened a visible native window on arm64. [macOS package job](https://github.com/sercxanto/rs-timelog/actions/runs/46752270497/job/143023341883)
- **Windows NSIS and portable.** Both executables opened visible native windows and exited
  cleanly on window close with the default setting. The installed app displayed the enabled
  close-to-tray option. Escape dismissed Settings and returned focus to its button. Closing the
  window then hid it. A second launch exited and restored the original foreground window and
  process. UI Automation confirmed entry focus. [Windows package job](https://github.com/sercxanto/rs-timelog/actions/runs/46752270497/job/143023341823)

The Linux AppImage verified the common report sample. `08:00 arrived`, `08:30 Project: Review -- team`
and `08:45 Coffee **` produced 30 minutes of work and 15 minutes of break. The activity and tag
appeared in both languages. In each language, the preview, clipboard and newly saved UTF-8 file
matched byte for byte, and the log stayed unchanged. [Linux package job](https://github.com/sercxanto/rs-timelog/actions/runs/46752270497/job/143026035725)

### Desktop checks still open

- **macOS DMG.** Record the Gatekeeper first-start path on the downloaded app. An earlier CI
  download on the owner's Mac in November 2026 started after the quarantine mark was removed.
  Verify the red close button and Cmd+W, Dock and second-launch recovery with the entry focused,
  menu bar actions and Cmd+Q. Verify enabled and disabled autostart across actual sign-ins.
- **Windows NSIS.** Recover by clicking the tray icon. Check entry focus, then open the editor
  and quit from the tray. Check that the icon disappears. Verify enabled and disabled autostart
  across actual sign-ins.
- **Ubuntu GNOME .deb.** Pin the installed launcher to the Dock and recover the hidden window with
  entry focus without the AppIndicator extension. With the extension enabled, exercise **Show
  window**, **Open in editor** and **Quit**. Verify enabled and disabled autostart across actual
  GNOME sign-ins.
- **AppImage before a trial release.** On a full Linux desktop with the gtimelog schema installed,
  repeat the fixed-path launch, first-start import and system-editor round trip. The Ubuntu
  Openbox/X11 package check passed all three. Other desktop environments or host editors may
  handle the AppImage library environment differently.

For each autostart check, expect one process after signing in with autostart enabled and none
on the next sign-in after disabling it.

## Small points, for when the code is touched

### First start and file handling

- "Choose other file…" accepts any file, so the first entry may be appended to the wrong one.
  Suggested: filter for `*.txt`, and confirm a non-empty file without entries.
- The file dialog is not modal on Linux: the form stays usable while it is open.
- The window stays blank while the first start reads GSettings (up to 5 s). A hanging `gsettings`
  is never killed. On Windows a console window may flash.
- A settings file appearing while the dialog is open needs a restart. Between the check and the
  write there is a small race (`persist_noclobber` would close it).
- `~otheruser` in `GTIMELOG_HOME` is not expanded, unlike in gtimelog.
- The parent folder of a new log file is not synced to disk.
- UTF-16 is recognised by its byte order mark only, and only when appending.

### Settings

- `Settings::to_toml` can serialize programmatically constructed values that `from_toml` rejects.
  The settings editor validates the updated document before writing it.

### File watching and editor

- No logger is set up, so `log::warn!` output is invisible.
- A symbolic link to a file in another folder is not watched, and a folder that comes back is not
  watched again (both in the README).
- File names are compared case-sensitively, also on macOS and Windows.
- A failing `xdg-open` is silent. A folder at the log path is handed to the opener.

### Core and command line tool

- `parse_timestamp` accepts ASCII digits only; Python's `int()` also takes `1_0` and other digits.
- U+001C to U+001F between tags count as whitespace for gtimelog, not for rs-timelog.
- A file with lone CR line endings loses the blank line before a new day (cosmetic).
- Untested: indented lines in `parse.rs`. `timed_entries` assumes sorted input without a
  `debug_assert`.
- `time.rs`: the "double sign" case and the second multi-byte case do not test what they say, and a
  comment is wrong; `python_int` checks sign and digits twice. `parse.rs` takes the length of a
  terminator from its text. `platform_line_ending` has a tautological test.
- The `gtimelogrc` reader differs from Python's on unusual files (`_` versus `-`, continuation
  lines).
- `rs-timelog-cli` panics when its output pipe is closed, and the help text repeats the default
  virtual midnight by hand.

### Tests and repository

- Compatibility test: it only asks for days gtimelog knows; the checksum of the download comes from
  PyPI at run time and is not pinned; a network failure ends in a traceback without a retry;
  `run.sh` looks a bare program name up in `PATH`.
- CONTRIBUTING gives no way to run the app outside the dev container without using one's own
  files.
- A test of unsaveable settings returns early, and so passes, when run as root.
- `DiagnosticsBanner` counts lines in the interface, which should only display.
- No separate content security policy for development (`devCsp`).
- `tempfile` is declared in three crates instead of the workspace.
- Dependabot opens separate pull requests for the Tauri crates and npm packages, which have to be
  updated together (see CONTRIBUTING).
- Dependabot skips major updates of TypeScript. Remove that entry from `dependabot.yml` once
  `typescript-eslint` supports TypeScript 7.
