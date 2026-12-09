# Visible warnings and CLI closed-pipe handling (OP-003, OP-005)

Short design for a small change. Status: proposed.

## Intent

The owner uses the app daily and wants failures that are currently silent to leave a trace,
and the CLI to behave well in pipelines. Two independent open points are done together because
both are small robustness fixes:

- **OP-003:** the desktop app calls `log::warn!` for watcher, menu, tray, window, event and
  archiving failures, but no logger is configured, so these messages go nowhere.
- **OP-005:** `rs-timelog-cli totals` prints with `println!`, which panics when the reader closes
  the pipe early (for example `rs-timelog-cli totals | head -1`).

The same change also brings [open points](../../open-points.md) up to date (see below).

## Goals

- Warnings and errors from the desktop app reach a file the user can find on Linux, macOS and
  Windows, also when the app is started from a launcher, dock or start menu without a console.
- The CLI never panics because its output pipe was closed.

## Non-goals and anti-goals

- No display of these warnings in the UI.
- No new log messages beyond what the change itself needs; no debug or info logging.
- **Anti-goal:** the log file must never contain the contents of the user's time log (entry
  text). Paths and error messages are fine; that is what the existing messages contain.
- No unbounded growth of the log file.

## Approaches considered

1. **Log file plus stderr via `tauri-plugin-log`** — chosen by the owner. Works on all three
   platforms, including without a console; size limit and rotation are built in. Costs one
   dependency and a documentation paragraph.
2. **stderr only via `env_logger`** — minimal, reaches the journal on GNOME, but is effectively
   lost on Windows and macOS, so OP-003 would only be half solved.
3. **Show warnings in the app** — most visible, but intrusive for tray/menu failures and much
   more work.

## Design

### OP-003: logging

- Register `tauri-plugin-log` (the stable 2.x line matching `tauri` 2.13) in
  [lib.rs](../../../app/src-tauri/src/lib.rs), as early as possible so warnings during setup
  are captured.
- Targets: the platform's app log directory (Tauri's `LogDir`: Linux
  `~/.local/share/io.github.sercxanto.rs-timelog/logs`, macOS
  `~/Library/Logs/io.github.sercxanto.rs-timelog`, Windows
  `%LOCALAPPDATA%\io.github.sercxanto.rs-timelog\logs`) and stderr.
- Level: `Warn` and above.
- Bounded size with rotation, keeping one old file.
- Rust only; the npm counterpart `@tauri-apps/plugin-log` is not added because the frontend
  does not log. No new capability permissions are needed.
- Document the file location in [usage](../../usage.md) (near known limitations) so the owner
  knows where to look.

### OP-005: CLI output

- `print_totals` writes through a locked stdout with `writeln!` and propagates I/O errors.
- A `BrokenPipe` error ends the program silently with exit code 0.
- Any other write error is reported on stderr and exits with code 1, like other CLI errors.
- Diagnostics on stderr keep their current behavior.
- A test runs the CLI with its stdout connected to a pipe whose reader is already closed and
  checks: no panic, exit code 0, nothing on stderr except diagnostics.

### Open points maintenance

- Remove OP-003 and OP-005 once done, with evidence in the PR.
- Remove **OP-009** (Wayland/NVIDIA): the owner decided not to test that specific setup. The
  compositing note in installation stays.
- Remove **OP-015** (Linux baseline): the owner uses Ubuntu 22.04 and decided that it stays the
  baseline; packages are built and tested on `ubuntu-22.04`, as
  [installation](../../installation.md#linux) already says. Runner retirement is handled when
  GitHub announces it.
- Recheck **OP-010, OP-014, OP-016** against #15 and the published `v0.1.0-rc.1` prerelease,
  and remove or narrow them based on evidence. Update the review date.

## Left to the builder

- Exact rotation size (around 1 MB is enough), log line format and timezone.
- Whether third-party crates are filtered more strictly than `Warn` if they turn out noisy.
- How the closed-pipe test is set up portably (Unix-only is acceptable if Windows cannot
  reproduce a broken pipe the same way).
