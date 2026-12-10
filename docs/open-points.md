# Open points

Reviewed against the repository on 2026-12-10. This is outstanding work, not a release
checklist: the owner is using the app personally first. Publication-only items are
marked below. Completed acceptance belongs in [history](history/acceptance.md).

Items inherited from earlier reviews are not runtime-confirmed unless stated.
“Code-inspected” identifies implementation evidence, not a fresh native acceptance.
Keep identifiers stable; remove an item when its completion criterion is met, and
preserve important verification evidence in history. Do not renumber the rest.

## Bugs

| ID     | Impact and evidence                                                                                                                                                                                                                                                           | Done when                                                                                                   |
| ------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| OP-004 | **File-watching gaps.** Cross-folder symlinks and missing/recreated folders need focus/reload or restart. Event file-name matching is also case-sensitive on all platforms. See [user limitations](usage.md#known-limitations) and [watch.rs](../app/src-tauri/src/watch.rs). | Target/folder recovery is exercised and handled; case-only path changes are tested on relevant filesystems. |

## Unverified checks

| ID     | What remains uncertain                                                                                                                                                                                                                                                                                                                                                                               | Done when                                                                                                                                                                          |
| ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |

No unverified check is open at present.

## Deferred improvements

| ID     | Why it remains                                                                                                                                                                                                                                                                                          | Done when                                                                                                                                                                                                           |
| ------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| OP-023 | **Test/development dependency advisories.** The 2026-12-06 npm audit still reports moderate paths in the WebdriverIO/Mocha toolchain; the old critical item no longer reproduces. The toolchain also still includes deprecated `whatwg-encoding`. This is not a full Rust or dependency security audit. | Supported dependency updates remove the paths, or remaining development-only findings have a reviewed acceptance; review the deprecated path too, and rerun both full and production-only npm audits.               |
| OP-024 | **Compatibility harness robustness.** The oracle is queried only for days it knows; its archive checksum is fetched from PyPI at runtime; network errors have no retry and show a traceback; a bare CLI name is resolved through PATH.                                                                  | Empty-period coverage, oracle pinning, network failure behavior and executable resolution have deliberate verified policies.                                                                                        |
| OP-026 | **Dependency automation constraints.** Dependabot splits Tauri Cargo/npm updates; TypeScript major updates are excluded pending typescript-eslint support.                                                                                                                                              | Compatible updates can proceed without broken mixed-minor Tauri packages, and the TypeScript exclusion is removed once support is verified. See [dependency rules](../CONTRIBUTING.md#dependency-and-action-rules). |
| OP-028 | **Debian pre-release versions in Tauri.** Tauri writes a SemVer pre-release such as `0.1.0-rc.1` unchanged into the `.deb`, where dpkg orders it after `0.1.0`. Tauri already converts it to `0.1.0~rc.1` for RPM. The CI works around this with [deb-version.sh](../.github/scripts/deb-version.sh).   | Tauri writes the tilde form for `.deb` itself (raise an issue or PR upstream), and the CI step and script are removed after verifying the package version.                                                          |
| OP-029 | **Dialogs look plain on Windows.** The owner finds the About dialog, like the app's other in-page dialogs, plain next to a native window: no native title bar or close button, only a Close button in the page. Reported on Windows on 2026-12-10; macOS and Linux were not compared.                   | The owner decides whether the dialogs should look more like native windows (title bar, close button, styling) or stay as they are.                                                                                  |

## Closed by decision

These items were closed by the owner's decision, not by implementation. Do not reopen them
without a new decision.

- OP-017 (2026-12-09): CodeQL code scanning is not enabled.
- OP-018, CSV part (2026-12-09): no CSV export. The design lists it as optional.
- OP-019, encoding part (2026-12-09): files without a recognizable encoding marker are never
  refused. Appending goes ahead in UTF-8 and the diagnostics warn; only a UTF-16 byte order mark
  blocks appending.
- OP-006 (2026-12-10): the macOS check of native text drops is not made. Windows is accepted.
- OP-011 (2026-12-10): the file picker is not checked on Linux and macOS. Windows is accepted.
- OP-012 (2026-12-10): editor failure handling is not reproduced or tested further.
- OP-007 (2026-12-10): the skipped desktop checks (GNOME cold launch, macOS window restore and
  autostart) are not made.
- OP-008 (2026-12-10): the CLI instructions are not verified on native Windows and macOS.
- OP-010 (2026-12-10): installs of downloaded release files are not checked.
- OP-018, macOS part (2026-12-10): shortcuts are not checked on macOS. Windows is accepted.
- OP-027 (2026-12-10): no native alternative to the isolated startup recipe is verified.
