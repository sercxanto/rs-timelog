# GSettings at First Start Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** The first start never runs `gsettings` on Windows (OP-030); on Linux and macOS a slow `gsettings` is killed and reaped, and the window says what it waits for (OP-002).

**Architecture:** `gtimelog_env.rs` decides by operating system whether to ask at all, and replaces its fire-and-forget worker thread with a child process that is polled against one deadline and killed when it runs out. `App.tsx` shows a hint after the startup call has been pending for 500 ms. Docs and open points are updated from the result.

**Tech Stack:** Rust 1.100 (edition 2024), Tauri 2.13, React + TypeScript, Vitest.

**Spec:** [docs/superpowers/specs/2026-12-10-gsettings-startup-design.md](../specs/2026-12-10-gsettings-startup-design.md)

## Global Constraints

- GSettings stay read-only; only `list-keys` and `get` are ever run.
- The overall limit stays `TIMEOUT` = 5 s, now one deadline for the whole read.
- Linux/macOS import order and results are unchanged: GSettings, then `gtimelogrc`, then defaults.
- A timeout gives `None` (never partial values), so the fallback applies.
- The hint appears only after 500 ms of waiting; text in English and German in the locale files.
- No Windows process is started, and no new dependency is added.
- Commit messages in English, Conventional Commits, ending with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.
- Work on a branch, never on `main`. Do not stage the unrelated change to `.devcontainer/devcontainer-lock.json`; stage by path.
- Before handoff: `mise run check` passes without warnings, then [build-cache cleanup](../../development.md#build-cache-cleanup).

## Review Focus

- `gsettings` answers `list-keys` and the first `get`, then hangs: the result is `None`, not the values read so far (Task 2).
- `gsettings` prints more than a pipe buffer holds (about 200 KB for one key): the value is read whole, no deadlock, no false timeout (Task 2).
- A Windows machine that has a `gsettings` on `PATH`: it is never started (Task 1).
- A fast first start: no hint is shown, not even briefly (Task 3).
- The startup call fails while the hint is showing: the error replaces the hint (Task 3).

---

### Task 0: Branch and documents

**Files:**
- Add: `docs/superpowers/specs/2026-12-10-gsettings-startup-design.md`, `docs/superpowers/plans/2026-12-10-gsettings-startup.md`
- Modify: the spec's "Killing the child" paragraph

- [ ] **Step 1:** `git switch -c fix/gsettings-startup`.
- [ ] **Step 2:** In the spec, replace "No thread is left behind." with "No child process is left behind; the thread that reads its output ends when the pipe closes." (A killed child's grandchild could keep the pipe open; joining the thread would then hang.)
- [ ] **Step 3: Commit**

```bash
git add docs/superpowers/specs/2026-12-10-gsettings-startup-design.md docs/superpowers/plans/2026-12-10-gsettings-startup.md
git commit -m "docs: design and plan for the GSettings first start (OP-030, OP-002)"
```

### Task 1: No GSettings on Windows (OP-030)

**Files:**
- Modify: `app/src-tauri/src/gtimelog_env.rs`

**Interfaces:**
- Produces: `fn asks_gsettings(os: &str) -> bool` (false only for `"windows"`) and `fn read_on(os: &str, command: impl Fn() -> Command + Send + 'static, timeout: Duration) -> Option<GtimelogValues>`, which returns `None` without calling `command` when `asks_gsettings(os)` is false and otherwise is `read_with`. `read_gsettings()` calls `read_on(std::env::consts::OS, || Command::new("gsettings"), TIMEOUT)`. `read_with` keeps its signature.

- [ ] **Step 1: Write the failing tests** in the `tests` module:

```rust
#[test]
fn only_windows_does_not_ask() {
    assert!(asks_gsettings("linux"));
    assert!(asks_gsettings("macos"));
    assert!(!asks_gsettings("windows"));
}

#[test]
fn on_windows_no_process_is_started() {
    let started = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&started);
    let found = read_on(
        "windows",
        move || {
            flag.store(true, Ordering::SeqCst);
            Command::new("gsettings")
        },
        Duration::from_secs(10),
    );
    assert_eq!(found, None);
    assert!(!started.load(Ordering::SeqCst));
}
```

- [ ] **Step 2:** Run `cargo test -p rs-timelog gtimelog_env` — expect a compile error: `asks_gsettings`, `read_on` not found.
- [ ] **Step 3:** Implement `asks_gsettings` and `read_on` as above and route `read_gsettings` through `read_on`. Update the doc comment of `read_gsettings` to say it is `None` on Windows.
- [ ] **Step 4:** Run `cargo test -p rs-timelog gtimelog_env` — expect all pass, including the existing script tests.
- [ ] **Step 5: Commit**

```bash
git add app/src-tauri/src/gtimelog_env.rs
git commit -m "feat: do not ask GSettings on Windows (OP-030)"
```

### Task 2: Kill a slow `gsettings` (OP-002)

**Files:**
- Modify: `app/src-tauri/src/gtimelog_env.rs`

**Interfaces:**
- Consumes: `read_on`, `read_with`, `query` from Task 1.
- Produces: `read_with(command: impl Fn() -> Command, timeout: Duration) -> Option<GtimelogValues>` without thread or channel (the `Send + 'static` bound goes away; Task 1's test closure still compiles), with `fn run(command: Command, args: &[&str], deadline: Instant, timed_out: &Cell<bool>) -> Option<String>`.

- [ ] **Step 1: Write the failing tests** in `mod with_a_script` (the existing helper `read(script, timeout)`):
  - `a_program_that_takes_too_long_is_killed`: the script writes its PID (`echo $$ > <pidfile>`) and then `exec sleep 3` when called with `list-keys`; with a 100 ms timeout the result is `None`, and afterwards `kill -0 <pid>` (run as a `Command`) fails, i.e. the process is gone. Interpolate the temp path into the script text.
  - `a_hang_after_some_answers_gives_nothing`: `list-keys` prints `hours`, `get settings-migrated` prints `true`, `get hours` runs `exec sleep 3`; with a 500 ms timeout the result is `None`, not `Some(default)`.
  - `a_large_answer_is_read_whole`: `get name` prints `'` + 200 000 `a` + `'` (for example `printf` with `head -c`); the result's `name` has length 200 000, and the call finishes well within `PATIENCE`.
- [ ] **Step 2:** Run `cargo test -p rs-timelog gtimelog_env` — expect the first two to fail (the child survives; partial values are returned) and the third to pass or fail depending on the old code; keep it as a guard.
- [ ] **Step 3: Implement** in `gtimelog_env.rs`:
  - `read_with`: `deadline = Instant::now() + timeout`, a `Cell<bool>` `timed_out`; run `query(&|args| run(command(), args, deadline, &timed_out))`; return `None` if `timed_out.get()`, else the query result.
  - `run`: return `None` at once, without spawning, if the deadline has passed (setting `timed_out`). Otherwise spawn with `stdin`/`stderr` null and `stdout` piped, `LC_ALL=C.UTF-8` as now; read stdout in a thread (`read_to_end`) so a full pipe cannot block the child; poll `try_wait` every 10 ms until the deadline. On the deadline: `kill()`, `wait()`, set `timed_out`, return `None`, and do not join the reader (it ends when the pipe closes). Otherwise join the reader and return the output only for a successful status, as now.
  - Update the module and function doc comments (no more "left behind").
- [ ] **Step 4:** Run `cargo test -p rs-timelog gtimelog_env` — expect all pass; run it three times to catch timing flakiness.
- [ ] **Step 5: Commit**

```bash
git add app/src-tauri/src/gtimelog_env.rs
git commit -m "fix: kill a hanging gsettings and give up on partial answers (OP-002)"
```

### Task 3: Hint while the startup state is pending (OP-002)

**Files:**
- Modify: `app/src/App.tsx`, `app/src/i18n.ts`, `app/src/locales/en.ts`, `app/src/locales/de.ts`, `app/src/styles.css`
- Test: `app/src/App.test.tsx`

**Interfaces:**
- Produces: `export function systemLanguage(): LanguageView` in `i18n.ts` (`'de'` if `navigator.language` starts with `de`, case-insensitive, else `'en'`); catalog key `lookingForGtimelogSettings: string` (English: `Looking for gtimelog settings …`; German: `Einstellungen von gtimelog werden gesucht …`); `export const STARTUP_HINT_DELAY_MS = 500` in `App.tsx`.

- [ ] **Step 1: Write the failing tests** in `App.test.tsx` with `vi.useFakeTimers()` and the existing `deferred<StartupState>()` helper:
  - `shows_no_hint_before_the_delay`: after `STARTUP_HINT_DELAY_MS - 1` ms, no `role="status"` element.
  - `shows_a_hint_after_the_delay_and_removes_it_with_the_state`: after `STARTUP_HINT_DELAY_MS`, `getByRole('status')` has the English text; resolving the promise removes it.
  - `shows_no_hint_when_the_state_arrives_in_time`: resolve before the delay, advance past it — still no status element.
  - `hint_uses_german_for_a_german_system`: `vi.spyOn(navigator, 'language', 'get').mockReturnValue('de-DE')` gives the German text.
  - `an_error_replaces_the_hint`: reject the promise after the hint appeared — the `role="alert"` text shows and the status element is gone.
- [ ] **Step 2:** Run `cd app && npx vitest run src/App.test.tsx` — expect the new tests to fail (no status element / missing exports).
- [ ] **Step 3: Implement.** Add `systemLanguage` and the catalog key (the `de` catalog has the same type as `en`, so the build fails until both have it). In `App`, a `useEffect` keyed on `startup` and `error` sets a `slow` flag after `STARTUP_HINT_DELAY_MS` while both are empty and clears its timer on cleanup; while `!startup && !error && slow` render `<p role="status" className="startup-hint">` with the text from `catalogFor(systemLanguage())`. A later `refreshStartup` after the first-start dialog keeps the old state, so the hint appears only for the first load. Add a `.startup-hint` rule in `styles.css` (muted text, padding as `.banner`).
- [ ] **Step 4:** Run `cd app && npx vitest run src/App.test.tsx` — expect all pass; then `npm run lint && npm run typecheck && npm run format:check`.
- [ ] **Step 5: Commit**

```bash
git add app/src
git commit -m "feat: say what the first start waits for (OP-002)"
```

### Task 4: Documentation, open points, final checks

**Files:**
- Modify: `docs/settings.md`, `docs/superpowers/specs/2026-11-26-rs-timelog-design.md`, `docs/open-points.md`, `docs/history/acceptance.md`

- [ ] **Step 1:** `settings.md`, step 1 of "Settings taken over from gtimelog": say GSettings are read on Linux and macOS only, and that a `gsettings` that does not answer within five seconds is stopped and the next source is used.
- [ ] **Step 2:** In the 2026-11-26 design at the GSettings step (line 218), add a German note after the builder decision: on Windows wird GSettings nicht gelesen (OP-030, 2026-12-10).
- [ ] **Step 3:** `open-points.md`: remove the OP-002 and OP-030 rows; in OP-011 drop the Windows-flash sentences and the OP-030 references, and shorten "Done when" to Linux/macOS picker reports. Do not renumber.
- [ ] **Step 4:** `history/acceptance.md`: add a short entry in the file's existing style: what changed, that it is verified by the tests of Tasks 1–3 on Linux, and that Windows and macOS were not run natively for this change.
- [ ] **Step 5:** Run `mise run check` — expect everything to pass without warnings. Then run the [build-cache cleanup](../../development.md#build-cache-cleanup) and report its result.
- [ ] **Step 6: Commit**

```bash
git add docs
git commit -m "docs: GSettings are read on Linux and macOS only; close OP-002 and OP-030"
```
