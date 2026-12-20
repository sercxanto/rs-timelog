# Login startup consolidation

Package 2 of the [consolidation roadmap](2026-12-20-consolidation-roadmap.md)
amends [version 1, section 9](2026-11-26-rs-timelog-design.md#9-taskleiste-autostart-einstellungen-sprache).
The operating system owns login startup for the current user. Keep the usual
window on login. A fresh installation creates no registration. Opening the app
or its settings never changes a registration.

## Approaches

We chose independent commands for reading and changing login startup. Returning
the status with preferences would save one call but make opening the settings
depend on system queries. Deferring the change until Save would keep Cancel
uniform but leave two writes that can fail independently. Immediate changes
make Cancel apply only to the settings draft.

We chose to keep the three native implementations and remove the unused
Tauri autostart plugin, its initialization and dependency. The native code
already handles AppImage paths and external disable signals. Switching back
to the plugin would require revalidating those features. Limit each backend
to our personal registration. Do not predict whether the next login will
successfully launch the program or manage arbitrary startup items.

## Settings file

Remove the autostart field from the core model, defaults, imports, generated
preferences and examples. Apply the [package 1 rules](2026-12-20-settings-consolidation-design.md)
unchanged. An old top-level `autostart` key of either truth value has no
effect. List it with other unknown keys and drop it on the next successful
settings save. No migration, special warning, silent exemption or startup
rewrite. Preserve validation, recovery, conflict detection and log protection.

Remove the saved-choice display, reconciliation checkbox, apply flag,
autostart-specific preference errors and cross-resource transaction.
Saving, reloading or cancelling the draft never writes the registration.
Toggling startup never saves, validates, resets or marks that draft dirty.

## Dialog and commands

Read `get_autostart_status()` independently each time Settings opens.
Show a disabled control while loading. Enabled and disabled reflect the
observed registration. For unavailable status, show an explicit unknown
state and localized reason, disable the control and retry on reopening.
Offer no forced repair. The remaining fields and actions stay available.

A click immediately requests `set_autostart(enabled)` with the desired
boolean. Disable the control until the result arrives. Display the observed
state even on failure. Keep the error next to the control. A known state
permits another attempt. Closing the dialog does not undo a pending change.

Proposed hint below the existing checkbox in each language:

    [x] rs-timelog bei der Anmeldung starten
        Änderungen gelten sofort, auch wenn du „Abbrechen“ wählst.

    [x] Start rs-timelog when I log in
        Changes take effect immediately, even if you select Cancel.

### Implementation choices proposed for review

- Keep the existing three-state AutostartStatus. Return it from the getter.
  The setter returns the observed status and an optional localized change
  error. A failed read can accompany a separate write error. Regenerate
  TypeScript bindings from Rust and delete obsolete types.
- Use a small testable backend with read and set operations. Run blocking
  system work off the UI thread, independently of the preferences lock.
  Serialize registration operations so reopening during a write reads the
  resulting state. Ignore late responses belonging to a closed dialog.
- Read again before an explicit change. Skip a redundant write if the
  requested state already holds. Refuse a write if status has become unknown.
  Otherwise attempt one change and always read back, including after errors.
  Report a write error even if the state changed. Report a known mismatch
  after apparent success. Never infer success from the requested value.
  An unavailable read or lost command response leaves status unknown.
- Remove snapshots, restore closures and rollback errors. Keep atomic
  replacement of Unix files with private permissions (0600) and idempotent
  removal. No polling, background repair or synchronization with TOML.

## Platform rules

### Linux

Manage only `autostart/rs-timelog.desktop` under the user's XDG configuration
directory. Ignore system directories and remove the code that masks system
entries. Disabling removes the personal file. A system-wide entry can
therefore still launch the app, including after removing a personal override.

Only a missing file means absence (off). A file without a Desktop Entry
group is malformed (unknown). Within that group, honor `Hidden=true` and
`X-GNOME-Autostart-enabled=false` as off on every desktop, including a
hidden entry without Exec. Otherwise require `Type=Application` and a
nonempty Exec for on. Unreadable or malformed registrations are unknown.
Ignore OnlyShowIn, NotShowIn and TryExec. Remove desktop detection, PATH
search and executable checks for those conditions. Keep durable AppImage
target selection and desktop command escaping when enabling.

### Windows

Manage only the current user's `rs-timelog` value in Run. Keep quoting
the executable. Read StartupApproved for that value but never create,
modify or delete approval data. Missing Run means off. With a valid Run
command, missing approval or recognized approval means on, a recognized
rejection means off and an unsupported record means unknown. Keep the
distinction between absent registry entries and access errors.

On explicit activation, allow creation of Run even if an old rejection
survives. If approval blocks activation, report off and direct the user
to enable rs-timelog in Task Manager. Leave the Run command in place so
that approval can take effect. Disabling removes only Run.

### macOS

Keep the personal `~/Library/LaunchAgents/rs-timelog.plist` and its existing
serialization. Absence means off. Require our label, RunAtLoad set to true
and ProgramArguments with an absolute executable as the first string.
Malformed or unreadable files mean unknown. Ignore host and session
restrictions and drop alternate Program parsing. Preserve the plist Disabled
default and the existing launchctl print-disabled override precedence.
An unreadable or indeterminate override means unknown. Respect external
disabling and explain how to allow the item in Login Items. Keep the
existing pre-write check even when the plist is missing. If launchctl
blocks activation, leave the plist absent or unchanged and ask the user
to allow the item before retrying.

Only when enabling, check the canonical current executable against temporary
locations and mounted disk images using the existing hdiutil inventory.
Keep support for permanent external volumes. Do not check the registered
target's existence, permissions or location on status reads. A moved app
can still appear registered. Disabling removes the personal plist.

## Verification and boundaries

- Test old TOML values against opposite OS states, unknown-key reporting,
  save and cancel. Prove ordinary preference operations never call a backend.
- Exercise independent loading, immediate changes, errors, retries, closing
  and reopening with a pending write, and preservation of unsaved edits.
  Cover no-op, unavailable, write failure with mutation and readback mismatch.
- Keep focused native tests for path escaping, AppImage selection, disabled
  entries, Windows approval preservation and macOS overrides and mounts.
  Use isolated files, registry keys and fake backends. Retire tests for
  reconciliation, rollback and deliberately removed platform behavior.
- Update user guidance, examples and affected screenshots. Verify dependency
  and binding cleanup, run repository checks and record native evidence
  separately. Real sign-ins remain subject to [OP-007](../../open-points.md)
  and the [acceptance history](../../history/acceptance.md). Never infer
  successful login from a registration test.
- Leave module layout, private helper names and test fixtures to the builder.
  Broader interface, frontend and CI cleanup remain in later packages.
