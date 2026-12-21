# File watching and cache consolidation

Package 4 of the [consolidation roadmap](2026-12-20-consolidation-roadmap.md).
The [version 1 design](2026-11-26-rs-timelog-design.md), [log file rules](../../../CONTRIBUTING.md#rules-for-the-log-file),
[settings recovery](2026-12-20-settings-consolidation-design.md),
[append warnings](2026-12-20-interface-consolidation-design.md) and
[archiving safeguards](2026-12-08-archive-design.md) remain in force.

## Why

Today the watcher follows changing directories and links by resolving the path
every two seconds on a separate thread. It tells React about edits while the
old Rust cache remains usable. A failed refresh can leave that cache intact.
The next search may show old totals and clear the error. Startup installs a
watcher more than once and requests the view twice to cover the time before
React starts listening. Archiving reads the file back and immediately asks the
window to read it again.

Keep automatic updates for ordinary edits and replacements, make Rust responsible
for validity of the shared display cache, and give each required read one owner.

## Approaches

- **Chosen watch policy.** Watch the configured directory and the resolved
  target directory. Rebuild on explicit refresh, including focus. This drops
  the two-second recovery loop at the cost of delayed recovery. Keeping the loop
  would preserve unattended recovery and its thread, stop channel and directory
  identity tracking. Watching only the configured directory would miss ordinary
  writes through links to other directories.
- **Chosen cache policy.** Invalidate in Rust before notifying React. Keeping
  invalidation in React would leave other commands dependent on the timing of
  a view request. Reading on every selection would parse the log on every
  search keystroke. Discarding unreadable data avoids a separate stale state
  and rules for continuing to browse old results.
- **Chosen startup policy.** Register listeners first, then load once. Loading
  immediately and again after registration can display data sooner when a
  listener is slow but always duplicates the initial request.
- **Chosen interface.** Keep `get_log_view` and `LogViewRequest.refresh`.
  Two commands would duplicate the entry point. A separate invalidation
  command would allow another request between invalidation and reload.

## What triggers a read

| Trigger                                                               | Action                                                                                                      |
| --------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| First log view, including after applying settings or leaving recovery | Wait for both listener attempts, then request one explicit refresh.                                         |
| Window focus, desktop show, Reload log                                | Explicit refresh. Keep existing focus and dialog rules.                                                     |
| Watcher change or rescan                                              | Invalidate in Rust, emit `log-changed`, request a normal view of the current selection.                     |
| Navigation, period, detail or search change                           | Request a normal view.                                                                                      |
| Suggestions, history, footer                                          | Use the same path-keyed cache, filling it on demand. Keep the five-second footer timer.                     |
| Virtual day rollover or dismissing an archive interruption            | Keep the current explicit refresh.                                                                          |
| Confirmed append                                                      | Keep the immediate Rust read-back and warnings. Request a normal view, following package 3 selection rules. |
| Archive attempt, including failure or nothing due                     | Clear the cache after `archive_log` returns. Request a normal view immediately on either outcome.           |
| Report or archive preview                                             | Keep the independent fresh read.                                                                            |

A normal view (`refresh: false`) can use a matching cache or fill an empty
one. An explicit refresh (`refresh: true`) renews observation and forces a
fresh read in one command. Both preserve the current archive recovery check
before using log contents, status checks, diagnostics and archive due notices.
A cache hit avoids rereading log contents. File status and archive marker checks
can still perform I/O.

## Watching

Keep the existing non-recursive directory watches, 250 ms debounce, filtering
by configured and resolved names, Windows and macOS case handling, rescan
handling and exclusion of read events. Keep one subscription per distinct
directory, including when both paths refer to the same folder. A symlink
target in another directory can have a different name. Preserve detection
of creation, removal, in-place writes and replacement by rename. Ignore other
files and subdirectories. Keep processing notifications of our own writes.
Suppressing them could hide an intervening external edit.

Remove the application's periodic worker and its shutdown machinery. The
debouncer owns the lifetime of the subscriptions. Resolve the current path
again on explicit refresh, install observation before reading and retire the
previous watcher. A missing folder, dangling link or failed registration must
allow the read to proceed. Log watcher failures without entry text. Retry
registration on the next explicit refresh. A real filesystem event may still
reveal a retargeted link earlier. Only an explicit refresh guarantees an attempt
to follow the new target or a missing or recreated directory. Changes can go
unnoticed until then, even while the window remains open.

This replaces the automatic recovery described in the
[OP-004 history](../../history/acceptance.md#file-watching-of-links-and-folders-2026-12-14).
Update [usage](../../usage.md#known-limitations) and the scope of
[OP-004](../../open-points.md) during implementation. Preserve historical
evidence and the outstanding native Windows and macOS coverage gap.

## Cache validity and errors

Keep one display cache containing parsed entries and completion candidates for
the active path. Synchronize reading and installing a cache entry with watcher
invalidation. An event received during a read must still invalidate its result
before the callback emits. A late callback from a retired watcher may cause
another read of the active file. It cannot select a path or supply data.

Clear the cache on a failed log read or log status lookup. This includes failed
fresh reads for reports and archive previews. Preserve their own error reporting.
A failed view request keeps the last successful view and shows the localized
read error. A later selection retries from an empty cache. Only a successful
view request clears the view error. A successful footer or suggestion request
can refill the cache without clearing that message. Repeated attempts while
the file is unreadable are acceptable. A missing file still means an empty
log, with distinct missing-file and missing-folder indicators.

Never use the cache to decide what to append or archive. Keep the mandatory
read immediately before appending, the distinction between uncertain and
confirmed writes, and the warning order (read-back before sync). On failed
read-back the next view retries immediately and may show a read error alongside
the warning. Keep every archive safety read, including the comparison before
rewriting. Move only the redundant post-archive read to the next consumer.
The main window requests that view immediately, independently of watcher delivery.

## Implementation choices

These are proposed details of the agreed behavior.

- Make explicit refresh the single installation point for the watcher. Drop
  eager setup and startup registrations. Applying settings retires the old
  watcher and clears cached data while the configuration is locked. The new
  window's initial refresh installs the replacement. No active log, watcher
  or cache is allowed during first start or settings recovery.
- Serialize commands through the existing configuration lock. Acquire it
  before changing the watcher or accessing the cache. Let callbacks share
  only the cache lock, releasing it before emission. Never hold that lock
  while replacing a watcher. Avoid a polling substitute or a second cache.
- Keep named normal and explicit loads in React. Preserve latest-response
  protection and wait for an outstanding explicit refresh before issuing a
  later normal view request. Rust may execute asynchronous commands out of
  submission order. A watcher event itself needs no refresh barrier because
  its invalidation has already happened.
- Move the initial request out of the hook's mount effect. After both listener
  attempts settle, show registration errors as today and load even on rejection.
  Ignore late setup completion after unmount and dispose late subscriptions.
  If registration never settles, the automatic first view waits too. Add no
  timeout. Keep user drafts, selections made during append, modal focus and
  independent action errors intact.

## Boundaries and verification

Keep the Tauri payloads, dependencies, log format, CLI, settings policy and
archive algorithm unchanged. Leave general component and event cleanup to
package 5. The builder chooses private helper layout and test fixtures within
the repository's existing conventions.

Test real watch events and explicit recovery after a directory change or link
retargeting. Replace tests requiring timed recovery with tests of the new
trigger. Exercise cache invalidation before emission, read failure followed by
search and recovery, settings transitions, append warnings, archive outcomes,
listener failure and cleanup, and overlapping requests. Retain desktop coverage
of external edits. Run the repository checks and record only verified platform
results.
