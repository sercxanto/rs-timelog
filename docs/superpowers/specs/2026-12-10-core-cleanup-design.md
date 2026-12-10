# Core and CLI cleanup (OP-013, OP-020, OP-021, OP-022, parts of OP-025)

Short design for a small change. Status: proposed.

## Intent

Several open points are small leftovers in the core and CLI crates, none of them a bug the owner
sees. The owner wants them out of the list without testing anything natively. All of them are
verified by `cargo test`, the compatibility test and the CI matrix. Behavior does not change,
except that `Settings::to_toml` refuses invalid values (OP-022).

## Goals

- **OP-013:** re-read each earlier review claim against the current source (untested indented lines,
  the sorted-input assumption in `timed_entries`, double-sign and multibyte test cases, a comment in
  `time.rs`, the platform-line-ending test). Add coverage where a real gap remains, fix tests and
  comments that mislead, and drop claims that no longer apply. The sorted-input claim looks done
  already: [timeline.rs](../../../crates/timelog-core/src/timeline.rs) states it as a precondition.
- **OP-020:** the `gtimelogrc` reader stays tolerant. It treats `_` and `-` in keys as equal and has
  no continuation lines, unlike Python's `RawConfigParser`. Tests pin the unusual cases: key
  spellings, a continuation line, and a settings file that appears during the first start (used only
  after a restart). The differences from gtimelog go into [settings.md](../../settings.md) as
  limitations.
- **OP-021:**
  - `python_int` in [time.rs](../../../crates/timelog-core/src/time.rs) validates once, not twice.
  - The CLI help keeps `[default: 02:00]` as text (clap cannot build it from a `NaiveTime`), and a
    test in the CLI crate fails if it differs from `DEFAULT_VIRTUAL_MIDNIGHT`.
  - Appending to a file that ends in a lone `\r` joins the added `\n` with it into a CRLF, so the
    blank line before a new day is missing. This stays, because it is cosmetic and such files are
    rare. A test in [append.rs](../../../crates/timelog-core/src/append.rs) states it.
  - The terminator length in the parser is taken from the style it matched. This is a call, not a
    defect: it stays as it is.
- **OP-022:** `Settings::to_toml` returns an error for any value that `from_toml` would reject
  (hours, office hours, log order, archive months, control characters in the paths), using the
  same `valid_*` functions as reading. What is written can always be read again.
- **OP-025, parts:** `tempfile` becomes a workspace dependency used by the three manifests that
  list it.

## Non-goals and anti-goals

- No change to the UI validation of the settings editor. **Anti-goal:** no second set of rules that
  can drift from the reader's.
- No gtimelog-exact reading of `gtimelogrc` (decided by the owner on 2026-12-10).
- No change to what is parsed, summed or appended, apart from the cases above.

## Approaches

- **OP-022, `to_toml` validates (chosen):** small, reuses the existing checks and makes the
  contract enforced. The existing test for non-finite hours changes to expect an error.
- **OP-022, document only:** less code, but the contract stays a comment. Not chosen.
- **OP-020, match gtimelog exactly:** more code and tests for an import of a settings file. Not
  chosen; tolerant plus documented limitations (chosen).

## Constraints

- Parsing, totals and appending are touched, so the
  [compatibility test](../../testing.md#compatibility-test) runs.
- Rust DTOs do not change, so no binding regeneration.
- `to_toml` has one caller outside tests, in
  [settings_store.rs](../../../app/src-tauri/src/settings_store.rs); its error already goes through
  `invalid`.

## Documentation

- [settings.md](../../settings.md): the `gtimelogrc` import limitations (OP-020).
- [open-points.md](../../open-points.md): remove OP-013, OP-020, OP-021 and OP-022. In OP-025,
  address the manifests and accept the other three concerns with a reason (below), then remove it.
  Evidence goes to [history](../../history/acceptance.md).

OP-025 concerns accepted without a change, with the reason to record:

- **Permission tests that skip themselves when run as root:** the tests run as an ordinary user here and in CI;
  as root they are skipped, not failing.
- **`DiagnosticsBanner` counting distinct lines in TypeScript:** moving it to Rust changes the DTOs
  for a presentational count.
- **No `devCsp`:** the only configured CSP is the strict one; checking a looser development one
  needs the dev server running by hand.

## Left to the builder

- The exact wording of the limitation text and of the new error message of `to_toml`.
- Whether a shared `validate` function or the existing `valid_*` calls are used inside `to_toml`.
- Which of the OP-013 claims still apply (decided by reading the source).
