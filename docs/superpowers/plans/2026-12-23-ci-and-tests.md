# CI and Tests Consolidation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Deliver installable Linux and Windows PR builds independently of macOS, with fewer repeated builds and tests.

**Architecture:** Keep one workflow with shared checks, three independent platform jobs and a fresh Linux package smoke runner. Use one workspace version reader and a tag-only publication job that requires all release checks and files.

**Tech Stack:** GitHub Actions, mise, Cargo, Bash, Tauri, npm, WebdriverIO, Python and the existing desktop smoke scripts.

**Spec:** [Approved package 7 design](../specs/2026-12-23-ci-and-tests-design.md)

## Global Constraints

- Read [CONTRIBUTING.md](../../../CONTRIBUTING.md) and the approved design. Continue on `refactor/ci-and-tests`.
- Keep Ubuntu 22.04 as the Linux package baseline, `windows-latest` for x86_64 NSIS and portable builds, and `macos-latest` for Universal apps with ad-hoc signing.
- Keep mise 2026.12.14, Node 26.13.1, Rust 1.100.1, Git Cliff 2.14.2, tauri-driver 2.2.0 and cargo-xwin 0.24.2. Preserve dependency and action pins, lockfiles, local mise commands and application behavior.
- Keep `--locked` for Cargo, exact SHA pins with version comments for external actions, read permissions by default, cache bypass for tags and finite per-job limits.
- Keep existing PR and tag concurrency behavior, documentation exclusions, package formats, filenames and CLI artifacts. Keep the existing app and test isolation rules.
- Use local release fixtures and ordinary CI events for verification. Never push or reuse a tag to test publication.

## Review Focus

1. A manual run on a version tag must run only macOS, even if a matching changelog and all files exist (Tasks 1 and 2).
2. A queued or failed macOS job must leave Linux and Windows builds and Linux smoke tests free to run (Task 2).
3. A missing official app file, even with a CLI artifact present, must prevent publication (Task 1).
4. An untracked, stale or missing generated binding must still fail the Linux check (Task 2).
5. A clean runner must build the frontend before using the CI hook override, and a Windows release build must exclude the E2E debug overlay (Task 2).

---

## File map

| File                             | Responsibility                                                            |
| -------------------------------- | ------------------------------------------------------------------------- |
| `.github/workflows/ci.yml`       | Event routing, shared checks, platform builds, smoke jobs and publication |
| `docs/releases.md`               | CI entry points, artifact and release procedures                          |
| `docs/testing.md`                | Check and package smoke procedures                                        |
| `app/e2e/specs/main.e2e.ts`      | Built-app behavior on Linux and Windows                                   |
| `.github/scripts/smoke-linux.py` | Linux artifact and native desktop checks                                  |

Use the existing test scripts and disposable fixtures to verify the workflow
changes. Keep temporary YAML assertions and release inputs outside the tracked
tree. Run workflow lint with `mise x aqua:rhysd/actionlint@1.7.12 -- actionlint .github/workflows/ci.yml`.

### Task 1 – Use one version reader and verify publication guards

**Files:** Modify `.github/workflows/ci.yml`. Test with
`.github/scripts/test-changelog-scripts.sh` and temporary release fixtures.

**Interfaces:** `.github/scripts/workspace-version.sh [Cargo.toml]` prints the
workspace version. `.github/scripts/changelog-section.sh VERSION [CHANGELOG.md]`
prints one nonempty section. The release step consumes `TAG`, `VERSION`,
`RUNNER_TEMP/release-notes.md` and exactly these app files from `dist/`.

| Artifact                    | Files, with `V` standing for the workspace version             |
| --------------------------- | -------------------------------------------------------------- |
| `rs-timelog-ubuntu-22.04`   | `rs-timelog_V_amd64.deb`, `rs-timelog_V_amd64.AppImage`        |
| `rs-timelog-windows-latest` | `rs-timelog_V_x64-setup.exe`, `rs-timelog_V_x64-portable.exe`  |
| `rs-timelog-macos-latest`   | `rs-timelog_V_universal.dmg`, `rs-timelog_V_universal.app.zip` |

- [ ] **1. Capture the guard regression.** Inspect the `release.if` expression.
      Require both `github.event_name == 'push'` and
      `startsWith(github.ref, 'refs/tags/v')`. On the starting revision the first
      predicate is absent. Leave the default upstream success condition intact.
- [ ] **2. Unify version reads.** In the bundle and publication steps use
      `.github/scripts/workspace-version.sh` instead of Cargo metadata and jq.
      Keep the existing changelog caller and package naming with `VERSION`.
      Remove the release job's Rust tool setup since it no longer reads Cargo
      metadata. Keep it where the compatibility check builds the CLI.
- [ ] **3. Gate publication on the event and files.** Add the push predicate
      from step 1. Preserve exact tag/version comparison, notes extraction,
      the six-file allowlist, `--verify-tag` and conditional `--prerelease`.
      Set the artifact download pattern to
      `rs-timelog-{ubuntu-22.04,windows-latest,macos-latest}`.
- [ ] **4. Exercise the actual release step bodies offline.** Extract the Bash
      `run` blocks for tag validation, notes extraction and release creation
      from the YAML. Run them with `bash -eo pipefail` in a temporary directory
      with the two repository scripts, synthetic inputs and a `gh` stub first in
      `PATH` that captures arguments. Use the actions' declared environment
      variables and source no real GitHub credentials. Verify the following outcomes.

  | Fixture                                               | Expected result                                                                      |
  | ----------------------------------------------------- | ------------------------------------------------------------------------------------ |
  | Version `0.1.0-rc.2`, tag `v0.1.0-rc.1`               | Tag step fails before `gh`                                                           |
  | Matching tag, absent or blank changelog section       | Notes step fails before `gh`                                                         |
  | Five expected files plus a CLI archive                | File validation fails before `gh`                                                    |
  | All six files for `0.1.0-rc.2` and a matching section | One stub invocation with `--verify-tag`, `--prerelease`, the notes and six app paths |
  | All six files for `0.1.0` and a matching section      | Same invocation with the stable tag and without `--prerelease`                       |

  Repeat step 1. Run `.github/scripts/test-changelog-scripts.sh` and workflow
  lint. Expect success and no lint diagnostics.

- [ ] **5. Commit** the workflow change by path with
      `ci: unify version reads and guard tag publication`.

### Task 2 – Run native checks and builds per platform

**Files:** Modify `.github/workflows/ci.yml`, `docs/releases.md`, `docs/testing.md`.

**Interfaces:** Consumes Task 1's version reader, app artifact names and
publication guard. Produces `linux`, `windows`, `macos` and
`linux-package-smoke` jobs. Keep the `frontend`, `changelog` and `gtimelog-compat`
shared checks. The `macos` job supports both automatic and manual runs.

- [ ] **1. Check the target graph against the current workflow.** In a
      temporary script, parse the YAML with a loader that keeps `on` as a
      string key, such as PyYAML's `BaseLoader`. Expect these assertions to
      fail against the initial version.

  ```python
  shared = {"frontend", "changelog", "gtimelog-compat"}
  assert "workflow_dispatch" in workflow["on"]
  assert set(jobs["linux"]["needs"]) == set(jobs["windows"]["needs"]) == shared
  assert jobs["linux-package-smoke"]["needs"] == "linux"
  assert not jobs["macos"].get("needs")
  assert set(jobs["release"]["needs"]) == shared | {
      "linux", "windows", "macos", "linux-package-smoke"
  }
  ```

  Compare the event conditions against the four rows in the design. In
  particular, the extra skipped jobs on a manual run must include `release`
  even on a tag, and a skipped macOS job must have no PR dependants.

- [ ] **2. Wire events and dependencies.** Add `workflow_dispatch` to
      `.github/workflows/ci.yml`. Skip all three shared checks on dispatch.
      Let their required success skip Linux and Windows on dispatch, and
      require Linux's success for its smoke job. Run macOS on push and
      dispatch only. Use the direct dependencies checked in step 1.
      Keep the existing filters, concurrency groups and permissions.
- [ ] **3. Assemble the desktop jobs.** Move system setup, the tool and npm
      caches, `mise run setup`, `mise run build:frontend` and
      `mise run --skip-deps check:rust` into each desktop job once.
      Retain Linux binding regeneration and the scoped `git status --porcelain
--untracked-files=all -- app/src/bindings` check. Activate the locked
      `e2e` profile for Linux and Windows, preserve Windows driver version
      matching and use Linux's D-Bus/Xvfb wrapper. Keep macOS native Rust and
      both rustup targets for its Universal build. Size the three desktop jobs
      for cold Rust, E2E where applicable, and release builds in one allocation.
- [ ] **4. Separate the debug and release builds while reusing frontend output.**
      From `app`, append `--config '{"build":{"beforeBuildCommand":null}}'` to
      each CI `tauri build` argument list before the Cargo `-- --locked` separator.
      Supply `--debug --no-bundle --config e2e/tauri.e2e.json` only for the E2E
      build. Keep the production bundle targets, AppRun verification and Debian
      rewrite, Windows NSIS and the macOS universal target with DMG and app bundling.
      Leave the Tauri base configuration and local build procedures intact.
      [Tauri 2.13.0 configuration merge](https://github.com/tauri-apps/tauri/blob/9379ff12ec0d87b969bb3e845acc5e34f19f5b31/crates/tauri-cli/src/helpers/config.rs#L144-L173)
- [ ] **5. Move artifact upload and smoke steps.** Upload each desktop
      package pair from Task 1 before native smoke checks. Keep separate CLI
      artifacts, including the Linux executable archive, Windows static CRT
      link and macOS universal CLI. The exact artifact names are
      `rs-timelog-cli-ubuntu-22.04`, `rs-timelog-cli-windows-latest` and
      `rs-timelog-cli-macos-latest`. Keep the Windows and macOS smoke calls in
      their desktop jobs and the Linux smoke calls on a fresh `ubuntu-22.04`
      runner after downloading the Linux desktop artifact. Keep all four Linux
      smoke modes, including first start before the gtimelog schema is installed.
- [ ] **6. Check binding failure modes locally.** In a disposable checkout
      run the exact scoped check from the Linux job against a clean set of
      generated bindings. Require success. Separately add an untracked
      `app/src/bindings/Unexpected.ts`, alter a tracked binding, and remove a
      tracked binding. Restore the fixture between cases and require a nonzero
      exit for each. Check the regeneration run leaves the scoped status empty.
- [ ] **7. Check CI routing, frontend reuse and native outcomes.** Rerun
      step 1 and workflow lint. In a clean Linux build run `mise run setup`
      and `mise run build:frontend`, then build the E2E and production
      variants with the exact workflow arguments from `app`. Expect one
      frontend build, embedded UI in both variants, and no frontend hook during
      either Tauri command. The Windows job log must show the debug overlay only
      on the E2E command. Run `mise run check` and `mise -E e2e,devcontainer lock --check`.
      Run `mise exec -- cargo build --locked -p timelog-cli` and
      `tests/compat/run.sh "${CARGO_TARGET_DIR:-target}/debug/rs-timelog-cli"`.
      Expect all comparisons and checks to pass without warnings. Check Linux
      and Windows artifacts and smoke logs on the PR run when available.
      Check automatic macOS on main and run `gh workflow run ci.yml --ref <branch>`
      after the dispatch trigger reaches the default branch. Confirm manual runs
      use one macOS runner and provide the two Universal app files and CLI.
      Record unavailable runner or desktop evidence explicitly.
- [ ] **8. Update the guides.** In releases, describe the trigger matrix,
      tag-only publication and the manual macOS branch selection and default-branch
      prerequisite. Explain the fork PR case. In testing, describe the platform
      jobs and how to find and interpret smoke results, keeping the fresh Linux
      installation prerequisites. Verify links and artifact names.
- [ ] **9. Commit** the workflow and both guides by path with
      `ci: isolate macOS and consolidate native platform jobs`.

### Task 3 – Trim test overlap and verify the retained outcomes

**Files:** Modify `app/e2e/specs/main.e2e.ts`, `.github/scripts/smoke-linux.py`,
`docs/testing.md`.

**Interfaces:** Consumes Task 2's native jobs and test entry points. Keep
`npm run e2e`, all four `smoke-linux.sh` modes and the exact behavior
checked by the remaining assertions.

- [ ] **1. Remove two redundant E2E assertions.** Retain the suite's initial
      synthetic-log safety assertions and remove `shows_the_entries_of_today`.
      Remove only the grouped-week scenario's final `from outside` assertion.
      Keep the dedicated external-change scenario, grouped-week search and
      report assertions, and the settings scenario's EN/DE previews,
      unchanged-original-log assertion and restart checks.
- [ ] **2. Simplify the AppImage report export check.** Keep the signature
      `verify_reports(execute, click, choose)`. Exercise one English report
      containing the seeded `Project: Review` entry. Require clipboard bytes
      and the new UTF-8 file bytes to equal the preview, and verify the source
      log still has identical bytes. Remove the German settings switch and the
      repeated report-content assertions. Keep GSettings, host editor and all
      other native assertions in the existing smoke modes.
- [ ] **3. Verify E2E and package smoke.** Run
      `mise -C app -E e2e exec -- npm run tauri build -- --debug --no-bundle --config e2e/tauri.e2e.json -- --locked`
      and `mise -C app -E e2e exec -- dbus-run-session -- xvfb-run -a npm run e2e`
      on Linux. Expect all ten remaining E2E scenarios to pass. Use the
      [package smoke commands](../../testing.md#package-smoke-tests) on disposable
      runners. Require the Xfce AppImage run to check GSettings, Mousepad,
      clipboard, the native save dialog and the unchanged log. Keep the other
      three Linux smoke results and native Windows results in the verification
      record. Run `mise run check:frontend` and verify the Python syntax with
      `python3 -c 'import ast; ast.parse(open(".github/scripts/smoke-linux.py").read())'`.
- [ ] **4. Update the testing guide** to describe the single real AppImage
      report export and the bilingual E2E previews.
- [ ] **5. Commit** the two test files and guide by path with
      `test: remove overlapping desktop assertions`.

At handoff, check the branch diff and documentation links. Report hosted,
local and unavailable evidence explicitly, including skipped native smoke
assertions and the first default-branch dispatch if still pending. Follow
the [build cache cleanup](../../development.md#build-cache-cleanup) after
the final build and test commands.
