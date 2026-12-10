# Core and CLI cleanup Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Close OP-013, OP-020, OP-021 and OP-022 and the tempfile part of OP-025 without changing what is parsed, summed or appended.

**Architecture:** Mostly tests and small simplifications in `timelog-core` and `timelog-cli`. One behavior change: `Settings::to_toml` refuses the values `Settings::from_toml` refuses. One manifest change: `tempfile` becomes a workspace dependency.

**Tech Stack:** Rust (edition 2024), chrono, serde/toml, clap, assert_cmd.

**Spec:** [2026-12-10-core-cleanup-design.md](../specs/2026-12-10-core-cleanup-design.md)

## Global Constraints

- Work on branch `chore/core-cleanup-op-013-022`. Every commit message ends with the line `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.
- Docs and code comments are English. Open-point IDs are never renumbered.
- Run checks from the repository root: `cargo fmt --check`, `cargo clippy --locked --workspace --all-targets -- -D warnings`, `cargo test --locked --workspace`. A task is done only when all three pass.
- `from_toml` and the settings editor's validation do not change.
- `Cargo.lock` must not change (`--locked` enforces it).

## Review Focus

- A `Settings` with NaN or infinite hours reaches `to_toml`: error, no panic (Task 5).
- Boundary values stay writable: hours `0.0` and `24.0`, archive months `1` and `99` (Task 5).
- A log whose last line ends in a lone `\r` gets a new day appended: the blank line is missing by design (Task 2).
- An indented entry line or indented `#` comment in a log (Task 2).
- A `gtimelogrc` continuation line that contains `=` or `:` (Task 4).

---

### Task 1: `python_int` and the timestamp tests (OP-021, OP-013)

**Files:**
- Modify: `crates/timelog-core/src/time.rs` (`python_int` at line 202, tests `rejects_malformed_numbers` and `counts_characters_not_bytes`)

**Interfaces:**
- Produces: nothing new; `parse_timestamp` keeps its signature and behavior.

Findings behind the test changes (verified by reading): `"2026-+-1-05 9:05"` is 16 characters but is rejected by the shape check (character 7 is `1`, not `-`), so it does not test a double sign. `"2026-ää-05 09:0"` is 15 characters and 17 bytes, but the comment says "16 bytes".

- [ ] **Step 1: Fix the tests**
  - In `rejects_malformed_numbers`, replace `"2026-+-1-05 9:05"` with `"2026-+--05 09:05"` (month field `+-`: a real double sign, correct shape).
  - In `counts_characters_not_bytes`, replace the second assertion with two: `"2026-ää-05 09:05"` is `None` (16 characters, 18 bytes, rejected for the letters), and `"2026-ä-05 09:05"` is `None` (15 characters, 16 bytes, rejected for the length, not mistaken for a 16-byte string). Rewrite the comment above them to state those character and byte counts.
  - Re-read the other tests of this file for comments that state something false (for example a count, a range or a Python claim); fix only what is demonstrably wrong.
- [ ] **Step 2: Run** `cargo test --locked -p timelog-core time::` — Expected: PASS. The production code is unchanged, so the corrected cases are rejected as before, now for the reason their names say.
- [ ] **Step 3: Simplify `python_int(field: &[char]) -> Option<i32>`** so validation happens once: reject unless the sign-stripped, trimmed text is a non-empty run of ASCII digits (reuse `ascii_number`'s result instead of discarding it), then parse the signed text. Keep the doc comment accurate.
- [ ] **Step 4: Run** `cargo test --locked -p timelog-core` — Expected: PASS, including `accepts_python_int_quirks_in_fields`.
- [ ] **Step 5: Commit** `chore: validate timestamp fields once and fix misleading cases (OP-021, OP-013)`.

### Task 2: Parser, append and platform tests (OP-013, OP-021)

**Files:**
- Modify (tests only): `crates/timelog-core/src/parse.rs`, `crates/timelog-core/src/append.rs`

**Interfaces:**
- Consumes: `parse_log(&[u8]) -> ParsedLog`, `append_text(&ParsedLog, NaiveDateTime, &str, NaiveTime, LineEnding) -> Result<String, AppendError>`, `DiagnosticKind::InvalidLine`.

gtimelog's reader (`_read` in `tests/compat/.cache/timelog.py`) skips a line whose part before `": "` is not a 16-character timestamp, so an indented entry line is not an entry there either. An indented `#` line is not an entry in either program.

- [ ] **Step 1: Write the tests** in `parse.rs`:
  - `indented_entry_line_is_not_an_entry`: `"  2026-11-26 08:30: a\n2026-11-26 09:00: b\n"` gives one entry (line 2) and one diagnostic `(DiagnosticKind::InvalidLine, 1)`.
  - `indented_comment_and_blank_lines_are_ignored`: `"  # note\n   \n2026-11-26 09:00: b\n"` gives one entry and no diagnostics.
- [ ] **Step 2: In `append.rs`**:
  - Add `lone_cr_before_a_new_day_leaves_no_blank_line`: file `b"2026-11-25 17:00: a\r"`, appended at 2026-11-26 09:00 with text `b`, `VM`, `LineEnding::Lf`, result `"\n2026-11-26 09:00: b\n"`; a comment says the `\r` and the added `\n` form one CRLF, so the cosmetic blank line is missing, which is accepted (OP-021).
  - Replace `platform_line_ending_is_crlf_on_windows_only` (it compares `cfg!(windows)` with the same fact) by two tests with literal expectations: one under `#[cfg(windows)]` expecting `LineEnding::CrLf`, one under `#[cfg(not(windows))]` expecting `LineEnding::Lf`.
- [ ] **Step 3: Run** `cargo test --locked -p timelog-core` — Expected: PASS. If an indented-line expectation fails, the parser differs from what this plan found: stop and report instead of changing the parser.
- [ ] **Step 4: Check the claim about `timed_entries`** in `timeline.rs`: confirm its doc comment states the sorted-input precondition. No code change.
- [ ] **Step 5: Commit** `test: pin indented lines, lone-CR appends and the platform line ending (OP-013, OP-021)`.

### Task 3: CLI help default (OP-021)

**Files:**
- Modify: `crates/timelog-cli/tests/cli.rs`

- [ ] **Step 1: Write the test** `help_names_the_default_virtual_midnight`: run `rs-timelog-cli totals --help` and `rs-timelog-cli append --help` (via `cargo_bin_cmd!`), and assert that each stdout contains `format!("[default: {}]", timelog_core::format_hhmm(DEFAULT_VIRTUAL_MIDNIGHT))`.
- [ ] **Step 2: Run** `cargo test --locked -p rs-timelog-cli help_names` — Expected: PASS. (The help text in `main.rs:57` stays.)
- [ ] **Step 3: Commit** `test: tie the help default to DEFAULT_VIRTUAL_MIDNIGHT (OP-021)`.

### Task 4: `gtimelogrc` tolerance (OP-020)

**Files:**
- Modify: `crates/timelog-core/src/gtimelog_import.rs` (tests), `docs/settings.md` (section "Settings taken over from gtimelog")

Already tested elsewhere, so no new test: `_`/`-` and case in keys (`rc_normalises_keys_but_not_values`, `reads_legacy_rc`), and a settings file that appears during the first start (`a_settings_file_that_appeared_meanwhile_*` in `app/src-tauri/src/first_start.rs`). Cite both in the history entry.

- [ ] **Step 1: Write** `rc_has_no_continuation_lines` in the test module of `gtimelog_import.rs`, using the existing `rc(lines)` helper:
  - `"name = Max\n  Mustermann"` gives `name == Some("Max")` (the indented line has no delimiter and is skipped; Python would join it).
  - `"name = Max\n  hours = 9"` gives `hours == Some(9.0)` and `name == Some("Max")` (the indented line is read as its own setting; Python would make it part of the name).
  - A comment says both differ from `RawConfigParser` on purpose (tolerant import, owner's decision of 2026-12-10).
- [ ] **Step 2: Run** `cargo test --locked -p timelog-core gtimelog_import` — Expected: PASS.
- [ ] **Step 3: Document** in `docs/settings.md`, after the numbered list of sources, a short paragraph on `gtimelogrc`: keys are read with `_` and `-` as the same character and without regard to case; a line that continues the previous value is not joined to it, and an indented line that looks like `key = value` counts as a setting of its own; and a settings file that appears while the first-start dialog is open is only used after a restart. Match the plain style of the page.
- [ ] **Step 4: Commit** `docs: state the gtimelogrc import limitations and pin them (OP-020)`.

### Task 5: `to_toml` refuses what `from_toml` refuses (OP-022)

**Files:**
- Modify: `crates/timelog-core/src/settings.rs` (`Settings::to_toml` at line 138, the test `writing_non_finite_hours_does_not_panic` at line 1105, the doc comment)

**Interfaces:**
- Produces: `pub fn to_toml(&self) -> Result<String, toml::ser::Error>` (signature unchanged). It returns an error, built with `serde::ser::Error::custom`, whose message names the setting, for: `hours` or `office-hours` failing `valid_hours`; `log-order` failing `valid_log_order`; `archive-months` failing `valid_archive_months`; `log-file` or `archive-folder` with a control character (a non-Unicode path keeps failing in serde as today).
- Consumes: `valid_hours`, `valid_log_order`, `valid_archive_months`. The only non-test caller is `settings_store.rs:322` (`.map_err(invalid)`), which needs no change.

- [ ] **Step 1: Write the failing tests** (replace `writing_non_finite_hours_does_not_panic`):
  - `to_toml_refuses_values_from_toml_refuses`: for each of `hours = NAN`, `hours = 25.0`, `office_hours = -1.0`, `office_hours = f64::INFINITY`, `log_order = "x"`, `archive_months = 0`, `archive_months = 100`, `log_file = Some("a\nb")`, `archive_folder = Some("a\tb")`, `Settings { that_field, ..Settings::default() }.to_toml()` is an `Err` whose message contains the setting's file name (`hours`, `office-hours`, `log-order`, `archive-months`, `log-file`, `archive-folder`).
  - `to_toml_writes_the_edges_of_every_range`: hours `0.0` and `24.0`, office hours `0.0` and `24.0`, archive months `1` and `99` each write and read back equal through `from_toml`.
- [ ] **Step 2: Run** `cargo test --locked -p timelog-core settings::` — Expected: FAIL in the first test (values are written), edges test PASS.
- [ ] **Step 3: Implement the checks** in `to_toml`, before serializing, reusing the `valid_*` functions and the control-character rule of `path_setting`. Update the doc comment to state the contract: what is written can be read again. The settings editor's validation stays as it is.
- [ ] **Step 4: Run** `cargo test --locked --workspace` — Expected: PASS, including the app crate's settings tests.
- [ ] **Step 5: Commit** `fix: make to_toml refuse values from_toml refuses (OP-022)`.

### Task 6: `tempfile` as a workspace dependency (OP-025)

**Files:**
- Modify: `Cargo.toml` (`[workspace.dependencies]`), `app/src-tauri/Cargo.toml:32`, `crates/timelog-file/Cargo.toml:13`, `crates/timelog-cli/Cargo.toml:22`

- [ ] **Step 1:** Add `tempfile = "3"` to `[workspace.dependencies]` and change the three manifests to `tempfile.workspace = true`, keeping each in its current section (a regular dependency in the app, dev-dependencies elsewhere).
- [ ] **Step 2: Run** `cargo build --locked --workspace` and `cargo test --locked --workspace` — Expected: PASS and no change to `Cargo.lock` (`git diff --stat Cargo.lock` is empty).
- [ ] **Step 3: Commit** `chore: share the tempfile version through the workspace (OP-025)`.

### Task 7: Open points, history and final checks

**Files:**
- Modify: `docs/open-points.md`, `docs/history/acceptance.md`

- [ ] **Step 1: In `open-points.md`** remove the rows OP-013, OP-020, OP-021, OP-022 and OP-025, and change the line "Reviewed against the repository on 2026-12-08" to 2026-12-10.
- [ ] **Step 2: In `acceptance.md`** add a section "Core and CLI cleanup 2026-12-10" (before "Release 0.1.0-rc.1", like its neighbors) that records: the commands run and that they passed (fmt, clippy, workspace tests, compatibility test); the OP-013 findings (what was wrong, what was fixed, which claims no longer applied: the sorted-input one); the OP-020 tests and the two existing tests that already covered the other cases; and the three OP-025 concerns accepted without a change with the reasons from the spec. State that no native check was made.
- [ ] **Step 3: Run the full checks**: `cargo fmt --check`; `cargo clippy --locked --workspace --all-targets -- -D warnings`; `cargo test --locked --workspace`; `cargo build --locked -p timelog-cli` then `tests/compat/run.sh "${CARGO_TARGET_DIR:-target}/debug/rs-timelog-cli"` (network needed; report if it cannot run). Expected: all pass.
- [ ] **Step 4: Check the docs**: every link in the three edited docs resolves (`grep` the targets or open them) and `docs/open-points.md` still lists the IDs OP-004, OP-023, OP-024, OP-026, OP-028 and OP-029 unchanged.
- [ ] **Step 5: Build-cache cleanup** as [development.md](../../development.md#build-cache-cleanup) describes, and report its result.
- [ ] **Step 6: Commit** `docs: close OP-013, OP-020, OP-021, OP-022 and OP-025` together with the design doc, this plan and the earlier closing of OP-006, OP-007, OP-008, OP-010, OP-011, OP-012, OP-018 and OP-027 in `open-points.md`. Do not add `.devcontainer/devcontainer-lock.json`.
