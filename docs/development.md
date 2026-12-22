# Development

[Contributor guide](../CONTRIBUTING.md) · [Testing](testing.md) · [Packages and releases](releases.md)

Run commands from the repository root unless a command or section says otherwise.

## Development environment

Use [mise](https://mise.jdx.dev/getting-started.html) 2026.12.14 or newer. It installs the Node.js
version from `mise.toml` and uses rustup to install the compiler and components in
`rust-toolchain.toml`. It can reuse an existing rustup or install it if needed. `mise.lock` and the
profile lockfiles are shared with CI.

For native development, install the [Tauri system prerequisites](https://v2.tauri.app/start/prerequisites/):

- **Linux:** a native compiler, `pkg-config` and the system libraries. See `LINUX_PACKAGES` in
  [ci.yml](../.github/workflows/ci.yml) for the Ubuntu packages.
- **macOS:** Xcode or the Xcode Command Line Tools for native development.
- **Windows:** Microsoft C++ Build Tools with the Windows SDK, and WebView2. The common commands
  work in native PowerShell; Bash and WSL are not needed.

Review the project configuration, then run `mise trust` and `mise install --locked` from the
repository root. Alternatively, open the repository in the **Dev Container**: it installs the
system packages in the image and runs the locked tool installation on creation, as `vscode`.
The container activates the `e2e` profile by default for Linux development and end-to-end testing.
The `rs-timelog-tools` Docker volume keeps mise's tools, the rustup toolchains and Cargo's home
across rebuilds. The container also keeps its own `app/node_modules` volume so switching between
the host and container does not reuse platform-specific npm binaries. Build output is in
`$CARGO_TARGET_DIR` (`/var/cache/cargo-target`), not `./target`.

If `gh` is installed in the Dev Container, creating the container puts a small wrapper
(`.devcontainer/gh-wrapper`) in front of it. The wrapper makes the system keyring unreachable for
`gh` only. The keyring cannot be unlocked there, so every `gh` command would hang. `gh` then keeps
its credentials in `~/.config/gh/hosts.yml` in the container, in plain text.

Use the same commands in both environments:

```sh
mise run setup    # Install frontend dependencies; repeat after package-lock.json changes.
mise run dev      # Start the app with your own settings and log.
mise run build    # Build the frontend and Rust workspace.
mise run check    # Run Rust and frontend tests, lint, formatting and type checks.
```

Use `mise exec -- <command>` for individual commands without activating a shell. For VS Code,
make the [mise shims visible to the editor](https://mise.jdx.dev/ide-integration.html) and restart
the editor after a PATH change. On Windows, add `%LOCALAPPDATA%\mise\shims` to your user Path.
The dev container already exposes its shims to VS Code. If rust-analyzer sees the wrong toolchain,
compare its logs with `mise exec -- rustup show active-toolchain` and
`mise exec -- rustc --print sysroot` from the workspace.

The container image includes LLVM 19, NSIS and the header from Debian Trixie for Windows
cross-builds. In the running container, run `mise run setup:windows` before your first
[Windows cross-check](testing.md#windows-cross-check) to install the locked cargo-xwin and
the Windows Rust target. Repeat after changing the Rust or cargo-xwin pin or losing the
tools volume. The cross-check commands activate the `devcontainer` profile explicitly.

macOS packages cannot be built in the dev container; use the CI or a Mac.

## Project-local agent skills

To use [Superpowers](https://github.com/obra/superpowers) with Codex and Claude Code,
run these commands at the repository root after setting up mise:

```sh
mise run skills:install
mise run skills:check
```

Restart your agent session so it discovers the skills. The installer uses the pinned
[Vercel Skills CLI](https://github.com/vercel-labs/skills) to restore `skills-lock.json`
into `.agents/skills/` and expose the same skills under `.claude/skills/`. Both directories
are ignored by Git. The check requires both directories to contain exactly the locked skills.
It verifies skill names, folder hashes and Claude Code symlink targets. Platforms that
install copies instead of symlinks will fail this check. When upgrading the CLI, verify
that the folder hash in `.devcontainer/check-skills.mjs` still matches the CLI.
The shared [agent workflow](../CONTRIBUTING.md#agent-workflow) provides the startup
instructions. This setup omits plugin hooks. Disable any duplicate Superpowers plugin
in this repository to avoid loading two versions.

Installation is optional. To install on container creation, merge the following object into the
existing `containerEnv` object in `.devcontainer/devcontainer.json` before rebuilding:

```json
{ "INSTALL_SUPERPOWERS": "1" }
```

With this option enabled, a failed installation or check stops the post-create script.

Run `mise run skills:update` to update the project's existing Superpowers skills.
Review the upstream changes and commit the updated `skills-lock.json`. After pulling
a lockfile change, repeat the install and check commands.

## Running the app

The app uses the settings and the log file of the user who runs it. To try changes without
touching real data, give it a temporary home folder. In the dev container:

```sh
mise -C app exec -- bash -c '
  set -e
  sandbox=$(mktemp -d)
  cleanup() { rm -rf -- "$sandbox"; }
  trap cleanup EXIT
  env -u GTIMELOG_HOME HOME="$sandbox" XDG_CONFIG_HOME="$sandbox/config" \
    XDG_DATA_HOME="$sandbox/data" npm run tauri dev
'
```

The window appears on the container's desktop: open <http://localhost:6080> (noVNC, password
`vscode`). Stop the app with Ctrl+C. Plain `mise run dev` runs it with the container user's
files. Both need the npm packages installed.

The app runs only once per session (the single instance plugin, keyed by the app identifier). If
your installed rs-timelog is running, the sandboxed app exits at once and only brings that one
forward, and that one writes to your real log. Quit it first. On Linux, you can also put
`dbus-run-session --` in front of `npm run tauri dev`, which gives the sandbox a session bus of its
own.

Outside the dev container, `mise run dev` starts it with your own files. The temporary home above
relies on the container's fixed tool directories; on a native setup rustup can look for its
toolchains below `HOME`.

## TypeScript bindings

The types in `app/src-tauri/src/dto.rs` are exported to `app/src/bindings` by
[ts-rs](https://github.com/Aleph-Alpha/ts-rs) when the tests run. The export is configured in
`.cargo/config.toml`, so run cargo inside the repository. Commit the result with the change that
caused it; the CI fails if the committed files are out of date.

After removing or renaming a type, regenerate from scratch so that no stale file stays behind:

```sh
rm -r app/src/bindings
cargo test -p rs-timelog
```

## Updating dependencies and tools

Follow the [dependency rules](../CONTRIBUTING.md#dependency-and-action-rules), including
matching the minor versions of Tauri Rust crates and npm packages. Commit lockfile changes.

Update tool pins in `mise.toml`, `rust-toolchain.toml` or the relevant `mise.<profile>.toml` in
a pull request. Regenerate the locks with `mise -E e2e,devcontainer lock` and `mise lock rust`
(select Rust explicitly because it is declared in `rust-toolchain.toml`). Verify with
`mise -E e2e,devcontainer lock --check`, and commit the updated locks with the config. If updating
the mise bootstrap version, also update the container download and CI pin.

## Refreshing screenshots

The README and user guide use real Linux app captures, with invented activities
from [screenshot-timelog.txt](examples/screenshot-timelog.txt) and explicit English
[settings](examples/screenshot-settings.toml). The current images were captured on
2026-12-19 using the app sources at `d3fd4d98a8a2f98f3f198bc5658f2ad59b728e63`;
the subsequent changes before capture were documentation only.

Use the Linux dev container with its existing E2E tools, `dbus-run-session`,
`xvfb-run`, `xdotool`, and Python's GTK 3 bindings (`python3-gi`, `gir1.2-gtk-3.0`).
The [capture helper](examples/capture-screenshots.py) uses the standard Python library
for WebDriver control and GDK for actual native window pixels. WebKit's WebDriver
screenshot call can hang when an HTML modal is open, so the helper does not use it.

From the repository root:

```sh
mise run setup
mise -C app -E e2e exec -- npm run tauri build -- --debug --no-bundle --config e2e/tauri.e2e.json -- --locked
mise -E e2e exec -- python3 docs/examples/capture-screenshots.py "${CARGO_TARGET_DIR:-target}/debug/rs-timelog"
```

The helper starts a private D-Bus/Xvfb session and temporary HOME/settings/log,
refuses occupied driver ports 4544/4545, and checks that Rust reads only the copied
sample file. The settings template's `@LOG_FILE@` is substituted in that temporary
copy. It does not register autostart, touch real logs or attach to another instance.
Loopback WebDriver requests bypass inherited HTTP proxies.

It selects the sample day through the UI and verifies 285 minutes of work and 45
minutes of breaks. The main window is 1000 × 600 pixels; the report capture uses
1000 × 700 so its preview is readable. Both PNGs are written to `docs/images/`.
The sample log's hash must be unchanged after capture. The private processes and
profile are cleaned up when the helper exits.
Both images are staged privately and replaced only after the displayed day, report
period/style/date and log hash pass verification; a failed refresh preserves the
previous pair.

For visual review of interface changes, add `--review <absolute output directory>`. The helper then
leaves `docs/images` alone and writes 16 PNGs to that directory: for `light` and `dark`, the main
window, the open menu, and the Reports, Settings, Shortcuts, About and Archive dialogs
(`<theme>-main.png`, `-menu.png`, `-reports.png`, `-settings.png`, `-shortcuts.png`, `-about.png`,
`-archive.png`) plus Settings in a 400 pixel wide window (`-settings-narrow.png`). Dark mode is
forced with `GTK_THEME=Adwaita:dark` for the app, and the helper stops with an error if the webview does
not report a dark colour scheme. The temporary copies of the settings and log also enable archiving and
start with old entries, so the Archive dialog offers a run; it is never confirmed, and the shipped
fixtures are not changed.

Keep the sample date within a month of the capture date; when refreshing later,
change all fixture dates to a recent fixed day while retaining the times and
activities. The helper deliberately refuses a long period-by-period navigation.
Inspect both images after capture, check them at README rendering size, and update
the provenance above if the app source changed. Follow build-cache cleanup below
after the final build/check activity.

## Build cache cleanup

After completing a feature, run the cleanup below once after the final build and test checks,
before handing the work back. This also applies when finishing a Superpowers workflow. This is
a manual finishing step; no cron job or compiler wrapper is required.

Use [cargo-autoprune](https://github.com/s00d/cargo-autoprune) 0.1.2. If it is missing, install it
once:

```sh
mise exec -- cargo install --locked --version 0.1.2 cargo-autoprune
```

From the repository root:

```sh
mise exec -- cargo autoprune status
mise exec -- cargo autoprune --max-size 10G
mise exec -- cargo autoprune status
```

If the tool says it cannot find Cargo profile directories in a known build cache,
check its layout before treating it as empty. Version 0.1.2 recognizes a profile
by `.cargo-lock` or `.cargo-build-lock` and a `CACHEDIR.TAG` in an ancestor directory.
A missing `/var/cache/cargo-target/CACHEDIR.TAG` caused this failure in the dev
container even with build output present. Restore the standard Cargo cache tag
only after confirming the directory is the intended Cargo build cache, then run
`status` again before cleanup. Its first line is
`Signature: 8a477f597d28d172789f06886806bc55`. The wrapper-not-configured notice is
informational for these manual commands; it does not require adding a wrapper.

The commands use `CARGO_TARGET_DIR` when set (`/var/cache/cargo-target` in the dev container),
otherwise `./target`. Cleanup covers all projects sharing that directory. The budget is **10 GiB
per profile directory**, including each cross-compilation profile, not 10 GiB for the whole
cache. Keep the default 600-second grace period. Add `--dry-run` to the cleanup command to
preview deletions.

The tool removes superseded artifacts and, when needed, the oldest remaining intermediate
artifacts to meet the budget. It takes Cargo's locks before deleting. Finish the current task's
checks first; other sessions sharing the cache may make cleanup wait. Needed artifacts are
rebuilt on the next build. Final programs and packages are retained, so the complete cache may
exceed the budget. Report the cleanup result, or why it could not run, in the handoff.
