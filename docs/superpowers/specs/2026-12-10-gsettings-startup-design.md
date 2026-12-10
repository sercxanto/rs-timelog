# GSettings at first start: not on Windows, bounded elsewhere (OP-030, OP-002)

Short design for a small change. Status: proposed.

## Intent

The first start asks the program `gsettings` for gtimelog's settings on every platform
([gtimelog_env.rs](../../../app/src-tauri/src/gtimelog_env.rs), called from
[commands.rs](../../../app/src-tauri/src/commands.rs)). Two open points come from that:

- **OP-030:** on Windows gtimelog normally keeps nothing there, so the call finds nothing, may cost
  the full timeout and may flash a console window where `gsettings` exists (for example MSYS2). The
  owner wants it gone and does not want to deal with the detail.
- **OP-002:** on Linux and macOS, a hanging `gsettings` keeps the window blank for up to five
  seconds (`App` renders nothing until the state is known), and after the timeout the child process
  and its worker thread are left running.

Both are in the same code and are done together. The Windows part of OP-011 (console flash) is
removed by OP-030.

## Goals

- On Windows the first start never starts `gsettings`; it goes on with `gtimelogrc`, then the
  defaults.
- On Linux and macOS a `gsettings` that takes too long is killed and reaped, not left behind. The
  fallback (`gtimelogrc`, then defaults) is unchanged.
- If the wait is noticeable, the window says what it is waiting for instead of staying blank.

## Non-goals and anti-goals

- No change to what is imported or in which order (GSettings, `gtimelogrc`, defaults) on Linux and
  macOS.
- No new settings, no progress bar, no cancel button.
- **Anti-goal:** no hint flashing up for the normal case, where `gsettings` answers at once or is
  absent.
- Not touched: holding the state lock while `gsettings` runs. Nothing else can be used before the
  first start is complete.

## Constraints

- GSettings must stay read-only; the app never writes to gtimelog's settings.
- Tests must not depend on a real `gsettings` and must not start a process for the Windows case.
- The dev container and CI run on Linux; the Windows path is covered by a test with the platform
  as an input, not by running Windows.

## Approaches considered

For the visible progress (OP-002):

1. **Kill the child and show a hint in the window** — chosen by the owner (A). Meets the
   completion criterion literally.
2. **Kill the child and shorten the timeout to 1–2 s, no new interface** — less code, but the
   window stays blank for that time. Not chosen.

For OP-030 there is one sensible way: decide in code, before any process is started. A
`cfg(windows)` split would leave the Windows branch untestable on Linux CI; a plain platform
check passed in as an input is testable everywhere.

## Design

**Windows (OP-030).** `read_gsettings` returns `None` without starting a process when the platform
is Windows. The decision is a small function with the platform as input, so a test can cover the
Windows case on any host and assert that no command is built. Linux and macOS behave as before.

**Killing the child (OP-002).** The 5 s limit stays and becomes a deadline for the whole read. Each
`gsettings` call is started as a child with piped output, waited for until the deadline, and killed
and waited on if it is not done by then. Output is read without risk of a full pipe blocking the
child. When the deadline passes, the remaining calls are skipped and the result is `None`, which
falls back to `gtimelogrc` as today. No child process is left behind; the thread that reads its
output ends when the pipe closes.

**Hint in the window.** While the startup state is pending, `App` shows a short text such as
"Looking for gtimelog settings …" only after the wait has lasted about half a second, so the common
case shows nothing new. The text exists in English and German in the existing locale files.

## Tests

- Windows: no process is started, the result is `None`, the first-start state falls through to
  `gtimelogrc`/defaults.
- Timeout: a script that sleeps past the deadline gives `None` quickly, and the child is gone
  afterwards (exists today as "given up on"; extended to check the process is terminated).
- Existing script tests for output, failing calls and UTF-8 keep passing.
- Interface: no hint before the delay, the hint after it, and removal once the state arrives.

## Documentation

- [settings.md](../../settings.md): GSettings are read on Linux and macOS only.
- The original design ([2026-11-26-rs-timelog-design.md](2026-11-26-rs-timelog-design.md)) gets a note
  at the GSettings step about this decision.
- [open-points.md](../../open-points.md): remove OP-030 and OP-002 when done, and update OP-011 to
  say the Windows flash is removed by OP-030. Evidence goes to history.

## Left to the builder

- How the child is waited on and its output collected (polling versus a reader thread).
- The exact hint wording and delay.
- Which language the hint uses before the settings language is known. My proposal: the system
  language (German if it starts with `de`, else English).
- The lock held during the read is left as it is.
