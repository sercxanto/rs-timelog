# Settings consolidation

Draft for approval, 2026-12-20. Package 1 of the [consolidation roadmap](2026-12-20-consolidation-roadmap.md).
This changes desktop settings handling described in the [settings guide](../../settings.md).
The [log file rules](../../../CONTRIBUTING.md#rules-for-the-log-file) still apply.

## Purpose

Make it easy to tell which settings and which log are in use. A damaged
configuration must never send the user to the wrong log. Remove the partial
TOML recovery parser, formatting-preserving edits and file identity tracking
used solely to detect conflicting edits.

## Approaches

The owner chose three simplifications.

- Block log access on invalid settings. Recovering a path from broken TOML
  allowed continued work but required guessing which parts could be trusted.
- Regenerate the whole settings file on explicit save. Preserving a hand-edited
  document would keep comments and formatting at the cost of a second editing
  model. Manual editing remains supported.
- Compare contents before saving. Unconditional overwrite would lose external
  edits. Tracking file identity as well would reject identical replacements.

## Startup and recovery

A missing file at startup still starts first-run setup and the one-time
gtimelog import. Valid settings, including a partial file with omitted optional
fields, keep their current meaning. Preserve existing validation, including
the refusal of ambiguous log keys such as `log_file` or nested `log-file`.
Ordinary unknown keys are warnings.

If the settings file is invalid or unreadable, leave it untouched. Show only
a recovery screen with the path and reason. Include the field and line when
available from the parser. The German screen could read as follows.

```text
Die Einstellungen konnten nicht geladen werden.
Ungültiger Wert für „hours“ in Zeile 4.
~/.config/io.github.sercxanto.rs-timelog/settings.toml

[Einstellungsdatei öffnen]   [Erneut laden]   [Beenden]
```

Open the settings file in the system editor. Retry reads the settings again
and enters normal operation only after validation succeeds. On failure keep
the screen and show the current error. Quit exits the application. Provide
English and German text using the existing localization mechanism.

While blocked, do not select, read, watch, open in an editor, append to or
archive a log. This includes commands from native menus and the tray. Enforce
the restriction in Rust. Never show a default log as a substitute.

## Editing and saving

- Show unknown keys in Settings and explain that saving removes them.
  Opening the dialog or cancelling leaves the file untouched.
- Keep the original contents from opening or explicitly reloading the dialog.
  If they change or disappear before saving, refuse the save and offer reload.
  A replacement with identical bytes is acceptable. A read error must not
  authorize overwrite. This check is best effort, without cross-process locking.
- Validate the edited settings and serialize the complete configuration using
  the existing settings format. Saving drops comments, unknown keys and custom
  formatting. Keep the existing temporary-file replacement, first-run protection
  against overwriting a newly created file, and safeguards for symlinks and
  settings/log aliases. A failed save must not apply the draft.
- Keep startup registration and its current saved setting working through
  this package. Package 2 owns the transition to OS-only registration.

## Proposed details for approval

- Apply the same recovery screen on an invalid explicit settings reload or
  when opening Settings discovers an invalid file. Stop watching the old log
  and discard its cached data. Preserve any unsent entry draft in memory.
  Do not add a background settings watcher.
- If the file disappears during editing, show a conflict. If it is still
  missing on explicit reload, offer first-run setup, as on a fresh start.
- Use the system language for recovery when no valid language is available.
  If the settings path is known to refer to the active or previously active
  log, refuse to launch the editor and explain the conflict. Reuse the
  existing alias check without guessing a log path from invalid settings.
  If the editor cannot start, keep the path and retry action visible.

## Evidence and boundaries

Cover startup, repair and reload, a failed retry, an external edit, an
identical replacement, a settings/log alias and full-file saving. Verify that
neither the default nor a previously selected log is accessed while blocked.
Keep tests for valid partial settings and real first-run behavior. Replace
obsolete tests for salvage and byte-preserving edits. Update the settings
guide and affected screenshots and regenerate any changed bindings.

The CLI, log format, archive algorithm and normal entry behavior are outside
this package. The builder chooses internal types, command boundaries and test
fixtures. Keep changes to the frontend interface local to settings recovery.
