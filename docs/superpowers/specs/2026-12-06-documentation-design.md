# Documentation structure and screenshots

Date: 2026-12-06

Status: approved by the owner on 2026-12-06, including the document structure
and real application screenshots. The independent builder check found no
important questions left.

## Intent

The owner wants to use rs-timelog personally before pursuing a wider release.
The documentation should describe the current application, make its benefits easy
to understand, and remain useful to agents maintaining it. The README currently
has 548 lines, CONTRIBUTING has 388, and the 212-line open-points document mixes
unresolved work with obsolete findings and historical acceptance records.

## Goals and boundaries

- Make the README a concise, inviting introduction for users, with a practical
  first-entry example and a real screenshot.
- Keep CONTRIBUTING a reliable entry point for agents and human contributors.
  Critical rules remain directly visible; specialist procedures have explicit
  reading and execution triggers.
- Preserve useful instructions while giving each subject one maintained home.
- Reconcile open points against the code, configuration and available evidence.
  Preserve important acceptance evidence separately.
- Add genuine screenshots of the current application with synthetic data.
- Keep all new and rewritten documentation in English.

This changes documentation and adds screenshot assets. It does not change app
behavior, dependencies, packaging, CI, versions, tags or releases. It does not
resolve the bugs discovered while checking documentation or add a documentation
site. Existing design documents and plans retain their historical and binding
status; their explicit amendments still apply.

Failure would mean hiding data-safety rules behind optional links, losing useful
instructions or acceptance evidence, presenting unverified checks as passed,
exposing personal data, or describing planned features as available.

## Approaches

1. **Shorten the existing files, with minimal extraction.** This involves fewer
   moves, but retains long documents mixing introductory and reference material.
2. **Organize by reader task, with concise entry points. Selected by the owner.**
   This gives users a short introduction and lets contributors read specialist
   instructions when relevant. It requires repairing links and maintaining clear
   ownership of each topic.

Use plain repository Markdown and PNG images. Additional documentation software
would add maintenance without helping this personal-use stage.

## Document ownership

| File                         | Maintained content                                                                                                                                                                                                                                  |
| ---------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `README.md`                  | Purpose, main benefits, genuine main-window screenshot, brief entry example, honest development status, installation entry point, guide links and license. Aim for 100–150 lines; clarity takes precedence over a hard limit.                       |
| `docs/installation.md`       | Current ways to obtain test builds, package names, platform installation, unsigned-package guidance, AppImage integration and installation troubleshooting. Describe a release download only if a release actually exists.                          |
| `docs/usage.md`              | First-start walkthrough, entries, corrections, suggestions, navigation, search, footer, reports, gtimelog behavior differences and relevant operational limitations. Include a report screenshot.                                                   |
| `docs/settings.md`           | Settings dialog, desktop controls and autostart, log/configuration paths, gtimelog import details, TOML reference and invalid-settings recovery. Usage links here for path-resolution details.                                                      |
| `docs/cli.md`                | CLI acquisition, platform commands, comparison with gtimelog, totals, append examples and CLI limitations.                                                                                                                                          |
| `CONTRIBUTING.md`            | Project authority and design references, ground rules, every log-file invariant, concise architecture map, standard setup/build/check commands, required-check policy and task-specific links. Aim for about 100–150 lines without weakening rules. |
| `docs/development.md`        | Native/container setup, isolated app startup, generated bindings, dependency/tool updates and cache cleanup.                                                                                                                                        |
| `docs/testing.md`            | Detailed lint/test commands, compatibility, E2E, package smoke checks and Windows cross-compilation checks, with platform prerequisites and safety constraints.                                                                                     |
| `docs/releases.md`           | CI behavior, package-build commands, artifact conventions, versioning and the release procedure. Link installation's canonical package-file table rather than duplicating it.                                                                       |
| `docs/open-points.md`        | Only outstanding bugs, unverified checks and deferred improvements, with stable item identifiers, impact, completion criteria and evidence/source when useful.                                                                                      |
| `docs/history/acceptance.md` | Concise dated acceptance records and important evidence links, clearly scoped to the tested commits, platforms and intentionally omitted checks.                                                                                                    |

No additional index page is needed: README and CONTRIBUTING provide navigation.
Preserve AGENTS.md and CLAUDE.md as short pointers to CONTRIBUTING. Repair relative
paths, heading anchors and current-document references when content moves. Update
live links in repository configuration or comments if they would otherwise break;
historical plans/specs may receive link repairs but no substantive rewriting.

## Contributor instructions

CONTRIBUTING must retain append-only and fresh-read rules, ambiguity safeguards,
encoding/line-ending handling, diagnostics, Rust/UI separation and clean-room
requirements. It must state which specialist guide is required for each task:

- Parsing, totals, corrections or appending: run the compatibility checks in testing.
- DTO changes: follow binding regeneration in development.
- Toolchain/dependency updates: follow lock/pin updates in development; retain the
  Tauri Rust/npm minor-version matching requirement.
- Desktop/E2E changes: read the platform prerequisites and isolation requirements
  in testing before running those checks.
- Package or release changes: read releases and the relevant package smoke checks.
- Feature completion: retain the existing build-cache cleanup requirement and link
  the detailed procedure in development.

Specialist files carry their own prerequisites, warnings and working-directory
information. A short entry file must not make an important obligation optional.

## Reconcile open points

Check each existing entry rather than moving the list unchanged. Remove resolved
items only when supported by code, configuration or recorded acceptance. In
particular, action SHA pinning is merged in PR #12; old stage/PR status statements
need correction; the old glib advisory and npm critical finding need comparison
with the current lockfiles and dated audit evidence.

Do not treat lack of a current finding as a complete security audit. An unverified
behavior stays unverified. If evidence is insufficient, keep a clearly described
verification task with a concrete completion criterion. Do not retain stale audit
counts as permanent current facts or present previously skipped checks as passed.

Move durable user-facing limitations into the relevant guide. An unresolved defect
may also stay in open points, linking to its user-facing explanation. Move accepted
historical checks and their source links into acceptance history. Preserve explicit
project choices as choices rather than rediscovering them as bugs. For personal
use, distinguish outstanding publication work from problems affecting daily use.

CONTRIBUTING will require checking relevant open items when planning work and
updating/removing affected entries when implementation or verification changes
their status. This documents upkeep without introducing scheduled automation.

## Screenshots

Builder proposal: two PNGs under `docs/images/`, in English to match the prose:
`main-window.png` in README and `report.png` in usage. Capture the actual Tauri app
on the available Linux desktop, with a caption identifying the platform. Show a
readable chronological day containing ordinary activities, categories and a break;
the report must use the same sample log. Alt text explains what each image shows.

Use a private temporary profile and D-Bus session to keep the log, settings,
window state and running instance separate from the owner's. Sample activities
and names must be invented, with no personal paths, real logs or desktop clutter
visible. Use a fixed sample period and explicit English settings; avoid a live
timer dominating the image. Native window capture or the existing Linux WebDriver
toolchain are appropriate. Browser mocks and generated illustrations are not
substitutes for application screenshots.

Record a concise refresh recipe, sample log/settings and the captured app commit
in development so screenshots can be refreshed after visible UI changes. Choose
capture dimensions and sample details during implementation. Do not add a CI
screenshot pipeline. If native capture is unavailable, report the actual obstacle
and leave the screenshot task explicit instead of shipping placeholders.

## Validation and handoff

- Compare the original section inventory with the new files to ensure useful
  instructions, constraints and acceptance evidence have a destination.
- Check local Markdown links, fragments and image references, including incoming
  references from other repository files.
- Check factual statements against source/configuration and available CI evidence.
  Only rerun checks needed to resolve an uncertain claim; do not imply that old
  package acceptance validates a newer build.
- Inspect both screenshots visually at their rendered size for legibility,
  consistency with the documented UI, and absence of personal data.
- Run `git diff --check` and appropriate existing Markdown formatting checks.
  If a build is needed for capture, follow existing build verification and cache
  cleanup requirements. A documentation-only restructure does not require adding
  product tests or rerunning the whole application test matrix.

After approval, write an implementation plan covering content migration,
open-point reconciliation, native screenshot capture, link repair and validation.
