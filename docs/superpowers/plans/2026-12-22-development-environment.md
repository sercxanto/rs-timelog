# Development Environment Consolidation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Prepare Linux and E2E by default and make Windows cross-build tools and verified Superpowers skills available on demand.

**Architecture:** Keep one Bookworm image and activate only the E2E profile at creation. Use explicit mise tasks for Windows setup and skill restoration. Let the pinned Skills CLI compare installed content with the lock and keep project-specific checks in Node.

**Tech Stack:** Dev Containers, Bash, mise, rustup, Node.js, npm, Vercel Skills CLI.

**Spec:** [Approved package 6 design](../specs/2026-12-22-development-environment-design.md)

## Global Constraints

- Read [CONTRIBUTING.md](../../../CONTRIBUTING.md) and the spec. Continue on `refactor/development-environment`.
- Keep mise 2026.12.14 as the minimum, Node 26.13.1, Rust 1.100.1, git-cliff 2.14.2, tauri-driver 2.2.0 and cargo-xwin 0.24.2.
- Keep `skills@1.11.0`, the existing skill set and both agents. Never modify a contributor's active skills.
- No new dependencies, tool upgrades, lock changes, app changes, CI changes or release changes.
- Keep LLVM 19, NSIS and the header from Debian Trixie in the Bookworm image. No MSI or Windows execution here.
- Keep native setup, desktop and noVNC, extension PATH, mounts, ownership repair, caches, conditional `gh` wrapper and keyring warning.

## Review Focus

1. A warm volume containing cargo-xwin must leave the default Linux profile unchanged (Task 1).
2. A new shell in `app` must resolve the same cross-builder as the repository root (Task 1).
3. An edited skill must fail the standalone check and remain edited (Task 2).
4. A Claude link to another valid skill or a copied directory must fail verification (Task 2).
5. An empty npm cache must produce actionable offline failure without changing the lock (Task 2).

---

## File map and execution

`.devcontainer/devcontainer.json` selects the default profile and `.devcontainer/setup.sh`
prepares it. `mise.toml` owns optional commands. Move the project checker out of
the container directory to `scripts/check-skills.mjs`. Keep setup instructions in
`docs/development.md` and Windows checks in `docs/testing.md`.

Run from the root in Bash. Review the [setup](../../development.md#development-environment).
In an existing container, run `export MISE_ENV=e2e` in the verification shell to
simulate the new default. This cannot prove a fresh container starts. Use the
following checks as temporary commands, with no new test infrastructure.
Run each block with `set -euo pipefail` in a subshell so an unexpected result fails it.

### Task 1: Defer Windows setup

**Files:** Modify `.devcontainer/devcontainer.json`, `.devcontainer/setup.sh`, `mise.toml`, `docs/development.md`, `docs/testing.md`.

**Interfaces:** Consumes `mise.e2e.toml`, `mise.devcontainer.toml` and `rust-toolchain.toml`. Produces `mise run setup:windows` (no arguments, exit zero on success) and a default `MISE_ENV=e2e`.

- [ ] **1. Run the default-profile regression check.** Expect failure on the current combined profile. Keep the block for the green check.

```bash
grep -Fq '"MISE_ENV": "e2e"' .devcontainer/devcontainer.json
if grep -Eq 'rustup target add|cargo-xwin' .devcontainer/setup.sh; then exit 1; fi
commands=$(mise run --dry-run setup:windows 2>&1)
grep -Fq 'env -u CARGO_TARGET_DIR mise -E devcontainer install --locked' <<<"$commands"
grep -Fq 'rustup target add x86_64-pc-windows-msvc' <<<"$commands"
```

- [ ] **2. Change container creation.** Set `containerEnv.MISE_ENV` to `e2e`, replace the stale Windows example with the setup command and a pointer to the Windows cross-check. Remove only the unconditional target installation from the script. Keep the four explicit trust calls and locked install outside the target volume.
- [ ] **3. Add `[tasks."setup:windows"]` in `mise.toml`.** Use the two commands checked above in order as separate run entries. Use `mise exec -- rustup target add x86_64-pc-windows-msvc` for the second. Propagate either failure. Leave `setup` as `npm ci` in `app`.
- [ ] **4. Document the workflow.** In development explain the default profile, retained system packages, one-time setup and reruns after tool pin or volume changes. In testing link to setup, show `mise run setup:windows` before the cross-check and retain the SDK terms, manifest and linker notes. Keep `mise run build:frontend`, use `mise -E devcontainer exec --` for Clippy and compile-only tests and `mise -C app -E devcontainer exec --` for the Tauri command. Keep all existing arguments.
- [ ] **5. Repeat step 1 and run `bash -n .devcontainer/setup.sh` and `mise -E e2e,devcontainer lock --check`.** Expect success and all three locks current.
- [ ] **6. Check repeat setup and fresh-shell discovery.** Run the following in the dev container. Expect success, the same pinned binary twice and no change to default activation.

```bash
mise which tauri-driver
mise run setup:windows
mise run setup:windows
mise exec -- rustup target list --installed | grep -Fx x86_64-pc-windows-msvc
root_tool=$(mise -E devcontainer which cargo-xwin)
test "$root_tool" = "$(mise -C app -E devcontainer which cargo-xwin)"
mise -E devcontainer exec -- cargo xwin --version | grep -F '0.24.2'
if mise which cargo-xwin 2>/dev/null; then exit 1; fi
mise which tauri-driver
```

- [ ] **7. Check Windows outputs when SDK terms are accepted and the SDK is available.** After `mise run setup`, run the updated [Windows cross-check](../../testing.md#windows-cross-check). Require clean Clippy, compiled tests, the portable executable and NSIS installer. Record any unavailable check and its exact command separately.
- [ ] **8. Commit only this task.**

```bash
set -- .devcontainer/devcontainer.json .devcontainer/setup.sh mise.toml docs/development.md docs/testing.md
git add -- "$@"
git diff --cached --check -- "$@"
git commit -m "refactor(dev): prepare Windows cross-builds on demand" -- "$@"
```

### Task 2: Make verified skills independent of container creation

**Files:** Modify `.devcontainer/setup.sh`, `mise.toml`, `docs/development.md`. Move `.devcontainer/check-skills.mjs` to `scripts/check-skills.mjs`.

**Interfaces:** Consumes the version 2 `skills-lock.json` and Task 1's Linux setup. Produces `skills:install`, `skills:check` and `skills:update` (no arguments, nonzero on any failure). The checker accepts the pinned package specifier as its only argument.

- [ ] **1. Run the task wiring regression check.** Expect failure because install currently omits verification.

```bash
for task in skills:install skills:update; do
  trace=$(mise run --dry-run "$task" 2>&1)
  test "$(grep -c 'install --frozen-lockfile --agent codex claude-code' <<<"$trace")" = 1
  test "$(grep -c 'node scripts/check-skills.mjs skills@1.11.0' <<<"$trace")" = 1
done
if grep -Eq 'INSTALL_SUPERPOWERS|skills:' .devcontainer/setup.sh; then exit 1; fi
```

- [ ] **2. Remove the opt-in block from `.devcontainer/setup.sh`.** Leave the Linux setup from Task 1 unchanged.
- [ ] **3. Set `[vars]` entry `skills_cli = "skills@1.11.0"` in `mise.toml`.** Use `{{vars.skills_cli}}` for both existing npx commands and the checker argument. Run `skills:check` after frozen install and only `skills:install` after the project update. Use sequential task references. Keep the explicit source and agent arguments.
- [ ] **4. Move the checker to `scripts/check-skills.mjs` using `mv`.** Create the parent directory first. Remove `folderHash` and crypto imports. Before invoking the CLI, retain the lock schema, entry skill, source, path and commit assertions and require 64 lowercase hexadecimal digits per `computedHash`. Validate the argument against `/^skills@\d+\.\d+\.\d+$/`. Use Node's synchronous child process API to run `npx --offline --yes <specifier> list --project --json` from the root with Windows command resolution. Include `mise run skills:install` in failure guidance for an unavailable CLI.
- [ ] **5. Validate the JSON results in the checker.** Compare sorted row names with sorted lock keys including multiplicity. Require each row's `scope` to equal `project`, `status` to equal `tracked` and `path` to resolve to that skill's canonical directory. Keep both directory listings, skill header names, real directories and exact Claude link checks. Fail on malformed output. Print the verified count only after all checks pass.
- [ ] **6. Rewrite the development guide's skills section.** Show install alone, session restart, optional offline check with cache prerequisite and explicit update followed by lock review. Keep symlink limitations, shared startup instructions and duplicate plugin advice. Remove the container switch and manual hash maintenance instructions.
- [ ] **7. Repeat step 1.** Require success and inspect both traces for restore before verification. Only update starts with `update --project --source obra/superpowers --yes`.
- [ ] **8. Prepare an isolated copy for the following checks.** From the root, create a temporary directory with `mktemp -d`, extract `git archive HEAD` there and overlay the edited `mise.toml` and `scripts/check-skills.mjs` at their new relative paths. Inside the copy trust only its reviewed project configs. Confirm both skill directories are absent. Run the following only there. Expect 15 verified skills initially. The negative checks must fail for the stated reason.

```bash
cp skills-lock.json original.lock
mise run skills:install
mise run skills:check
cmp original.lock skills-lock.json
skill=.agents/skills/brainstorming/SKILL.md
printf '\nlocal edit\n' >> "$skill"
if mise run skills:check; then exit 1; fi
grep -Fxq 'local edit' "$skill"
mise run skills:install
link=.claude/skills/brainstorming
mv "$link" saved-link
ln -s ../../.agents/skills/using-superpowers "$link"
if mise run skills:check; then exit 1; fi
unlink "$link"
cp -R .agents/skills/brainstorming "$link"
if mise run skills:check; then exit 1; fi
mv "$link" copied-skill
mv saved-link "$link"
mise run skills:check
if npm_config_cache="$PWD/empty-cache" mise run skills:check >cache.log 2>&1; then exit 1; fi
grep -Fq 'mise run skills:install' cache.log
cmp original.lock skills-lock.json
```

- [ ] **9. Check directory membership in the copy.** Require a nonzero exit for each mismatch and a clean check after restoration.

```bash
mv .agents/skills/brainstorming missing-skill
if mise run skills:check; then exit 1; fi
mv missing-skill .agents/skills/brainstorming
mkdir .claude/skills/extra
if mise run skills:check; then exit 1; fi
rmdir .claude/skills/extra
mise run skills:check
```

- [ ] **10. Test update in the copy.** Run `mise run skills:update` and `mise run skills:check` in the copy. Require successful verification against its resulting lock. Discard only the temporary copy. Report any network-blocked checks.
- [ ] **11. Verify the integrated setup from the real root.** Run `bash -n .devcontainer/setup.sh`, `mise -E e2e,devcontainer lock --check`, `mise run setup` and `mise run check`. Expect current locks and warning-free checks. Run `app/node_modules/.bin/prettier --config app/.prettierrc --check docs/development.md docs/testing.md` and verify changed links and commands.
- [ ] **12. Verify creation on a Docker host if available.** Use a disposable checkout with both tasks applied. Give the named volumes unique test prefixes in that copy, since the current names are shared across checkouts. Run `devcontainer up --workspace-folder .` there. Require successful post-create, active tauri-driver, no cargo-xwin or Windows target installed (`mise ls --installed` and `mise exec -- rustup target list --installed`) and no skills restored. Repeat Task 1 step 6 there. Recreate with `devcontainer up --workspace-folder . --remove-existing-container` using the same test volumes and verify the default still excludes cargo-xwin. Without a host, record this procedure as unverified. Never clear shared volumes.
- [ ] **13. Commit only this task.** Verify that the branch has no lockfile, app or CI changes and that the working tree is clean.

```bash
set -- .devcontainer/setup.sh .devcontainer/check-skills.mjs scripts/check-skills.mjs mise.toml docs/development.md
git add -A -- "$@"
git diff --cached --check -- "$@"
git commit -m "refactor(dev): restore and verify agent skills explicitly" -- "$@"
git diff --name-only main...HEAD
git status --short
```

After the last checks follow [build cache cleanup](../../development.md#build-cache-cleanup)
and report the result, the checks actually run and any unverified platform or network steps.
