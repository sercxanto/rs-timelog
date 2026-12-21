# Rust and Frontend Interface Consolidation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** One error type carrying only a translatable `MessageView`, no English
error texts in Rust, `add_entry` returning only warnings, and no `app_version`
command.

**Architecture:** Convert in four green steps, each its own commit: the
`CommandError` shape, then the preference errors and settings issues, then
`add_entry`, then the version. Each step regenerates the TypeScript bindings
and updates the interface in the same commit, so `mise run check` passes after
every task.

**Tech Stack:** Rust (Tauri 2, serde, ts-rs), React + TypeScript (Vite, Vitest).

**Spec:** [docs/superpowers/specs/2026-12-20-interface-consolidation-design.md](../specs/2026-12-20-interface-consolidation-design.md)

## Global Constraints

- Read [CONTRIBUTING.md](../../../CONTRIBUTING.md) first; its log file rules and ground rules apply unchanged.
- Serialized error: `{ "kind": "failed" | "maybeWritten" | "conflict", "message": MessageView }`.
- `MessageView` fields and every `MessageCode` stay as they are; no catalog entry loses a parameter it uses.
- No new `MessageCode` unless a case would otherwise lose information; a new one needs both `en.ts` and `de.ts`.
- No `log::warn!` may start using message text; logs name paths and errors, never entry text.
- Mirror types (`PeriodView`, `DetailLevelView`, …), `desktop_platform`, `LogViewRequest.refresh`, the preferences `revision`, the `preferences-applied` event and the autostart guard in `api.ts` stay untouched.
- After any DTO removal or rename: `rm -r app/src/bindings && cargo test -p rs-timelog`, then commit the regenerated bindings.
- Commits follow Conventional Commits, in English, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- `mise run check` passes after each task (Clippy with `-D warnings`, no warnings in test output).

## Review Focus

1. **Appending fails half-way:** a write that may have reached the file must still reject with `kind: 'maybeWritten'` and show "may not have been added", never "not added". Pinned in Task 1, step 1.
2. **Unrelated log file in first start and in settings:** after the shape change both dialogs must still offer the confirmation, now reading `error.message.code`. Pinned in Task 2, step 1 (`logFileDialog.test.ts`).
3. **Settings recovery after a broken `settings.toml`:** the recovery screen must still show the localized reason with line and field. Pinned in Task 2, step 1 (Rust test on `SettingsLoad::Invalid`).
4. **Read-back fails twice in a row after adding:** the warning must stay visible next to the read error, and the next add must clear it. Pinned in Task 3, step 1.
5. **A plugin rejects with a plain JavaScript `Error`** (dialog, clipboard): the user sees its `message`, not "Error: …". Pinned in Task 1, step 1.

---

### Task 1: One `CommandError` shape

**Files:**

- Modify: `app/src-tauri/src/dto.rs`, `commands.rs`, `archive.rs`, `first_start.rs`, `report.rs`, `input.rs`, `state.rs` (all under `app/src-tauri/src/`)
- Modify: `app/src/i18n.ts`, `app/src/format.ts`, `app/src/useEntryDraft.ts`, `app/src/logFileDialog.ts`
- Test: Rust tests in the files above; `app/src/i18n.test.ts` (create), `app/src/format.test.ts`, `app/src/useEntryDraft`/`EntryInput` tests, `app/src/testData.ts`, component tests that build `{ kind: 'io', message, localized }`
- Regenerate: `app/src/bindings/CommandError.ts`, `CommandErrorKind.ts`

**Interfaces:**

- Produces (Rust, `dto.rs`):
  - `pub struct CommandError { pub kind: CommandErrorKind, pub message: Box<MessageView> }` (or unboxed if Clippy allows it; the binding is the same)
  - `pub enum CommandErrorKind { Failed, MaybeWritten, Conflict }`
  - `impl CommandError { pub fn failed(message: MessageView) -> Self; pub fn maybe_written(message: MessageView) -> Self; pub fn conflict(message: MessageView) -> Self }`
  - `CommandError::io` is removed.
- Produces (TS): `localizedError(error: unknown, language: LanguageView): string` in `i18n.ts`. It localizes `error.message` when that is an object with `code`, shows `error.message` of a JS `Error`, and otherwise shows `String(error)`. Until Task 2 it also unwraps `error.failure` (the old `PreferenceError`).

- [ ] **Step 1: Write the failing tests**

Rust: convert every test that asserts on `error.message` text to code and parameters. Examples:

- `input.rs:343`: `assert_eq!(error.message.code, Code::InvalidDate); assert_eq!(error.message.value.as_deref(), Some("tomorrow"));`
- `archive.rs:642–733`: assert `error.message.code` plus `path`, or `detail` containing `"denied"`, instead of `error.message.contains(…)`.
- `first_start.rs:729`: `assert_eq!(error.message.code, Code::FirstStartNotAbsolute)` and its `path`/`value` as built today.
- `first_start.rs:1112`: assert the `…NotUnicode` code.
- Appending: a test in `commands.rs` that a `WriteOutcome::Partial` failure yields `kind == CommandErrorKind::MaybeWritten` with `Code::AppendMaybeWritten`, and that `NothingWritten` yields `Failed` with `Code::AppendNotWritten`. Extend the existing tests if they exist.
- `EmptyText` and `ContainsLineBreak` yield `Failed` with `AppendEmptyText` / `AppendLineBreak`.

TS (`app/src/i18n.test.ts`, new):

- `localizedError({ kind: 'failed', message: { code: 'readLog', path: '/l', value: null, detail: 'denied', field: null } }, 'en')` equals `en.messages.readLog(...)` followed by `' denied'`.
- `localizedError(new Error('broken'), 'en')` returns `'broken'`.
- `localizedError('invalid args', 'en')` returns `'invalid args'`.
- Move the cases of `format.test.ts` covering `errorMessage` here and delete them there.

- [ ] **Step 2: Run to verify they fail**

Run: `cargo test -p rs-timelog` and `cd app && npx vitest run src/i18n.test.ts`
Expected: compile errors on `error.message.code` (Rust); the `i18n` test fails on the `CommandError` case.

- [ ] **Step 3: Implement**

- Replace `CommandError::io(text, msg)` with `CommandError::failed(msg)` everywhere. Delete the `format!` text and keep only the `MessageView`.
- In `append_error`, the `not_saved` and `nothing_written` closures build only `MessageView`s. Its `Ok` type becomes `MessageView` (was `(String, MessageView)`); adapt `add_entry_at` (`problem` keeps working until Task 3: set it from `None`, see step note).
- `archive::guard_append`: drop the `failure.message = format!("The entry was not added. …")` rewrite and return `read_error(&dir, &error)` directly.
- `open_recovery_settings`, `open_log_file`: if the `why` string is "The path is not valid Unicode", use the existing `OpenLogPathNotUnicode` code. Otherwise keep the text as `detail`.
- Places that built `CommandError::io(issue.message, issue.localized)` from a `PreferenceFailure` (`commands.rs:164`, `first_start.rs:275`, `state.rs:104`) use `CommandError::failed(issue.localized)` for now.
- Step note on `AddEntryResult.problem`: it must not carry English text after this task. Set it to `None` in every path and leave the field for Task 3 to delete. The interface already prefers `warnings`, and the warnings cover both cases.
- TS: rewrite `localizedError` per Interfaces; delete `errorMessage` from `format.ts` and point its callers at `localizedError`. `useEntryDraft.ts` keeps checking `kind === 'maybeWritten'`. `logFileDialog.ts` reads `code` and `path` from `failure.message` (with `failure` still unwrapped from `.failure` for preferences).
- Update mocks in tests and `testData.ts` from `{ kind: 'io', message: '…', localized }` to `{ kind: 'failed', message: <MessageView> }`.
- Regenerate the bindings.

- [ ] **Step 4: Run to verify they pass**

Run: `mise run check`
Expected: all green; `git status` shows only the two changed bindings among `app/src/bindings`.

- [ ] **Step 5: Commit**

```bash
git add -A app/src-tauri/src app/src
git commit -m "refactor: send command errors as translatable messages only"
```

---

### Task 2: Preference errors and settings issues

**Files:**

- Modify: `app/src-tauri/src/dto.rs`, `preferences.rs`, `settings_store.rs`, `state.rs`, `first_start.rs`, `commands.rs`
- Modify: `app/src/api.ts`, `app/src/i18n.ts`, `app/src/logFileDialog.ts`, `app/src/components/SettingsDialog.tsx`
- Test: Rust tests in `preferences.rs`, `settings_store.rs`, `first_start.rs`; `app/src/logFileDialog.test.ts`, `app/src/components/SettingsDialog.test.tsx`, `app/src/i18n.test.ts`
- Regenerate: delete `PreferenceError.ts` and `PreferenceFailure.ts` from `app/src/bindings`

**Interfaces:**

- Consumes: `CommandError::{failed, conflict}` from Task 1.
- Produces:
  - `save_preferences`, `save_config`, `check_unrelated_log` and `into_settings` return `Result<_, CommandError>`. `get_preferences` and `reload_preferences` keep returning `Option<Preferences>`.
  - `impl From<io::Error> for CommandError` (or a named helper, builder's call). Mapping: `specific_issue(&error)` wins; else `AlreadyExists` gives `conflict(PreferenceConflict + detail)`, and every other kind gives `failed(PreferenceValidation + detail)` for `InvalidData`/`InvalidInput` or `failed(PreferenceIo + detail)`. These are the same codes as today.
  - `SettingsLoad::Invalid(MessageView)`; `Config.settings_error: Option<MessageView>`; `Config::settings_alias() -> Option<MessageView>`; `settings_store::log_path_issue(...) -> MessageView`; `settings_store::specific_issue(&io::Error) -> Option<&MessageView>`.
  - A private `struct SettingsIssue(MessageView)` in `settings_store.rs`, implementing `Debug`, `Display` (debug-formats the message, only for test output) and `std::error::Error`, wrapped by `invalid_issue(MessageView) -> io::Error`.
  - TS: `savePreferences` rejects with `CommandError`. `localizedError` no longer unwraps `.failure`.

- [ ] **Step 1: Write the failing tests**

- `settings_store.rs:646–672`: replace `message.message.contains(path)` and `contains("hours = \"x\"")` with assertions on `SettingsLoad::Invalid(view)`: `view.code == Code::SettingsInvalidField`, `view.field == Some("hours")`, `view.line == Some(<line>)`, `view.path == Some(<path>)`, and `view.detail` containing `hours`. Keep the values the test uses today.
- `preferences.rs`: `unrelated_refusal` returns `error.message` from a `CommandError` with `kind == Failed`. Add a check that a stale revision yields `kind == CommandErrorKind::Conflict` and `Code::PreferenceConflict`.
- `logFileDialog.test.ts`: the rejection `{ kind: 'failed', message: { code: 'unrelatedLogFile', path: '/x', … } }` is recognized and returns `'/x'`. The cases with `failure: {…}` are deleted.
- `SettingsDialog.test.tsx`: a `{ kind: 'conflict', message: {...preferenceConflict} }` rejection shows the reload offer.

- [ ] **Step 2: Run to verify they fail**

Run: `cargo test -p rs-timelog` and `cd app && npx vitest run src/logFileDialog.test.ts src/components/SettingsDialog.test.tsx`
Expected: compile errors in Rust, and failing TS assertions on the new shape.

- [ ] **Step 3: Implement**

- Remove `PreferenceError` and `PreferenceFailure` from `dto.rs`. Convert their users per Interfaces, and drop all `message:` texts (`preferences.rs:51,74,86,169,223`, `settings_store.rs:51,76–80,92,116`).
- `first_start.rs` `Recovery { error, .. }` uses `settings_error.clone()` directly.
- `SettingsDialog.tsx:153`: test `failure.kind === 'conflict'` on the `CommandError`.
- `localizedError`, `logFileDialog.ts`: remove the `.failure` unwrapping.
- Regenerate the bindings from scratch.

- [ ] **Step 4: Run to verify they pass**

Run: `mise run check`
Expected: all green, `PreferenceError.ts` and `PreferenceFailure.ts` gone, and `grep -rn "PreferenceFailure\|PreferenceError\|\.localized" app/src app/src-tauri/src` finds nothing.

- [ ] **Step 5: Commit**

```bash
git add -A app/src-tauri/src app/src
git commit -m "refactor: report settings failures through the common command error"
```

---

### Task 3: `add_entry` returns only warnings

**Files:**

- Modify: `app/src-tauri/src/dto.rs`, `commands.rs`, `view.rs`
- Modify: `app/src/useLogView.ts`, `app/src/useEntryDraft.ts`, `app/src/components/MainWindow.tsx`
- Test: `commands.rs` tests, `view.rs` tests, `app/src/useLogView.test.ts`, `app/src/App.test.tsx`, `app/src/testData.ts`
- Regenerate: delete `DayView.ts`; `AddEntryResult.ts` changes

**Interfaces:**

- Produces:
  - `pub struct AddEntryResult { pub warnings: Vec<MessageView> }`
  - `add_entry_at(state, text, now, read) -> Result<AddEntryResult, CommandError>`, signature unchanged. On a failed read-back it calls `state.clear_cache()` and pushes `AppendWrittenNotReread` first, then `AppendWrittenNotSynced` if applicable.
  - Removed: `DayView`, `view::build_day_view`, `commands::read_view`, `join_problems`.
  - TS: `type AppendProblem = MessageView[]`. `useLogView.add(text)` sets `addProblem` to `warnings` (or `null` if empty), then: if the selection changed while adding, `load(false)`; else `choose({ date: null })` and `load(false)`.

- [ ] **Step 1: Write the failing tests**

Rust (`commands.rs`):

- `an_entry_that_was_added_but_not_read_again_is_reported_as_added` asserts `warnings[0].code == Code::AppendWrittenNotReread` with `path`, and `!state.has_log_cache()`.
- A new test `a_failed_read_back_is_read_again_by_the_next_view`: after an add whose `read` fails, `log_view_at(&state, &LogViewRequest::default(), now)` (refresh `false`) returns a view containing the new entry. This shows that `with_log` re-reads the empty cache.
- The test helper `add_to` returns `LogView` via `log_view_at` instead of `DayView`; it asserts `added.warnings.is_empty()`.

TS (`useLogView.test.ts`):

- `addEntry` resolving `{ warnings: [notReread] }` sets `addProblem` to `[notReread]`, selects today, and calls `getLogView` with `refresh: false`.
- **Review Focus 4:** if that `getLogView` also rejects, `error` is set and `addProblem` still equals `[notReread]`. A following successful `addEntry` with `{ warnings: [] }` sets `addProblem` to `null`.
- Delete the cases built on `problem` strings and `view: addedDay`.

- [ ] **Step 2: Run to verify they fail**

Run: `cargo test -p rs-timelog add` and `cd app && npx vitest run src/useLogView.test.ts`
Expected: FAIL (cache still set; old result shape).

- [ ] **Step 3: Implement**

- Shrink `AddEntryResult` and rewrite the tail of `add_entry_at`. On success, read with `read(&path)` and `store_log`. On failure, use `clear_cache` and the warning.
- Before deleting `build_day_view`, compare each `view.rs` test that uses `view_of`/`view_from` (`names_the_day_its_neighbours_and_the_file`, `lists_the_entries_of_the_day_with_end_time_and_duration`, `the_virtual_midnight_decides_what_belongs_to_the_day`, `an_empty_day_has_no_entries`, `reports_every_kind_of_diagnostic_for_any_day`, `another_day_is_not_today_and_neighbours_cross_month_and_year`, and any other) against the `build_log_view` tests. Port every outcome that has no `build_log_view` counterpart to `build_log_view` with period `Day`, then delete the rest with the function.
- TS: implement `add` per Interfaces. Remove the `typeof addProblem === 'string'` branch in `MainWindow.tsx`.
- Regenerate the bindings from scratch.

- [ ] **Step 4: Run to verify they pass**

Run: `mise run check`
Expected: all green, `DayView.ts` gone, and `grep -rn "DayView\b\|build_day_view\|join_problems" app` finds nothing.

- [ ] **Step 5: Commit**

```bash
git add -A app/src-tauri/src app/src
git commit -m "refactor: return only warnings after adding an entry and read again after a failed read-back"
```

---

### Task 4: App version from Tauri

**Files:**

- Modify: `app/src-tauri/src/commands.rs`, `app/src-tauri/src/lib.rs`, `app/src/api.ts`

**Interfaces:**

- Produces: `getAppVersion(): Promise<string>` in `api.ts`, now `getVersion()` from `@tauri-apps/api/app`. The `app_version` command and its registration are removed.

- [ ] **Step 1: Implement**

The existing `AboutDialog.test.tsx` mocks `getAppVersion` and stays as it is. Make the change, then confirm that `app/src-tauri/capabilities/default.json` still lists `core:default`. `core:app:default` includes `allow-version`.

- [ ] **Step 2: Verify**

Run: `mise run check`, then start the app isolated as in [running the app](../../development.md#running-the-app) and open About.
Expected: checks green. The About dialog shows `Version 0.1.0-rc.2`, the value of `version` in the root `Cargo.toml`. If it differs or is empty, revert this task and add a one-line note to the design's “Left to the builder” saying why the command stays.

- [ ] **Step 3: Commit**

```bash
git add app/src-tauri/src/commands.rs app/src-tauri/src/lib.rs app/src/api.ts
git commit -m "refactor: read the app version through the Tauri API"
```

---

### Task 5: Final verification and handoff

**Files:** none, unless a check fails.

- [ ] **Step 1: Leftover scan**

Run: `grep -rnE "CommandError::io|\.localized|PreferenceFailure|errorMessage\(|problem:" app/src app/src-tauri/src --include=*.rs --include=*.ts --include=*.tsx | grep -v bindings`
Expected: no output.

- [ ] **Step 2: Full checks**

Run: `mise run check` and `mise run build`
Expected: green, no warnings in test output.

- [ ] **Step 3: Compatibility test, if needed**

If `git diff --stat main -- crates/` is non-empty, run the [compatibility test](../../testing.md#compatibility-test). Otherwise, note in the PR that it was not required.

- [ ] **Step 4: Build-cache cleanup**

Run the three `cargo autoprune` commands from [build cache cleanup](../../development.md#build-cache-cleanup) and report the result.

- [ ] **Step 5: Pull request**

Title: `refactor: consolidate the Rust and frontend interface (package 3)`. The body names the behavior change: after a failed read-back the window reads again at once. It also lists the removed types (`DayView`, `PreferenceError`, `PreferenceFailure`) and the removed `app_version` command.
