# Open points through stage 3

What the reviews have left open, as of 2026-11-29. Check this list when planning a stage, and delete entries
that are done. "Design" means the [design of version 1](superpowers/specs/2026-11-26-rs-timelog-design.md).

## Stage 1 is merged but not finished

By design section 12 a stage ends with installable test builds from the CI for all three systems.
The [first CI run](https://github.com/sercxanto/rs-timelog/actions/runs/46171942458) (commit
`dca8e0f`) built them, with all its jobs green. Still open:

1. The owner tests the builds and compares the totals of the real log file with gtimelog (success
   criterion 2 in design section 2).
2. A trial tag `v0.1.0` creates a release. It needs its own approval.

## Stage 3 package and desktop checks

- Obtain the Linux, Windows and macOS test packages from the CI run for the stage 3 commit.
- On macOS, check report preview, clipboard and the native save dialog with the downloaded build.
- On Windows, check clipboard and saving with a synthetic log. Cross-platform Clippy passed for
  Windows x86-64. The Linux debug build passed both export checks on an isolated X11 desktop with
  a synthetic log. The test compared the clipboard and the saved file to the preview, and confirmed
  that the log bytes stayed the same.
- Compare the totals of the real log file with gtimelog separately, as listed above.
- Before a trial release, check the AppImage on a Linux desktop, including the editor and GSettings
  import described below.

## Not verified yet

| What | How to find out |
| --- | --- |
| macOS: dropping text on the input field. On the owner's Mac (2026-11-28) the app was built and ran, picked up changes made in an editor, refused pasted text of two lines, its file dialog worked, the totals of a sample log were right and the Rust tests passed. | a Mac |
| macOS: the **Open Anyway** and Control-click steps in the README. On the owner's Mac (2026-11-28) macOS called a downloaded CI build damaged; it started once the quarantine mark was removed. | a Mac |
| Windows: the installer, the portable app and `rs-timelog-cli` start (only the tests have run there) | Windows |
| Windows: dropping text on the input field probably does nothing, because Tauri's `dragDropEnabled` is on by default | Windows |
| Windows and macOS: the README steps for `rs-timelog-cli` | those systems |
| CI: the release job, which downloads the artifacts and publishes them, only runs for a tag | the trial tag |
| Ubuntu: the packages of the CI start, and the app of the `.deb` can be pinned to the dock | a real desktop |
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
  instances run side by side, because `tauri-plugin-single-instance` falls back silently. Not
  checked: that the window comes forward and the cursor lands in the entry field after a second
  start: that needs a desktop. macOS and Windows are not checked at all.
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

- macOS calls a downloaded build damaged, although its signature is consistent with its contents.
  Notarising needs an Apple certificate, which version 1 does without. Check the macOS steps in
  the README with a release download.
- AppImage: the editor and `gsettings` inherit the AppImage's library settings
  (`LD_LIBRARY_PATH`, `GIO_MODULE_DIR`, `XDG_DATA_DIRS`). The editor may not start, and the import
  may silently skip GSettings. Rated a release blocker candidate.
- CI: `gh release create` without `--verify-tag`; no `concurrency` or `timeout-minutes`; builds for
  a tag use a restored cache; actions are pinned to tags, not to commits.

## Stage 4: tray, settings, translations

- Not yet tested by hand, because changing `settings.toml` is awkward without the settings dialog
  (owner's tests of stage 2 on macOS, 2026-11-29):
  - The automatic switch to the new day: set `virtual-midnight` a few minutes ahead, restart the
    app and wait. Automatic tests cover it.
  - Testing with a copy of the log file, set as `log-file`.
- macOS: closing the window quits the app. Design section 9 wants it to stay in the Dock.
- Unknown keys in `settings.toml`, including gtimelog's spellings (`virtual_midnight`,
  `gtk-completion`), are ignored without a message. So is a misspelled `log-file` or one below a
  `[section]` header: the default log is used.
- Error messages about settings are technical (e.g. for `hours = "7"`). A double-quoted Windows
  path whose backslashes happen to be valid escapes names a garbled path.
- Invalid settings: some broken files are refused although their log file could be told; nested
  keys are treated differently in valid and invalid files; the banner says "using defaults" even
  if the log file was taken from the file.
- A relative `log-file` is resolved against the working directory.
- `to_toml` can write values that `from_toml` rejects, if code sets them. A path that is not Unicode
  would be saved lossily.
- The settings file gets mode 0600. A settings file that is a dangling symbolic link counts as none.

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
