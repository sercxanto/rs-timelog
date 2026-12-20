# Settings consolidation implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace partial settings recovery and document patching with one validated configuration, one recovery screen and a complete save guarded by a content comparison.

**Architecture:** Rust decides whether the app can access a log. React renders the startup state and keeps the entry draft across transitions. Settings edits use the same validation as startup.

**Tech Stack:** Rust, serde/TOML, tempfile, Tauri 2, ts-rs, React, TypeScript, Vitest and WebdriverIO.

**Spec:** [Approved settings design](../specs/2026-12-20-settings-consolidation-design.md) · [Roadmap, package 1](../specs/2026-12-20-consolidation-roadmap.md)

## Global Constraints

- Work from `refactor/settings` with its existing design commits. Follow [CONTRIBUTING.md](../../../CONTRIBUTING.md) and [open points](../../open-points.md). Commit only the named changes after each green task.
- Keep the CLI, gtimelog import, log format, archive algorithm and OS startup registration unchanged. Preserve autostart rollback until package 2. Use existing dependencies. Do not watch settings in the background.
- All log content access stays in `timelog-file`. Never log entry text. Use synthetic data and [isolated startup](../../development.md#running-the-app). Windows E2E stays CI-only.
- Paths below use `rust/` for `app/src-tauri/src/` and `ui/` for `app/src/`. Rust tests live in their owning modules. Run from the repository root.
- Before task 1, use the [development setup](../../development.md#development-environment), then `mise run setup` and `mise run build:frontend`. Both must succeed. Regenerate and commit [bindings](../../development.md#typescript-bindings) with each DTO change before typechecking. Never edit generated files by hand.

## Review Focus

1. An identical file replacement permits saving. A changed or deleted file leaves the draft intact and cannot be overwritten.
2. Redirecting a settings symlink cannot overwrite the former target or a log with identical bytes.
3. Invalid `hours` blocks even an unambiguous `log-file`. Neither the configured nor the default log can be watched or accessed.
4. An editor request in recovery cannot open a known log alias. An editor failure still permits retry.
5. Opening Settings during a draft can uncover a broken file. A late response from the previous log cannot restore its view or discard the draft.

---

### Task 1 — Replace token edits with a complete save

**Files** `rust/settings_store.rs`, `rust/preferences.rs`, `ui/locales/{en,de}.ts`, `ui/components/SettingsDialog.test.tsx`, `docs/settings.md`.

**Interfaces** Keep `SettingsDocument::open(path: &Path) -> io::Result<Self>`, `check_current(&self) -> io::Result<()>` and `save_open(document: &mut Option<Self>, settings: &Settings, env: &Env) -> io::Result<()>`. Use `Settings::to_toml` for the whole file.

- [ ] Replace byte-preservation tests with `save_rewrites_known_settings`. Start with a comment, CRLF, an unknown table and valid partial settings. Check `assert_eq!(fs::read_to_string(&path).unwrap(), settings.to_toml().unwrap())` even on explicit Save without field changes. Opening and cancelling leave the original bytes intact.
- [ ] Split the replacement test into `identical_bytes_allow_save` and `changed_or_missing_requires_reload`. Check `assert_eq!(error.kind(), io::ErrorKind::AlreadyExists)` for conflicts. Keep unreadable-file, concurrent creation, private-file, alias and failure tests. On Unix add `retargeted_link_protects_old_target_and_log` with identical bytes and assert the log and previous target are untouched.
- [ ] In `SettingsDialog.test.tsx`, mock `{ ...preferences(), unknownKeys: ['extra'] }`. Assert `expect(screen.getByText('Saving removes these unknown settings: extra')).toBeTruthy()` before Save. Check Cancel never calls `savePreferences`. In the conflict test verify the dialog retains edited values and offers reload.
- [ ] Run `mise exec -- cargo test --locked -p rs-timelog settings_store::` and `mise -C app exec -- npm test -- SettingsDialog`. Expect failures on preserved formatting, identical replacement and the old retention message.
- [ ] Remove `edit_document`, the unchanged-value shortcut and the retained identity handle. Compare original and current bytes including absence. Reject a changed symlink destination as a path safety failure even when its bytes match. Re-resolve the current target for temporary-file placement and verify it still matches at publication. Keep the symlink, old/new/active log alias checks, sync, private creation and first-run no-clobber behavior. Retain the session revision only for stale dialog requests.
- [ ] Update `unknownKeys` in both catalogs, using “Beim Speichern werden diese unbekannten Einstellungen entfernt: extra” for the German example. Document regeneration and conflict handling. Preserve valid optional fields and the unrelated-log confirmation.
- [ ] Repeat both commands and `mise exec -- cargo test --locked -p rs-timelog preferences::`. Expect all green, including rollback on failed writes and no application of failed drafts.
- [ ] Commit `refactor(settings): regenerate settings and compare contents before saving`.

### Task 2 — Block log access and recover at startup

**Files** `crates/timelog-core/src/{settings,lib}.rs`, `rust/{settings_store,state,first_start,commands,preferences,input,report,archive,desktop,dto,lib}.rs`, `ui/{App.tsx,App.test.tsx,api.ts,locales/en.ts,locales/de.ts}`, new `ui/components/SettingsRecovery.tsx`, `ui/bindings/`.

**Interfaces** Replace the salvage tuple with `read_document(path: &Path) -> (SettingsLoad, Option<SettingsDocument>)`. Replace unguarded access in log commands with `Config::active_log_path(&self) -> Result<PathBuf, CommandError>`. Extend `StartupState` with `Recovery { path: String, error: MessageView, language: LanguageView }`. Register `retry_settings(app: AppHandle, state: State<'_, AppState>) -> StartupState` and `open_settings_file(app: AppHandle, state: State<'_, AppState>) -> Result<(), CommandError>`. Expose `retrySettings(): Promise<StartupState>` and `openSettingsFile(): Promise<void>`.

- [ ] In Rust replace tests expecting fallback with `invalid_settings_block_all_log_access`. Test `hours = 25` with and without a valid explicit path, malformed TOML, invalid UTF-8, unreadable input, `log_file` and nested `log-file`. Check `assert!(matches!(startup, StartupState::Recovery { .. }))`, no import, `assert!(config.active_log_path().is_err())`, no watcher or cache, and errors before any log read, append, archive recovery, report, history, footer, suggestion or editor operation. Use temporary logs, the injected read callback in `add_entry_at` and an opener spy. Assert zero calls and unchanged bytes. Keep valid partial and missing-file cases. Verify `hours = 25` on line 4 identifies `hours` and line 4.
- [ ] Add `retry_revalidates_settings` for invalid → changed error → repaired file. Check the current diagnostic and `assert!(matches!(startup, StartupState::Ready { .. }))` after repair. In `App.test.tsx` check `expect(getLogView).not.toHaveBeenCalled()` until ready. Exercise German and English actions, failed editor launch, retry and quit.
- [ ] Run `mise exec -- cargo test --locked -p rs-timelog` and `mise -C app exec -- npm test -- App.test.tsx`. Expect missing recovery interfaces first. After adding declarations verify failures on the old fallback behavior.
- [ ] Remove `load_with_log_file`, `LogFileEntry`, `salvage_log_file`, the line scanner, exports and salvage-only tests. Keep `log_file_issue_field` for parseable ambiguous keys. Validate `log-file` via `resolve_override` and use parser spans for field and line. Derive blocked status from the existing settings failure. Remove `log_file_unknown`. Never resolve a fallback path on failure.
- [ ] Require ready state at every log entry point, including initial watcher setup in `lib.rs`, report export after the picker, and menu readiness in `desktop.rs`. Keep the config guard through dependent cache and report reads. Block stale saves before reaching any log checks. Clear stale state on transitions. Replace watchers after releasing the config lock. Keep the existing watcher → config and config → cache lock order.
- [ ] Implement recovery and retry through the same load path. Keep missing-file setup and first-run rechecks. On each failed attempt return the latest error. Keep the prior log path for alias checks only. Leave `get_startup_state` observational when blocked. Pass only the Rust-owned settings path to the system opener, reusing the Linux host launcher. Keep actions available if the opener fails. Use `ensure_distinct` for known log paths, including after a failed retry. Return localized editor errors without losing the recovery screen.
- [ ] Render `SettingsRecovery` in `App` instead of mounting the log window when blocked. Use the existing system language resolver, the spec's three actions and existing `quitApp`. Show the latest reason and path. Regenerate bindings.
- [ ] Repeat both commands, then `mise exec -- cargo test --locked -p timelog-core settings::` and `mise run check:frontend`. Expect green with no stale salvage references.
- [ ] Commit `refactor(settings): block log access until settings are valid`.

### Task 3 — Use the same recovery screen during editing

**Files** `rust/{preferences,state,commands,first_start,dto}.rs`, `ui/{App.tsx,App.test.tsx,api.ts,testData.ts,locales/en.ts,locales/de.ts}`, `ui/components/{MainWindow,MainWindow.test,SettingsDialog,SettingsDialog.test,LogFileNotice}.tsx`, remove `ui/components/SettingsWarning.tsx`, `ui/bindings/`, `app/e2e/{sandbox.ts,specs/main.e2e.ts}`, `docs/settings.md`.

**Interfaces** Return `Option<Preferences>` from `get_preferences` and `reload_preferences`, exposed as `Promise<Preferences | null>`. A null result means the app has left normal operation. Use `onUnavailable: () => void` from the dialog through `MainWindow` to `App` to request the current `StartupState`. Only successful preferences go through `applyPreferences`.

- [ ] Add `invalid_open_and_reload_stop_the_log` using a ready app with a populated cache. Check both commands return `None` in separate runs, the old session cannot save, the watcher and cache are empty, and old log commands fail. In `recovery_refuses_known_log_alias` replace settings with a hard link to the previous log. Check this known alias before reading settings and before dispatching the opener. Assert the opener call count is zero. Test deletion → conflict → explicit reload → `FirstStart`.
- [ ] In `App.test.tsx` add `keeps an unsent draft through recovery`. Type `Review`, discover invalid settings on open or reload, resolve a delayed old view and assert `expect(entryField()).toBeNull()`. After repair expect `expect((entryField() as HTMLInputElement).value).toBe('Review')` and no automatic submission. Replace obsolete disabled-mode tests in both components.
- [ ] Expose the seeded settings path alongside the sandbox log paths. Before the final language-switch E2E, type `Review`, corrupt only the seeded settings and open Settings. Check for recovery actions and no entries table. Restore the original settings in `finally`, retry and check the draft and both logs are unchanged. Clear the draft before the next test.
- [ ] Run `mise exec -- cargo test --locked -p rs-timelog preferences::` and `mise -C app exec -- npm test -- App.test.tsx MainWindow SettingsDialog`. Expect the old dialog or warning instead of recovery. Confirm behavior failures after updating signatures.
- [ ] Route invalid open and reload through task 2's blocked state, remembering the previous active path solely for alias protection. Invalidate the editing session, cache and watcher, then refresh native menus. Route a missing file on explicit reload to first-run setup. Preserve normal valid-open semantics, successful reload and save. A save conflict leaves the draft in place until explicit reload.
- [ ] Handle null on both dialog paths by calling `onUnavailable`, even if the dialog has just closed. Stop rendering the log immediately while the app requests `getStartupState()`. Lift `useEntryDraft` into `App` so unmounting the log window preserves pending outcomes and unsent text. Pass the draft to `MainWindow` and update its test harness. Keep the existing ordering guard for late settings responses.
- [ ] Remove the disabled-mode banner and copy, `addingDisabled`, `error` and `errorMessage` from `SettingsStatusView` and `documentError` and `documentErrorMessage` from `Preferences`. Keep missing-log notices for valid settings. Adjust `App.test.tsx` and `testData.ts` to the reduced types. Regenerate bindings.
- [ ] Update [settings](../../settings.md#invalid-settings-file) for startup, repair, deletion and reload. Check [screenshots](../../development.md#refreshing-screenshots) and refresh any affected captures. Verify links, formatting and both languages.
- [ ] Repeat the targeted tests, then run `mise run build` and `mise run check`. Expect no failures or warnings. Run the [compatibility test](../../testing.md#compatibility-test) for the append guard and the [Linux E2E build and suite](../../testing.md#end-to-end-tests) with the documented isolation. Expect matching totals and bytes, successful repair and the existing restart test passing.
- [ ] Commit `refactor(settings): recover from invalid settings during editing`. Check `git diff --check main...HEAD` is silent and `git status --short` is clean.
- [ ] Review the whole branch against the spec. After final checks follow [build-cache cleanup](../../development.md#build-cache-cleanup) and report the result.
