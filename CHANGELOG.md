# Changelog

All notable changes to rs-timelog are documented in this file. The format is based on [Keep a Changelog](https://keepachangelog.com/).

## [0.1.0] - 2026-12-29

The first stable release of rs-timelog is available for Windows, macOS and Linux.
It records completed activities in a gtimelog-compatible `timelog.txt` and lets
you browse, search, report on and archive your time. The app is available in
English and German.

### Added

- Use gtimelog-style keyboard shortcuts for views, search and reports. Open the
  shortcuts dialog from the app menu to see the full list. ([#20](https://github.com/sercxanto/rs-timelog/pull/20), [#39](https://github.com/sercxanto/rs-timelog/pull/39))
- Drop text into the entry field on Windows. The log diagnostics now also flag
  NUL characters and warn when the log contains invalid UTF-8. ([#20](https://github.com/sercxanto/rs-timelog/pull/20))

### Changed

- Dialogs have clearer headers and close buttons in both light and dark mode. ([#32](https://github.com/sercxanto/rs-timelog/pull/32))
- If settings cannot be loaded at startup, the app offers to open the settings
  file and retry. Log access waits until the settings are valid. Saving settings
  checks for external edits and warns before removing unknown keys. ([#35](https://github.com/sercxanto/rs-timelog/pull/35))
- The login startup checkbox reflects your operating system's registration and
  applies changes immediately. After upgrading from a release candidate, Settings
  may list `autostart` as an unknown key. The app ignores that old setting and
  removes it on the next successful save. ([#36](https://github.com/sercxanto/rs-timelog/pull/36))

### Fixed

- Returning to the window or choosing **Reload log** refreshes watches after
  changes to the log folder or a symlink. The app clears stale log data when it
  can no longer read the file. ([#27](https://github.com/sercxanto/rs-timelog/pull/27), [#38](https://github.com/sercxanto/rs-timelog/pull/38))
- Fixed a first-start delay caused by looking up gtimelog settings. Windows
  skips the GSettings lookup, and the lookup has a time limit elsewhere. ([#21](https://github.com/sercxanto/rs-timelog/pull/21))
- Empty optional paths are treated as unset. The app validates settings before
  asking you to confirm a new log and rejects a log path that points to the
  settings file. ([#45](https://github.com/sercxanto/rs-timelog/pull/45))

Dependency updates: [#43](https://github.com/sercxanto/rs-timelog/pull/43), [#50](https://github.com/sercxanto/rs-timelog/pull/50), [#49](https://github.com/sercxanto/rs-timelog/pull/49), [#31](https://github.com/sercxanto/rs-timelog/pull/31), [#30](https://github.com/sercxanto/rs-timelog/pull/30), [#25](https://github.com/sercxanto/rs-timelog/pull/25), [#24](https://github.com/sercxanto/rs-timelog/pull/24), [#23](https://github.com/sercxanto/rs-timelog/pull/23)

## [0.1.0-rc.2] - 2026-12-09

### Added

- Header bar with menu button, About dialog and forward navigation limit ([#16](https://github.com/sercxanto/rs-timelog/pull/16))
- feat: archive old months out of timelog.txt ([#17](https://github.com/sercxanto/rs-timelog/pull/17))
- feat: write warnings to a log file, handle closed CLI pipes (OP-003, OP-005) ([#18](https://github.com/sercxanto/rs-timelog/pull/18))

### Changed

- chore: prepare release 0.1.0-rc.2 ([#19](https://github.com/sercxanto/rs-timelog/pull/19))

## [0.1.0-rc.1] - 2026-12-06

### Added

- Stage 2: complete input ([#2](https://github.com/sercxanto/rs-timelog/pull/2))
- Stage 3: period views and reports ([#4](https://github.com/sercxanto/rs-timelog/pull/4))
- Stage 4: desktop integration and preferences ([#5](https://github.com/sercxanto/rs-timelog/pull/5))
- feat: show chronological intervals and refine the entry row ([#7](https://github.com/sercxanto/rs-timelog/pull/7))

### Changed

- chore: manage the development toolchain with mise ([#3](https://github.com/sercxanto/rs-timelog/pull/3))
- ci: pin GitHub Actions to full commit SHAs ([#12](https://github.com/sercxanto/rs-timelog/pull/12))
- docs: reorganize documentation and add real app screenshots ([#13](https://github.com/sercxanto/rs-timelog/pull/13))
- Prepare release 0.1.0: harden release CI, set package publisher ([#15](https://github.com/sercxanto/rs-timelog/pull/15))

### Fixed

- fix: confirm before using an unrelated file as the log (OP-001) ([#14](https://github.com/sercxanto/rs-timelog/pull/14))

Dependency updates: [#6](https://github.com/sercxanto/rs-timelog/pull/6), [#8](https://github.com/sercxanto/rs-timelog/pull/8), [#9](https://github.com/sercxanto/rs-timelog/pull/9), [#10](https://github.com/sercxanto/rs-timelog/pull/10), [#11](https://github.com/sercxanto/rs-timelog/pull/11)
