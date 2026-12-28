# Open points

Reviewed against the repository on 2026-12-10. This is outstanding work, not a release
checklist: the owner is using the app personally first. Publication-only items are
marked below. Completed acceptance belongs in [history](history/acceptance.md).

Items inherited from earlier reviews are not runtime-confirmed unless stated.
“Code-inspected” identifies implementation evidence, not a fresh native acceptance.
Keep identifiers stable; remove an item when its completion criterion is met, and
preserve important verification evidence in history. Do not renumber the rest.

## Bugs

No bug is open at present.

## Unverified checks

| ID  | What remains uncertain | Done when |
| --- | ---------------------- | --------- |

No unverified check is open at present.

## Deferred improvements

| ID     | Why it remains                                                                                                                                                                                                                                                                           | Done when                                                                                                                                                                                                                                                              |
| ------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| OP-026 | **Dependency automation.** After the [minor-only group missed a patch](history/acceptance.md#dependabot-tauri-grouping-2026-12-28), the [tauri group](../.github/dependabot.yml) now includes all version updates for the six paired packages. TypeScript major updates remain excluded. | Verify on GitHub that the group picks up patches and majors and proposes eligible matching minor updates together. Remove the TypeScript exclusion once typescript-eslint support is verified. See [dependency rules](../CONTRIBUTING.md#dependency-and-action-rules). |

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
- OP-004 (2026-12-21) remains closed by decision. File watching has not been verified natively
  on Windows or macOS. This includes links, case-only differences and recovery on focus or
  **Reload log** after a directory or link changes. The
  [earlier Linux and Windows CI results](history/acceptance.md#file-watching-of-links-and-folders-2026-12-14)
  cover periodic recovery. Windows CI excluded links and case-only differences.
- OP-028 (2026-12-28) is closed because the [CI workaround](../.github/scripts/deb-version.sh)
  meets our release requirements. It keeps `0.1.0-rc.1` in the filename and writes
  `0.1.0~rc.1` inside the Debian package so dpkg orders it before `0.1.0`.
  We proposed the same approach for [Tauri issue #14869](https://github.com/tauri-apps/tauri/issues/14869)
  in [PR #15375](https://github.com/tauri-apps/tauri/pull/15375#issuecomment-8128795314).
