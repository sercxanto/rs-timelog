# Confirming an unrelated log file

Status: approved approach 2026-12-06. Resolves [OP-001](../../open-points.md) and the same gap
in the settings dialog. Amends the [version 1 design](2026-11-26-rs-timelog-design.md),
section 6 “Erster Start”.

## Intent

A user who picks the wrong file in a file dialog (a shopping list, a config file) must not
have rs-timelog append entries to it unnoticed. This follows the log-file rule “nothing may be
lost unnoticed” in [CONTRIBUTING.md](../../../CONTRIBUTING.md). Legitimate log files, including
ones with an unusual name or extension, must stay selectable.

## Goals and non-goals

- Goal: choosing a file that looks unrelated needs an explicit confirmation, both on the first
  start and when the log file is changed in the settings dialog.
- Goal: the file dialogs prefer text files without excluding other files.
- Non-goal: protecting against a file becoming unrelated later (edited by someone else after
  being chosen). Appending keeps its existing rules.
- Anti-goal: a check that only the user interface performs, or one that blocks a real gtimelog
  log, including a new empty one.

## Definition

A file is **unrelated** when it contains at least one line that is not blank but no valid
entry as parsed by `timelog-core`. A file with only comments counts as unrelated; an empty file
or one with only blank lines does not. A file that cannot be read is an error as today, not
unrelated.

## Approaches

1. **Backend check on commit, UI confirmation (chosen).** `complete_first_start` and
   `save_preferences` read the chosen file when they apply it. If it is unrelated and the
   request does not carry a confirmation, they fail with a dedicated error code. The UI shows
   an in-app notice with a “use anyway” action that resends the same request confirmed.
   The decision stays in Rust, uses the file's state at commit time, and cannot be bypassed
   by the UI.
2. Check when picking, via a separate command. Earlier feedback, but commit checks nothing
   and the file can change in between. Rejected (acceptable only as an addition to 1).
3. Like 1, but with the native `ask()` dialog. Inconsistent with the app's in-app error
   banners and another native dialog to verify on every platform (compare OP-011). Rejected.

## Design

- **Core/file:** a function in `timelog-file` (all log access goes through it) that tells
  whether the file at a path is unrelated, built on `parse_log`.
- **First start:** `FirstStartChoice::UseExisting` gains a confirmation flag (default false).
  `complete` checks after `require_file` and returns the new code when unrelated and not
  confirmed. `CreateNew` is unaffected.
- **Settings:** the save request gains the same flag. The check runs only when the effective
  log path changes compared with the saved settings, so saving unrelated preferences does not
  ask again. It applies to a custom path and to switching back to the default path.
- **Error code:** a new `Code` variant carrying the path; English and German texts in the
  existing catalogs. Bindings are regenerated.
- **UI:** both dialogs show the notice in their existing error area with a “use anyway” button
  and keep the user's choice; changing the choice dismisses the notice. Confirming resends
  with the flag set.
- **File dialogs:** filters “Text files (*.txt)” first and “All files” second. Where a platform
  cannot offer “All files”, the filter is omitted there rather than blocking other names.
- **Docs:** update [usage](../../usage.md) or [settings](../../settings.md) where the choice of
  the log file is described, remove OP-001 from open points once verified.

## Left to the builder

Exact names of the flag, code and function; notice wording in both languages; how to verify
the filter behavior on each platform (record unverified platforms honestly); test placement
(Rust unit tests for the check and both commands, Vitest for both dialogs, E2E only if
cheap).
