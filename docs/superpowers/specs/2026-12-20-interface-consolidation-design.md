# Rust and frontend interface consolidation

Package 3 of the [consolidation roadmap](2026-12-20-consolidation-roadmap.md).
It removes duplicate responses, types and error texts between the Tauri commands
(`app/src-tauri`) and the user interface (`app/src`). Features stay as they are.
The [version 1 design](2026-11-26-rs-timelog-design.md), the
[log file rules](../../../CONTRIBUTING.md#rules-for-the-log-file) and the
decisions of packages 1 and 2 remain in force; none of them fixes the shape of
command errors or of the `add_entry` response.

## Why

Every failure is written twice: once as an English sentence (`message`) and once
as a translatable `MessageView` (`localized`). The interface shows only the
translation; the English text survives as a fallback and as an anchor for Rust
tests. Two error shapes (`CommandError` and `PreferenceError` with a nested
`PreferenceFailure`) make the interface unpack both. `add_entry` builds a whole
`DayView` that the interface only tests for presence, plus an English `problem`
that repeats its `warnings`. Each of these is code to maintain, translate and
test without a user-visible benefit.

## Goals

- One error type for all commands, carrying only a `MessageView`.
- No English user-facing text produced in Rust for the interface.
- `add_entry` returns only its warnings.
- One command fewer: the app version comes from Tauri's own API.

## Non-goals

- Typed parameters per message code (a TypeScript union instead of the open
  `path`, `value`, `detail`, `field`, `line` fields). Worth a separate change.
- Mirror types such as `PeriodView`, `DetailLevelView`, `LanguageView` and their
  `From` conversions stay: removing them would put `ts-rs` and serde attributes
  into `timelog-core`, which must stay free of interface concerns.
- `desktop_platform` stays: replacing it needs an extra plugin.
- The `refresh` flag of `LogViewRequest` and the cache policy belong to package 4.
- The `preferences-applied` window event dispatched from `api.ts`, and the guard
  against overlapping autostart calls in `api.ts`, are frontend state and belong
  to package 5.
- The preferences `revision` stays. It ensures a dialog saves only the document
  it opened, a protection settled in package 1.

## Anti-goals

- A failure that used to tell the user something must still tell it, in both
  languages. No message code may lose a parameter the catalogs use.
- The distinction between "nothing was written" and "may have been written" for
  appending must survive exactly.
- Log messages (`log::warn!`) keep naming paths and errors, never entry text.
  They do not use the removed English texts today and must not start to.

## Approaches

1. **One error type, converted area by area (chosen).** `CommandError` becomes
   `{ kind, message: MessageView }`; `PreferenceError` and `PreferenceFailure`
   go away. Converted in one pull request, in commits by area, each leaving
   bindings, tests and type checks green.
2. **Domain error enums per area, mapped to `MessageView` at the boundary.**
   Cleaner layering, but a larger rewrite and an extra layer where the message
   is built directly today. Works against the goal of less code.
3. **As 1, plus typed parameters per message code.** Safer translations, but a
   project of its own across 60+ codes. Out of scope (see non-goals).

## Design

### Error type

`app/src-tauri/src/dto.rs`:

```rust
pub struct CommandError {
    pub kind: CommandErrorKind,
    pub message: MessageView,
}

pub enum CommandErrorKind {
    /// The command failed. For an entry being added, nothing of it was written.
    Failed,
    /// Adding the entry failed while writing; some or all of it may be in the file.
    MaybeWritten,
    /// The settings changed since the dialog read them; reload before saving.
    Conflict,
}
```

Serialized as `{ "kind": "failed" | "maybeWritten" | "conflict", "message": MessageView }`
(camelCase, as today). Constructors `CommandError::failed(MessageView)`,
`::maybe_written(MessageView)` and `::conflict(MessageView)` replace
`CommandError::io(text, localized)`. `MessageView` itself is unchanged. The
field may stay a `Box<MessageView>`, as `localized` is today, if Clippy's
`result_large_err` requires it; the binding is the same either way.
_(My call after the builder check.)_

Mapping of today's kinds:

| Today                                                    | After          |
| -------------------------------------------------------- | -------------- |
| `CommandErrorKind::Io`, `EmptyText`, `ContainsLineBreak` | `Failed`       |
| `CommandErrorKind::MaybeWritten`                         | `MaybeWritten` |
| `PreferenceError::Validation`, `PreferenceError::Io`     | `Failed`       |
| `PreferenceError::Conflict`                              | `Conflict`     |

The interface distinguishes nothing else today: `maybeWritten` in
`useEntryDraft.ts`, `conflict` in `SettingsDialog.tsx`. Which failure occurred
stays visible through the message code (for example `appendEmptyText`,
`unrelatedLogFile`, `preferenceValidation`).

`save_preferences`, `reload_preferences` and every other command that returned
`PreferenceError` return `CommandError`. The `io::ErrorKind` mapping in
`impl From<io::Error> for PreferenceError` (`AlreadyExists` → conflict,
`InvalidData`/`InvalidInput` → validation, else I/O) moves to a
`From<io::Error> for CommandError` or equivalent helper, with the same codes.

### Settings issues

`settings_store` carries a `PreferenceFailure` (text plus message) inside an
`io::Error` to report specific issues (`specific_issue`, `invalid_issue`,
`SettingsLoad::Invalid`, `Config::settings_alias`). These carry only the
`MessageView`. Since a value inside `io::Error` must implement
`std::error::Error`, a small private wrapper (for example
`struct SettingsIssue(MessageView)`) may hold it; its `Display` need only be
good enough for test failure output and is never shown to users. Builder's call.

### English texts removed

Every English sentence built only for `CommandError::message` or
`PreferenceFailure::message` goes, including:

- the `format!` texts beside each `MessageView` in `commands.rs`, `archive.rs`,
  `first_start.rs`, `report.rs`, `preferences.rs` and `settings_store.rs`;
- the closures in `append_error` that compose "Nothing was written, so you can
  try again." and "Part of it may be in the file now…": the catalog entries for
  `appendNotWritten` and `appendMaybeWritten` already say this;
- `join_problems` and the "The entry was added, but … could not be read again"
  text;
- in `archive::guard_append`, the "The entry was not added." prefix on the read
  error. The interface already wraps any rejection of `add_entry` in
  `entryNotAdded` / `entryMaybeNotAdded`.

`append_error` keeps returning, on success-with-warning (`NotSynced`), the
`MessageView` for `appendWrittenNotSynced`, now without the text half of its
tuple.

Internal explanations that are not user-facing and are passed as `detail`
(for example "Settings recovery is inactive" or "The path is not valid Unicode"
in `open_recovery_settings`) are reviewed case by case: if a dedicated code
already exists (`OpenLogPathNotUnicode`, `FirstStartPathNotUnicode`), use it;
otherwise keep the short text as `detail`, as today. No new codes are needed
for this package unless a case would otherwise lose information; adding one
then needs both catalog entries.

### `add_entry`

```rust
pub struct AddEntryResult {
    /// What is wrong although the entry is in the file, ready to be localized.
    pub warnings: Vec<MessageView>,
}
```

- `view` and `problem` are removed, and with them `DayView`, `build_day_view`
  (`view.rs`), `read_view` (`commands.rs`) and their tests.
- After a successful append, Rust reads the log afresh as today and stores it in
  the cache. If that read fails, it **clears the cache** (`AppState::clear_cache`)
  and adds the `appendWrittenNotReread` warning. Warnings keep their order:
  not-reread first, then not-synced.
- `DayEntryView` stays: `LogDaySectionView` uses it.

`useLogView.add` becomes: clear the problem, call `addEntry`, show `warnings`
(or nothing when empty), then select today and `load(false)`, unless the
selection changed while writing, in which case only `load(false)`. With an empty
cache, `load(false)` reads the file through `with_log`.

**Behavior change.** When the log cannot be read back after an append, the
window used to keep its old view with the warning. It now tries to read again at
once; if that also fails, the usual read error appears in addition to the
warning, as for any other failed load. When the read succeeds, the window shows
today, as after any successful append.

`AppendProblem` in the interface (today `MessageView[] | string`) becomes
`MessageView[]`; the `typeof addProblem === 'string'` branch in `MainWindow.tsx`
goes.

### App version

Remove the `app_version` command and its registration. `getAppVersion()` in
`api.ts` calls `getVersion()` from `@tauri-apps/api/app`; `core:default` already
grants `core:app:allow-version`. `tauri.conf.json` names no version, so Tauri
uses the crate's (`0.1.0-rc.2` from the workspace `Cargo.toml`). The builder
verifies the About dialog shows the same version as before; if it does not,
keep the command and record why.

### Interface

- `localizedError(error, language)` in `i18n.ts` no longer unpacks `failure`:
  if `error` is an object whose `message` has a `code`, localize that
  `MessageView`; else, for a JavaScript `Error` (plugin calls may reject with
  one), show its `message`, as `errorMessage` does today; otherwise show
  `String(error)`, which covers rejections Tauri itself produces as plain
  strings (such as argument errors). _(My call after the builder check: keeps
  today's display of plain errors.)_
- `errorMessage` in `format.ts` goes; its callers use `localizedError`.
- `logFileDialog.ts` reads the `unrelatedLogFile` code and path from
  `error.message` instead of `error.localized`.
- `useEntryDraft.ts` checks `kind === 'maybeWritten'`; `SettingsDialog.tsx`
  checks `kind === 'conflict'` on the error directly, not on `failure`.
- `testData.ts` and component tests follow the new shapes.

### Bindings

Regenerate per [binding regeneration](../../development.md#typescript-bindings).
Delete `DayView.ts`, `PreferenceError.ts` and `PreferenceFailure.ts`; commit the
changed `CommandError.ts`, `CommandErrorKind.ts` and `AddEntryResult.ts`.

## Tests

- Rust tests that assert on substrings of English messages assert on the
  `MessageCode` and on the parameters instead (`path`, `value`, `detail`,
  `field`). Where a test checked that the path or a cause appears in the text,
  it checks the corresponding parameter.
- Kept outcomes: nothing written vs. maybe written; written but not synced;
  written but not re-read (now also: cache cleared); conflict on save; unrelated
  log confirmation; archive refusals and interruption blocking appends.
- Removed with the code: tests of `build_day_view`, of `join_problems`, and of
  the English wording.
- Frontend: `localizedError` with a `CommandError`, with a plain string; the
  add flow showing warnings and loading today when re-reading failed.
- The compatibility test is not required: parsing, totals and appending do not
  change. Run it anyway if `timelog-file` or `timelog-core` is touched.
- `mise run check` passes; build-cache cleanup per CONTRIBUTING before handoff.

## Documentation

- Add a line for package 3 to the roadmap's decisions, pointing here.
- No `CHANGELOG.md` edit: its sections are drafted from the commits at release
  time ([releases](../../releases.md)). The pull request title should name the
  user-visible change (reading again after a failed read-back).
- No user guide changes: no visible text changes.

## Left to the builder

- Names of the constructors and of the settings-issue wrapper.
- The order of commits within the pull request, as long as each is green.
- Whether `From<io::Error>` for `CommandError` or a named helper maps
  preference I/O errors.
