# Frontend Consolidation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Simplify frontend state and events, enable period navigation while typing, block window shortcuts in dialogs and remove the settings comparison table.

**Architecture:** React owns the open menu or dialog and routes desktop and keyboard actions to the same handlers. The settings dialog returns applied preferences directly. A keyed log view discards obsolete data while the app retains the entry draft and pending outcome.

**Tech Stack:** React 19, TypeScript, Tauri 2, Vitest, Testing Library, WebdriverIO.

**Spec:** [Approved package 5 design](../specs/2026-12-22-frontend-consolidation-design.md)

## Global Constraints

- Read [CONTRIBUTING.md](../../../CONTRIBUTING.md), the spec and its linked decisions. Continue on `refactor/frontend-consolidation`.
- Keep React and TypeScript, the current appearance, accessibility and both languages. No new dependencies, global store, Rust or generated binding changes, Tauri protocol changes, date arithmetic in the UI, or general CI and test reorganization.
- Keep the existing desktop integration and log format. Use synthetic data only. Never log entry text.
- Preserve settings revision and recovery, independent OS login startup, append outcomes, archive safety and the [package 4 read policy](../specs/2026-12-21-file-watching-cache-design.md#what-triggers-a-read), including the five-second footer timer.
- Keep native macOS Settings and Quit. Preserve input method composition, existing keyboard layouts, translated labels and modal focus containment.

## Review Focus

1. Alt+Right at the newest period consumes the shortcut without navigating or disturbing a text selection (Task 1).
2. A failed reload after a settings conflict leaves the draft visible and Save blocked (Task 2).
3. A delayed registration from a replaced log cannot start an extra refresh or steal focus (Task 3).
4. Typing again while an old suggestion is selected cannot submit or pick that obsolete choice (Task 4).
5. A pending append finishes while a dialog is open. Focus stays in the dialog and warnings survive (Task 5).

---

## File map and execution

Paths below are relative to the repository root. In `app/src/`, `shortcuts.ts`
matches keys, `api.ts` wraps commands, `useDialogAction.ts` guards individual
operations and `useLogListeners.ts` owns registration. In `app/src/components/`,
`MainWindow.tsx` owns window state and its keyed log view, `LogHeader.tsx`
renders navigation and `AppMenu.tsx` manages menu keyboard focus. Dialogs and
`EntryInput.tsx` own local edits. Tests sit beside their components. The
desktop regression belongs in the existing sequential E2E spec.

Use the [development setup](../../development.md#development-environment).
Run from the root. Start with `mise run check:frontend` and expect a clean
baseline. Use the existing `setup`, `chooseMenu`, `deferred` and fixture helpers.
For each red check verify the stated behavioral failure before editing production
code. Keep passing characterization tests. Repeat the indicated test command
after each change and require a clean exit with no warnings. For each commit
stage only that task's listed changed files with `git add --` and use the same
paths after `git commit -m "<task message>" --`.

### Task 1: Unify keyboard handling and restore navigation while typing

**Files:**

- Modify: `app/src/shortcuts.ts`, `app/src/components/MainWindow.tsx`, `app/src/components/ShortcutsDialog.tsx`, `docs/usage.md`.
- Test: `app/src/shortcuts.test.ts`, `app/src/components/MainWindow.test.tsx`, `app/e2e/specs/main.e2e.ts`.

**Interfaces:** Export `type Navigation = 'previous' | 'next' | 'today'`. Extend `ShortcutAction` with `'quit' | Navigation`. Export `shortcutFor(event: KeyPress, mac: boolean, editable?: boolean): ShortcutAction | null`. Keep `shortcutLabel` for table entries and leave navigation labels in the help component. Consume `navigate(target: Navigation): void` and the existing menu actions.

- [ ] **1.** Replace the blanket editable exclusion test with `navigates from entry and search`. For Linux and Windows, focus each field, set a selection in `Review` and press Alt+Left, Right or Home. Compare each request with the corresponding button using a stable mocked view. Exercise day, week and month. For `consumes unavailable next` use `logView({ nextDate: null })` and record the call count after typing. Check the selection again after the boundary key.

  ```ts
  expect(document.activeElement).toBe(field);
  expect([field.value, field.selectionStart, field.selectionEnd]).toEqual([
    "Review",
    1,
    4,
  ]);
  expect(
    fireEvent.keyDown(field, {
      key: "ArrowRight",
      altKey: true,
      cancelable: true,
    }),
  ).toBe(false);
  expect(getLogView).toHaveBeenCalledTimes(before);
  expect([field.selectionStart, field.selectionEnd]).toEqual([1, 4]);
  ```

- [ ] **2.** In `shortcutFor` replace the old Ctrl+Q exclusion. Check `expect(shortcutFor(press('q', { ctrl: true }), false)).toBe('quit')`, macOS returns `null`. For all three navigation keys expect `null` on macOS in editable controls and the action outside. Include composing, Shift+Alt and Ctrl+Alt negatives. In `blocks window keys in every dialog` open each of Settings, Archive, Reports, About and Keyboard shortcuts through the menu. Use `preferences()`, `logView({ archiveEnabled: true })` and `{ kind: 'nothingDue', oldestKept: { year: 2026, month: 10 }, folder: '/logs/archive' }` for the preview. Press Ctrl+Q, Ctrl+E and Alt+Left. Assert `expect(quitApp).not.toHaveBeenCalled()`, no editor call, unchanged view call count and Escape still closes. Assert the existing localized navigation note appears only on macOS in both languages.
- [ ] **3.** Add `navigates while typing` before `corrects_the_time` in the E2E suite. Import `Key` from `webdriverio`. Save the initial `h1` text and log bytes. Set `Review` in `entryField()`, use `await browser.keys([Key.Alt, Key.ArrowLeft])`, wait for a different heading, then Alt+Right to return. Repeat Alt+Left then Alt+Home. After each key check `await expect(entryField()).toBeFocused()` and `await expect(entryField()).toHaveValue('Review')`. Verify original heading and `expect(fs.readFileSync(logFile())).toEqual(originalLog)` before clearing the field.
- [ ] **4.** Run `mise exec -- npm --prefix app test -- shortcuts MainWindow`. Expect failures for field navigation, the help note and Ctrl+Q.
- [ ] **5.** In `shortcuts.ts` match exact Alt navigation separately from the digit mappings. Add Quit to `SHORTCUTS` with Ctrl+Q, `macKey: 'Q'` and `macMenuBar: true`. In `MainWindow.tsx` use one window key listener with a current React effect event. Ignore handled keys, composition, unknown platform while loading and open dialogs. Pass editable status from input, textarea, select or contenteditable. Prevent default for matched actions, even at a boundary. Reuse the header's Rust targets and menu quit handler. Keep the existing platform failure fallback.
- [ ] **6.** In `ShortcutsDialog.tsx` condition the existing note on `mac`. Update both navigation passages and the modal rule in `docs/usage.md`. Retain the native macOS exception. Run the step 4 command again and require all green. Run the desktop regression with the complete suite in Task 5.
- [ ] **7.** Commit `fix(ui): allow period navigation while typing and respect modal shortcuts`.

### Task 2: Simplify conflict handling and protect in-flight dialog actions

**Files:**

- Create: `app/src/useDialogAction.ts`.
- Modify: `app/src/components/SettingsDialog.tsx`, `app/src/components/ArchiveDialog.tsx`, `app/src/locales/en.ts`, `app/src/locales/de.ts`, `app/src/styles.css`.
- Test: `app/src/components/SettingsDialog.test.tsx`, `app/src/components/ArchiveDialog.test.tsx`.

**Interfaces:** Export `useDialogAction(): { busy: boolean, isRunning: () => boolean, run: (action: () => Promise<void>) => Promise<void> }`. Consume the existing preference commands and `archiveOldEntries()`. Keep `Draft` local. Omit `logFile` from the inherited values and redefine `Draft.logFile` as `{ custom: boolean, picked: string | null }` and convert back to `PreferenceValues.logFile` only for saving.

- [ ] **1.** Replace both comparison tests with `keeps a conflicting draft through failed reload`. Open with `preferences({ archive: true })`, enter `My draft` and `5` in the name and months fields, reject Save with `commandError('preferenceConflict', {}, 'conflict')`. Assert the existing error, then reject Reload once with `new Error('offline')`. At both points check the following. After a successful retry verify `expect(name.value).toBe('On disk')` and Save enabled.

  ```ts
  expect(dialog.queryByRole("table")).toBeNull();
  expect(
    dialog.getByText(
      "Reload settings to discard this draft and open the current file.",
    ),
  ).toBeTruthy();
  expect([name.value, months.value, save.disabled]).toEqual([
    "My draft",
    "5",
    true,
  ]);
  ```

- [ ] **2.** Add `remembers the last picked path`. Choose custom without a path and assert `expect(save.disabled).toBe(true)`. Pick `/logs/b.txt`, switch to default and back, cancel a picker and save. Expect `expect(savePreferences).toHaveBeenCalledWith(1, expect.objectContaining({ logFile: '/logs/b.txt' }))`. Keep unrelated-file, legacy language, archive and autostart tests. In the pending archive test click the close button and repeat Archive before resolution. Assert `expect(onClose).not.toHaveBeenCalled()` and `expect(archiveOldEntries).toHaveBeenCalledOnce()`.
- [ ] **3.** Run `mise exec -- npm --prefix app test -- SettingsDialog ArchiveDialog api.test`. Expect the conflict table assertion to fail.
- [ ] **4.** Remove `changesBetween`, the table, its CSS and preference keys `loadedValues`, `draftValues`, `enabled`, `disabled`. Keep `unset`, `reloadDiscards` and sticky conflict status across picker and reload failures. Initialize the single file choice in `draftFrom(values: PreferenceValues): Draft`. Reset unrelated confirmation whenever the target changes. Preserve other form conversions and validation.
- [ ] **5.** Implement `useDialogAction` with an immediate ref guard and rendered busy flag. Ignore overlapping calls, release in `finally`, leave failure handling with the caller. Replace both dialogs' busy pairs. Use `isRunning()` for synchronous dismissal checks. Keep picker refocus, Save error clearing, archive callbacks and disabled controls. Keep the distinct first-start, report export and login startup lifetimes separate.
- [ ] **6.** Repeat step 3. Require green including `reopened_read_waits_for_pending_set` for both results. Commit `refactor(ui): simplify settings conflicts and guard dialog actions`.

### Task 3: Apply settings directly and isolate log subscriptions

**Files:**

- Create: `app/src/useLogListeners.ts`.
- Modify: `app/src/api.ts`, `app/src/components/SettingsDialog.tsx`, `app/src/components/MainWindow.tsx`.
- Test: `app/src/components/SettingsDialog.test.tsx`, `app/src/components/MainWindow.test.tsx`. Rerun `app/src/App.test.tsx`, `app/src/api.test.ts` and `app/src/useLogView.test.ts`.

**Interfaces:** Replace optional `onSaved` with required `onApplied: (preferences: Preferences, source: 'save' | 'reload') => void`. Keep `onClose(): void` for dismissal and `onUnavailable(): void` for recovery. Consume Task 2's guard. Export `useLogListeners(language: LanguageView, loadView: () => Promise<void>, reload: () => Promise<void>, focusEntry: () => void): string | null` for the localized registration error. Keep `useLogView`'s public interface.

- [ ] **1.** Replace every synthetic settings event with a real save or reload. Add `async function reloadSettings(user: UserEvent, applied: Preferences): Promise<void>` in the window tests. Mock open and reload, use `chooseMenu`, wait for the loaded form, click Reload settings, wait for the new values and enabled form, then close with Escape. Use this even before the first log response in `late_registration_after_settings_change` with `render` and `userEvent.setup()` instead of awaiting `setup()`. Resolve both old listeners, call their callbacks and verify both stops ran once, `expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Menu' }))` and `expect(getLogView).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ refresh: true }))`.
- [ ] **2.** In the save test resolve only the deferred command with revision 2 and German status. Keep its menu focus, default detail, footer, notice and both text assertions. Add `reload keeps Settings open and returns to search`. Type `Review`, press Ctrl+P, reload the same path with revision 2, assert the dialog remains active, close with Escape and check the new search element. In the dialog harness spy on `onApplied` for success and retain `onClose` assertions for cancellation only. Test `late open cannot replace the reopened form` with two deferred opens, cancelling the first, resolving the second first, editing the name, then resolving the first. Assert `expect(name.value).toBe('My draft')`.

  ```ts
  expect(document.activeElement).toBe(
    screen.getByRole("searchbox", { name: "Search" }),
  );
  expect(getLogView).toHaveBeenLastCalledWith({
    date: null,
    period: "day",
    detail: null,
    query: "Review",
    refresh: true,
  });
  expect(screen.queryByText("Settings saved.")).toBeNull();
  ```

- [ ] **3.** Run `mise exec -- npm --prefix app test -- MainWindow SettingsDialog App.test api.test useLogView useFooter`. Expect unsuccessful settings propagation without the event.
- [ ] **4.** Remove `latestAppliedRevision`, `applyPreferences` and event publication from `api.ts`. Preserve command names, arguments, return types and `pendingChange`. In `SettingsDialog.tsx` emit the result once on Save or Reload, including confirmation saves. Replace the loaded form on reload. Preserve one opening request under StrictMode, ignore stale successes and route null to recovery even after dismissal. A platform lookup failure must never hide an already applied reload.
- [ ] **5.** In `MainWindow.tsx` capture the query and logical focus target when opening Settings. Drop live query mirroring and the event listener. Apply status with a new log key and captured initial query, clear action errors and close with a notice only on Save. Keep Settings outside the keyed view. Restore the opener through `Modal` when still present. After replacement use stable control identifiers for entry, search, selects and menu, with entry fallback on dismissal. Never focus the replacement while Settings is open.
- [ ] **6.** Extract the two-listener effect into `useLogListeners`. Read the current focus policy with `useEffectEvent` so opening a dialog or editing a query cannot restart subscriptions. Keep the ready and ended checks, deduplicated errors, one explicit load after both attempts settle, normal watcher loads and explicit focus reloads. Dispose subscriptions even after late setup. Keep manual reload, desktop show, rollover and archive triggers unchanged.
- [ ] **7.** Repeat step 3. Require green including late draft, append, archive Later, listener and closed-dialog recovery tests. Verify `git grep -n preferences-applied -- app/src` returns no matches (exit 1). Commit `refactor(ui): apply settings directly and isolate log subscriptions`.

### Task 4: Keep one entry draft and discard obsolete suggestions

**Files:** Modify `app/src/components/EntryInput.tsx` and test in `app/src/components/EntryInput.test.tsx`. Retain footer coverage in `app/src/components/MainWindow.test.tsx`.

**Interfaces:** Keep `draft: EntryDraft`, `onSubmit: (text: string) => Promise<void>`, `focusOnMount?: boolean` and `EntryInputHandle.focus(): void`. Remove `onTextChange`.

- [ ] **1.** Add `editing invalidates the selected suggestion immediately`. Type `p`, wait for the list, press Down, defer the next `getSuggestions`, type `x` and press Enter before the reply. Resolve it with `suggested`. Assert `expect(onSubmit).toHaveBeenCalledExactlyOnceWith('px')`, `expect(screen.queryByRole('listbox')).toBeNull()` and `expect(field.getAttribute('aria-activedescendant')).toBeNull()`.
- [ ] **2.** Run `mise exec -- npm --prefix app test -- EntryInput MainWindow App.test`. Expect the old selected item to intercept Enter.
- [ ] **3.** Delete `reported`, the callback effect, its harness parameter and `reports_text_changes`. Keep `passes_the_typed_text_to_the_footer`. Derive open from list length. Clear stale results and selection synchronously on edit, close, pick, paging, blur and submit. Keep request invalidation, history ordering and cleanup, caret placement, IME checks, multiline guards, duplicate submit protection and late write outcomes.
- [ ] **4.** Repeat step 2. Require green. Commit `refactor(ui): derive suggestion visibility and rely on the shared draft`.

### Task 5: Give the menu and dialogs one owner

**Files:**

- Create: `app/src/components/LogHeader.tsx`.
- Modify: `app/src/components/MainWindow.tsx`, `app/src/components/AppMenu.tsx`, `app/src/components/EntryInput.tsx`.
- Test: `app/src/components/MainWindow.test.tsx`, `app/src/components/AppMenu.test.tsx`.

**Interfaces:** Consume Tasks 1, 3 and 4. In `MainWindow.tsx` define `ReportStart = Pick<ComponentProps<typeof ReportDialog>, 'period' | 'anchorDate' | 'reportStyle'>` and `Surface = null | { kind: 'menu' | 'about' | 'shortcuts' | 'archive' } | { kind: 'reports', start: ReportStart } | { kind: 'settings', query: string, opener: string }`. Add `open: boolean` and `onOpenChange: (open: boolean) => void` to `AppMenu`. Export `LogHeader(props: LogHeaderProps): ReactElement` taking `period: PeriodView`, `heading: string | undefined`, `canPrevious: boolean`, `canNext: boolean`, `navigate: (target: Navigation) => void` and `menu: ComponentProps<typeof AppMenu>`.

- [ ] **1.** Use a controlled harness for `AppMenu`. In `parent can close the menu`, render with open true, assert `expect(screen.getByRole('menu')).toBeTruthy()`, then rerender false. Assert `expect(screen.queryByRole('menu')).toBeNull()` and `expect(button.getAttribute('aria-expanded')).toBe('false')`. Retain keyboard, outside click, disabled item and focus tests.
- [ ] **2.** In `append finishes behind Reports`, defer adding an entry, open Reports with Ctrl+D and save the active control. Trigger a watcher update with a different anchor date, resolve the append with `{ warnings: [commandError('appendWrittenNotSynced', { path: '/logs/timelog.txt' }).message] }`. Keep the original preview and check the warning after Escape.

  ```ts
  expect(screen.getByRole("dialog").contains(focused)).toBe(true);
  expect(document.activeElement).toBe(focused);
  expect(getReport).toHaveBeenLastCalledWith({
    range: { kind: "period", period: "day", date: sample.anchorDate },
    style: "plain",
  });
  await user.keyboard("{Escape}");
  expect(
    screen.getByText(/could not confirm that it is safely on disk/),
  ).toBeTruthy();
  ```

- [ ] **3.** Run `mise exec -- npm --prefix app test -- AppMenu MainWindow EntryInput Modal ReportDialog ArchiveDialog`. Expect the externally controlled menu test to fail. Keep the append case as a characterization test.
- [ ] **4.** Replace separate flags with `useState<Surface>(null)` in the persistent window. Render Settings there and render the other dialogs in the keyed view from the same state. Keep report inputs frozen and archive callbacks bound to the active view. Keep notices, Later and tray errors outside the key. Extract header markup and button semantics to `LogHeader`. Keep `data-menu-action` for the capture helper. Keep desktop platform detection at window level across log remounts.
- [ ] **5.** Implement `dispatchAction(action: ShortcutAction | AppMenuAction, source: 'keyboard' | 'menu' | 'native'): void` in the keyed view. Use current state in the key and native listeners. Keep desktop show and tray editor separate. Toggle F10 directly, close the popup before other actions, and restore button focus before removing a focused menu item. Preserve shortcut focus, menu and archive bar return targets. In `AppMenu` replace local open state with controlled props and derive enabled stops from item data using button refs. Retain ARIA attributes.
- [ ] **6.** Derive modal blocking from `Surface`. Replace modal DOM queries in both window and entry handlers. Guard the focus callback passed to Task 3’s listener and the desktop show action without blocking refresh. For delayed submit focus, add optional `modalOpen?: boolean` to `EntryInput` and read the latest committed flag via a ref updated in a layout effect. Do not refocus merely because the flag changes. Keep initial focus and ignore a detached field. Preserve native menu blocking, tray alerts, focus refresh and cleanup of late menu subscriptions.
- [ ] **7.** Repeat step 3. Run `mise run check:frontend` and `mise run build:frontend`. Expect clean exits and no warnings. Run `mise exec -- app/node_modules/.bin/prettier --check docs/usage.md` and check changed links.
- [ ] **8.** Follow [E2E isolation](../../testing.md#end-to-end-tests). In the Linux container run the following. Expect the full suite including Task 1 to pass and review captures to show usable shortcuts and settings in both themes. Leave Windows coverage to the existing CI job. Report unrun platforms explicitly. No native macOS acceptance is required.

  ```sh
  mise -C app -E e2e exec -- npm run tauri build -- --debug --no-bundle --config e2e/tauri.e2e.json -- --locked
  mise -C app -E e2e exec -- dbus-run-session -- xvfb-run -a npm run e2e
  review_dir=$(mktemp -d)
  mise -E e2e exec -- python3 docs/examples/capture-screenshots.py "${CARGO_TARGET_DIR:-target}/debug/rs-timelog" --review "$review_dir"
  ```

- [ ] **9.** Inspect the [review images](../../development.md#refreshing-screenshots). Neither changed dialog is a published screenshot. Correct unintended layout changes before committing. Check `git diff --check` and commit `refactor(ui): coordinate the menu and dialogs through one window state`. After the final checks run [build cache cleanup](../../development.md#build-cache-cleanup) and report the result.
