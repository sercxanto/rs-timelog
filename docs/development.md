# Development

[Contributor guide](../CONTRIBUTING.md) · [Testing](testing.md) · [Packages and releases](releases.md)

Run commands from the repository root unless a command or section says otherwise.

## Development environment

Use [mise](https://mise.jdx.dev/getting-started.html) 2026.11.14 or newer. It installs the Node.js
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
The `rs-timelog-tools` Docker volume keeps mise's tools, the rustup toolchains and Cargo's home
across rebuilds. The container also keeps its own `app/node_modules` volume so switching between
the host and container does not reuse platform-specific npm binaries. Build output is in
`$CARGO_TARGET_DIR` (`/var/cache/cargo-target`), not `./target`.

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

macOS packages cannot be built in the dev container; use the CI or a Mac.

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
