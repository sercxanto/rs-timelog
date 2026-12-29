# Acceptance history

These are dated records for specific builds, not a claim that every later build
has the same native acceptance. Outstanding and deliberately skipped checks live
in [open points](../open-points.md). The source is the owner/CI evidence formerly
collected in that document; no skipped test is inferred to have passed.

## Foundation and stage 3

- On the owner's Mac on 2026-11-28, a native build ran, picked up external editor
  changes, refused pasted text containing two lines, opened its file dialog and
  showed correct sample totals; Rust tests passed. The exact build commit was not
  recorded in that note, and text dropping was not tested.
- The [first CI run](https://github.com/sercxanto/rs-timelog/actions/runs/46171942458)
  for `dca8e0f` built installable test packages for all three systems with all jobs green.
- [Stage 3 CI](https://github.com/sercxanto/rs-timelog/actions/runs/46284654270)
  built the packages for `172e3eb`. The owner accepted weekly navigation/search,
  both report styles, custom dates, clipboard, saving/cancellation and log protection
  on macOS 26.7.3 (Apple Silicon, synthetic log).
- On 2026-11-30, Windows 25H2 (26200.9974) acceptance covered weekly navigation/search,
  preview/clipboard/saving, cancellation and log protection; installed and portable
  apps both started. An isolated Linux X11 debug build also matched preview,
  clipboard and saved report bytes without changing the synthetic log.
- On 2026-11-30, a local comparison using the owner's real log matched gtimelog
  0.12.0 work and slacking totals for day, week and month, at virtual midnights
  02:00 and 00:00. No real log data was committed.
- Linux second-start behavior was checked with a D-Bus session: status 0 and the
  original instance remained. Without a bus, two instances could run. This remains
  a documented [desktop constraint](../usage.md#known-limitations).

## Stage 4 accepted 2026-12-04

Stage 4 was accepted and closed for commit
`bc34db594cc57d44b0a94198794010375d59fe6b` in
[CI run 47180379656](https://github.com/sercxanto/rs-timelog/actions/runs/47180379656).
[PR #5](https://github.com/sercxanto/rs-timelog/pull/5) has since merged.

- **Windows:** the owner confirmed all desktop checks passed.
- **Ubuntu 22.04 GNOME:** the owner accepted the updated .deb and confirmed that
  AppImage rendered when started from the command line.
- **macOS:** CI verified Window → Show Window and Control+0 restored the closed
  window in the English DMG and German ZIP.
  [Bundle job](https://github.com/sercxanto/rs-timelog/actions/runs/47180379656/job/144522571993)

Explicitly skipped: GNOME cold launch from a pinned favorite after AppImage integration;
macOS hidden-window restoration after a live language change, and enabled/disabled
autostart across real sign-ins. These are still OP-007, not passed checks.

## Earlier stage 4 package evidence

[CI run 46818133605](https://github.com/sercxanto/rs-timelog/actions/runs/46818133605)
built and exercised all six version-0.1.0 package files for
`adc9113b6340c7bc90c974a52952789fc78a8fd5`. The checked-out PR merge commit was
`568690bfd6dd046bacfc71fd55d72c99e5738be3`; both had tree
`73a2299bfea935ec6b95d4d3c13a790ad1f83ff3`.

| Platform                             | Recorded checks and evidence                                                                                                                                                                                                                                                                                                                                                           |
| ------------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Ubuntu 22.04.5 x86_64/X11, .deb      | Fresh-runner apt install; installed desktop launch in Openbox; default close exits; geometry persistence; close-to-tray hides; second launch restores focus and permits immediate entry. [Linux package job](https://github.com/sercxanto/rs-timelog/actions/runs/46818133605/job/143253654289)                                                                                        |
| Ubuntu AppImage                      | FUSE launch in full Xfce; GSettings source/work goal import; host Mousepad edits detected; visible virtual-day rollover in a separate Openbox session. Launcher digest checked. [Linux package job](https://github.com/sercxanto/rs-timelog/actions/runs/46818133605/job/143253654289), [build job](https://github.com/sercxanto/rs-timelog/actions/runs/46818133605/job/143252208241) |
| macOS 26.7.2 (25G332), Apple Silicon | DMG/ZIP contained arm64 and x86_64 slices, passed ad-hoc signature verification and opened native windows on arm64. Intel execution was not demonstrated by this runner. [macOS job](https://github.com/sercxanto/rs-timelog/actions/runs/46818133605/job/143252209953)                                                                                                                |
| Windows Server 2025 x64 (10.0.26100) | NSIS/portable startup, default close, enabled tray option, Escape/focus, hide and second-start foreground restoration, entry focus via UI Automation. [Windows job](https://github.com/sercxanto/rs-timelog/actions/runs/46818133605/job/143252250519)                                                                                                                                 |

The AppImage report sample (`08:00 arrived`, `08:30 Project: Review -- team`,
`08:45 Coffee **`) yielded 30 minutes of work and 15 of break. English and German
preview/clipboard/new UTF-8 file matched byte for byte; the log remained unchanged.

Earlier GNOME testing found a white web view with working native menus and a
missing declared WebKit dependency. Apt repair resolved the package state; the
original cause was not established. A favorite pinned from a raw AppImage window
failed after exit, while the registered desktop entry cold-launched twice on
isolated X11. A November macOS download launched after quarantine removal.

## Maintenance verification 2026-12-06

- [PR #12](https://github.com/sercxanto/rs-timelog/pull/12) merged as
  `248cba55123062e8f17e71d1fb6f792174165ad0`, pinning external Actions to full SHAs.
  Its [main CI run](https://github.com/sercxanto/rs-timelog/actions/runs/47634678110)
  completed successfully. This is CI evidence, not a repeat of owner-native checks.
- The current lockfile's glib 0.22.11 is outside the affected range of
  [GHSA-wrw7-89jp-8q8g](https://github.com/advisories/GHSA-wrw7-89jp-8q8g), which is
  fixed in 0.20. The old glib-0.18 finding is no longer applicable to this lockfile.
- A fresh `npm audit --json` reproduced moderate development-tool findings but no
  critical finding; `npm audit --omit=dev --json` reported none. This is a dated
  check of the npm lockfile, not a full dependency or Rust security clearance.
- Windows E2E is intentionally CI-only because it uses the real APPDATA settings
  directory with backup/restore. The WebView2 admin debugging-argument workaround
  is already in the E2E overlay; these are [testing constraints](../testing.md#end-to-end-tests),
  not unfinished Windows implementation. See also
  [WebView2Feedback #5645](https://github.com/MicrosoftEdge/WebView2Feedback/issues/5645).

## Unrelated log file confirmation 2026-12-06

OP-001 was closed on branch `fix/op-001-unrelated-log-file` (code through `3b15d9a`).
The first start and Settings refuse a non-empty file without log entries until the
user confirms it with **Use anyway**; Rust unit tests cover the file check, both
commands, the unchanged-path, default-path and `~` cases, and Vitest covers both dialogs.
This is automated evidence from the dev container only: no native dialog was opened, and
the file filters remain unverified on every system (tracked in OP-011).

## Shortcuts, text drops and encoding warnings 2026-12-09

On branch `claude/dazzling-bell-mprd90`. Tauri's drop handling is off and the interface refuses
file drops itself (OP-006). gtimelog's shortcuts and their macOS Command variants are
implemented (OP-018). Files that are not entirely UTF-8, or hold NUL characters, are warned about
and still appended to in UTF-8 (OP-019). Rust tests and Vitest cover the drop guard, the
shortcut table, the main window's shortcuts, the NUL diagnostic, the banner and appending to
files without an encoding marker. In the Linux debug app under Xvfb, Alt+2, Alt+5, Ctrl+? and
F10 did what the user guide says, and the shortcuts dialog was checked in English and German.
No native Windows or macOS check was made; OP-006 and OP-018 stay open for that.

OP-019 was closed the same day. Creating the log file, the first append to a missing log file and
archiving now sync the folder of every new file and folder on Unix; Windows has no such call for
folders. A unit test covers which folders are synced. `strace` of `rs-timelog-cli append` showed
`fsync` of the file and then of its folder for a new log, and only of the file for the next entry.

## Windows check by the owner 2026-12-10

On the owner's Windows PC, in two rounds. The About dialog shows `0.1.0-rc.2` for both the tag
and `main`, so it cannot tell them apart.

**First round, an older build.** Archiving worked with a synthetic log (line endings and an
editor holding the file were not reported). A first start created the log file empty; the header
bar, menu button and About dialog worked, and navigation forward was limited. The same build
showed WebView2's own find bar on Ctrl+F, the print dialog on Ctrl+P, no effect for Ctrl+L, no
“Keyboard shortcuts” menu entry and no text drop. That is what a build without commit `0eb8fc5`
does, so it was most likely `v0.1.0-rc.2`. These results are not evidence about `main`.

**Second round, the `rs-timelog-windows-latest` artifact of
[CI run 48409375781](https://github.com/sercxanto/rs-timelog/actions/runs/48409375781)**
(`main` at `0eb8fc5`). The menu showed the shortcut hints and the **Keyboard shortcuts** entry.

- Ctrl+F, Ctrl+P and Ctrl+L, Alt+2, Alt+5 and F10 did what the user guide says. WebView2 left
  Ctrl+F and Ctrl+P to the app, so no WebView2 setting is needed.
- Text dragged from Notepad into the entry field was inserted. Two lines were refused with the
  message about several lines. A file dragged from Explorer onto the entry field and onto the
  list did nothing, and the window did not open it.

- The other shortcuts (Alt+1, 3, 4, 6, Ctrl+E, Ctrl+D and the shortcuts dialog) worked.
- The log file picker of the settings dialog opened as a modal Windows dialog with the “Text
  files” and “All files” filters (OP-011, file picker part).

Not exercised: a console flash on first start (OP-011). The app runs `gsettings` on every
platform, but a Windows PC without that program should show no window. The owner skipped this
check; OP-011 notes the idea of not asking GSettings on Windows at all.

## GSettings at the first start 2026-12-10

On branch `fix/gsettings-startup`. The first start no longer runs `gsettings` on Windows
(OP-030). On Linux and macOS a `gsettings` that does not answer within five seconds is killed
and waited for, and the result is then nothing, not the values read so far (OP-002). The window
shows “Looking for gtimelog settings …” (German: “Einstellungen von gtimelog werden gesucht
…”) once the wait has lasted half a second. Rust tests cover the Windows decision without a
process, the kill of a hanging script (the process is gone afterwards), a hang after some
answers and an answer of 200 000 bytes; Vitest covers the hint before and after its delay, in
German, and its replacement by the state or an error. All of this ran on Linux only: Windows and
macOS were not run natively for this change, and no real `gsettings` was involved.

## Core and CLI cleanup 2026-12-10

On branch `chore/core-cleanup-op-013-022`, closing OP-013, OP-020, OP-021, OP-022 and the
`tempfile` part of OP-025 ([design](../superpowers/specs/2026-12-10-core-cleanup-design.md),
[plan](../superpowers/plans/2026-12-10-core-cleanup.md)). Checked on Linux only, with no native
check on Windows or macOS. Passed after the last change: `cargo fmt --check`,
`cargo clippy --locked --workspace --all-targets -- -D warnings`,
`cargo test --locked --workspace` (all 656 tests in the workspace) and the
[compatibility test](../testing.md#compatibility-test) (1440 comparisons match). `Cargo.lock` is
unchanged.

**OP-013, each claim read against the source.**

- Untested indented lines: a gap. Tests now state that an indented entry line is an invalid line
  (gtimelog does not read it as an entry either) and that an indented `#` line and a line of
  blanks are ignored.
- Sorted input of `timed_entries`: no longer applies. Its documentation states the precondition.
- Double-sign test case: misleading. `"2026-+-1-05 9:05"` fails the shape check, so it tested no
  double sign. It is now `"2026-+--05 09:05"`.
- Multibyte test case: misleading. Its comment said 16 bytes, but `"2026-ää-05 09:0"` is 15
  characters and 17 bytes. The tests now use a 16-character string of 18 bytes and a 15-character
  string of 16 bytes, with their counts in the comment. No other comment of `time.rs` was found
  to be wrong.
- Platform line ending test: tautological, since it derived its expectation from the same fact it tested. It
  is replaced by two tests with literal expectations, one for Windows and one for the other
  systems. Only the one for Linux ran here.

**OP-021.** `python_int` validates once. A test ties `[default: 02:00]` in the help of `totals`
and `append` to `DEFAULT_VIRTUAL_MIDNIGHT` (it fails when the text says another time). A test
states that a log ending in a lone `\r` gets no blank line before a new day, which stays because
it is cosmetic.

**OP-020.** The reader stays tolerant, and the limitations are in
[settings.md](../settings.md#settings-taken-over-from-gtimelog). A new test pins that a
continuation line is neither joined nor rejected and that an indented `key = value` line is a
setting of its own. Other cases were already tested: `_`/`-` and case in keys
(`rc_normalises_keys_but_not_values`, `reads_legacy_rc`) and a settings file that appears during
the first start (`a_settings_file_that_appeared_meanwhile_*` in `first_start.rs`).

**OP-022.** `Settings::to_toml` returns an error naming the setting for values that
`Settings::from_toml` refuses (hours, office hours, log order, archive months, control characters
in the two paths). Tests cover each refusal, which failed before the change, and the edges 0 and
24 hours and 1 and 99 months, which write and read back equal.

**OP-025.** `tempfile` is a workspace dependency. Three concerns are accepted without a change:

- Permission tests that return early as root: they run as an ordinary user here and in CI, and are
  skipped, not failing, as root.
- `DiagnosticsBanner` counting distinct lines in TypeScript: moving it to Rust changes the DTOs
  for a presentational count.
- No `devCsp`: the only configured CSP is the strict one, and checking a looser one needs the
  development server run by hand.

## File watching of links and folders 2026-12-14

On branch `fix/file-watching-recovery`. The log file is watched in its own folder and, if it is
a link, in the folder of the file it leads to. Every two seconds it is looked at where the log
is; if that has changed, the folders are watched anew and the user interface reads the file
again (OP-004). Rust tests cover a change of the file behind a link in another folder under
another name, a link pointed at another folder, a folder that is not there at the start, and a
folder removed and made again. The comparison of names without regard to case, used on Windows
and macOS, is covered by a test of the comparing function only. The tests ran on Linux, in a
dev container. In
[CI on `windows-latest`](https://github.com/sercxanto/rs-timelog/actions/runs/49336493957) the
Rust tests that need no links also passed, among them a folder removed and made again and a
folder that appears later. That run was of the first commit of the change, before the review
fixes. The tests with links are for Unix only. The owner did not try file watching natively on
Windows or macOS and decided on 2026-12-14 not to, so a case-only difference between the
configured and the on-disk name is not seen working on those systems, and macOS is not recorded
here.

## Release 0.1.0-rc.1 2026-12-06

Evidence from GitHub, collected on 2026-12-08.

- Tag `v0.1.0-rc.1` (`fa3244f7ed83667b2696d824f52da81e8702670d`): every job of
  [CI run 47692799629](https://github.com/sercxanto/rs-timelog/actions/runs/47692799629)
  passed, including the Windows, macOS and Linux package smoke tests and the release job.
  Its log shows no restored cache.
- The [prerelease](https://github.com/sercxanto/rs-timelog/releases/tag/v0.1.0-rc.1) holds
  `rs-timelog_0.1.0-rc.1_amd64.deb`, `rs-timelog_0.1.0-rc.1_amd64.AppImage`,
  `rs-timelog_0.1.0-rc.1_x64-setup.exe`, `rs-timelog_0.1.0-rc.1_x64-portable.exe`,
  `rs-timelog_0.1.0-rc.1_universal.dmg` and `rs-timelog_0.1.0-rc.1_universal.app.zip`.
- The downloaded `.deb` has version `0.1.0~rc.1` and names the publisher, Georg Lutz, as
  maintainer.

No downloaded release file was installed for this record; that is still OP-010.

## npm advisories and the compatibility harness 2026-12-14

Closes OP-023 and OP-024. Evidence comes from the dev container only.

- **OP-023, reviewed acceptance.** `npm audit --omit=dev` reports no finding. The full
  `npm audit` reports 18 moderate findings, all in the WebdriverIO end-to-end tooling (none in
  anything that ships with the app), and no high or critical one. They come from four packages:
  `css-what` 6.2.2 (via `cheerio-select`), `minimatch` 10.2.6 (via `mocha`, `readdir-glob`) and
  `glob` 13.0.7 (via `mocha`). The packages that pin them are at their latest releases: `mocha`
  12.0.3, `archiver` 8.0.0 (needs `readdir-glob` ^3), `cheerio` 1.2.0 (needs `cheerio-select` ^2,
  which needs `css-what` ^6) and every `@wdio/*` package. The fixes `npm audit` offers are downgrades
  to `@wdio/cli` 8.46.0 and `@wdio/mocha-framework` 9.33.1. The advisories describe denial of
  service through crafted glob patterns, selectors or HTML, and the tooling only reads patterns
  and pages that this repository wrote, in tests run by developers and CI. They are accepted until
  the parent packages move. The copies that could be updated within their ranges were: `minimatch`
  11.0.9 → 11.0.13 and `glob` 14.0.6 → 14.0.9; `npm run lint`, `typecheck`, `test` and
  `format:check` pass with them. The deprecated `whatwg-encoding` 3.1.1 comes from `cheerio` 1.2.0
  through `encoding-sniffer` ^0.2.1; the successor `encoding-sniffer` 1.x uses `@exodus/bytes`, but
  `cheerio` does not allow it yet. It is a test-only dependency and is accepted for the same reason.
  This is a dated check of the npm lockfile, not a full dependency or Rust security audit.
- **OP-024, harness policies.** [Testing](../testing.md#compatibility-test) states them: a pinned
  wheel checksum instead of one fetched from PyPI at run time, three tries with pauses and a short
  error message for network failures, a path with a directory part for the program under test, and
  days, weeks and months without entries. `tests/compat/test_harness.py` tests the first three
  without a network. A real run matched gtimelog in 5682 comparisons, up from 1440, among them 1431
  empty days, 920 empty weeks and 319 empty months. A proxy that invented one minute in the month
  of days with an empty day and week made 921 comparisons fail, which the old test could not see. Downloading with
  the pinned URL, reusing the cache with the network refused, and failing after three tries without
  a cache and without a network were each tried by hand.

## Visual polish of the interface 2026-12-19

Closes OP-029. Evidence comes from the dev container only.

- The interface was restyled after GNOME: an accent colour, styled buttons, fields, selects and
  text areas that look alike on WebKitGTK and WebView2, and dialogs with a header row, a close
  button (✕, "Close dialog") and rounded corners. Frontend unit tests (390), the Linux end-to-end
  tests (9) and the Linux review captures passed. The captures were made with
  `capture-screenshots.py --review`: 16 images of the main window, the menu and every dialog in
  light and dark mode, plus Settings in a 400 pixel wide window, each compared with the images from
  before the restyle. The container lacked `xvfb-run` and `xdotool`, so the captures ran on a
  private Xtigervnc display with stand-ins for those two tools.
- **Windows and macOS were not checked visually, by the owner's decision.** The look is the same
  CSS on every platform, but no native window was compared.
- Lowest measured contrast, from the colour values on every surface they appear on (page, header,
  controls, fields, warning, error and selection backgrounds): 4.51:1 for text (4.5:1 required) and
  3.28:1 for control borders and focus rings (3:1 required). White text on the main action's blue
  has 4.77:1, so that blue is `#1c71d8` rather than GNOME's `#3584e4` (3.77:1). A unit test
  (`styles.test.ts`) holds these thresholds.

## Settings consolidation verified 2026-12-20

The isolated native Linux E2E suite passed all ten cases, including recovery after
corrupting the seeded settings during editing. After repair, the unsent entry was
still in the field and the bytes of both synthetic logs matched their pre-recovery
copies. The language and log selection also persisted across restart. The
gtimelog 0.12.0 reference run matched all 5,682 comparisons.

## Login startup consolidation verified 2026-12-20

The Linux debug app from `66465d2` ran under WebDriver on a private D-Bus/Xvfb
desktop with temporary home and XDG directories. A synthetic system-wide entry
was present. Opening Settings showed startup off and created no personal file.
Enabling it wrote a mode 0600 desktop entry for the debug executable. After
closing with Escape and reopening, the checkbox was on. Replacing the personal
entry externally with a hidden entry made it appear off on reopening. Enabling
and then disabling removed the personal entry. The system entry, settings file
and sample log stayed byte-for-byte unchanged.

All ten Linux E2E cases passed. The immediate-effect hint was readable in light
and dark mode at window widths of 1000 and 400 pixels after scrolling to the
control. Windows-target Clippy checked the registry tests. The portable Windows
approval and macOS launch agent tests ran on Linux.

No real sign-in, packaged AppImage registration, native Windows registry or
macOS desktop check was performed. [OP-007](../open-points.md#closed-by-decision)
remains closed by decision.

The isolated Linux run on `7679cad` also checked both obsolete TOML values
against the opposite personal registration. Cancel preserved the file and Save
removed the unknown key without changing the registration. Replacing the entry
between opening Settings and clicking the checkbox with invalid flags, duplicate
Desktop Entry groups or a dangling symlink produced **Unknown**. The app left
the bytes or link target intact. Reopening after repair restored the control.

## CI and test consolidation verified 2026-12-23

A clean local Debian 12 x86_64 checkout on the `refactor/ci-and-tests` branch
built rs-timelog 0.1.0-rc.2. The two CI build variants embedded the same frontend
output. Building the Linux .deb, AppImage and separate executable CLI archive
succeeded. The .deb reported version `0.1.0~rc.2`, and the bundled AppImage
launcher matched the pinned digest.

The ten remaining Linux WebDriver scenarios passed in an isolated D-Bus/Xvfb
session, including the English and German report previews. All four Linux package
smoke modes passed locally:

- The installed .deb launched through its desktop entry and painted its main
  view in Openbox. The registered editor received the synthetic log. Window
  geometry, close-to-tray, reopening and keyboard focus checks passed.
- In Xfce before the gtimelog schema was installed, the AppImage painted the
  welcome view and created an empty log after Continue.
- With the gtimelog schema installed, the AppImage imported the work goal and
  displayed the change saved by Mousepad. The English report's clipboard and
  native save bytes matched the preview. Export left the synthetic log unchanged.
- In Openbox, the AppImage advanced the displayed day without restarting when
  the test crossed virtual midnight.

The container used the AppImage extract-and-run mode because it had no FUSE
device. GTK, Xfce and D-Bus emitted diagnostics during startup or teardown.

The local release fixtures blocked mismatched tags, missing and blank release
notes, and incomplete desktop artifacts. A stub recorded the six desktop paths
and the flags for stable and prerelease publication. The 15 compatibility
harness tests and 5,682 gtimelog comparisons passed.

### Hosted verification 2026-12-26

The [CI run on main](https://github.com/sercxanto/rs-timelog/actions/runs/51385873366)
passed for merge commit `a5019a2` on attempt 3. Linux and Windows packaged the
app and the fresh Ubuntu 22.04 runner passed the Linux smoke tests. GitHub
cancelled the first two macOS attempts while they waited for a runner.

The [successful macOS job](https://github.com/sercxanto/rs-timelog/actions/runs/51385873366/job/160568645667)
uploaded the DMG and app ZIP for 0.1.0-rc.2 and a separate CLI archive. The smoke
test verified both `x86_64` and `arm64` slices and the ad-hoc signature in each
app package. Both apps opened a visible window on arm64 and passed native menu
and shortcut checks, in English from the DMG and in German from the ZIP.

The separate [manual run on main](https://github.com/sercxanto/rs-timelog/actions/runs/51936417231)
passed on the same commit on 2026-12-26. Only the macOS job ran. It uploaded
the DMG, app ZIP and separate CLI archive, and repeated the architecture,
ad-hoc signature, window launch, native menu and shortcut checks. GitHub
skipped the release job.

## Dependabot Tauri grouping 2026-12-28

After [PR #46](https://github.com/sercxanto/rs-timelog/pull/46) merged as
`10bb92e`, GitHub ran both members of `tauri-minor`. The
[Cargo](https://github.com/sercxanto/rs-timelog/actions/runs/52361485697) and
[npm](https://github.com/sercxanto/rs-timelog/actions/runs/52361485225) jobs
each checked the three intended packages with a seven-day cooldown. Both jobs
finished without errors or eligible minor updates.

The [regular Cargo job](https://github.com/sercxanto/rs-timelog/actions/runs/52361483279)
and [regular npm job](https://github.com/sercxanto/rs-timelog/actions/runs/52361483246)
received an additional `>= 0` ignore rule for each package in the shared group.
That excluded every version from the regular jobs. The shared group also
excluded patches and majors, leaving both without a version update path.
Dependabot closed [PR #42](https://github.com/sercxanto/rs-timelog/pull/42),
which included `tauri` 2.13.1. The new
[PR #47](https://github.com/sercxanto/rs-timelog/pull/47) omitted that patch.

After [PR #48](https://github.com/sercxanto/rs-timelog/pull/48) merged as
`1f50fb6`, GitHub ran the new `tauri` group. The
[Cargo](https://github.com/sercxanto/rs-timelog/actions/runs/52364374325) and
[npm](https://github.com/sercxanto/rs-timelog/actions/runs/52364373778) jobs
each checked three packages with the seven-day cooldown and no version
exclusions. Both jobs reported [PR #49](https://github.com/sercxanto/rs-timelog/pull/49).

## Release 0.1.0 preparation 2026-12-29

The local Debian x86_64 build produced a `.deb` with package version `0.1.0`.
`dpkg` ordered the published candidate's `0.1.0~rc.2` before it. In a private
D-Bus/Xvfb session, WebDriver ran the executables extracted from the published
RC2 package and the local 0.1.0 package at the same path with an isolated home
and XDG profile. RC2 enabled login startup through Settings and saved both the
desktop entry and the `autostart` key. The 0.1.0 app reopened the synthetic log,
showed the existing registration and warned about the obsolete key. Saving
removed the key, preserved the log path, language, work goal and virtual day
boundary, and kept the registration and log byte for byte. The packages were
extracted for this check, with no system installation.

The AppImage launcher matched the pinned digest. In extract-and-run mode,
the first-start smoke check created an empty log after **Continue**, and the
virtual-day rollover smoke check advanced the day in the same window and
process. The private desktop sessions emitted startup and teardown diagnostics.

The local Rust and frontend checks passed, as did all 5,682 gtimelog comparisons
and the changelog checks. `npm audit --omit=dev` reported no findings. The full
npm audit reported 7 moderate and 16 high findings in the WebdriverIO test
dependency tree.
It updated `tauri` from 2.13.0 to 2.13.1 in `Cargo.lock` only. No npm update
was eligible. The regular [Cargo](https://github.com/sercxanto/rs-timelog/actions/runs/52364369994)
and [npm](https://github.com/sercxanto/rs-timelog/actions/runs/52364370079)
jobs excluded the paired packages. This verified a single patch proposal.
The run had no matching minor updates across ecosystems or major updates.
