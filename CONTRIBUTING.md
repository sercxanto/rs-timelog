# Contributing to rs-timelog

Start here for repository work, whether you are a coding agent or a person.
The [README](README.md) introduces the application to users.

## Agent workflow

At the start of every agent session, including reviews and investigations, check for
`.agents/skills/using-superpowers/SKILL.md`. If present, invoke `using-superpowers`
before responding, asking clarifying questions or starting repository work. If native
skill invocation is unavailable, read that file directly and follow it. Apply the
relevant skills and project rules throughout the session.

See [project-local agent skills](docs/development.md#project-local-agent-skills) for setup.

## Project authority

Write design documents and implementation plans in English. Use the actual localized
UI text when documenting or testing a translation.

- The [version 1 design](docs/superpowers/specs/2026-11-26-rs-timelog-design.md) is binding.
  The [briefing](rs-timelog-briefing.md), especially “Fakten zu gtimelog”, is part of it;
  the design wins where they differ. Behave like gtimelog 0.12 unless a design specifies otherwise.
- Approved amendments cover the [chronological view](docs/superpowers/specs/2026-12-05-chronological-view-design.md),
  [documentation structure](docs/superpowers/specs/2026-12-06-documentation-design.md) and
  [archiving old months](docs/superpowers/specs/2026-12-08-archive-design.md).
  The documentation amendment replaces the original requirement to keep contributor procedures
  in one file. The archive design allows the one exception to “Append only” below.
- The approved package designs in the [consolidation roadmap](docs/superpowers/specs/2026-12-20-consolidation-roadmap.md)
  amend the version 1 design where specified.
- Read the applicable design and plan before changing their area. Historical plans cover
  [stage 1](docs/superpowers/plans/2026-11-26-etappe-1-fundament.md),
  [stage 2](docs/superpowers/plans/2026-11-28-etappe-2-eingabe.md),
  [stage 3](docs/superpowers/plans/2026-11-29-etappe-3-ansichten-und-berichte.md) and
  [stage 4](docs/superpowers/plans/2026-11-30-etappe-4-desktop-und-einstellungen.md).
- Check relevant [open points](docs/open-points.md) when planning work. After a fix or verification,
  update or remove affected entries using evidence. Keep important acceptance evidence in
  [acceptance history](docs/history/acceptance.md); do not mark untested behavior as passed.

## Ground rules

- **When in doubt, behave like gtimelog 0.12.** Deviate only where the design says so.
- **Clean room.** gtimelog is licensed under the GPL-2, rs-timelog under the Apache License 2.0.
  Never copy code or test data from gtimelog into this repository. You may read its
  `src/gtimelog/timelog.py` to learn how it behaves, then implement that behaviour in your own
  words. Write test fixtures yourself. The compatibility test downloads gtimelog at run time as a
  reference; the download is never committed or shipped.
- The user interface only displays. Totals, durations, dates and everything else it shows are
  computed in Rust. It does no date arithmetic; formatting minutes as `H:MM` is fine.
- Log messages may name paths and errors, never the text of log entries.
- Code, identifiers, comments and new documentation are in English. Commit messages are in English
  too and follow [Conventional Commits](https://www.conventionalcommits.org/).

## Rules for the log file

gtimelog must always be able to read the file, and nothing may be lost unnoticed. A change that
breaks one of these rules is a bug.

- **Append only.** The file is changed by writing at its end, and in no other way: no truncating,
  rewriting or replacing, not even to repair something. The one exception is archiving, which may
  rewrite the log in place, in the steps of the
  [archive design](docs/superpowers/specs/2026-12-08-archive-design.md). All other code still never
  truncates or rewrites the log.
- **Read it afresh** directly before every append, because other programs change it too. What gets
  appended is computed from that state.
- **Never guess the file.** If an unusable settings file may name a log file that cannot be told
  from it, the app refuses to append anywhere.
- Append in append mode, as one buffer in one `write_all`. If the last line has no terminator, add
  one first. A blank line comes before the first entry of a new virtual day.
- **Keep the line endings** of the file (those of its first terminated line). A file without any
  gets the platform's: CRLF on Windows, LF elsewhere.
- Write UTF-8 without a byte order mark. A file starting with a UTF-16 byte order mark is not
  appended to.
- **Tolerate** a byte order mark, invalid UTF-8 (shown with replacement characters) and mixed line
  endings when reading.
- **Report, do not hide.** Invalid lines do not count, as in gtimelog, and unsorted entries are
  sorted by time. Both become diagnostics with line numbers, as do invalid UTF-8, NUL characters
  and a byte order mark. Blank lines and `#` comments are not invalid.
- **Warn, do not block, on encodings.** Without a UTF-16 byte order mark the encoding is not
  guessed: entries are appended in UTF-8, and the diagnostics warn about the rest.
- No new syntax in the file. Timestamps are local time as `YYYY-MM-DD HH:MM`, without seconds or
  time zone.

All access to the contents of the log file goes through `timelog-file`. The app keeps what it read
of the log in a cache. It is for display only (suggestions, history, footer) and is never used for
appending.

## Repository layout

| Path                  | Content                                                                                                                                                                                                                                                              |
| --------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/timelog-core` | Domain logic: parsing and diagnostics, virtual midnight, durations and totals, the text to append, gtimelog's paths, the settings format, the import of gtimelog's settings. No Tauri and no I/O; the current time, the environment and file contents are passed in. |
| `crates/timelog-file` | Reads the log file, appends to it, creates it and archives old months out of it.                                                                                                                                                                                     |
| `crates/timelog-cli`  | `rs-timelog-cli`: prints totals and appends entries. Used to compare with gtimelog.                                                                                                                                                                                  |
| `app/src-tauri`       | The Tauri shell, crate `rs-timelog`: commands, the data sent to the interface, settings file, first start, `gsettings` calls, file watching, opening the editor.                                                                                                     |
| `app/src`             | The user interface, React and TypeScript, built with Vite.                                                                                                                                                                                                           |
| `app/src/bindings`    | TypeScript types generated from Rust. Do not edit.                                                                                                                                                                                                                   |
| `app/e2e`             | End-to-end tests (WebdriverIO and `tauri-driver`).                                                                                                                                                                                                                   |
| `tests/compat`        | Compatibility test against gtimelog.                                                                                                                                                                                                                                 |
| `.devcontainer`       | Development container.                                                                                                                                                                                                                                               |
| `.github`             | CI workflow, the scripts it uses (`scripts/`) and Dependabot configuration.                                                                                                                                                                                          |
| `CHANGELOG.md`        | Release history. Its section for a version is the text of the GitHub release.                                                                                                                                                                                        |

## Start development

Read [development setup](docs/development.md#development-environment), review the project
configuration, then run `mise trust` and `mise install --locked`. From the repository root:

```sh
mise run setup    # Install frontend dependencies; repeat after package-lock.json changes.
mise run dev      # Uses your real settings and log. See isolated startup before experimenting.
mise run build    # Build the frontend and Rust workspace.
mise run check    # Rust and frontend tests, lint, formatting and type checks.
```

Before trying the UI with synthetic data, follow [isolated startup](docs/development.md#running-the-app).
Use the [testing guide](docs/testing.md) for individual commands and prerequisites.

## Required checks and procedures

The build, tests, lint, type and formatting checks must pass, with no warnings in test output.
Run checks appropriate to the change; the full matrix runs in CI. Documentation-only changes
need factual, link, image and formatting checks rather than new product tests.

| When you change or do this                     | Required reading and action                                                                                                                                  |
| ---------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Parsing, totals, time corrections or appending | Run the [compatibility test](docs/testing.md#compatibility-test) against gtimelog.                                                                           |
| Rust DTOs                                      | Follow [binding regeneration](docs/development.md#typescript-bindings); commit generated changes, removing stale files after renames/removals.               |
| Dependencies or tool pins                      | Follow [dependency and tool updates](docs/development.md#updating-dependencies-and-tools); update and verify the corresponding lockfiles.                    |
| Desktop behavior or E2E tests                  | Read [E2E prerequisites and isolation](docs/testing.md#end-to-end-tests) before running tests; Windows tests use real settings and require `CI=true`.        |
| Packages or release workflow                   | Read [packages and releases](docs/releases.md) and run relevant [package smoke tests](docs/testing.md#package-smoke-tests).                                  |
| Finish a feature or Superpowers workflow       | Run [build-cache cleanup](docs/development.md#build-cache-cleanup) after final build/test checks, before handoff; report its result or why it could not run. |

## Dependency and action rules

Cargo operations in CI use `--locked`; commit `Cargo.lock` with dependency changes.
The `tauri` crate and `@tauri-apps/api`, and each `tauri-plugin-*` and corresponding
`@tauri-apps/plugin-*`, must have matching minor versions. Dependabot can propose the
Rust and npm halves separately: update both in one change.

Pin every external GitHub Action to a full commit SHA with its exact release version
in an inline comment. Use the [tool-update procedure](docs/development.md#updating-dependencies-and-tools)
for mise, Rust and profile lockfiles.

## Documentation map

User instructions live in [installation](docs/installation.md), [usage](docs/usage.md),
[settings](docs/settings.md) and [CLI](docs/cli.md). Contributor procedures live in
[development](docs/development.md), [testing](docs/testing.md) and [releases](docs/releases.md).
The release history is [CHANGELOG.md](CHANGELOG.md), written for each release; see
[releases](docs/releases.md). Keep each topic in its owning guide and repair incoming links when moving a section.
Update screenshots after visible UI changes using the recipe in development.
AGENTS.md and CLAUDE.md remain pointers to this file.
