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
