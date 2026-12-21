# File Watching and Cache Consolidation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Keep the displayed log current after edits and read failures, with one initial view request and no periodic directory probing.

**Architecture:** Rust invalidates one path-keyed display cache before emitting changes. React requests normal views after invalidation and explicit refreshes for startup, focus and manual reload. The explicit refresh installs directory watches before reading under the same configuration lock.

**Tech Stack:** Rust, Tauri 2, notify-debouncer-mini 0.8, same-file, React, TypeScript, Vitest, WebdriverIO.

**Spec:** [Approved package 4 design](../specs/2026-12-21-file-watching-cache-design.md)

## Global Constraints

- Read [CONTRIBUTING.md](../../../CONTRIBUTING.md), the spec and its linked decisions first. Work on `refactor/file-watching-cache`.
- Keep the Tauri payloads, dependencies, log format, CLI, settings policy and archive algorithm unchanged. Keep `get_log_view`, `LogViewRequest.refresh` and `log-changed`.
- Only `timelog-file` accesses log contents. Preserve the fresh read immediately before appending, archive safeguards and read-back before sync in warning order. Never log entry text.
- Keep non-recursive directory watches, 250 ms debounce, Windows and macOS case handling and the five-second footer timer. No polling substitute, listener timeout or second cache.
- No active log, watcher or cache during first start or settings recovery. Take the configuration lock first. Never hold the cache lock while replacing a watcher or emitting.
- Preserve localized errors, drafts, selection during append and modal focus. Leave general frontend work to package 5.

## Review Focus

1. A change during append read-back cannot leave stale suggestions after notification (Task 1).
2. A failed refresh followed by search keeps reporting the read failure until a successful view (Tasks 1 and 2).
3. A listener resolves after a settings remount. Only the current window may initiate its first load (Task 2).
4. A search overtakes a failed explicit refresh and succeeds on retry. Only the new result should be visible (Task 2).
5. A target appears behind a dangling link. Refresh must read it and observe subsequent writes in its directory (Task 3).

---

## File map and execution

Under `app/src-tauri/src/`, `state.rs` owns cache and watcher lifetime,
`commands.rs` coordinates views and append, `report.rs` and `archive.rs` own
independent reads, `watch.rs` owns subscriptions, `lib.rs` emits Tauri events
and `preferences.rs` retires the old state. Under `app/src/`, `useLogView.ts`
orders requests and `components/MainWindow.tsx` selects triggers. Tests live
alongside these files. Only Task 3 changes user documentation.

Run from the root in the configured dev container. Follow [development setup](../../development.md#development-environment)
if needed. Run `mise run build:frontend` before Rust tests. Each command below
must exit successfully except the explicit red checks. For red checks, first
rule out setup and compilation failures. Keep the tests passing between commits.

### Task 1: Make log reads and invalidation consistent

**Files:**

- Modify and test: `app/src-tauri/src/state.rs`, `app/src-tauri/src/commands.rs`, `app/src-tauri/src/report.rs`, `app/src-tauri/src/archive.rs`.

**Interfaces:**

- Consume `timelog_file::read_log(&Path) -> io::Result<ParsedLog>` and the existing injected reader of `add_entry_at`.
- Keep `AppState::with_log<T>(&self, path: &Path, f: impl FnOnce(&LogCache) -> T) -> io::Result<T>` and `clear_cache(&self)`.
- Add crate-visible `AppState::reread_log(&self, path: &Path, read: impl FnOnce(&Path) -> io::Result<ParsedLog>) -> io::Result<()>` for append read-back and crate-visible `AppState::read_fresh(&self, path: &Path) -> io::Result<ParsedLog>` for reports and archive previews.
- Add private `invalidating(cache: Arc<Mutex<Option<LogCache>>>, on_change: impl Fn() + Send + 'static) -> impl Fn() + Send + 'static` in `state.rs`.

- [ ] **1. Pin cache failures and archive outcomes in the existing Rust test modules.**

Use `log_file()`, `config`, `at(26, 10, 0)` and `log_view_at` in commands.
Prime a normal view of the existing fixture, replace the log with a directory,
request an explicit refresh, then a normal search for Review. Restore the path
as a file with arrival at 08:00 and Review at 08:15 on 2026-11-26.

```rust
// failed_refresh_does_not_serve_old_search_results
assert_eq!(refresh.unwrap_err().message.code, Code::ReadLog);
assert!(!state.has_log_cache());
assert_eq!(search.unwrap_err().message.code, Code::ReadLog);
assert_eq!(recovered.unwrap().totals.work_minutes, 15);

// failed_status_discards_cache (Unix, replace the primed file with a self-link,
// then request a normal view so metadata fails before a cache hit)
assert_eq!(view.unwrap_err().message.code, Code::ReadLog);
assert!(!state.has_log_cache());

// failed_report_discards_cache and failed_preview_discards_cache
// Prime with with_log, replace file by directory, request a day report or preview.
assert_eq!(result.unwrap_err().message.code, Code::ReadLog);
assert!(!state.has_log_cache());
```

For the report use `state(dir.path(), path.clone())`, `ReportRangeView::Period`
with `crate::dto::PeriodView::Day`, `date: None`, `style: None` and `now()`. For the preview
use `setup()` and `dec_8()`. In `archive_command_moves_entries_and_refreshes_cache`,
`nothing_due_archives_nothing` and the overlap case of `archive_errors_are_localized`,
prime before the command and assert `assert!(!state.has_log_cache());` immediately
after it. Retain archive bytes, error codes, counts and subsequent candidate checks.

- [ ] **2. Prove real notification invalidation in `state.rs`.** Extend
      `the_log_file_in_use_is_watched` to prime the missing log, write `LOG`, wait
      for the existing channel and check the cache before asking for suggestions.

```rust
assert!(!state.has_log_cache());
assert_eq!(candidates(&state, &path), ["Mail", "arrived"]);
```

- [ ] **3. Run red tests.** `mise exec -- cargo test --locked -p rs-timelog --lib` must expose stale cache hits or retained cache entries in the new assertions.

- [ ] **4. Serialize cache fills and invalidation in `state.rs`.** Share the existing
      cache via `Arc`. Wrap the watcher callback with `invalidating` so it clears even
      on rescan, releases the guard, then calls the emitter. Retain poison recovery.
      On a miss, discard a mismatched entry before reading inside `with_log`.
      In `reread_log` hold the same lock from clearing through reading and installing
      `LogCache::new`. In `read_fresh` clear on error and leave success uncached.
      Replace test-only priming via `store_log` with `with_log(&path, |_| ())`.
      Use `std::sync::Arc` and initialize the cache with `Arc::default()`.

- [ ] **5. Pin the race using the new helper in `state.rs`.** In
      `change_during_read_back_invalidates_before_emitting` prime the file and use
      a scoped thread and channels. Inside the injected reader capture the old
      `ParsedLog`, change the file to a single Review entry, signal the worker to
      invoke the wrapped callback and wait for its start acknowledgement. Return
      the old log without waiting for emission. Inside the reader also assert
      `assert!(matches!(state.cache.try_lock(), Err(std::sync::TryLockError::WouldBlock)));`
      so the test detects an unlocked read even if the worker runs late.
      Have the emitter inspect the shared
      cache with `try_lock` and send whether it is empty. Bound receives by `ARRIVAL`.

```rust
assert!(emitted.recv_timeout(ARRIVAL).unwrap());
assert!(!state.has_log_cache());
assert_eq!(candidates(&state, &path), ["Review"]);
```

- [ ] **6. Route each caller through the right read.** In `commands.rs` replace
      the explicit read/store in `log_view_at` with a clear followed by the common
      status check and `with_log`. Clear on status error too. Keep recovery before
      projection. In `add_entry_at` clear before calling `append_entry` so even an
      I/O or uncertain write failure cannot leave stale data. Keep `append_error`
      classification and use `reread_log(&path, read)` for confirmed writes including
      sync warnings. Never feed cached entries to the writer.

- [ ] **7. In `report_at` and `archive_preview_at` use `state.read_fresh` with their
      existing error mapping.** In `archive_old_entries_at` replace the post-operation
      read and warning branch with one `state.clear_cache()` immediately after
      `archive_log`, before matching the outcome. Keep interruption checks. Remove
      unused imports, `store_log` and outdated read-back comments.

- [ ] **8. Run green tests.** `mise exec -- cargo test --locked -p rs-timelog --lib`
      must pass including `a_failed_read_back_is_read_again_by_the_next_view`,
      `the_view_finishes_an_interrupted_rewrite_and_reads_the_log_again` and all new tests.

- [ ] **9. Commit.**

```sh
git add -- app/src-tauri/src/{state,commands,report,archive}.rs
git commit -m "refactor: invalidate the display cache before notifying log changes"
```

### Task 2: Load once after registration and use normal requests after invalidation

**Files:**

- Modify: `app/src/useLogView.ts`, `app/src/components/MainWindow.tsx`.
- Test: `app/src/useLogView.test.ts`, `app/src/components/MainWindow.test.tsx`, existing `app/src/App.test.tsx` and `app/src/useFooter.test.ts`.

**Interfaces:**

- Consume Task 1's invalidation guarantee and existing `getLogView(request: LogViewRequest): Promise<LogView>`.
- Return stable `loadView(): Promise<void>` (normal) and `reload(): Promise<void>` (explicit) from `useLogView`. Keep `select` and `add` signatures.

- [ ] **1. Pin listener timing in `MainWindow.test.tsx`.** Replace
      `reads_the_day_again_once_listening_has_started` with
      `loads_once_after_both_listeners_settle`. Use direct `render(<TestWindow settings={settingsStatus()} />)`
      with deferred registrations and a resolved `sample`. The usual `setup()` waits for a heading
      and would hang here. Check before either resolves, after the first and after the second.

```ts
expect(getLogView).not.toHaveBeenCalled();
await act(async () => logChanged.resolve(stopLogChanged));
expect(getLogView).not.toHaveBeenCalled();
await act(async () => windowFocus.resolve(stopWindowFocus));
expect(getLogView).toHaveBeenCalledExactlyOnceWith(
  expect.objectContaining({ refresh: true }),
);
```

Also render directly in the existing early-unmount test and assert zero calls
after both unsubscribes. In `late_registration_after_settings_change` defer the
first pair with `mockReturnValueOnce`, dispatch `preferences-applied`, let the
new listeners resolve, then resolve the old pair with distinct stop mocks.

```ts
expect(oldStopLog).toHaveBeenCalledOnce();
expect(oldStopFocus).toHaveBeenCalledOnce();
expect(getLogView).toHaveBeenCalledExactlyOnceWith(
  expect.objectContaining({ refresh: true }),
);
```

During the delayed setup test, trigger the already registered log callback
before focus registration completes and assert `expect(getLogView).not.toHaveBeenCalled()`.
Keep the existing listener rejection warning and require one load. For
`refetches_on_log_changed` and `refetches_on_focus`, check the last request
after navigating to yesterday. Keep manual and desktop refresh assertions.

```ts
expect(getLogView).toHaveBeenLastCalledWith(
  expect.objectContaining({
    date: "2026-11-25",
    refresh: listen === onWindowFocus,
  }),
);
```

- [ ] **2. Pin archive callbacks.** Change the archive success assertion to
      `refresh: false`. Add `archive_failure_requests_a_normal_view` using the same
      due preview, clear the view mock before confirming and reject `archiveOldEntries`
      with `commandError('archiveChanged', { path: '/logs/timelog.txt' })`.

```ts
expect(getLogView).toHaveBeenCalledExactlyOnceWith(
  expect.objectContaining({ refresh: false }),
);
expect(screen.getByRole("dialog")).toBeTruthy();
expect(dialog.getByRole("alert")).toBeTruthy();
```

- [ ] **3. Pin selection ordering in `useLogView.test.ts`.**
      Add `mount_does_not_read` using `renderHook(useViewWithAppendStatus)`
      and `expect(getLogView).not.toHaveBeenCalled()`. For the two cases below,
      start from `setup()`, defer an explicit reload, then select query Mail.
      Reject the reload with `commandError('readLog', { path: '/l' })`.
      Let the waiting request resolve to `added` or reject with the same error.
      Await both calls inside `act`.

```ts
// successful_search_after_failed_refresh_clears_the_error
expect(result.current.view).toEqual(added);
expect(result.current.error).toBeNull();
// failed_search_after_failed_refresh_keeps_the_view
expect(result.current.view).toEqual(today);
expect(result.current.error).toBe("Could not read /l.");
```

- [ ] **4. Run red tests.** `mise -C app exec -- npm test -- src/useLogView.test.ts src/components/MainWindow.test.tsx` should show the early read, wrong refresh flags and retained error after successful retry.

- [ ] **5. Update `useLogView.ts`.** Remove the mount effect. Wrap `load(false)`
      in `loadView`, use it for selection and after append, keep `reload` around
      `load(true)`. Preserve `latest`, `wanted`, `choices` and the wait for the pending
      explicit request. After either settlement recheck the request number and let the
      winning view determine its own error. Delete `refreshError`. Keep the promise
      identity check in cleanup. In hook tests call `await act(() => result.current.reload())`
      in the setup helper (using `hook.result`) and both standalone render cases that expect an initial view.
      Keep the no-read test independent. Remove unused effect and wait helpers.

- [ ] **6. Update `LogWindow` in `MainWindow.tsx`.** Use the live
      `Promise.allSettled` continuation as the sole automatic initial `reload()`.
      Ignore callbacks from disposed effects and coalesce early log/focus notifications
      into that first refresh. Preserve focus behavior. Register both callbacks immediately. Gate calls to
      `loadView` on the live effect having completed its setup. Keep focus, show, manual reload, rollover and interruption
      dismissal explicit. Use `loadView` in both archive callbacks, retaining action-error
      clearing on success and the dialog on failure. Keep callbacks stable in effect
      dependencies. Correct call counts that included the extra mount request,
      remove the second old-day mock in the rollover test and wait for the new
      window's initial load before simulating a change after settings application.

- [ ] **7. Run green tests.** `mise run check:frontend` must pass lint, formatting,
      types and Vitest without warnings, including append warnings, pending navigation,
      late responses, footer rollover, remount, recovery and dialog focus.

- [ ] **8. Commit.**

```sh
git add -- app/src/useLogView{,.test}.ts app/src/components/MainWindow{,.test}.tsx
git commit -m "refactor: load the first view after registration and reuse invalidated log reads"
```

### Task 3: Renew watches on explicit refresh and remove periodic recovery

**Files:**

- Modify and test: `app/src-tauri/src/watch.rs`, `app/src-tauri/src/state.rs`, `app/src-tauri/src/commands.rs`, `app/src-tauri/src/preferences.rs`.
- Modify: `app/src-tauri/src/lib.rs`, `docs/usage.md`, `docs/open-points.md`.
- Exercise: `app/e2e/specs/main.e2e.ts` without changing the existing external-edit scenario.

**Interfaces:**

- Consume Task 1's `invalidating` and Task 2's `refresh` mapping. Keep `watch::watch_log(path: &Path, on_change: impl Fn() + Send + 'static) -> notify::Result<LogWatcher>`.
- Replace `AppState::watch_log` with `pub(crate) fn replace_watcher(&self, path: &Path, on_change: impl Fn() + Send + 'static)` and add `pub(crate) fn reset_log(&self)`. Both require the caller to hold the config lock.
- Add `pub(crate) fn log_view_with_events(state: &AppState, request: &LogViewRequest, now: NaiveDateTime, emit: impl Fn(&'static str) + Send + 'static) -> Result<LogView, CommandError>` in `commands.rs`. Keep the three-argument `log_view_at` as a test-only wrapper passing `|_| {}`.

- [ ] **1. Prove the installation boundary.** In `commands.rs` use the existing
      `log_file()` fixture and a new state. First call a normal view, then an explicit
      refresh. In `preferences.rs` extend `commands_and_watcher_follow_the_new_log_in_its_own_directory`
      to check immediately after save, before the next view.

```rust
// only_explicit_refresh_starts_watching
assert!(!state.has_log_watcher()); // after the normal request
assert!(state.has_log_watcher()); // after refresh
// after switching from A to B
assert!(!state.has_log_watcher());
assert!(!state.has_log_cache());
```

- [ ] **2. Run the boundary tests red.** `mise exec -- cargo test --locked -p rs-timelog --lib -- only_explicit_refresh commands_and_watcher` must expose the current missing installation on refresh and eager registration on save.

- [ ] **3. Move registration into the command.** In `commands.rs` inject
      `app: AppHandle` into `get_log_view` and delegate to `log_view_with_events` with
      `crate::log_change_emitter(&app)`. Move the view body there. Under one config
      guard resolve the active path once, then only for `request.refresh` call
      `state.replace_watcher(&path, move || emit(crate::LOG_CHANGED_EVENT))` before
      recovery and the forced read. Never reacquire config there. In `state.rs`
      replace the stored guard with the new result, logging and storing `None` on
      failure. Keep the invalidating callback. In `reset_log` release the old
      watcher before clearing the cache.

- [ ] **4. Remove eager installation.** Delete `watch_log_file` and
      `watch_log_events` in `lib.rs`, their calls in setup and startup commands, and
      the unused injected `app` in `complete_first_start`. In `retry_config`,
      `save_config` and `read_preferences_config` use `reset_log` at existing clear
      sites inside the config guard. Remove the emitter-only `save` and
      `read_preferences` wrappers, call the config functions directly and preserve
      menu updates. A valid dialog open or rejected save leaves current observation intact.

- [ ] **5. Exercise the new boundary with real files.** Migrate old state and
      preferences watcher tests to `log_view_with_events` with `refresh: true` and
      a channel emitter. In the A-to-B test use a separate channel for each explicit
      load, wait for the old sender to disconnect, and use a normal view after the
      external write. Keep assertions on suggestions, history, footer, report,
      editor and append. In blocked-settings tests try an explicit request and check
      the original error and absence of watcher/cache. Replace the old invalid-path
      watcher test with a switch from a watched file to a missing parent. Verify
      that the previous sender disconnects even though the new watch fails.

Replace the timed recovery tests in `watch.rs` and `state.rs` with these command
tests. Start with a missing directory, remove and recreate a watched folder,
or on Unix retarget a symlink or create its missing target in another directory.
Write the two-line `LOG` fixture there. Refresh with a new channel, drain
initial events as in `watch.rs::settle`, append a 10:00 Review line externally
and ask for a normal view after notification. Use `at(26, 12, 0)` in `commands.rs`.
In the missing-folder case start with an explicit refresh while the folder
is absent. After creating the file, request a normal view before the next refresh and check
`assert!(!state.has_log_watcher());` to prove that navigation does not rearm it.

```rust
// refresh_finds_new_folder, refresh_follows_recreated_folder,
// refresh_follows_retargeted_link, refresh_finds_dangling_link_target
assert_eq!(entries(&refreshed).last().unwrap().text, "Mail");
assert_eq!(events.recv_timeout(Duration::from_secs(10)).unwrap(), "log-changed");
assert_eq!(entries(&normal).last().unwrap().text, "Review");
// refresh_finds_new_folder, before the folder exists
assert_eq!(initial.log_file_status, LogFileStatusView::FolderMissing);
assert!(!state.has_log_watcher());
```

- [ ] **6. Test the name filter before changing it.** In a Unix test
      `ignores_crossed_link_and_target_names` put `timelog.txt` in the target folder
      and `real.txt` in the link folder alongside the actual `timelog.txt` link to
      `real.txt`. After settling, write the decoys, check `assert_not_called(&calls);`,
      then append to the actual target and check `assert_called(&calls);`.

- [ ] **7. Run `mise exec -- cargo test --locked -p rs-timelog --lib`.** The
      old worker keeps the missing-folder watcher alive and the current filter
      matches crossed names. Both assertions should fail. Resolve unrelated failures before changing the low-level watcher.

- [ ] **8. Simplify `watch.rs`.** Use `pub type LogWatcher = Debouncer<RecommendedWatcher>`.
      Resolve the configured path and optional canonical target once per registration.
      Subscribe non-recursively to the configured parent and, if distinct by
      `same_file::is_same_file`, the target parent. Absence of the configured parent
      leaves no subscription and must not fail the view. Use the registration error path when no directory can be watched.
      A dangling target still allows watching the link's existing parent. Preserve bare names, case rules,
      read exclusion, 250 ms debounce and rescan handling. Filter each directory's
      own names, including both names in a shared folder. Remove `Place`, retained
      handles, `LOCATE_EVERY`, worker, stop channel and callback mutex. Keep
      test-only channels and threads. Trigger the busy-callback drop test by writing
      a file inside an existing directory. Retain the ordinary write, rename,
      unrelated-file, no-read-loop, link, drop and case tests.

- [ ] **9. Update the documented limitation.** In `docs/usage.md` explain
      that after a directory disappears, reappears or a link changes target, users
      can refocus the window or choose **Reload log** to restore watching. Update
      OP-004 in `docs/open-points.md` to distinguish earlier results from the new
      policy. Preserve its history link and unverified native Windows/macOS cases.

- [ ] **10. Verify the integrated result.** Follow [testing and isolation](../../testing.md#end-to-end-tests).
      Run in the configured Linux container with a temporary E2E home as provided by
      the harness. All commands must pass without test warnings. Confirm
      `reads_the_file_again_after_an_outside_change` sees the edit without refocusing.
      Record any unavailable platform or prerequisite explicitly.

```sh
mise exec -- cargo test --locked -p rs-timelog --lib
mise run build
mise run check
mise exec -- cargo build --locked -p timelog-cli
tests/compat/run.sh "${CARGO_TARGET_DIR:-target}/debug/rs-timelog-cli"
mise -C app -E e2e exec -- npm run tauri build -- --debug --no-bundle --config e2e/tauri.e2e.json -- --locked
mise -C app -E e2e exec -- dbus-run-session -- xvfb-run -a npm run e2e
git diff --check
git status --short
```

- [ ] **11. Commit the reviewed paths.** Check the changed Markdown links,
      ensure no generated bindings or lockfiles changed and review the full diff
      against `main`.

```sh
git add -- app/src-tauri/src/{watch,state,commands,preferences,lib}.rs docs/usage.md docs/open-points.md
git diff --cached --check
git commit -m "refactor: renew log watches on explicit refresh without directory polling"
git diff --check main...HEAD
git status --short --branch
```

- [ ] **12. Finish verification.** After the final review and any reruns,
      follow [build cache cleanup](../../development.md#build-cache-cleanup).
      Report the before/after status, commits, verification results and remaining
      platform limits. Leave the branch available for review.
