# Visible Warnings and CLI Closed-Pipe Handling Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Desktop warnings reach a bounded log file (OP-003), the CLI no longer panics on a closed output pipe (OP-005), and the open points list is brought up to date.

**Architecture:** The desktop app registers `tauri-plugin-log` writing `Warn`+ to the platform log directory and stderr; existing `log::warn!` calls stay as they are. The CLI writes its totals through a fallible writer and turns `BrokenPipe` into a silent successful exit. Open points are edited from evidence.

**Tech Stack:** Rust 1.100 (edition 2024), Tauri 2.13, `tauri-plugin-log` 2.x, `assert_cmd`.

**Spec:** [docs/superpowers/specs/2026-12-08-warnings-and-cli-pipe-design.md](../specs/2026-12-08-warnings-and-cli-pipe-design.md)

## Global Constraints

- Log level `Warn` and above; no new debug/info logging.
- Never log the contents of the user's time log (entry text). Paths and error messages are fine.
- Log file size bounded (about 1 MB), rotation keeps one old file.
- Rust half only: do **not** add `@tauri-apps/plugin-log` (the frontend does not log).
- CLI: `BrokenPipe` on stdout → exit code 0, no message. Other stdout write errors → message on stderr, exit code 1.
- Commit messages in English, Conventional Commits, ending with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- Work on a branch, never on `main`. `Cargo.lock` changes go into the commit that adds the dependency.
- Before handoff: `mise run check` passes without warnings, then [build-cache cleanup](../../development.md#build-cache-cleanup).

## Review Focus

1. A stdout pipe closed before the first write (`totals | true`): exit 0, empty stderr apart from diagnostics — Task 1 test.
2. `--json` output to a closed pipe takes the same path as the table — Task 1 test.
3. Diagnostics still go to stderr when stdout is closed — Task 1 test asserts stderr contains the `line N:` diagnostic.
4. A warning emitted during `setup` (before the window exists) still reaches the file — Task 2 manual check uses the "Not watching" warning, which fires in setup.
5. The log directory cannot be created (read-only data dir): the app must still start — Task 2 manual check notes the outcome; if the plugin fails startup, fall back to stderr only and record it.

---

### Preparation

- [ ] Create a branch from `main`: `git switch -c feat/warnings-and-cli-pipe`. Leave the pre-existing uncommitted changes to `.devcontainer/devcontainer-lock.json` and `Cargo.lock` out of all commits (stash them if they get in the way, and restore them at the end).
- [ ] Commit the spec and this plan: `docs: design and plan for visible warnings and CLI pipe handling`.

### Task 1: CLI exits cleanly on a closed pipe (OP-005)

**Files:**
- Modify: `crates/timelog-cli/src/main.rs` (`main`, `run`, `print_totals`, `print_row`)
- Test: `crates/timelog-cli/tests/cli.rs`

**Interfaces:**
- Produces: nothing used by other tasks.

- [ ] **Step 1: Write the failing tests** in `crates/timelog-cli/tests/cli.rs`, using the existing `log_file` helper and a sample that contains one invalid line so a diagnostic exists. Give the child a stdout whose read end is already closed, using `std::io::pipe()` (drop the `PipeReader` before spawning; pass the `PipeWriter` as `Stdio`). This works on Unix and Windows (`ERROR_NO_DATA` maps to `BrokenPipe`); if Windows CI disagrees, gate the tests with `#[cfg(unix)]` and say so in the commit.

```rust
#[test]
fn totals_to_a_closed_pipe_exits_quietly() {
    // run `totals --file <log> --date 2026-11-26` with stdout = closed pipe
    assert_eq!(output.status.code(), Some(0));
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(!stderr.contains("panicked"));
    assert!(stderr.lines().all(|line| line.starts_with("line ")), "{stderr}");
    assert!(stderr.contains("invalid-line"));
}

#[test]
fn json_totals_to_a_closed_pipe_exits_quietly() {
    // same with `--json`
    assert_eq!(output.status.code(), Some(0));
    assert!(!String::from_utf8(output.stderr).unwrap().contains("panicked"));
}
```

- [ ] **Step 2: Run them and see them fail**

Run: `cargo test -p timelog-cli --test cli closed_pipe`
Expected: FAIL — exit code 101 and `panicked` / `failed printing to stdout` in stderr.

- [ ] **Step 3: Implement**

  - Introduce `enum Failure { Message(String), BrokenPipe }` in `main.rs` (or an equivalent private type); `run` returns `Result<(), Failure>`, with `From<String>` so existing `?`/`map_err` sites stay readable.
  - `print_totals(path, date, vm, as_json, out: &mut impl Write) -> Result<(), Failure>` writes every line with `writeln!`; `print_row` takes the writer too. `run` passes `io::stdout().lock()`. End with `out.flush()`.
  - An `io::Error` from writing/flushing: `ErrorKind::BrokenPipe` → `Failure::BrokenPipe`; anything else → `Failure::Message(format!("cannot write the output: {error}"))`.
  - `main`: `Ok` and `Failure::BrokenPipe` → `ExitCode::SUCCESS`; `Failure::Message` → print to stderr, `ExitCode::FAILURE`.
  - Diagnostics stay on stderr via `eprintln!` as today.

- [ ] **Step 4: Run the CLI tests**

Run: `cargo test -p timelog-cli`
Expected: all PASS, no warnings. Also `cargo clippy -p timelog-cli --all-targets -- -D warnings` clean.

- [ ] **Step 5: Compatibility test** — output format is unchanged, but `print_totals` is what the [compatibility test](../../testing.md#compatibility-test) compares; run it as described there. Expected: PASS.

- [ ] **Step 6: Commit** — `fix(cli): exit quietly when the output pipe is closed (OP-005)`.

### Task 2: Warnings go to a log file (OP-003)

**Files:**
- Modify: `app/src-tauri/Cargo.toml` (add `tauri-plugin-log = "2.10"`), `Cargo.lock`
- Modify: `app/src-tauri/src/lib.rs` (register the plugin)
- Modify: `docs/usage.md` (new bullet under “Known limitations” or a short “Where warnings go” subsection directly before it)
- Modify: `CONTRIBUTING.md` (one line under “Ground rules”)

**Interfaces:**
- Consumes: nothing.
- Produces: nothing used by other tasks; existing `log::warn!` call sites are unchanged.

- [ ] **Step 1: Add the dependency** with `cargo add -p rs-timelog tauri-plugin-log@2.10` (no features). Check it resolves against `tauri` 2.13 without a second `tauri` version in `Cargo.lock` (`cargo tree -p rs-timelog -d` shows no duplicate `tauri`).

- [ ] **Step 2: Register the plugin in `run()`** in `lib.rs`, directly **after** the single-instance plugin (that one must stay first, see its comment). Configuration:
  - `level(log::LevelFilter::Warn)`
  - `targets([Target::new(TargetKind::LogDir { file_name: None }), Target::new(TargetKind::Stderr)])` — `clear_targets()` first if the builder has defaults.
  - `max_file_size(1_000_000)`, `rotation_strategy(RotationStrategy::KeepOne)`
  - `timezone_strategy(TimezoneStrategy::UseLocal)`
  If third-party crates turn out noisy at `Warn` during the manual check, add `level_for` filters for them and note it in the commit.

- [ ] **Step 3: Build and lint**

Run: `cargo build -p rs-timelog && cargo clippy -p rs-timelog --all-targets -- -D warnings && cargo test -p rs-timelog`
Expected: success, no warnings.

- [ ] **Step 4: Manual check in an isolated profile.** Follow [isolated startup](../../development.md#running-the-app); never use the real settings or log. Point the settings' log file at a path inside a folder that does not exist, start the app, close it. Expected:
  - The app starts and shows its usual state for a missing folder.
  - `$HOME/.local/share/io.github.sercxanto.rs-timelog/logs/` (inside the temporary HOME) contains a log file with a `WARN` line starting `Not watching`, and the same line appeared on stderr.
  - The file contains no entry text.
  - Review Focus 5: make that `logs` folder's parent read-only (`chmod a-w`) and start again. Record whether the app starts. If it does not, keep the file target but make startup not depend on it (e.g. fall back to stderr only) and re-check.
  Record the commands and results for the PR description.

- [ ] **Step 5: Document**
  - `docs/usage.md`: where warnings go, one short paragraph with the three paths: Linux `~/.local/share/io.github.sercxanto.rs-timelog/logs/`, macOS `~/Library/Logs/io.github.sercxanto.rs-timelog/`, Windows `%LOCALAPPDATA%\io.github.sercxanto.rs-timelog\logs\`. Say it holds only warnings and errors (paths, no entries), is limited to about 1 MB, keeps one older file.
  - `CONTRIBUTING.md` ground rules: “Log messages may name paths and errors, never the text of log entries.”
  - Run `npx prettier --check` (or the repo's Markdown format check from `mise run check`) on the changed Markdown.

- [ ] **Step 6: Commit** — `feat: write warnings to a log file (OP-003)`, including `Cargo.lock`.

### Task 3: Bring the open points up to date

**Files:**
- Modify: `docs/open-points.md`
- Modify (only if evidence is added): `docs/history/acceptance.md`

- [ ] **Step 1: Collect evidence** for OP-010, OP-014 and OP-016:
  - OP-014: confirm in `.github/workflows/ci.yml` the `--verify-tag` flag, `timeout-minutes` on every job, the `concurrency` block and the `cache: ${{ github.ref_type != 'tag' }}` / no-cache policy for tag runs (including `Swatinem/rust-cache`). Anything missing stays in OP-014 with the narrower remainder.
  - OP-016: download `rs-timelog_0.1.0-rc.1_amd64.deb` from the `v0.1.0-rc.1` release into the scratchpad (`gh release download v0.1.0-rc.1 -p '*.deb'`) and read `dpkg-deb -f <deb> Maintainer`. Remove OP-016 only if it no longer says `github`.
  - OP-010: the `v0.1.0-rc.1` prerelease has all six packages (`gh release view v0.1.0-rc.1`). Its “Done when” also requires install checks of the released files; if none are recorded in history, keep OP-010 narrowed to those install checks rather than removing it. Add a short release entry (run link, six asset names) to `docs/history/acceptance.md`.

- [ ] **Step 2: Edit `docs/open-points.md`**
  - Remove OP-003 and OP-005 (Tasks 1–2 done).
  - Remove OP-009: owner decided on 2026-12-08 not to test the Wayland/NVIDIA setup specifically.
  - Remove OP-015: owner decided on 2026-12-08 that Ubuntu 22.04 stays the baseline; packages are built and tested on `ubuntu-22.04`; runner retirement is handled when GitHub announces it.
  - Apply the Step 1 outcomes to OP-010/014/016.
  - Change the first line to “Reviewed against the repository on 2026-12-08.”
  - Do not renumber the remaining entries. Check no remaining link points at a removed ID (`grep -rn "OP-00[359]\|OP-01[0456]" docs README.md CONTRIBUTING.md`); `usage.md` keeps its known limitations.

- [ ] **Step 3: Check formatting and links** with the repo's Markdown checks from `mise run check`.

- [ ] **Step 4: Commit** — `docs: update open points after OP-003/OP-005 and owner decisions`.

### Finish

- [ ] Run `mise run check`. Expected: passes, no warnings in test output.
- [ ] Run [build-cache cleanup](../../development.md#build-cache-cleanup) and report the result.
- [ ] Hand over via superpowers:finishing-a-development-branch.
