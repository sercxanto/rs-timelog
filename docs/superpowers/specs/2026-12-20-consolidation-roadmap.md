# Consolidation before the first release

The goal is to make rs-timelog easier to maintain while keeping its features.
This roadmap records the approved consolidation decisions. The [version 1 design](2026-11-26-rs-timelog-design.md)
and [log file rules](../../../CONTRIBUTING.md#rules-for-the-log-file) remain in force.
Each package documents any changes to those commitments in its own design.

## Approaches

A purely internal cleanup would remove redundant code but leave complicated
recovery rules in place. A broader product review would reopen the feature set.
We chose internal cleanup plus targeted changes to behavior where a simpler
rule can safely replace special cases.

Prefer one way to do each job. Explain what complexity disappears and which
user-visible behavior changes. Keep tests for real outcomes, including data
protection and gtimelog compatibility. Retire tests for deliberately removed
behavior alongside the code.

## Order of work

Each package gets its own design, implementation plan, checks and pull request.
Keep the application releasable after each merge. Revisit the next package
against the code as it stands then.

1. **Settings** — simplify validation, loading, saving and conflict detection.
2. **Login startup** — let the operating system own the setting and review the platform code.
3. **Rust and frontend interface** — review redundant responses, types and error messages.
4. **File watching and cache** — review when the app reads the log and updates the display.
5. **Frontend** — simplify component state and event handling.
6. **Development environment** — review the dev container, toolchain and optional agent skills.
7. **CI and tests** — review overlapping checks, builds and release procedures.

## Package decisions

### 1. Settings

- At startup, a missing settings file starts first-run setup. Invalid or
  unreadable settings show only a recovery screen with actions to open the
  settings file, retry or quit. Leave the file intact and open no log until
  settings are valid. See the [package 1 design](2026-12-20-settings-consolidation-design.md).
- The app owns `settings.toml`. Users may edit it manually. On save, write
  the complete configuration through a temporary file. Report unknown keys
  before saving. Saving discards them, comments and custom formatting.
- Compare file contents with the copy read when the dialog opened or last
  reloaded. If they differ, refuse to overwrite and offer to reload.
  Keep the separate protection against settings and log paths referring
  to the same file.
- These decisions apply to the settings file only. Keep the existing login
  startup behavior working until package 2.

### 2. Login startup

The operating system owns login startup. The app reads and changes the
current user's registration through native platform code. The Tauri autostart
plugin was removed. An old `autostart` key follows the usual unknown-key
handling in Settings and is removed on the next successful save.
See the [package 2 design](2026-12-20-autostart-consolidation-design.md).

### 3. Rust and frontend interface

One error type for all commands that carries only the translatable message;
English error texts in Rust go. Adding an entry returns only its warnings.
See the [package 3 design](2026-12-20-interface-consolidation-design.md).

### 4. File watching and cache

Rust invalidates the display cache before notifying the window and discards
it on read errors. Start with one explicit refresh after listener registration.
Keep `LogViewRequest.refresh`. Explicit refreshes, including focus and manual
reload, renew watches on the configured and resolved directories. This replaces
periodic recovery after directory or symlink changes.
See the [package 4 design](2026-12-21-file-watching-cache-design.md).

### 5. Frontend

Unify menu, dialog and shortcut handling. Apply settings directly and remove
redundant component state. Block main window shortcuts, including Ctrl+Q,
while a modal dialog is open. Keep native macOS Quit unchanged.

On Linux and Windows, Alt+Left, Alt+Right and Alt+Home navigate even while
typing in the entry or search field. Keep the macOS editing exception.
Remove the settings conflict comparison table. Keep the editable draft,
blocked save and warning that reloading discards edits.
See the [package 5 design](2026-12-22-frontend-consolidation-design.md).

### 6. Development environment

Keep one dev container with Linux and E2E tools active by default. Prepare
Windows x86_64 cross-builds on demand with `mise run setup:windows`.
Install and verify optional project skills for Codex and Claude Code with
`mise run skills:install` independently of container creation.
See the [package 6 design](2026-12-22-development-environment-design.md).

### 7. CI and tests

Pull requests with non-documentation changes run shared checks and build Linux
and Windows packages. macOS runs automatically on main pushes with
non-documentation changes and on `v*` tags. Manual runs build and check macOS
only.

Publication requires a `v*` tag that matches the workspace version, successful
shared checks, all three desktop builds, Linux package smoke tests, the matching
nonempty changelog section and all six expected app artifacts from the same run.
See the [package 7 design](2026-12-23-ci-and-tests-design.md).
