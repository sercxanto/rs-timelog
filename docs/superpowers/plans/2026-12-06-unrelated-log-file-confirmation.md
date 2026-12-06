# Unrelated Log File Confirmation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Choosing a non-empty file without log entries as the log file, on the first start or in
Settings, requires an explicit “use anyway”; file dialogs prefer `.txt` without hiding other files.

**Architecture:** `timelog-file` decides whether a file is unrelated. The two Tauri commands that
commit a log path (`complete_first_start`, `save_preferences`) refuse an unrelated file with the
new message code `unrelatedLogFile` unless the request carries a confirmation flag. Both dialogs
show the refusal in their error area with a “use anyway” button that resends the same request
confirmed.

**Tech Stack:** Rust (timelog-core, timelog-file, Tauri 2 shell), ts-rs bindings, React +
TypeScript, Vitest + Testing Library, `@tauri-apps/plugin-dialog` (rfd 0.18 underneath).

**Spec:** [2026-12-06-unrelated-log-file-confirmation-design.md](../specs/2026-12-06-unrelated-log-file-confirmation-design.md)

## Global Constraints

- All log access goes through `timelog-file`; the UI decides nothing about file contents.
- **Unrelated** = at least one non-blank line but no valid entry; comment-only counts as unrelated;
  empty or blank-only does not. A leading UTF-8 BOM is not content.
- The check runs at commit time on the file as it is then, not when picking.
- Settings check only when the effective log path (`resolve_log_path`) changes.
- `CreateNew` on first start is unaffected.
- English code, comments, docs; Conventional Commits ending with
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Regenerate and commit `app/src/bindings` after DTO changes (`cargo test -p rs-timelog`).
- No warnings in test output; `cargo clippy --locked --workspace --all-targets -- -D warnings`.

## Builder calls recorded here

- Confirmation travels as a separate command argument (`confirmUnrelated?: boolean`), like the
  existing `applySavedAutostart`, not inside `FirstStartChoice` or `PreferenceValues`.
- An unreadable file: first start fails as today (`firstStartUseLog`); Settings does not ask
  (today's behavior, reading later reports the error).
- Path comparison in Settings is on resolved paths, without canonicalizing.
- File dialog filters: Linux and Windows get “Text files (*.txt)” then “All files (*)”; macOS
  gets no filter, because rfd merges all filters into one allowed-type list there
  (`rfd-0.18.0/src/backend/macos/file_dialog/panel_ffi.rs`, `add_filters`), which could make
  non-`.txt` logs unselectable. GTK and the portal map `*` to all files; Windows maps it to `*.*`.

## Review Focus

1. A file with only a UTF-8 BOM and blank lines must be accepted without confirmation (Task 1).
2. A UTF-16 or binary file must count as unrelated, not crash or pass (Task 1).
3. Saving Settings while the current, unchanged log is unrelated must not ask again (Task 3).
4. Switching Settings from a custom path back to the default must ask if the default file is
   unrelated, and `~`-relative paths that resolve to the current log must not ask (Task 3).
5. After the notice, picking another file or radio option must clear it so “use anyway” cannot
   confirm a different file than the one named (Tasks 4 and 5).

---

### Task 1: Detect an unrelated file in `timelog-file`

**Files:**
- Modify: `crates/timelog-file/src/lib.rs` (next to `read_log`)
- Test: `crates/timelog-file/tests/file.rs`

**Interfaces:**
- Produces: `pub fn is_unrelated_log(path: &Path) -> io::Result<bool>`. Missing file → `Ok(false)`;
  other read errors → `Err`.

- [ ] **Step 1: Write the failing tests** in `tests/file.rs`, each writing bytes to a temp file:
  - `unrelated_text_without_entries` — `b"milk\neggs\n"` → `true`
  - `comment_only_is_unrelated` — `b"# notes\n"` → `true`
  - `utf16_text_is_unrelated` — `b"\xFF\xFEa\x00\n\x00"` → `true`
  - `empty_blank_and_bom_only_are_not_unrelated` — `b""`, `b"\n \r\n\t\n"`, `b"\xEF\xBB\xBF\n"` → `false`
  - `a_log_with_one_entry_among_junk_is_not_unrelated` — `b"junk\n2026-12-06 09:00: arrived\n"` → `false`
  - `missing_file_is_not_unrelated` → `Ok(false)`
- [ ] **Step 2:** `cargo test --locked -p timelog-file` — FAIL, `is_unrelated_log` not found.
- [ ] **Step 3: Implement** with `read_bytes`, strip a leading `EF BB BF`, non-blank =
  any byte that is not ASCII whitespace, related = `!parse_log(&bytes).entries.is_empty()`.
  Doc comment states the definition.
- [ ] **Step 4:** `cargo test --locked -p timelog-file` — PASS.
- [ ] **Step 5: Commit** `feat(file): tell whether a file looks unrelated to a time log`

### Task 2: Refuse an unrelated file on first start

**Files:**
- Modify: `app/src-tauri/src/dto.rs` (`MessageCode`), `app/src-tauri/src/first_start.rs`
  (`complete`, tests), `app/src-tauri/src/commands.rs` (`complete_first_start`)
- Regenerate: `app/src/bindings/MessageCode.ts`

**Interfaces:**
- Consumes: `timelog_file::is_unrelated_log`.
- Produces: `MessageCode::UnrelatedLogFile` (TS `'unrelatedLogFile'`), message view with
  `.with_path(path)`; `first_start::complete(config, env, choice, confirm_unrelated: bool)`;
  command arg `confirm_unrelated: Option<bool>` (TS `confirmUnrelated`).

- [ ] **Step 1: Write failing tests** in `first_start.rs` tests (extend the `complete` helper with
  the flag; existing calls pass `false`):
  - `an_unrelated_existing_file_needs_confirmation` — file `"milk\n"`; `complete(.., false)` errs
    with `localized.code == Code::UnrelatedLogFile` and `path == Some(file)`; `config.first_start`
    still `Some`; no settings file written.
  - `a_confirmed_unrelated_file_is_used` — same file, `true` → `Ok`, `settings.log_file == file`.
  - `creating_a_new_file_never_asks` — `CreateNew` at an existing unrelated file, `false` → `Ok`.
- [ ] **Step 2:** `cargo test --locked -p rs-timelog first_start` — FAIL (compile error on arity).
- [ ] **Step 3: Implement**: in `UseExisting`, after `require_file`, call `is_unrelated_log`;
  `Err` → existing `FirstStartUseLog` error; `Ok(true) && !confirm_unrelated` →
  `CommandError::io("… contains no log entries", MessageView::new(Code::UnrelatedLogFile).with_path(..))`.
  Command passes `confirm_unrelated.unwrap_or(false)`.
- [ ] **Step 4:** `cargo test --locked -p rs-timelog` — PASS; bindings regenerated.
- [ ] **Step 5: Commit** `feat(app): ask before using an unrelated file on first start` incl. bindings.

### Task 3: Refuse an unrelated file in Settings

**Files:**
- Modify: `app/src-tauri/src/preferences.rs` (`save_config`, `save`, `save_preferences`, tests)

**Interfaces:**
- Consumes: `is_unrelated_log`, `Code::UnrelatedLogFile`, `resolve_log_path`.
- Produces: `save_config(state, revision, changes, apply_saved_autostart, confirm_unrelated: bool)`;
  command arg `confirm_unrelated: Option<bool>` (TS `confirmUnrelated`). Refusal is
  `PreferenceError::Validation` with `localized.code == UnrelatedLogFile`, `path` = new log path.

- [ ] **Step 1: Write failing tests** (test helper `save_config` gains the flag, default `false`):
  - `changing_to_an_unrelated_file_needs_confirmation` — Validation/UnrelatedLogFile, settings
    file unchanged, session revision still valid so a retry works.
  - `a_confirmed_unrelated_file_is_saved`.
  - `saving_other_values_with_an_unrelated_log_does_not_ask` — current log unrelated, change
    `hours` only → `Ok`.
  - `returning_to_an_unrelated_default_log_asks` — custom path → `log_file: None`, default file
    contains `"milk\n"` → refused.
  - `an_unreadable_new_log_does_not_ask` (Unix, permission 000; skip when root like existing tests).
- [ ] **Step 2:** `cargo test --locked -p rs-timelog preferences` — FAIL.
- [ ] **Step 3: Implement** in `save_config`, after `into_settings` and `check_current`, before
  autostart/persist: inside `with_system_env`, if `resolve_log_path(&settings, env) !=
  config.log_path_in(env)` and `is_unrelated_log(&new) == Ok(true)` and not confirmed → refuse.
- [ ] **Step 4:** `cargo test --locked -p rs-timelog` and clippy — PASS.
- [ ] **Step 5: Commit** `feat(app): ask before switching Settings to an unrelated file`

### Task 4: Shared dialog helper, texts, first-start notice

**Files:**
- Create: `app/src/logFileDialog.ts`, `app/src/logFileDialog.test.ts`
- Modify: `app/src/api.ts` (`completeFirstStart`, `savePreferences`), `app/src/locales/en.ts`,
  `app/src/locales/de.ts`, `app/src/components/FirstStart.tsx`, `FirstStart.test.tsx`

**Interfaces:**
- Consumes: TS `MessageCode` with `'unrelatedLogFile'`; command args `confirmUnrelated`.
- Produces:
  - `chooseLogFile(text: Catalog): Promise<string | null>` — calls `getDesktopPlatform()` and
    `open({ title: text.chooseLogFile, multiple: false, directory: false, filters })`, filters
    `[{ name: text.textFiles, extensions: ['txt'] }, { name: text.allFiles, extensions: ['*'] }]`
    except `undefined` on `'macos'`.
  - `unrelatedLogPath(error: unknown): string | null` — path when the (possibly
    `PreferenceError`-wrapped) failure's `localized.code === 'unrelatedLogFile'`.
  - `completeFirstStart(choice, confirmUnrelated?: boolean)`;
    `savePreferences(expectedRevision, changes, applySavedAutostart?, confirmUnrelated?)`.
  - Catalog keys: `textFiles`, `allFiles`, `useAnyway`, message `unrelatedLogFile({ path })`.
    EN: `'Text files'`, `'All files'`, `'Use anyway'`,
    `` `${path} contains no time log entries. New entries would be appended to it.` ``
    DE: `'Textdateien'`, `'Alle Dateien'`, `'Trotzdem verwenden'`,
    `` `${path} enthält keine Einträge eines Zeitlogs. Neue Einträge würden an diese Datei angehängt.` ``

- [ ] **Step 1: Failing tests**
  - `logFileDialog.test.ts`: filters on `'linux'` and `'windows'` equal the two above; `'macos'`
    calls `open` without `filters`; `unrelatedLogPath` returns the path for a `CommandError` and a
    `{ kind: 'validation', failure }`, `null` for other codes.
  - `FirstStart.test.tsx`:
    `asks_before_using_an_unrelated_file` — first call rejects with code `unrelatedLogFile`;
    alert shows the EN text and a **Use anyway** button; click → second call
    `(choice, true)`; `onDone` called.
    `changing_the_choice_clears_the_unrelated_notice` — after the notice, select another radio:
    no alert, no **Use anyway**.
- [ ] **Step 2:** `mise -C app exec -- npx vitest run src/logFileDialog.test.ts src/components/FirstStart.test.tsx` — FAIL.
- [ ] **Step 3: Implement**: FirstStart keeps `unrelated: string | null`; `submit(confirm = false)`;
  any `setChoice` clears it; picker uses `chooseLogFile`.
- [ ] **Step 4:** `mise run check:frontend` — PASS.
- [ ] **Step 5: Commit** `feat(app): confirm an unrelated log file on first start`

### Task 5: Settings dialog notice

**Files:**
- Modify: `app/src/components/SettingsDialog.tsx`, `SettingsDialog.test.tsx`

**Interfaces:**
- Consumes: `chooseLogFile`, `unrelatedLogPath`, `savePreferences(.., confirmUnrelated)`, catalog keys.

- [ ] **Step 1: Failing tests**
  - `asks_before_saving_an_unrelated_log_file` — first save rejects with a validation failure of
    code `unrelatedLogFile`; alert + **Use anyway**; click → `savePreferences` called with
    `confirmUnrelated` `true` and the same values; `onSaved` called.
  - `editing_the_log_file_clears_the_unrelated_notice` — after the notice, switch to the default
    path option: no **Use anyway**.
  - `the_picker_uses_log_file_filters` — `open` receives the Linux filters (platform mock `'linux'`).
- [ ] **Step 2:** `mise -C app exec -- npx vitest run src/components/SettingsDialog.test.tsx` — FAIL.
- [ ] **Step 3: Implement**: notice in the existing `problem` alert area; a change to `logFile`
  (radio or picker) clears an unrelated problem; confirm reruns the same `submit` path with the flag
  (keeping the `reconcile`/`applySavedAutostart` argument).
- [ ] **Step 4:** `mise run check:frontend` — PASS.
- [ ] **Step 5: Commit** `feat(app): confirm an unrelated log file in Settings`

### Task 6: Documentation, open points, full verification

**Files:**
- Modify: `docs/settings.md` (the “Choose other file…” bullet, lines ~40–42, and the Log file
  row), `docs/open-points.md` (remove OP-001), `docs/history/acceptance.md` (dated evidence entry)

- [ ] **Step 1:** Replace “The picker does not check log content; do not select an unrelated
  document…” with: a non-empty file without entries asks for **Use anyway** first, also in Settings;
  the picker prefers text files and can show all files (no filter on macOS).
- [ ] **Step 2:** Full checks: `cargo fmt --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`,
  `cargo test --locked --workspace`, `mise run check:frontend`. Expected: all pass, no warnings,
  `git status` shows no binding drift.
- [ ] **Step 3:** Remove OP-001 from open points only for what was verified; add an acceptance
  history line naming the commit and stating native dialog filters are unverified on each OS
  (add them to OP-011's scope rather than claiming them).
- [ ] **Step 4: Commit** `docs: describe confirmation of unrelated log files, close OP-001`
- [ ] **Step 5:** Run [build-cache cleanup](../../development.md#build-cache-cleanup) and report it.
