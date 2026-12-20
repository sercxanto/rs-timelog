# Changelog and Release Notes from One Source Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `CHANGELOG.md` is the single source of the GitHub release notes: the tag run publishes exactly the section of the released version.

**Architecture:** Two small bash scripts in `.github/scripts/` read the workspace version and cut one section out of `CHANGELOG.md`. A pinned `git-cliff` drafts new sections (mise task `changelog`). CI checks early (every push and pull request) that the current version has a section and, in the tag run, passes that section to `gh release create --notes-file`.

**Tech Stack:** bash and awk, git-cliff (pinned through mise), GitHub Actions.

**Spec:** [2026-12-20-changelog-design.md](../specs/2026-12-20-changelog-design.md)

## Global Constraints

- `CHANGELOG.md` at the repository root, English, [Keep a Changelog](https://keepachangelog.com/) layout, sections `## [<version>] - <YYYY-MM-DD>` newest first, groups `### Added`, `### Changed`, `### Fixed`. No `Unreleased` section, no link-reference footer.
- Nothing in CI writes to the repository; no new workflow permissions.
- Commit messages are English Conventional Commits. Tools are pinned through mise with lock files, updated by the [tool-update procedure](../../development.md#updating-dependencies-and-tools). Every external action stays pinned to a full commit SHA; this plan adds none.
- Dependabot pull requests (`chore(deps…)`, `chore(deps-dev…)`) appear in a draft only as one line, `Dependency updates: [#30](…), [#31](…)`.
- Draft groups: `feat` → Added, `fix` → Fixed, `perf` and `refactor` → Changed. `docs`, `ci`, `test` and other `chore` commits and non-conventional commits are left out of drafts.
- Pull request links use the full URL `https://github.com/sercxanto/rs-timelog/pull/<n>`.
- Never read, copy or stage `timelog.txt` in the repository root (private). Stage only named paths: the working tree has unrelated changes that must not be committed here — `.devcontainer/devcontainer-lock.json`, `.devcontainer/setup.sh`, `docs/development.md` (a `gh` wrapper for the dev container, from another session) and the untracked `.devcontainer/gh-wrapper`. Task 5 edits `docs/development.md` only if needed; the plan does not need it, so leave that file alone.
- End every commit message with `Co-Authored-By: Claude Sonnet 5.5 <noreply@anthropic.com>`.

## Review Focus

- Version `0.1.0` must not match the section `0.1.0-rc.1` (prefix), and dots in a version are not wildcards.
- The last section of the file, with or without a final newline, is extracted completely.
- A missing version, a section with only blank lines, and a missing file fail with a clear message and a non-zero exit, and print nothing to stdout.
- A release with no Dependabot pull requests has no “Dependency updates” line, and a group without commits has no empty heading.
- Commit messages without `(#n)` produce an entry without a link, not a broken one.

## File Structure

| File | Responsibility |
| --- | --- |
| `.github/scripts/workspace-version.sh` (new) | Prints `version` of `[workspace.package]` |
| `.github/scripts/changelog-section.sh` (new) | Prints the body of one version's section |
| `.github/scripts/test-changelog-scripts.sh` (new) | Tests both scripts against temporary fixtures |
| `cliff.toml` (new) | git-cliff header, groups, links, Dependabot line |
| `mise.toml`, `mise*.lock` | git-cliff pin, task `changelog` |
| `CHANGELOG.md` (new) | Sections `0.1.0-rc.2` and `0.1.0-rc.1` |
| `.github/workflows/ci.yml` | Job `changelog`; `release` job uses `--notes-file` |
| `docs/releases.md`, `CONTRIBUTING.md` | Procedure and documentation map |

---

### Task 1: Version and section scripts

**Files:**
- Create: `.github/scripts/workspace-version.sh`, `.github/scripts/changelog-section.sh`, `.github/scripts/test-changelog-scripts.sh`

**Interfaces:**
- Produces: `workspace-version.sh [Cargo.toml]` prints the version (default file `Cargo.toml`), exit 1 with a message on stderr if there is none. `changelog-section.sh <version> [file]` prints the section body (default file `CHANGELOG.md`) without its heading and without leading or trailing blank lines; exit 1 with a message on stderr if the file or section is missing or the body is blank; exit 2 on wrong usage. Both use `set -euo pipefail` and the header-comment style of `deb-version.sh`; both are executable.

- [ ] **Step 1: Create the branch and commit the design and this plan**

```bash
git switch -c feat/changelog
git add -- docs/superpowers/specs/2026-12-20-changelog-design.md docs/superpowers/plans/2026-12-20-changelog.md
git commit -m "docs: design and plan for a changelog that feeds the release notes" -- docs/superpowers/specs/2026-12-20-changelog-design.md docs/superpowers/plans/2026-12-20-changelog.md
```

- [ ] **Step 2: Write the failing tests** in `test-changelog-scripts.sh`. It builds fixtures in a `mktemp -d` directory (removed by a trap), compares actual with expected output, counts failures and exits 1 if any. Cases, by name:
  - `version_from_workspace_package`: a `Cargo.toml` with `[package] version = "9.9.9"` before and `[workspace.package]` `version = "0.1.0-rc.2"` prints `0.1.0-rc.2`; a file without `[workspace.package]` fails.
  - `section_in_the_middle`: fixture with `## [0.2.0] - 2026-12-20`, `## [0.1.0] - …`, `## [0.1.0-rc.1] - …`, each with a `### Added` list. `0.1.0` prints exactly the `0.1.0` body (heading excluded, neither `0.2.0` nor `0.1.0-rc.1` lines in it).
  - `prefix_version_is_exact`: `0.1.0-rc` and `0.1` fail (no such section); `0.1.0-rc.1` prints only its own body.
  - `last_section_without_final_newline`: the last section's final line is present.
  - `blank_body_fails`: a heading followed only by blank lines fails with empty stdout.
  - `missing_file_and_usage`: a nonexistent file exits 1; no arguments exits 2.

- [ ] **Step 3: Run** `bash .github/scripts/test-changelog-scripts.sh`. Expected: fails because the scripts do not exist.

- [ ] **Step 4: Implement both scripts.** `workspace-version.sh`: `awk` over the lines inside `[workspace.package]` until the next `[` table header. `changelog-section.sh`: `awk` with a fixed-string comparison (`index($0, "## [" v "]") == 1`) to start, the next line beginning with `## ` to stop, then trim blank lines at both ends in awk; no regex built from the version.

- [ ] **Step 5: Run** the test again. Expected: all cases pass, exit 0. Also run `shellcheck` on the three files if it is available (`command -v shellcheck`); fix findings.

- [ ] **Step 6: Commit**

```bash
git add -- .github/scripts/workspace-version.sh .github/scripts/changelog-section.sh .github/scripts/test-changelog-scripts.sh
git commit -m "ci: add scripts that read the workspace version and a changelog section" -- .github/scripts/workspace-version.sh .github/scripts/changelog-section.sh .github/scripts/test-changelog-scripts.sh
```

---

### Task 2: git-cliff draft and mise task

**Files:**
- Create: `cliff.toml`
- Modify: `mise.toml`, the mise lock files that the update procedure regenerates

**Interfaces:**
- Consumes: `.github/scripts/workspace-version.sh` (Task 1).
- Produces: `mise run changelog` prepends a draft section for `v<workspace version>` to `CHANGELOG.md`, built from the commits since the latest tag. Section heading `## [<version without v>] - <date>`.

- [ ] **Step 1: Pin git-cliff.** Pick the newest release (`mise ls-remote git-cliff`), add `git-cliff = "<version>"` under `[tools]` in `mise.toml`, then regenerate and verify the locks exactly as in [development](../../development.md#updating-dependencies-and-tools) (`mise -E e2e,devcontainer lock`, `mise lock rust`, then `mise -E e2e,devcontainer lock --check`). Run `mise install --locked` and check `git cliff --version`.

- [ ] **Step 2: Add the task** to `mise.toml`:

```toml
[tasks.changelog]
description = "Prepend a draft changelog section for the workspace version"
run = 'git cliff --unreleased --tag "v$(.github/scripts/workspace-version.sh)" --prepend CHANGELOG.md'
```

- [ ] **Step 3: Write `cliff.toml`.** Requirements, all from the Global Constraints:
  - `[changelog]` `header` is the Keep a Changelog title plus one introductory sentence; the body template prints `## [{{ version | trim_start_matches(pat="v") }}] - {{ timestamp | date(format="%Y-%m-%d") }}`, then one `### <group>` block per non-empty group, each entry `- <description> ([#n](url))`.
  - `[git]` `conventional_commits = true`, `filter_unconventional = true`, `commit_parsers` for the groups above; Dependabot commits (message `^chore\((deps|deps-dev)\)`) get group `Dependencies`; a parser skips `^chore\(release\)` and `prepare release`. Pull request links come from `link_parsers` on `\(#(\d+)\)` (no GitHub token is needed). The description drops the trailing `(#n)`.
  - The `Dependencies` group renders once at the end as `Dependency updates: <links separated by ", ">`, and not at all when empty.

- [ ] **Step 4: Verify on real history** without touching the file: `git cliff --unreleased --tag v0.2.0` (prints to stdout). Expected for the commits after `v0.1.0-rc.2`: Added contains “visual polish after GNOME” (#32) and “gtimelog shortcuts, text drops, encoding warnings and folder sync” (#20); Fixed contains #21 and #27; the last line is `Dependency updates:` with #23, #24, #25, #30 and #31; no `chore`/`docs` entries; each entry has a working-form link. Fix `cliff.toml` until this holds.

- [ ] **Step 5: Commit**

```bash
git add -- cliff.toml mise.toml mise.lock mise.e2e.lock mise.devcontainer.lock
git commit -m "chore: draft changelog sections with git-cliff" -- cliff.toml mise.toml mise.lock mise.e2e.lock mise.devcontainer.lock
```

(Stage only the lock files that actually changed.)

---

### Task 3: `CHANGELOG.md` with the existing releases

**Files:**
- Create: `CHANGELOG.md`

**Interfaces:**
- Consumes: `cliff.toml` header (Task 2); the existing GitHub releases `v0.1.0-rc.1` (2026-12-06) and `v0.1.0-rc.2` (2026-12-09).
- Produces: sections `## [0.1.0-rc.2] - 2026-12-09` above `## [0.1.0-rc.1] - 2026-12-06`; `changelog-section.sh 0.1.0-rc.2` succeeds, which the CI check of Task 4 needs.

- [ ] **Step 1: Fetch the release texts**, for both tags: `timeout 30 gh release view <tag> --json body --jq .body`. If `gh` does not answer within the timeout, stop and ask the user to paste both bodies; do not substitute git-cliff drafts without saying so. (Checked on 2026-12-20: `rc.1` lists 14 bullets, of which 5 are Dependabot — #6, #8, #9, #10, #11 — and `rc.2` lists 4, #16 to #19.)

- [ ] **Step 2: Write the file.** Header as in `cliff.toml`, then the two sections. Keep every non-Dependabot entry and its pull-request link from the release bodies, with the title unchanged; drop the `by @user in <url>` tail and replace it by the `([#n](url))` link. Several titles have no Conventional Commit prefix, so group by hand:
  - Added: `feat:` entries and the feature titles without prefix (“Stage 2: complete input”, “Stage 3: period views and reports”, “Stage 4: desktop integration and preferences”, “Header bar with menu button, About dialog and forward navigation limit”).
  - Fixed: `fix:` entries.
  - Changed: everything else (`chore:`, `ci:`, `docs:`, “Prepare release 0.1.0: …”, “chore: prepare release 0.1.0-rc.2”).
  - The Dependabot bullets become one `Dependency updates:` line at the end of the section.
  - Drop the “What’s Changed”, “New Contributors” and “Full Changelog” boilerplate.

  Check that, per section, the entries plus the Dependabot links equal the number of bullets in the release body (14 for `rc.1`, 4 for `rc.2`).

- [ ] **Step 3: Verify**

```bash
.github/scripts/changelog-section.sh 0.1.0-rc.2 | head
.github/scripts/changelog-section.sh "$(.github/scripts/workspace-version.sh)" > /dev/null && echo ok
```

Expected: the rc.2 body, then `ok`.

- [ ] **Step 4: Commit**

```bash
git add -- CHANGELOG.md
git commit -m "docs: add CHANGELOG.md with the 0.1.0 release candidates" -- CHANGELOG.md
```

---

### Task 4: CI check and release notes from the file

**Files:**
- Modify: `.github/workflows/ci.yml`

**Interfaces:**
- Consumes: both scripts (Task 1); a `CHANGELOG.md` with a section for the current version (Task 3).
- Produces: job `changelog` (runs on pull requests, pushes to `main` and tags); the `release` job publishes with `--notes-file`.

- [ ] **Step 1: Add job `changelog`** after `frontend`: `runs-on: ubuntu-24.04`, `timeout-minutes: 5`, steps: the same pinned `actions/checkout` as the other jobs, then one step that runs `.github/scripts/test-changelog-scripts.sh` and `.github/scripts/changelog-section.sh "$(.github/scripts/workspace-version.sh)" > /dev/null`. It needs no mise and is not in any `needs`. (My call: a separate job rather than a step in `frontend`, so it fails within seconds and needs no tools.)

- [ ] **Step 2: Change the `release` job.** After “Check the tag against the version”, add the step `Extract the release notes`: `.github/scripts/changelog-section.sh "$VERSION" > "$RUNNER_TEMP/release-notes.md"`. In `Create the release`, replace `--generate-notes` with `--notes-file "$RUNNER_TEMP/release-notes.md"`. Update the comments in the job where they mention generated notes.

- [ ] **Step 3: Verify without CI.**
  - Parse the YAML: `python3 -I -c 'import sys, yaml; yaml.safe_load(open(".github/workflows/ci.yml"))'` (or `actionlint` if available).
  - Run the new step's commands locally from the repository root. Expected: no output, exit 0.
  - Prove the check can fail: with `VERSION=9.9.9 .github/scripts/changelog-section.sh "$VERSION"` expect exit 1 and a message on stderr.

- [ ] **Step 4: Commit**

```bash
git add -- .github/workflows/ci.yml
git commit -m "ci: check the changelog early and publish its section as release notes" -- .github/workflows/ci.yml
```

---

### Task 5: Documentation

**Files:**
- Modify: `docs/releases.md`, `CONTRIBUTING.md`

- [ ] **Step 1: `docs/releases.md`.** In the numbered release procedure, insert after the version bump: run `mise run changelog`, edit the new section by hand (the draft is only a start), and commit it with `Cargo.toml` and `Cargo.lock`. Replace “creates a GitHub release with generated notes” by “with the matching section of `CHANGELOG.md` as notes”, and add that the workflow fails if the section is missing, and that a pull request already fails (job `changelog`) when the version in `Cargo.toml` has no section. State that a later correction of `CHANGELOG.md` does not change a published release; change that with `gh release edit v<version> --notes-file <file>`. Keep the existing statement that a pushed tag is never reused.

- [ ] **Step 2: `CONTRIBUTING.md`.** Add `CHANGELOG.md` to the documentation map (release history, written for each release, see releases) and a row for it in the repository layout table; extend the `.github` row to mention the scripts. Keep the table aligned as it is now.

- [ ] **Step 3: Check** that every new relative link resolves (`test -e` on each target path) and that the described commands are the ones in `mise.toml` and the workflow. Documentation-only: no product tests.

- [ ] **Step 4: Commit**

```bash
git add -- docs/releases.md CONTRIBUTING.md
git commit -m "docs: describe the changelog in the release procedure" -- docs/releases.md CONTRIBUTING.md
```

---

### Task 6: Final check

- [ ] **Step 1:** Run `bash .github/scripts/test-changelog-scripts.sh` and `mise -E e2e,devcontainer lock --check`. Run `git cliff --unreleased --tag v0.2.0` once more (stdout only, so `CHANGELOG.md` stays unchanged) and confirm it still prints a draft. Confirm `git status` shows only the pre-existing unrelated changes listed in the Global Constraints.
- [ ] **Step 2:** Run the [build-cache cleanup](../../development.md#build-cache-cleanup) if any build ran in this work; otherwise report that none was needed.
- [ ] **Step 3:** Open a pull request from `feat/changelog` only if the user asks. Do not push a tag.

## Self-review notes

- Spec coverage: source file and format (Tasks 2, 3), release notes from the file (Task 4), early failure (Task 4 job), procedure and docs (Task 5), backfill (Task 3), extraction edge cases (Task 1 tests), Dependabot line and PR links (Task 2).
- Not tested automatically: the tag run itself. It is checked only by the local run of its commands (Task 4, Step 3) and by the first real release.
