# Settings Review Fixes Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make corrected settings recoverable without restarting, show the default log for an empty path, validate confirmed saves and bring the project guidance up to date.

**Architecture:** Reject a settings/log alias before activating the newly read configuration. Normalize empty paths once in Rust and use the browser's existing form constraints for both save actions.

**Tech Stack:** Rust, TOML, Tauri 2, React 19, TypeScript, Vitest and Testing Library.

**Spec:** [Settings design](../specs/2026-12-20-settings-consolidation-design.md), [settings guide](../../settings.md), [frontend design](../specs/2026-12-22-frontend-consolidation-design.md) and [consolidation roadmap](../specs/2026-12-20-consolidation-roadmap.md).

## Global Constraints

- Continue on `fix/settings-review` from `9902efa` with the plan commit. Keep the four tasks in one PR. The review reproduced Task 1 on Linux and Tasks 2 and 3 on both `9902efa` and the pre-consolidation revision `538846e`.
- Follow [CONTRIBUTING.md](../../../CONTRIBUTING.md), [development setup](../../development.md#development-environment) and [open points](../../open-points.md). Run from the repository root. Start with `mise run setup` and `mise run build:frontend`.
- Use temporary files and synthetic data. Keep log content access in `timelog-file`. Preserve the existing protections for appending, archiving, saving and opening files. Keep the CLI, UI copy, bindings, dependencies and CI unchanged.

## Review Focus

1. A self-reference at startup must enter recovery immediately. Correcting it must make Retry work in the same process (Task 1).
2. Opening or reloading Settings must reject an externally introduced alias while protecting the previously active log (Task 1).
3. An empty path must produce the same preference values as an omitted path (Task 2).
4. Clearing either required hours field after the unrelated-file warning must prevent the confirmed write (Task 3).
5. An explicit zero must still disable a goal. Confirmation must apply only to the selected file (Task 3).

---

## File map

| File                                                                                     | Responsibility                                                                             |
| ---------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------ |
| `app/src-tauri/src/settings_store.rs`                                                    | Validate the candidate log when reading settings                                           |
| `app/src-tauri/src/preferences.rs`                                                       | Exercise startup, external edits, repair and preference values in the existing test module |
| `crates/timelog-core/src/settings.rs`                                                    | Deserialize empty optional paths consistently                                              |
| `app/src/components/SettingsDialog.tsx` and `app/src/components/SettingsDialog.test.tsx` | Confirm a file choice with the current valid form                                          |
| `CONTRIBUTING.md` and `docs/superpowers/specs/2026-12-20-consolidation-roadmap.md`       | Identify the approved amendments and completed decisions                                   |

### Task 1 — Reject a self-reference before it becomes the active log

**Interfaces.** Keep `read_document(path: &Path) -> (SettingsLoad, Option<SettingsDocument>)` and `existing_alias(settings: &Path, log: &Path) -> Option<MessageView>`. See the [package 1 plan](2026-12-20-settings-consolidation.md) for the existing protections.

- [ ] Add `settings_alias_recovers_after_external_repair` in the preferences tests. Use `TempDir`, `config_for(&path)` with `path` set to the absolute settings path, then `AppState::new(Config::load(path.clone()))`. Use `with_system_env` and `crate::first_start::startup_state` as in `state::tests::retry_revalidates_settings`. Assert the following before editing the file.

```rust
assert!(matches!(startup, crate::dto::StartupState::Recovery { error, .. }
    if error.code == Code::SettingsLogAlias));
assert!(state.lock().active_log_path().is_err());
assert!(!state.has_log_cache() && !state.has_log_watcher());
assert_eq!(fs::read_to_string(&path).unwrap(), config_for(&path));
```

- [ ] In the same test, replace the settings contents with `config_for(&repaired)` naming a separate temporary log. Assert `matches!(crate::commands::retry_config(&state, env, || panic!("import")), crate::dto::StartupState::Ready { .. })` and `assert_eq!(state.log_path(), repaired)`.
- [ ] Add `opening_or_reloading_rejects_a_new_log_alias` for `reload` in `[false, true]`. Start each case with `state_with_log`, then write a configuration naming a hard link to the settings file. Assert `read_preferences_config(&state, reload).is_none()`, `state.lock().settings_error.as_ref().unwrap().code == Code::SettingsLogAlias` and unchanged original log bytes. Keep `recovery_refuses_known_log_alias` for the reverse case where settings become a link to the old log.
- [ ] Run `mise exec -- cargo test --locked -p rs-timelog preferences::tests::`. Expect the new cases to fail because the candidate configuration is accepted.
- [ ] In `settings_store::read_document`, for a present, successfully parsed document, use `crate::state::with_system_env` and `crate::state::resolve_log_path` on the candidate settings. On a known alias return `(SettingsLoad::Invalid(issue), None)` before publishing a loaded document. Leave missing files on the first-start path. Retain the pre-read guard in `Config::read_settings` and the previous log during recovery. Clearing that guard would let a real log be opened as settings.
- [ ] Run `mise exec -- cargo test --locked -p rs-timelog`. Expect all tests to pass, including the existing unreadable-log, alias, recovery and first-start tests.
- [ ] Commit the two Tauri files with `fix(settings): reject a log alias before activating settings`.

### Task 2 — Treat an empty log path as the default

**Interface.** Keep `path_setting<'de, D: Deserializer<'de>>(deserializer: D, key: &str) -> Result<Option<PathBuf>, D::Error>`. The existing optional fields map `None` to `null` in the dialog.

- [ ] Add `empty_paths_open_as_defaults` in the preferences tests. Write `log-file = ""` and `archive-folder = ""` on separate lines in a temporary settings file. Use `open(&state)` with a state loaded from that file.

```rust
assert_eq!(opened.values.log_file, None);
assert_eq!(opened.values.archive_folder, None);
assert_eq!(opened.status.log_path, opened.default_log_path);
```

- [ ] Run `mise exec -- cargo test --locked -p rs-timelog empty_paths_open_as_defaults`. Expect `Some("")` where the test expects `None`.
- [ ] In the core settings deserializer, map only the empty string to `None` for both paths, as documented. Keep nonempty strings verbatim and preserve control-character rejection. Avoid a second normalization in React.
- [ ] Repeat the focused command and run `mise exec -- cargo test --locked -p timelog-core settings::`. Expect the new test and all settings tests to pass.
- [ ] Commit the core and preferences files with `fix(settings): treat empty optional paths as unset`.

### Task 3 — Validate the current draft on “Use anyway”

**Interfaces.** Keep `submit(event: SubmitEvent<HTMLFormElement>)` and `save(confirmUnrelated: boolean)` in the dialog. Preserve the [package 5](2026-12-22-frontend-consolidation.md) conflict and busy rules.

- [ ] Add a parameterized test `validates %s before confirming an unrelated file` for `Work per day (hours)` and `Office hours per day`. Reuse the setup in `asks before saving an unrelated log file` through the first rejected Save. For each label, use these checks.

```ts
const field = dialog.getByRole('spinbutton', { name: label })
const confirm = dialog.getByRole('button', { name: 'Use anyway' })
await user.clear(field)
await user.click(confirm)
expect(savePreferences).toHaveBeenCalledTimes(1)
expect(onApplied).not.toHaveBeenCalled()
await user.type(field, '0')
await user.click(confirm)
expect(savePreferences).toHaveBeenCalledTimes(2)
expect(savePreferences).toHaveBeenLastCalledWith(
  1,
  expect.objectContaining({ logFile: '/home/u/shopping.txt', [key]: 0 }),
  true,
)
```

- [ ] Pair the labels with keys `hours` and `officeHours` in `it.each`. Run `mise -C app exec -- npm test -- SettingsDialog.test.tsx`. Expect a second save call while the field is empty.
- [ ] Attach a `useRef<HTMLFormElement>(null)` to the existing form. Guard the confirmation path with `form.current?.reportValidity()` before converting strings to numbers. Keep the ordinary submit path and Enter unconfirmed. Keep the warning visible on invalid input and preserve its reset when the log selection changes.
- [ ] Repeat the dialog test command. Expect both new cases, ordinary Save, changing the file, busy and conflict tests to pass.
- [ ] Commit the dialog and test with `fix(ui): validate settings before confirming a log choice`.

### Task 4 — Reconcile contributor guidance and verify the branch

**References.** The current roadmap still calls package 7 undecided. The authority section in `CONTRIBUTING.md` omits the consolidation amendments.

- [ ] In the roadmap, link the [package 2 design](../specs/2026-12-20-autostart-consolidation-design.md) and record OS ownership, removal of the plugin and the old key's normal unknown-key handling. Replace the final pending paragraph with a package 7 section linking the [CI design](../specs/2026-12-23-ci-and-tests-design.md). Describe Linux and Windows PR builds, automatic macOS on qualifying main pushes and version tags, manual macOS-only runs and the full release gate.
- [ ] Link the roadmap from Project authority in `CONTRIBUTING.md` and explain that approved package designs amend version 1 where specified. Keep the original design and historical plans intact. Verify the roadmap links all seven designs and every changed relative link resolves.
- [ ] Run `mise run check` and `git diff --check main`. Expect successful checks, no test warnings and no whitespace errors. Check that `git status --short -- app/src/bindings` is empty.
- [ ] Follow the [testing guide](../../testing.md#end-to-end-tests). Run the following in the Linux dev container. Expect matching comparisons and all isolated desktop tests to pass. Windows E2E stays CI-only.

```sh
mise exec -- cargo build --locked -p timelog-cli
tests/compat/run.sh "${CARGO_TARGET_DIR:-target}/debug/rs-timelog-cli"
mise -C app -E e2e exec -- npm run tauri build -- --debug --no-bundle --config e2e/tauri.e2e.json -- --locked
mise -C app -E e2e exec -- dbus-run-session -- xvfb-run -a npm run e2e
```

- [ ] Commit the documentation with `docs: link the approved consolidation decisions`. Review `git diff --stat main...HEAD`, run [build-cache cleanup](../../development.md#build-cache-cleanup) and report the result. Hand off one PR against `main` with the regression evidence and actual CI status. Leave merging and release tagging to the owner.
