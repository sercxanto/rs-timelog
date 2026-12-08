# Archiving old months

Status: approved by the user 2026-12-08. Amends the [version 1 design](2026-11-26-rs-timelog-design.md),
section 6 “Umgang mit der Logdatei”, and the log-file rule “Append only” in
[CONTRIBUTING.md](../../../CONTRIBUTING.md).

## Intent

The user has kept a time log for about nine years. They open `timelog.txt` in an editor regularly
to correct entries, and entries from years ago only get in the way there. With gtimelog they moved
old entries by hand into monthly files in a separate archive folder. rs-timelog should do this for
them, on request and safely, so that `timelog.txt` stays short and readable.

Once archived, entries are no longer part of rs-timelog's views, reports, footer totals or
suggestions. The user does not need them there.

## Goals, non-goals, anti-goals

- Goal: optionally move every entry of complete months older than a configurable age (default
  2 months) out of `timelog.txt` into one file per month in a user-chosen archive folder.
- Goal: the app offers this when something is due and the user can also start it from the menu.
  It never archives without the user's confirmation.
- Goal: the feature is off by default. With it off, the app behaves exactly as today.
- Non-goal: reading, searching, reporting on or completing from archive files.
- Non-goal: moving entries back from the archive, archive granularities other than months,
  compression, a command-line variant.
- Anti-goal: any entry lost, duplicated or changed unnoticed, in `timelog.txt` or in the archive.
- Anti-goal: `timelog.txt` or an archive file that gtimelog cannot read.
- Anti-goal: rewriting `timelog.txt` while it holds lines the app did not expect (changed by an
  editor or gtimelog after the app read it).

## Constraints

- Every log-file rule in CONTRIBUTING.md still applies, except that this one action may replace
  the contents of `timelog.txt`, in the way described under “Shortening the log”. Normal
  appending is unchanged.
- All access to the log file and to archive files goes through `timelog-file`; the selection of
  what to archive is computed in `timelog-core` without I/O; the interface only displays.
- No new syntax in any file. Archive files are ordinary gtimelog log files.
- gtimelog and an editor may have the file open at the same time (not writing at the same time).

## Approaches

The question was how the app shortens `timelog.txt`, which until now it may only append to.

1. **Write a new file and swap it in** (temporary file in the same folder, then rename over
   `timelog.txt`). `timelog.txt` is never half written. But on Windows the rename fails while
   another program holds the file open, and a symbolic link would be replaced by a plain file
   unless resolved first.
2. **Truncate and rewrite in place, with a full backup copy first (chosen by the user).** Works
   while another program has the file open, keeps the file's identity, permissions and links.
   The risk, a crash between truncating and writing, is covered by the backup and by a marker
   that lets the next start detect and finish or report the interrupted step.
3. In place without a backup. Rejected: a crash at the wrong moment would lose the current,
   not yet archived entries.

## Settings

Three new keys in `settings.toml` and matching fields in the settings dialog:

| Key              | Default | Meaning                                                                    |
| ---------------- | ------- | -------------------------------------------------------------------------- |
| `archive`        | `false` | whether archiving is offered at all                                        |
| `archive-folder` | unset   | absolute path or `~/` path of the archive folder                           |
| `archive-months` | `2`     | how many complete months before the current one stay in `timelog.txt`, 1–99 |

- In the dialog, a checkbox “Archive old entries” (German: “Alte Einträge archivieren”) shows,
  when ticked, the number of months and the folder with a “Choose folder…” button.
- An unset `archive-folder` means the folder `archive` next to the log file. The dialog shows the
  folder that will be used. (Builder call: the folder is created on first archiving, not when
  saving the settings.)
- `archive = true` with an unusable folder setting does not block saving; archiving then reports
  the problem when it runs.

## What gets archived

- Entries belong to the month of their **virtual day** (virtual midnight as configured). An entry
  at 01:30 on 1 November with virtual midnight 02:00 belongs to October. A day is never split
  across two files.
- With `archive-months = 2` on 8 December 2026, October and November stay; September 2026 and every
  earlier month are archived. The current month always stays.
- The lines to archive are a prefix of the file: from the start of the file to the end of the
  line of the last entry that belongs to an archived month. Comment lines and blank lines inside
  that prefix go with it; those after it stay in `timelog.txt`. Within the prefix, each month's
  file gets the lines after the previous month's last entry up to and including its own last
  entry; lines before the first entry go with the first month.
- Lines are copied byte for byte, line endings included. (Builder call: a byte order mark at the
  start of `timelog.txt` stays at the start of `timelog.txt` and is not copied to an archive file.)
- **Archiving is refused** if the file starts with a UTF-16 byte order mark, if the prefix
  contains an invalid line, if any entry of an archived month appears after an entry of a kept
  month (unsorted across the boundary), or if months interleave within the prefix (an entry
  appears after an entry of a later month). The app names the lines, so the user can fix them in
  the editor. Unsorted entries within one month (Builder call: they go into that month's file as
  they are, still unsorted, as the file is never repaired), unsorted entries within the kept
  months, and invalid UTF-8 or a UTF-8 byte order mark do not block archiving.

## Archive files

- Path: `<archive folder>/<YYYY>/timelog_<YYYY>-<MM>.txt`, for example `2020/timelog_2020-01.txt`.
  Missing folders are created.
- A new file gets the month's lines as they are.
- An existing file is only appended to, with the same rules as appending to the log (missing final
  line terminator added first, nothing else changed). Appending is allowed only if the latest
  entry in the file (by time, not by position) is earlier than the earliest entry being added. If the file already ends with exactly the lines to
  be added, they are not added again (a previous attempt got this far). Otherwise archiving stops
  before changing anything and names the file and the overlapping entries.
- Each archive file is synced to disk after writing.

## Shortening the log

Order of steps when the user confirms:

1. Read `timelog.txt` and compute the months, the prefix and the checks above.
2. Write a full copy of what was read to `<archive folder>/timelog-backup.txt` and sync it. The
   backup is temporary: it exists only while archiving runs, or after an interruption that needs
   the user (see below). A backup left from such an interruption is replaced. (The backup file is
   the app's own file; writing it via a temporary file is fine.)
3. Check and write all archive files as above. If a check fails, no archive file has been written
   yet; delete the backup and stop.
4. Write a marker `<archive folder>/archiving-in-progress` that records the log file's path, the
   length of the prefix and a checksum of the bytes read in step 1. Sync it.
5. Read `timelog.txt` again. If it differs from step 1 at all, remove the marker and the backup,
   stop and report that the file changed. The archive files then already hold the months; the next attempt
   recognises them (see “Archive files”).
6. Open `timelog.txt` for writing without replacing it, truncate it, write the remaining bytes in
   one `write_all`, sync.
7. Remove the marker, then delete the backup. Re-read the log as after any change; the file
   watcher will see it as well.

**Recovering an interrupted step 6.** In the app, at start and before every append, if the
archive folder of the current settings holds a marker for the current log file (Builder call:
`rs-timelog-cli` does not check, as it reads no settings and is a comparison tool that is not
shipped; gtimelog does not check either):

- `timelog.txt` equals the backup without its prefix: archiving finished; remove the marker and
  the backup.
- `timelog.txt` equals the backup: step 6 never started; remove the marker and the backup. (The
  archive already holds the months; the next archiving recognises them.)
- anything else: do not append and do not archive. Show a message that archiving was interrupted,
  with the backup's path and an action to open the archive folder. The user fixes the file and
  dismisses the message, which removes the marker. The backup stays; the message says so, and the
  user deletes it when no longer needed (or the next archiving replaces it).

## The interface

- **Due notice.** When archiving is on and at least one complete month is due, a bar above the
  list says, for example, “September 2026 can be archived (412 entries).” or, for several months,
  “January 2017 to September 2026 can be archived (34,120 entries).” with “Archive…” and “Later”.
  “Later” hides it until the next start of the app. The check runs whenever the log is read.
- **Menu.** The menu button gets “Archive old entries…” above “Settings…”, only while archiving is
  on.
- **Confirmation.** Both open the same dialog: the months and the number of entries, the archive
  folder, and the advice to close `timelog.txt` in the editor and in gtimelog first. “Archive” runs
  the steps above; “Cancel” closes it. Nothing due: the dialog says so and shows the oldest month
  that stays.
- **Result.** Success shows briefly how many entries were moved and where. Every refusal or
  failure shows the reason in the app's usual error area, in English and German.

## Changes to binding documents

- CONTRIBUTING.md, “Append only”: allow the archive action as the one exception, with a link to
  this design.
- Version 1 design, section 6: note the exception and link here.
- docs/settings.md and docs/usage.md: describe the settings, the notice, the menu item, the backup
  and the archive layout.

## Left to the builder

Exact names of functions, codes, DTOs and setting fields; wording in both languages; the form of
the checksum; where the check for a due month is triggered in the existing read path; test
placement (core unit tests for month selection and the prefix including virtual midnight and
comments; `timelog-file` tests for each step and each recovery case, including a simulated crash
after truncation; Vitest for notice, menu and dialog; E2E only if cheap).
