# Frontend consolidation

Package 5 of the [consolidation roadmap](2026-12-20-consolidation-roadmap.md).
The [version 1 design](2026-11-26-rs-timelog-design.md) and
[log file rules](../../../CONTRIBUTING.md#rules-for-the-log-file) remain in force.

## Purpose and approaches

Make it easier to follow a user action from the keyboard, the menu or the
desktop to its result. Today the main window has three global key handlers,
reads accessibility attributes to decide when to simulate a click, and tracks
five dialogs separately. Settings reach the window through a global event.
The search text is copied on every edit. These mechanisms obscure which data
must survive a change of log.

- **A. Local cleanup.** Fix the three behaviors below, combine key handlers
  and remove unused code. This has the smallest diff but leaves the parallel
  dialog states and indirect settings updates in place.
- **B. Structural simplification (chosen by the owner).** Also give each
  state one owner, pass settings directly and share the handling of equivalent
  actions. This touches more tests, especially those that manufacture window
  events, but lets them exercise the actual dialog and menu paths.

Keep React and TypeScript, the current appearance, accessibility and both
languages. No new dependencies, global store, Rust or generated binding changes,
Tauri protocol changes, date arithmetic in the UI, or general CI and test
reorganization. Keep the existing desktop integration and log format.

## Agreed behavior changes

### Main window shortcuts

While any of the five modal dialogs is open, ignore all main window shortcuts,
including Ctrl+Q on Linux and Windows. Keep Escape, Tab, form keys and other
dialog controls working. The native macOS Quit command, window controls
and tray commands retain their existing behavior.

### Period navigation

Use Alt+Left, Alt+Right and Alt+Home (Alt+Pos1 in German) throughout the
main window on Linux and Windows, including the entry and search fields.
They perform the same previous, next and today actions as the header buttons
for days, weeks and months. Keep the active field, selection or caret, draft
and filter. Prevent the webview default for a handled key even when there is
no next or previous period. Never navigate past the dates supplied by Rust.

Keep the existing macOS restriction in editable controls, including Option+Left
and Option+Right for moving by word. Outside those controls keep Option+Left,
Option+Right and Option+Home. Preserve normal text editing, input method
composition and keys already handled by a control. Do not capture extra
modifiers. Keep the other platform mappings, including native macOS Settings
and Quit, and the existing handling of keyboard layouts.

Update the shortcuts dialog in English and German. Show the restriction only
on macOS. Correct both navigation descriptions and the dialog rule in the
[user guide](../../usage.md#keyboard-shortcuts).

### Conflicting settings edits

Remove the comparison table, its value formatter, unused translations and
dedicated styling. It compares the originally loaded values with the form,
without showing the new file contents. Supersede that part of the
[stage 4 plan](../plans/2026-11-30-etappe-4-desktop-und-einstellungen.md).
Keep the localized conflict error and the explicit warning that reloading
discards edits. Keep the editable draft visible and Save disabled until a
successful reload or dismissal. A failed retry must not silently unlock Save.
Reload still applies the current file and leaves Settings open. Cancel or
Escape discards the remaining draft. Preserve the
[package 1 protections](2026-12-20-settings-consolidation-design.md), including
revision checks, unknown key warnings and recovery on invalid settings.

## Proposed implementation

These are engineering choices within approach B. The builder chooses private
names, file boundaries and fixtures. Prefer small local functions to new
abstractions where behavior differs.

### Window, menu and dialogs

- Keep the entry draft, pending submission and append outcome at app level.
  Keep applied settings, the open menu or dialog, session notices, action
  errors and the archive reminder dismissal at window level. Model closed,
  menu, Settings, Reports, Archive, Keyboard shortcuts and About as mutually
  exclusive choices. Capture the displayed period, date and style at report
  opening. A later refresh must not retarget an open preview.
- Keep a keyed log view for data tied to the applied settings. Separate log
  and focus subscriptions from action handling and header rendering. Keep
  Settings outside the part that remounts so an explicit reload can change
  languages and logs while editing. Keep the common modal's focus containment,
  accessible name, close button and busy dismissal rules.
- Route keyboard, menu button and native actions through shared handlers.
  Make the menu controlled. F10 toggles it directly. Close it before another
  action and retain arrow, Home, End, Tab, Escape and outside-click behavior.
  Use state for deciding which actions are available. Reserve DOM access for
  actual focus, text selection and event targets. Avoid simulated clicks,
  reading back ARIA state and repeated searches for open dialogs.
- Return focus to the menu button after a menu-opened dialog, to the entry
  after the archive bar and to the previous control after a shortcut. If
  applying settings replaced that control, restore the corresponding field
  or menu button, with the entry as fallback. A pending submit or focus
  event must never move focus out of an open dialog.
- Keep native application menu actions blocked behind a dialog. Desktop
  show still refreshes. The tray editor still works and reports failures
  inside the open dialog without moving focus. Preserve independent action
  errors across automatic refreshes.

### Applying settings and changing logs

- Return command results directly from `api.ts`. Replace `preferences-applied`
  and its module-level revision tracking with a typed callback on successful
  save or explicit reload. Opening valid settings only loads the form. Keep
  Rust's revision and ignore stale results. Serialize saves and reloads in
  the dialog, including against dismissal. Do not let a late successful open
  overwrite edits. A null result on open or reload must still leave the log
  immediately, even if the opening dialog has since closed.
- The current selection owns the live search text. Carry it across application
  of settings by taking a snapshot when opening Settings. Restore it with
  today's day view and the configured default detail, including when the path
  stays the same. Keep the saved confirmation for Save only. Discard old
  results, suggestions and history. Preserve entry text and late append
  outcomes even through recovery. Never resubmit automatically.
- Keep the file choice and last custom path together. Switching to default
  and back restores the chosen file. Cancelling the picker leaves the choice
  alone. A custom choice without a path cannot be saved. Changing the target
  invalidates any unrelated-file confirmation. Keep hidden archive values,
  validation, unsupported language handling and original revision intact.
- Keep the [login startup](2026-12-20-autostart-consolidation-design.md)
  pending-write guard across dialog lifetimes. A reopened dialog waits for
  the change to settle and reads the OS status afresh even on rejection.
  The old result cannot update the new dialog. This ordering is independent
  of the settings form and cannot be replaced by disabling Save.

### Entry and asynchronous actions

- Remove the test-only `onTextChange` callback and its effect. The shared
  draft already feeds the footer. Derive suggestion visibility from the
  available list and clear the selection with the list. Ignore late replies
  after closing, editing or switching logs. Retain ordered history browsing,
  IME handling, multiline paste and drop protections and immediate reuse of
  the field while a submission is pending.
- Share only the immediate duplicate-action guard and rendered busy state
  where they have the same lifetime, for example Settings and Archive.
  Keep operation-specific errors, dismissal and completion local. Report
  export must still use the matching preview. First start stays blocked on
  successful completion until the startup screen changes.
- Preserve the [package 3 append outcomes](2026-12-20-interface-consolidation-design.md)
  and [package 4 read policy](2026-12-21-file-watching-cache-design.md#what-triggers-a-read).
  In particular, wait for both listener attempts before one initial explicit
  refresh per active log view. Dispose late subscriptions. Keep normal loads
  behind an outstanding refresh, the last successful display on read error,
  the five-second footer timer, virtual midnight rollover and selections
  made during an append. Keep archive success and failure refreshes.

## Acceptance

Test the three behavior changes through real controls with mocked Tauri
commands. Exercise keyboard and native menu actions, logical focus after
settings replacement, late replies across log changes and recovery, failed
reload after a conflict, rapid repeated actions and both languages. Replace
synthetic settings events and callback-only tests with user outcomes. Keep
coverage for warnings, data protection and listener ordering. Include a Linux
and Windows desktop regression for navigation while typing using the existing
isolated E2E suite. Preserve [closed native checks](../../open-points.md#closed-by-decision).
Run frontend checks and the applicable [desktop checks](../../testing.md#end-to-end-tests).
Check the guide, shortcuts help and affected captures using the
[screenshot procedure](../../development.md#refreshing-screenshots). Record
only verified results. Leave broader test consolidation to package 7.
