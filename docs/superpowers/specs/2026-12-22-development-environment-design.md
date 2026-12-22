# Development environment consolidation

Package 6 of the [consolidation roadmap](2026-12-20-consolidation-roadmap.md).
Keep the [version 1 design](2026-11-26-rs-timelog-design.md#3-rahmenbedingungen)
and the [documentation responsibilities](2026-12-06-documentation-design.md#document-ownership).

## Purpose

Make the Linux dev container usable without first compiling Windows tools or
setting up an agent. Keep one documented way to enable each optional capability.
Keep the same native developer commands, locked tools, local Linux packages and
Windows x86_64 cross-builds. Official packages still come from CI.

Today the container enables both mise profiles at creation. The only tool in
`devcontainer` is `cargo-xwin`. Even a Linux-only checkout builds it on a cold
cache and installs a Windows Rust target. Installing Superpowers on creation
requires editing a tracked file, repeats the manual steps and can block startup.
The project's skill checker also reimplements the pinned CLI's folder hash,
including its path ordering, exclusions and line-ending rules.

## Approaches

- **One image with optional setup in the running container (owner's choice).**
  Keep LLVM 19, NSIS and the header from Debian Trixie in the Bookworm image.
  Defer the two Windows tool installations. This avoids a second image and
  rebuilds when switching tasks. Image size stays unchanged.
- **Separate Linux and cross-build image targets.** This would also spare
  Linux developers the system packages and NSIS workaround. It would require
  choosing a target outside the container, rebuilding and testing two variants.

Keeping all tools active by default would preserve the old cost. Dropping
cross-builds would remove a required local capability. For skills the owner
chose one explicit mise command over maintaining a second container entry
point or leaving versions and verification to individual contributors.

## Agreed workflow

- Creating a container prepares Linux development and E2E tooling. Keep
  `mise run setup` as the explicit frontend dependency installation step.
  Creation skips cargo-xwin, the Windows Rust target and agent skills.
- Run `mise run setup:windows` once in the running dev container before the
  first Windows cross-check. Repeat after changing the Rust or cargo-xwin
  pin or losing the tool volume. Repeating it is safe. The Windows checks
  still cover Clippy, compiling tests without running them and building the
  NSIS installer and portable executable. No MSI or Windows execution here.
- Run `mise run skills:install` from the repository root in either environment
  to restore and verify the locked Superpowers skills for Codex and Claude Code.
  Restart the agent session for discovery. Remove `INSTALL_SUPERPOWERS`.
  Preserve standalone `skills:check` and explicit `skills:update`. An error
  fails the requested task without making the skills a development prerequisite.

## Technical decisions

These are implementation choices for the agreed workflow.

### Windows tools

Set the container's `MISE_ENV` to `e2e`. Keep the existing `devcontainer` profile
name and locks so the CI lock check and tool-update procedure remain valid.
Keep explicit trust limited to the four existing project files. Leave the
default locked install outside `CARGO_TARGET_DIR` and remove the unconditional
target installation.

The new task installs the locked `devcontainer` profile with
`CARGO_TARGET_DIR` unset for that install alone, then uses the project's rustup
to add `x86_64-pc-windows-msvc`. Stop on either failure. The later cross-check
commands explicitly select `-E devcontainer`, including the command run in
`app`. Installing a tool in a shared volume does not activate its profile in
future shells. Do not edit local configuration or permanently export a profile.
Keep the SDK download and its license notice at the point of actual cross-use.

Keep the desktop and noVNC, extension PATH, volume ownership repair, separate
npm and Cargo build volumes, tool and packaging caches and conditional `gh`
wrapper. They address editor discovery, platform-specific binaries, remapped
users and a locked keyring. Keep the existing security note for `gh`.

### Project skills

Use one pin for `skills@1.11.0` across the three mise tasks.
`skills:install` runs the existing frozen restore, then `skills:check`.
`skills:update` keeps the explicit project update from `obra/superpowers`,
then calls `skills:install` once. Only update may change `skills-lock.json`.

Replace the custom hash with the CLI's `list --project --json` status. Use
the cached CLI offline for the check. If it is unavailable, fail with guidance
to run the install command. The check must never repair missing or edited
skills. Require a valid version 2 lock with the entry skill, the expected
source, paths, commits and content hashes. Match the complete locked set to
project rows with status `tracked` and the canonical installation paths.
Keep the exact directory sets, skill names and Claude symlinks to the
corresponding Codex directories. A copied directory still fails. The CLI
alone cannot verify the symlink destinations. Keep local skills ignored and
the conditional startup instructions in [CONTRIBUTING.md](../../../CONTRIBUTING.md#agent-workflow).

## Boundaries and verification

Keep mise 2026.12.14 as the minimum, Node 26.13.1, Rust 1.100.1, git-cliff
2.14.2, tauri-driver 2.2.0 and cargo-xwin 0.24.2. No new dependencies, tool
upgrades, lock changes, app changes, CI changes or release changes. Leave the
broader review of builds and checks to package 7. Preserve the existing
[build cache cleanup](../../development.md#build-cache-cleanup).

Update [development](../../development.md) for setup and skills and
[testing](../../testing.md#windows-cross-check) for the cross-check commands.
Check a clean start and repeated setup with a warm volume. Verify the default
profile, explicit Windows tool selection from both working directories and the
existing Linux checks. Distinguish tool discovery from an actual cross-build.
Run all three Windows checks when the SDK is available under accepted terms.
Without that prerequisite, complete the setup and discovery checks, record the
cross-build as unverified and leave the exact commands for follow-up. Apply the
same rule to cold container creation when a Docker host is unavailable.
Use a disposable checkout for installation, update and negative skill checks.
Never modify a contributor's active skills or claim a container rebuild,
platform check or SDK download that was not exercised.

The implementer may choose internal variable names, diagnostics and the layout
of the small verification script. Keep the command names and failure behavior
above. Prefer focused command checks over a new test harness.
