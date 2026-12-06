# Documentation and Screenshots Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace long entry documents and stale open points with focused, current
guides and two real application screenshots, supporting the owner's personal use.

**Architecture:** README introduces the application and routes users to four
guides. CONTRIBUTING retains binding rules and routes contributors to three
specialist guides. Outstanding work and historical acceptance have separate homes;
screenshots use a private Linux app instance with synthetic data.

**Tech Stack:** Repository Markdown, PNG, existing Tauri/React app, mise,
Linux WebDriver through the installed tauri-driver/WebKitWebDriver tools.

**Spec:** [Approved documentation design](../specs/2026-12-06-documentation-design.md).

## Global Constraints

- Keep all new and rewritten documentation in English.
- Use plain repository Markdown and PNG images.
- Do not change app behavior, dependencies, packaging, CI, versions, tags or releases.
- Preserve every log-file invariant and the clean-room and Rust/UI rules directly in CONTRIBUTING.
- Preserve AGENTS.md and CLAUDE.md as short pointers to CONTRIBUTING.
- Aim for 100–150 lines in README and CONTRIBUTING, without sacrificing clarity or obligations.
- Capture the actual Tauri app, using synthetic data, a private temporary profile and D-Bus session.
- Do not add product tests, dependencies or a CI screenshot pipeline for this documentation work.
- Scope acceptance evidence to the tested platform and commit; unverified checks remain unverified.

## Review Focus

1. Old deep links: moved sections must remain reachable through repaired incoming links (Tasks 1, 2, 5).
2. Agent obligations: shortening CONTRIBUTING must retain safety rules and conditional check requirements (Tasks 2, 5).
3. Ambiguous old findings: unsupported resolutions must stay explicit verification tasks (Tasks 3, 5).
4. Real user files or running instances: screenshot capture must use isolated files and a private bus (Task 4).
5. Misleading screenshots: both images must show the current app, matching sample data and readable text (Tasks 4, 5).

## Files and ownership

- Modify `README.md`; create `docs/installation.md`, `docs/usage.md`,
  `docs/settings.md`, `docs/cli.md` (user documentation).
- Modify `CONTRIBUTING.md`; create `docs/development.md`, `docs/testing.md`,
  `docs/releases.md` (contributor documentation).
- Rewrite `docs/open-points.md`; create `docs/history/acceptance.md` (current work and evidence).
- Create `docs/images/main-window.png`, `docs/images/report.png`,
  `docs/examples/screenshot-timelog.txt`, `docs/examples/screenshot-settings.toml`.
- Repair affected incoming links in repository Markdown, and documentation URLs
  in configuration/comments only where relocation makes them stale.
- Do not substantively rewrite historical specifications or plans.

## Task 1: Restructure user documentation

**Files:** README and the four user guides listed above; affected incoming links.

**Interfaces:** Consumes the current README as the content inventory. Produces
canonical guides with stable headings; `docs/installation.md#packages` owns the
desktop package-file table, `docs/usage.md#time-corrections` owns correction rules,
and `docs/settings.md#log-file-location` owns path-resolution details.

- [ ] Save an inventory of every original README heading and its destination in
      a temporary working note. Include installation warnings, invalid-settings
      safeguards, correction fallbacks and limitations, not just ordinary usage.
- [ ] Create installation, usage, settings and CLI guides using the approved
      ownership table. Cross-link detailed path/import rules from the short first-start
      walkthrough. Keep the distinction between desktop packages and the separate CLI.
- [ ] Rewrite README around the value of post-activity entry, text-file ownership,
      gtimelog compatibility, autocomplete, views/reports and supported platforms.
      Include a small typed-entry example, honest development status, installation
      entry point, guide navigation and license. Omit development-stage history.
- [ ] Repair incoming links to moved README headings as part of this migration;
      search tracked text with `rg -n 'README\.md|#time-corrections|#known-limitations'`.
      Do not add image links until Task 4 has produced the files.
- [ ] Compare the new content with the inventory. Check settings defaults and
      supported operations against `crates/timelog-core/src/settings.rs`, the app's
      locale/component files and `.github/workflows/ci.yml`. Verify that no available
      release is claimed without checking actual release availability.
- [ ] Run `git diff --check`; confirm all links introduced by this task resolve.
      Commit the complete user-guide migration with a Conventional Commit message.

## Task 2: Restructure contributor instructions

**Files:** CONTRIBUTING and the three contributor guides listed above; incoming links.

**Interfaces:** Consumes the current CONTRIBUTING inventory and Task 1's canonical
package table. Produces task-specific procedures with prerequisites and explicit
read/run triggers in CONTRIBUTING.

- [ ] Inventory the original contributor rules and commands in a temporary note.
      Distinguish unconditional obligations from platform/task-specific procedures.
- [ ] Create development, testing and releases guides. Preserve working directories,
      mise commands, lock updates, binding regeneration, Windows CI-only E2E restrictions,
      isolated startup, session-bus requirements, package smoke prerequisites and cache
      cleanup details. Releases links to installation's package table.
- [ ] Rewrite CONTRIBUTING to retain authority/design references, all ground rules,
      all log-file rules, the concise architecture map, standard setup/build/check
      commands and required-check policy. Include relevant current design amendments.
- [ ] Add explicit task-to-guide instructions for compatibility tests, DTO changes,
      dependency/tool pins, desktop/E2E work, packaging/releases and feature-completion
      cleanup. Retain Tauri Rust/npm minor-version matching as a visible requirement.
- [ ] Repair incoming links to moved CONTRIBUTING sections, including references in
      active repository files. Preserve AGENTS.md and CLAUDE.md as existing pointers.
- [ ] Compare every original rule against its retained text or required procedure.
      Check all documented command names against mise/package scripts and CI. Run
      `git diff --check`, then commit the contributor-guide migration.

## Task 3: Reconcile outstanding work and acceptance evidence

**Files:** `docs/open-points.md`, `docs/history/acceptance.md`, relevant guide limitations.

**Interfaces:** Consumes all original open-point entries, Git history, current
source/lockfiles and available CI/owner evidence. Produces only outstanding items
in open points, dated acceptance in history, and linked user-facing limitations.

- [ ] Classify every original item as resolved, outstanding, unverified, accepted
      limitation or historical evidence. Record the supporting source while working;
      a task is not resolved solely because its wording is old.
- [ ] Check the merged action pins, stage/PR status, current glib version against
      the cited advisory, and current npm audit results. Use the connected GitHub tools
      for current release/CI/PR facts. Run a focused check only if a claim requires it;
      do not preserve old audit counts as assertions about the current dependency tree.
- [ ] Create concise dated history records preserving real-log compatibility and
      stage/package acceptance links, tested commits, platform limits and skipped tests.
- [ ] Rewrite open points under Bugs, Unverified checks and Deferred improvements.
      Give each item a stable `OP-001`-style identifier, impact, completion criterion
      and evidence link/source when useful. Mark publication-only work separately from
      daily-use issues. Group closely related findings without losing their criteria.
- [ ] Place durable limitations in the relevant user guide, linking there from any
      remaining defect. Keep deliberate choices as choices rather than false bugs.
      Add the planning/completion upkeep instruction to CONTRIBUTING.
- [ ] Trace every old item to its disposition and confirm that skipped native checks
      were not promoted to passed. Run `git diff --check`, then commit this reconciliation.

## Task 4: Capture and document actual application screenshots

**Files:** The two PNGs and two sample files listed above; README, usage and development.

**Interfaces:** Consumes the current app, installed Linux WebDriver tooling and
Task 2's build/isolation instructions. Produces English screenshots with the same
sample log, descriptive alt text, Linux captions and a refresh recipe with provenance.

- [ ] Add an invented fixed sample day (for example 2026-12-04) containing arrival,
      categorized work, a `Coffee **` break and Mail. Add a settings template selecting
      English, chronological view, plain/categorized reporting and disabled autostart
      and close-to-tray. Use a placeholder log path, substituted only into a temporary copy.
- [ ] Build the current native app if no verified current build exists. Use the
      existing E2E overlay and locked commands from testing; resolve tool paths before
      giving the application its temporary HOME/XDG directories.
- [ ] Launch the driver and app under a private D-Bus and Xvfb session, with temporary
      settings pointing only at the copied sample log. Use free ports and fail if a
      driver already occupies them. Follow existing E2E isolation safeguards without
      running the unrelated test suite against the screenshot sample.
- [ ] Through the real UI select the sample day and chronological view. Verify the
      heading and expected sample rows, wait for the UI to settle, and capture the
      window using WebDriver screenshot support. Open Reports, verify its period and
      sample text, and capture the report. Choose readable dimensions; do not capture
      unrelated desktop content or personal paths. Keep temporary capture helpers outside
      tracked product/test files.
- [ ] Use `view_image` to inspect both actual PNGs. Check activity text, durations,
      matching dates, absence of loading/errors and readable rendering. Hash the temporary
      sample log before and after capture and verify it was not changed by the session.
- [ ] Insert the image links, alt text and Linux captions into README and usage.
      Document exact refresh commands, sample inputs, window settings and captured app
      commit in development. The recipe must be reproducible with the existing tooling.
- [ ] Stop only the processes started for capture and remove the temporary profile.
      If a build ran, perform the required cache cleanup once after the final build/check
      activity and record its result. If capture is blocked, report the actual obstacle;
      do not substitute mocks, generated art or broken image links.
- [ ] Check image references and `git diff --check`; commit screenshots and their recipe.

## Task 5: Validate the complete documentation migration

**Files:** All changed documentation/assets and any remaining stale incoming links.

**Interfaces:** Consumes Tasks 1–4. Produces a coherent documented current state,
reviewable diff and an evidence-based handoff.

- [ ] Implement a temporary local Markdown link/fragment check outside the repository
      (no new dependency): resolve relative paths from each source file, decode URL
      fragments, recognize GitHub heading slugs including duplicates, skip fenced code
      examples/external URLs, and include image references. Run it over tracked Markdown;
      distinguish pre-existing historical issues from new regressions and fix affected links.
- [ ] Run the installed Prettier against changed Markdown only, using the existing
      app configuration: `mise -C app exec -- npx --no-install prettier --config .prettierrc --check <paths-relative-to-app>`.
      Format only the changed documents if needed. Do not introduce a formatter
      dependency or mass-format unrelated files.
- [ ] Recheck the two source inventories, every contributor invariant, file ownership,
      current/unverified status distinctions, image captions and screenshot provenance.
      Read README as a prospective user and CONTRIBUTING as an agent starting a task.
- [ ] Run `git diff --check`, inspect the final branch diff and worktree status, and
      confirm no app/config/dependency changes escaped the documentation scope.
- [ ] Obtain an independent whole-branch review using the agreed execution workflow;
      resolve supported findings and repeat only affected checks. Commit any final fixes.
- [ ] Report the new entry points, approximate entry-file sizes, screenshot locations,
      validation results and any remaining capture/check limitations. Do not push, merge,
      tag or publish as part of this documentation task.

## Self-review

The five tasks cover every section of the approved design. Task 1 owns user content,
Task 2 owns mandatory agent instructions, Task 3 owns evidence/status reconciliation,
Task 4 owns real screenshots and refreshability, and Task 5 checks the migration as
a whole. Verification uses content inventories, targeted source/evidence checks,
link checks and visual inspection rather than product tests that mirror prose.

Recommended execution: native implementation in this session, then an independent
whole-branch review. The tasks share many links and editorial decisions, so keeping
one implementer avoids repeated context loading and conflicting edits.
