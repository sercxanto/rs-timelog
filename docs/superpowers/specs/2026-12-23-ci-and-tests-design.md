# CI and tests consolidation

Package 7 of the [consolidation roadmap](2026-12-20-consolidation-roadmap.md).
This design amends the macOS trigger in [version 1, section 11](2026-11-26-rs-timelog-design.md#11-pakete-ci-und-releases).
The test and package commitments in sections 10 and 11 otherwise apply.

## Purpose

Make Linux and Windows checks and installable test builds available even when
GitHub has no macOS runner. Reduce repeat setup, builds and assertions before
the first official release. Preserve the application behavior, its package
formats and the checks that protect the log and gtimelog compatibility.

Today the package matrix waits for every Rust and E2E matrix member. Linux
package smoke tests then wait for every package matrix member. macOS consumes
two runner allocations per run. Linux and Windows repeat checkout, tools,
dependencies and frontend builds across Rust checks, E2E and bundling.
The workflow also uses three calls to two different version readers. The
Linux AppImage smoke test checks report content in both languages in addition
to the WebDriver tests that already check those previews.

## Approaches

- **Run macOS on request for PRs, and automatically on main and tags
  (owner's choice).** Keep one independent macOS job for Rust checks and
  packaging. This reduces routine demand for the scarce runners and gives
  the owner a way to request a build before merging a macOS-sensitive change.
- **Start an independent macOS check for every PR.** Linux and Windows could
  finish while the macOS check waits. Every PR would still add to the queue.

The owner kept Linux and Windows test packages on PRs because they support
pre-merge acceptance. Moving builds to main and tags would save work and
delay the first opportunity to install and try a change. The owner also
kept the native checks on each package build and chose to cut duplicate
assertions. Running deeper smoke tests only after merge would delay feedback
on desktop integration.

## Triggers and release rules

| Event                                                        | Shared checks, Linux and Windows | macOS | Publish                         |
| ------------------------------------------------------------ | -------------------------------- | ----- | ------------------------------- |
| Pull request with a non-documentation change                 | Run                              | Skip  | No                              |
| Push to main with a non-documentation change                 | Run                              | Run   | No                              |
| Push of a `v*` tag                                           | Run                              | Run   | After all required jobs succeed |
| Manual run from the Actions page on a selected branch or tag | Skip                             | Run   | No                              |

Keep the existing documentation-only exclusions for PR and main runs, tag
cache bypass, and concurrency semantics for PRs, main and tags. A manual run
checks the selected ref in this repository and reports its own result in
Actions. It is optional for merging and uses only one macOS runner. A fork PR
runs the shared, Linux and Windows jobs as usual. To request a macOS run for
fork code, a maintainer must select a branch in this repository containing the
reviewed commit. A missing runner, a cancelled run and a failed check remain
visible as such. Preserve explicit warnings when the runner lacks a graphical
session or Accessibility access and a native assertion cannot run. Keep the
existing conditional Windows taskbar check and warning.

Continue to publish only on a push of a `v*` tag matching the workspace
version. Require successful shared checks, all three desktop build jobs and
Linux package smoke tests. Use the exact nonempty changelog section for the
version and the same six expected app files from the same run. Keep the CLI
artifacts available separately. Retain the prerelease flag for a SemVer
prerelease, `--verify-tag`, a write token scoped to the publication job, and
the policy of never reusing a pushed tag. Development verification must use
local or simulated release inputs and ordinary CI events.

## CI structure

Use the existing workflow with explicit Linux, Windows and macOS jobs so the
Linux package smoke job can depend on the Linux build alone. The shared jobs
cover the frontend checks, tool-lock validation, changelog and gtimelog
compatibility. Linux and Windows package builds wait for those shared checks
and their own platform's Rust and E2E checks. macOS has no incoming job
dependencies, and no check or package job on another platform depends on it.
Keep the fresh Ubuntu 22.04 runner for installing and smoke-testing the
Linux packages. Ubuntu 22.04 also remains the Linux package baseline.

Set up the locked tools and frontend dependencies once per desktop job. Build
the embedded frontend once and use that output for Rust checks and both Tauri
builds where applicable. Suppress the frontend build hook only in those CI
invocations. Keep the debug E2E overlay and application separate from the
release build, including the Windows WebView2 debug configuration. Keep the
committed binding check on Linux, removing old generated files before tests
and failing for changed, missing or untracked bindings. Preserve the local
mise entry points and the tool and package version pins.

Use the existing workspace version script as the common reader for changelog
checks, desktop and CLI packaging, and release validation. Use explicit
release filenames and preserve the current artifact names, archives,
architectures and signatures. Keep an installable desktop artifact available
for diagnosis when a later smoke check fails, while retaining the failing
check as a publication blocker. Keep the Debian prerelease rewrite
([OP-028](../../open-points.md#deferred-improvements)) and the verified AppImage
launcher until there is evidence that the underlying packaging problems have
been resolved. Keep action SHA pins with version comments, least-privilege
permissions, locked Cargo commands and time limits sized for cold builds.

## Test cleanup

- Leave compatibility fixtures and harness behavior intact, including the
  pinned clean-room reference, empty reporting periods, time corrections and
  appending checks. Preserve Rust and Vitest coverage of the file rules and
  business behavior.
- Keep the Linux and Windows E2E scenarios covering entry, completion,
  external updates, navigation, settings recovery and persistence. Remove
  the repeated startup assertion already enforced by the suite setup and
  the grouped-week scenario's dependency on text written by the previous
  external-change test. Keep synthetic fixtures, settings protection and
  separate platform driver prerequisites.
- Keep native package assertions for launch and rendering, editor hand-off,
  desktop window behavior, AppImage first start, real GSettings import,
  clipboard, native save and day rollover, and macOS archive structure and
  ad-hoc signatures. Exercise the real clipboard and native save once using
  the English report. Compare both exported results byte for byte with the
  preview and keep the unchanged-log assertion. Leave the existing E2E
  assertions for English and German report content in place.

## Verification and builder decisions

Use the repository's existing toolchain and avoid a new CI framework, a
self-hosted runner or additional product hooks. Exact step factoring,
cache configuration and finite job limits are implementation choices.
Update the testing and release guides along with workflow references. Explain
how to select the PR branch for a manual macOS run, where to find its result,
and that GitHub first requires the dispatch trigger on the default branch.

Verify the trigger and dependency graph, version and release guards, binding
drift detection, isolation, native artifact inventory and the retained
test outcomes. Verify local and hosted Linux and Windows checks as available.
Record macOS artifacts and native test evidence when a runner executes the
jobs. A late or unavailable runner leaves its checks pending or unverified.
Verify the manual path when the default-branch prerequisite is met, and do
not push a test release tag. The active rules reported by GitHub for `main`
protect it against deletion and non-fast-forward pushes. They do not require
CI check names. Recheck if the rules change during implementation. Preserve
the documentation-only skip policy and leave repository settings to the owner.
