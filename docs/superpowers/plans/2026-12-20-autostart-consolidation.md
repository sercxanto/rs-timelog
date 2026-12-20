# Login Startup Consolidation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make the current user's OS registration the only login startup setting and change it immediately.

**Architecture:** Rust reads and changes the native registration under a dedicated lock. React loads the status independently of the preferences draft and displays the observed outcome. Each backend handles only its own personal entry.

**Tech Stack:** Rust, Tauri 2, ts-rs, React, TypeScript, Vitest, XDG desktop files, windows-registry, plist and launchctl.

**Spec:** [Approved package 2 design](../specs/2026-12-20-autostart-consolidation-design.md)

## Global Constraints

- Opening the app or its settings never changes a registration. Keep the usual window on login.
- No migration, special warning, silent exemption or startup rewrite. Preserve validation, recovery, conflict detection and log protection.
- No polling, background repair or synchronization with TOML. No rollback or forced repair.
- Keep atomic replacement of Unix files with private permissions (0600) and idempotent removal.
- Keep Linux, Windows and macOS support. Use isolated files, registry keys and fake backends.
- Use the existing tool pins and dependencies. Remove the autostart plugin. Generate bindings from Rust. Keep English and German messages in sync.

## Review Focus

- An external change between opening and clicking must prevent a redundant or unverifiable write (Task 1).
- Closing and reopening during a change must show the final state even if responses arrive out of order (Tasks 1–2).
- A personal XDG override can hide a system entry. Removing the personal file leaves system files untouched (Task 3).
- A Windows rejection can outlive Run. Recreating Run must preserve approval bytes and explain the remaining block (Task 4).
- A launchd veto can outlive the plist. Enabling must leave the file absent until the user allows it (Task 5).

---

Read [CONTRIBUTING](../../../CONTRIBUTING.md), the spec and its linked decisions.
Work on `refactor/autostart`. From the root follow [setup](../../development.md)
and [testing](../../testing.md). Run `mise run setup` and `mise run build:frontend`
before Rust tests. Use `mise exec --` for Cargo. After each manifest change run
`mise exec -- cargo metadata --format-version 1 >/dev/null` and inspect the
lockfile diff for unrelated updates. For each commit stage only the task's
listed changes and check `git diff --cached --check`.

### Task 1: Verify a single system change independently of preferences

**Files:** Modify and test `app/src-tauri/src/autostart.rs`. Modify `app/src-tauri/src/lib.rs` and
`app/src-tauri/src/dto.rs`. Generate `app/src/bindings/AutostartChange.ts`.

**Interfaces:** Consume existing `Backend::enabled(&self) -> io::Result<bool>`
and `set_enabled(&self, enabled: bool) -> io::Result<()>`. Produce
`get_autostart_status(state: State<'_, Registration>) -> AutostartStatus` and
`set_autostart(state: State<'_, Registration>, enabled: bool) -> AutostartChange`
as async Tauri commands. The client supplies only the boolean to the setter.

- [ ] **1.** Extend Fake with a read count and an ignored-write flag. Add these tests using a fresh fake per case, setting the listed flags before calling `change(&fake, true)`.

```rust
// already_enabled_or_unreadable_skips_write: enabled=true, then separately fail_read=true
assert!(fake.state.lock().unwrap().writes.is_empty());
assert_eq!(fake.state.lock().unwrap().reads, 1);
assert!(matches!(result.status, AutostartStatus::Enabled | AutostartStatus::Unavailable(_)));
// write_failed_after_mutation: fail_after_write=true
assert!(matches!(result.status, AutostartStatus::Enabled));
assert!(result.error.is_some());
assert_eq!(fake.state.lock().unwrap().writes, [true]);
// both_failures_survive: fail_after_write=true, fail_read_after_write=true
assert!(matches!(result.status, AutostartStatus::Unavailable(_)));
assert!(result.error.is_some());
// ignored_write_reports_mismatch: ignore_write=true
assert!(matches!(result.status, AutostartStatus::Disabled));
assert!(result.error.is_some());
```

- [ ] **2.** Run `mise exec -- cargo test --locked -p rs-timelog autostart::`. Expect missing `change`.
- [ ] **3.** Export camelCase `AutostartChange { status: AutostartStatus, error: Option<MessageView> }` in dto.rs. Implement `status(backend: &dyn Backend) -> AutostartStatus` and `change(backend: &dyn Backend, enabled: bool) -> AutostartChange`. Read first, return unchanged on unknown or equal, otherwise set once and always reread. Keep any write error via `change_message`. Use MessageCode::AutostartChange for a known mismatch after apparent success and AutostartStatusRead for read failures. Keep a failed read distinct from a change error.
- [ ] **4.** Implement `Registration::new(backend: impl Backend + 'static) -> Self` around `Arc<Mutex<Box<dyn Backend>>>`. Expose `Registration::read(&self) -> AutostartStatus` and `Registration::set(&self, enabled: bool) -> AutostartChange` for the worker and test. Use `tauri::async_runtime::spawn_blocking` in the commands, locking across the whole operation. Map worker or lock failures to unavailable. Register both handlers and manage one Registration built from Native in `app/src-tauri/src/lib.rs`. Keep the old preferences path operational only until Task 2.
- [ ] **5.** Add `read_waits_for_change` with a channel-gated backend and separately started read on the same Registration. While the write is paused assert `assert!(registration.0.try_lock().is_err())`. Release it and assert `assert!(matches!(read.join().unwrap(), AutostartStatus::Enabled))`. Exercise the same locked operations as the commands, without sleeps.
- [ ] **6.** Repeat step 2 and run `mise exec -- cargo test --locked -p rs-timelog`. Expect passing tests and the generated nullable error field.
- [ ] **7.** Commit `feat(autostart): expose verified login startup operations`.

### Task 2: Switch the dialog and remove the settings transaction

**Files:** Modify `crates/timelog-core/src/{settings,gtimelog_import}.rs`,
`app/src-tauri/src/{lib,state,dto,preferences,autostart}.rs`,
`app/src-tauri/src/autostart/{linux,macos,windows,registration_file}.rs`,
`app/src-tauri/Cargo.toml`, `Cargo.lock`, `app/src/{api,testData}.ts`,
`app/src/components/SettingsDialog.tsx`, `app/src/locales/{de,en}.ts`,
`docs/settings.md` and `docs/examples/screenshot-settings.toml`.
Create `app/src/components/AutostartControl.tsx`. Regenerate `app/src/bindings/`.
Create a test for the pending setter in `app/src/api.test.ts` with mocked invoke and a deferred change. Test inline in Rust and in `app/src/{App,components/MainWindow,components/SettingsDialog}.test.tsx`.

**Interfaces:** Consume Task 1. Produce `getAutostartStatus(): Promise<AutostartStatus>`,
`setAutostart(enabled: boolean): Promise<AutostartChange>` and
`savePreferences(expectedRevision: number, changes: PreferenceValues, confirmUnrelated?: boolean): Promise<Preferences>`.

- [ ] **1.** Replace reconciliation tests with `old_autostart_is_unknown_until_save` for both booleans. Use the existing temporary AppState and open/save_config helpers. Also check the core round trip.

```rust
assert_eq!(opened.unknown_keys, ["autostart"]);
assert_eq!(fs::read_to_string(&path).unwrap(), original);
let saved = save_config(&state, opened.revision, opened.values).unwrap();
assert!(saved.unknown_keys.is_empty());
assert!(!fs::read_to_string(&path).unwrap().contains("autostart"));
// core: old_autostart_has_no_effect
assert_eq!(Settings::from_toml(&original).unwrap(), Settings::default());
```

- [ ] **2.** Mock the getter in all three suites. In SettingsDialog use setup and deferred promises for the following cases. Pair each legacy value with the opposite getter state. Verify Cancel leaves the unknown key unsaved.

```ts
// status pending or unavailable, including rejected IPC
expect(box.hasAttribute("disabled")).toBe(true);
expect(
  dialog.getByRole("button", { name: "Save" }).hasAttribute("disabled"),
).toBe(false);
// toggle with an unsaved name and invalid hours, then cancel
expect(setAutostart).toHaveBeenCalledExactlyOnceWith(true);
expect(savePreferences).not.toHaveBeenCalled();
expect(name.value).toBe("draft");
// write error with successful readback after mutation: render observed enabled and localized error, allow retry
expect(box.checked).toBe(true);
expect(box.disabled).toBe(false);
// unmount during write, reopen with fresh off result, resolve old enabled last
expect(reopenedBox.checked).toBe(false);
// confirm unrelated log in the existing Use anyway test
expect(savePreferences).toHaveBeenLastCalledWith(1, expect.anything(), true);
expect(setAutostart).not.toHaveBeenCalled();
```

- [ ] **3.** In `reopened_read_waits_for_pending_set` call setAutostart then getAutostartStatus before resolving the setter. Assert `expect(invoke).toHaveBeenCalledTimes(1)` before settlement and `expect(invoke).toHaveBeenCalledTimes(2)` after awaiting the getter, including a rejected setter. Run `mise exec -- cargo test --locked --workspace old_autostart` and `mise -C app exec -- npm test -- SettingsDialog api.test`. Expect old key assertions and missing independent API calls to fail.
- [ ] **4.** Remove the field from Settings, defaults, import fixtures, serialized expectations, PreferenceValues and testData. Remove Preferences.autostart_status, PreferenceError::Autostart, AutostartFailure and both rollback codes. Leave unknown-key handling untouched.
- [ ] **5.** Remove the backend from AppState and all preferences helpers. Drop only `apply_saved_autostart` from save_preferences, save, save_config and callers. Preserve revision, alias, unrelated-log checks, save_open, watcher and menu updates. Replace the persist closure with its direct call. Remove obsolete rollback tests. Opening, reloading and saving with no Registration managed must succeed.
- [ ] **6.** Remove plugin setup and dependency, Restore, capture, apply, ApplyError, checked_set, Unix Snapshot and Windows restore_value. Retain the two Backend methods, private atomic writes and idempotent removal. Convert native test calls from apply to change, dropping restoration assertions. Keep the existing Windows approval behavior until Task 4. Refresh Cargo.lock.
- [ ] **7.** Follow [binding regeneration](../../development.md#typescript-bindings) from a clean generated directory using `mise exec -- cargo test --locked -p rs-timelog`. Expect no AutostartFailure.ts and updated PreferenceValues, Preferences, PreferenceError and MessageCode.
- [ ] **8.** Implement the three API signatures above. Use the exact command names, pass `{ enabled }` to the setter and applyPreferences only to preference responses. Preserve ordinary two-argument save and pass true as argument three only on unrelated-file confirmation.
- [ ] **9.** Replace the old dialog block and reconciliation state with `AutostartControl()` using `useTexts().preferences`. Load independently on open. Keep the control mounted across draft edits. In api.ts let a reopened getter await any in-flight setter, including its failure, before invoking Rust. Clear the pending reference on settlement. Ignore stale completions on unmount. Use the observed checkbox state, disable while pending, show localized unknown plus reason on unavailable or lost response, and show any separate change error inline. Use both exact hints from the design, preserve the checkbox names and remove stale translations. Never submit the form from this control.
- [ ] **10.** Remove the sample key and settings table row. Document unknown-key removal, immediate effect including Cancel, reopening after errors, personal registration scope and limits of status in docs/settings.md.
- [ ] **11.** Repeat the commands from step 3, then `mise run check`. Expect green with no warnings. Check that the generated bindings and lockfile contain no obsolete plugin or failure types.
- [ ] **12.** Commit `refactor(autostart): separate immediate changes from preferences`.

### Task 3: Limit Linux to the personal desktop file

**Files:** Modify and test `app/src-tauri/src/autostart/linux.rs`,
modify `app/src-tauri/Cargo.toml`, `Cargo.lock` if changed and `docs/settings.md`.

**Interfaces:** Keep Task 1's Backend. Reduce helpers to
`status(entry: &Path) -> io::Result<bool>` and `desktop_entry_enabled(data: &str) -> io::Result<bool>`.

- [ ] **1.** Replace desktop, PATH and masking tests with these assertions. Use separate temporary personal and system directories. Keep the durable AppImage and escaping test.

```rust
// personal_only: create a valid system file, register then remove the personal file
assert!(!status(&entry).unwrap());
assert!(!entry.exists());
assert_eq!(fs::read(&system).unwrap(), original);
// personal_status: base = "[Desktop Entry]\nType=Application\nExec=/app\n"
assert!(desktop_entry_enabled(&format!("{base}OnlyShowIn=X;\nNotShowIn=Y;\nTryExec=/absent")).unwrap());
assert!(!desktop_entry_enabled("[Desktop Entry]\nHidden=true").unwrap());
assert!(!desktop_entry_enabled(&format!("{base}X-GNOME-Autostart-enabled=false")).unwrap());
assert!(desktop_entry_enabled("[Other]\nExec=/app").is_err());
assert!(desktop_entry_enabled("[Desktop Entry]\nType=Application\nExec=").is_err());
```

- [ ] **2.** On Linux run `mise exec -- cargo test --locked -p rs-timelog autostart::linux`. Expect old signatures to fail.
- [ ] **3.** Read only entry_path(), return false for absence and propagate read errors. In Desktop Entry handle either disable marker first, then require Application and nonempty Exec. Delete system directory, masking, desktop and TryExec logic. Disable with registration_file::remove. Keep startup_target, desktop_exec and register. Remove the Linux nix dependency and refresh the lock.
- [ ] **4.** Document that a system entry may still launch the app after personal removal and that desktop conditions are ignored.
- [ ] **5.** Repeat step 2. Expect PASS including private file mode (`assert_eq!(fs::metadata(&entry).unwrap().permissions().mode() & 0o777, 0o600)` immediately after register).
- [ ] **6.** Commit `refactor(linux): manage only the personal login entry`.

### Task 4: Make Windows approval read-only

**Files:** Modify and test `app/src-tauri/src/autostart/windows.rs`. Modify
`app/src-tauri/src/{autostart,dto}.rs`, `app/src/locales/{de,en}.ts`,
`app/src/bindings/MessageCode.ts` (generated) and `docs/settings.md`.
Retain tests in `app/src-tauri/src/autostart/windows_approval.rs`.

**Interfaces:** Keep Backend. Map a typed `windows::ApprovalBlocked` I/O cause
via change_message to `MessageCode::AutostartApprovalWindows`.

- [ ] **1.** Replace the rejection replacement test with `rejection_survives_enable` using TestKeys, both with and without a preexisting Run. Seed the existing rejected byte fixture only in test setup.

```rust
let result = change(&backend, true);
assert!(matches!(result.status, AutostartStatus::Disabled));
assert!(matches!(result.error.unwrap().code, MessageCode::AutostartApprovalWindows));
assert_eq!(&*approval.get_value(NAME).unwrap(), &rejected);
assert!(value(&backend.run).unwrap().is_some());
backend.set_enabled(false).unwrap();
assert!(value(&backend.run).unwrap().is_none());
assert_eq!(&*approval.get_value(NAME).unwrap(), &rejected);
```

- [ ] **2.** On Windows run `mise exec -- cargo test --locked -p rs-timelog autostart::windows`. Expect the missing code or overwritten rejection.
- [ ] **3.** Factor `Native::approved(&self) -> io::Result<bool>` from enabled, preserving type checks, missing values and the existing binary decoder. Only write the quoted current executable to Run on enable. If approved() returns false, return ApprovalBlocked while retaining Run. On disable remove only Run. Keep missing Run off and errors distinct from absence.
- [ ] **4.** Add the code and translations, “Enable rs-timelog in Task Manager under Startup apps.” and “Aktiviere rs-timelog im Task-Manager unter Autostart-Apps.” Document that approval is external.
- [ ] **5.** Run `mise exec -- cargo test --locked -p rs-timelog` to regenerate bindings and exercise the portable decoder. Repeat step 2 on Windows. Expect PASS including absent keys, quoted paths, unknown approval and unchanged bytes.
- [ ] **6.** Commit `refactor(windows): preserve Task Manager startup approval`.

### Task 5: Limit macOS location checks to activation

**Files:** Modify and test `app/src-tauri/src/autostart/{macos,launch_agent}.rs`.
Modify `app/src-tauri/src/{autostart,dto}.rs`, `app/src-tauri/Cargo.toml`,
`Cargo.lock` if changed, `app/src/locales/{de,en}.ts`,
`app/src/bindings/MessageCode.ts` (generated) and `docs/settings.md`.

**Interfaces:** Keep Backend. Replace registration with
`registration(data: &[u8]) -> io::Result<bool>` returning the Disabled default.
Use `ensure_allowed(disabled: Option<bool>) -> io::Result<()>` for activation.

- [ ] **1.** Update the XML round trip and add portable parser tests using serialize and plist dictionary mutations. Keep existing override, escaping and mount fixtures.

```rust
// moved_target_is_registered: serialize("/missing/rs-timelog", bundle_id)
assert!(!registration(&data).unwrap());
assert!(registration(b"broken").is_err());
assert!(registration(&program_without_arguments).is_err());
assert!(registration(&relative_target).is_err());
assert!(registration(&wrong_label).is_err());
assert!(registration(&run_at_load_false).is_err());
assert!(registration(&disabled_with_session_and_host_limits).unwrap());
// veto_prevents_creation: portable pre-write guard
assert!(ensure_allowed(Some(true)).is_err());
assert!(ensure_allowed(Some(false)).is_ok());
assert!(ensure_allowed(None).is_ok());
```

- [ ] **2.** Run `mise exec -- cargo test --locked -p rs-timelog autostart::launch_agent`. Expect the old parser type and missing guard to fail.
- [ ] **3.** In launch_agent.rs validate label, boolean RunAtLoad=true, string arguments starting with an absolute macOS path, and optional boolean Disabled. Reject malformed entries. Ignore host/session restrictions. Preserve launchctl parsing. Define the guard here with typed `ApprovalBlocked` for a true override.
- [ ] **4.** In macos.rs return off for missing plist, otherwise use `!disable_override()?.unwrap_or(disabled)`. Remove access, canonicalization and durability probes from reads. Keep enable-only canonicalization, temporary and image checks, and call ensure_allowed before writing even if no plist exists. Keep removal independent of these checks. Retain nix user for getuid and drop its fs feature. Refresh the lock.
- [ ] **5.** Map the typed veto to AutostartApprovalMac. Use “Allow rs-timelog in Login Items, then try again.” and “Erlaube rs-timelog in den Anmeldeobjekten und versuche es erneut.” Keep the temporary-location message. Document moved targets and the required retry.
- [ ] **6.** Repeat step 2 and run `mise exec -- cargo test --locked -p rs-timelog` for generated bindings. Expect PASS. On macOS also verify the native disk inventory test and in an isolated account confirm a veto leaves an absent plist absent.
- [ ] **7.** Commit `refactor(macos): check installation location only on activation`.

## Final verification and handoff

- [ ] Run `mise run build` and `mise run check`. Expect zero exits, no warnings or unexpected generated changes. Check `git diff --check main...HEAD`.
- [ ] Follow [E2E isolation](../../testing.md#end-to-end-tests) and [screenshot capture](../../development.md#refreshing-screenshots). Build the debug E2E app per the recipe and run `mise -E e2e exec -- python3 docs/examples/capture-screenshots.py "${CARGO_TARGET_DIR:-target}/debug/rs-timelog" --review "$(mktemp -d)"`. Inspect light/dark settings at both widths for readable hints and no clipping. Verify keyboard access with the dialog tests. The two published images do not contain Settings. Replace only affected published images and update provenance if applicable.
- [ ] In isolated native accounts test on/off, external disabling, reopening and a real login each way. Expect one usual window when enabled and no launch when disabled with no other registration. Cover a fixed AppImage, installed macOS app and Windows Run. Report unavailable systems explicitly. Record actual evidence in [acceptance history](../../history/acceptance.md) and update [OP-007](../../open-points.md) only as supported. Commit any evidence separately.
- [ ] Follow [build-cache cleanup](../../development.md#build-cache-cleanup) after all checks. Report status before and after, commits, remaining native gaps and `git status --short`. Stop before merge.
