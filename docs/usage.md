# Using rs-timelog

[Overview](../README.md) · [Installation](installation.md) · [Settings](settings.md)

## First start

The first launch asks which log file to use. Check the proposed file, choose your
intended existing time log, or create a new `timelog.txt` at the suggested location. If you already
use gtimelog, select its file to keep your history. Use the two programs one at a time.

The dialog also shows any settings imported from gtimelog. **Continue** saves your
selection; closing the dialog leaves it unsaved and does not change an existing log.
You can change the log file and preferences later with **Settings…** in the [menu](#the-header-bar).

For nonstandard paths, environment variables and the import rules, see
[log file location](settings.md#log-file-location) and
[settings taken over from gtimelog](settings.md#settings-taken-over-from-gtimelog).
On macOS, use **Choose other file…** for a location supplied through shell variables:
apps opened through Finder or the Dock do not receive those variables.

## Your log file

rs-timelog changes the file only by appending to its end, with one exception: if you turn it on,
[archiving](#archiving-old-entries) shortens the file by moving old months out of it. Correct
existing entries with **Open in editor** (in the [menu](#the-header-bar)); editing inside
rs-timelog is not available. The file is read again when it changes, when the window gets focus, and on
**Reload log** in the menu, subject to the
[file-watching limitations](#known-limitations).

Invalid lines, out-of-order entries, invalid UTF-8, NUL characters and a byte order mark are
reported with line numbers. Blank lines and comments starting with `#` are allowed. A file
starting with a UTF-16 byte order mark cannot be appended to; save it as UTF-8 first.

Other encodings are not guessed. A file in another encoding, such as Windows-1252, shows invalid
UTF-8, and one in UTF-16 without a byte order mark shows NUL characters. The warning then says that
the file is not entirely UTF-8. rs-timelog still adds new entries, in UTF-8, so save the file as
UTF-8 in your editor to keep it from mixing two encodings.

## Adding entries

Type what you have done into the field below the daily totals and press Enter or **Add**. The entry
ends now, and the field is empty at once, so you can go on typing. An entry is one line.
Pasting text with a line break between its parts inserts nothing and explains why.
Line breaks at the start or end are trimmed. Text dropped into the field uses the same
validation when the platform delivers it. Dropping a file onto the window does nothing.
Native text dropping works on Windows; on macOS it is still [unverified](open-points.md#unverified-checks).

`**` in the text marks slacking, `***` an entry that counts towards neither total.

### Time corrections

If you forgot to enter something, say when it ended at the start of the text:

| You type       | The entry ends                             |
| -------------- | ------------------------------------------ |
| `09:30 Review` | at 09:30                                   |
| `-15 Mail`     | 15 minutes before now                      |
| `+20 Mail`     | 20 minutes after the last entry of the day |

The time and the text must be separated by a space. The time is not part of the text that is
saved. With a correction that is not allowed, or none at all, the text is saved unchanged and the
entry ends now:

- The time must not be in the future, and not before the last entry in the file.
- `+N` and `-N` take N from 1 to 199, without a leading zero.
- `+N` is no correction if there is no entry yet on the current (virtual) day: the text is then
  saved unchanged and the entry ends now.
- `HH:MM` before the virtual midnight counts as a time of the next calendar day, because the day
  has not ended yet.
- Digits are ASCII digits, and the space can be any white space character.

### Suggestions

While you type, the earlier entries that contain the characters you typed in this order appear in a
list above the field. Case does not matter, and every typed character needs a place of its own in
the suggestion: `ml` finds `Mail`, but `ll` does not. The list shows the entries used last first,
at most 50 of them.

| Key                   | Effect                                                                                                                    |
| --------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| ↓ and ↑               | select a suggestion; ↑ goes back to your own text                                                                         |
| Enter                 | puts the selected suggestion into the field; Enter again adds it                                                          |
| Escape                | closes the list until you type again                                                                                      |
| Page Up and Page Down | step back and forward through the earlier entries that start with what you typed (capitals matter here), without the list |

A time correction you typed stays in front of the suggestion you pick. Suggestions come from the
last 1000 different entries. Set `completion = false` in the [settings](settings.md#toml-settings-file) to switch the
list off; Page Up and Page Down still work.

## Reviewing entries

### The header bar

The top row works like gtimelog's header bar: a linked group of three icon buttons on the left,
the heading of the period in the middle and a menu button (☰) on the right. In a narrow window
only the heading wraps; the buttons stay on one row.

- **Previous** (‹) and **Next** (›) move by one period. **Today** (the house icon) returns to the
  period containing the current virtual day. Each button has a tooltip, and you can also use
  Alt+Left, Alt+Home and Alt+Right even while typing on Linux and Windows. On macOS,
  use Option with these keys outside editable fields.
- **Next** is disabled, and Alt+Right does nothing, when the next period would start after
  today. In a week or month view whose next period has already begun, **Next** goes to today
  instead of a later date, so the view never shows the future.
- The menu button opens a menu with **Reload log**, **Open in editor**, **Reports…**,
  **Archive old entries…** (only while [archiving](#archiving-old-entries) is turned on),
  **Settings…**, **Keyboard shortcuts**, **About rs-timelog** and **Quit rs-timelog** (Ctrl+Q).
  Open it with a click, F10, or with Enter, Space or ↓ on the focused button; move with ↑, ↓, Home
  and End, choose with Enter,
  and close it with Esc or a click outside. **About rs-timelog** shows the version, the project
  and gtimelog websites and the licence. The tray menu is unchanged.
- On Linux and Windows there is no separate menu bar; the menu button holds every action. On
  macOS the system menu bar stays as well, and the menu button is shown there too.

A view following today advances automatically at virtual midnight.

### Keyboard shortcuts

The shortcuts are those of gtimelog. On macOS, Command takes the place of Alt and Ctrl, because
Option with a digit types a character there. While a dialog is open, main window shortcuts
are inactive, including Ctrl+Q. The native macOS Quit command (⌘Q) remains available.
**Keyboard shortcuts** in the menu lists the shortcuts for your platform.

| Action                              | Linux and Windows   | macOS      |
| ----------------------------------- | ------------------- | ---------- |
| Chronological, grouped, by category | Alt+1, Alt+2, Alt+3 | ⌘1, ⌘2, ⌘3 |
| Day, week, month                    | Alt+4, Alt+5, Alt+6 | ⌘4, ⌘5, ⌘6 |
| Search                              | Ctrl+F              | ⌘F         |
| Go to the entry field               | Ctrl+L              | ⌘L         |
| Open in editor                      | Ctrl+E              | ⌘E         |
| Reports                             | Ctrl+D              | ⌘D         |
| Settings                            | Ctrl+P              | ⌘,         |
| Open the menu                       | F10                 | —          |
| Keyboard shortcuts                  | Ctrl+?              | ⌘?         |
| Quit                                | Ctrl+Q              | ⌘Q         |

On Linux and Windows, Alt+Left, Alt+Right and Alt+Home go to the previous period, next
period and today, including in the entry and search fields. On macOS, use ⌥Left, ⌥Right
and ⌥Home outside editable fields. In text fields, ⌥Left and ⌥Right move by word.

gtimelog's shortcuts for sorting, the task list, editing the last entry
and sending reports have no counterpart, as rs-timelog does not have these functions.

### Period, view and search

Use **Period** to select a day, week (Monday to Sunday) or calendar month.

Use **View** to list entries in time order, group them by activity title, or summarize work by
category. Chronological rows show the duration (`0 h 35 min`), the start and end times
(`09:00–09:35`) and the activity text. Work durations appear in orange and time ranges in green;
break rows are gray. The first entry of each virtual day shows zero minutes and equal start and
end times. The day heading shows the selected weekday, full date and ISO week number.

Grouping by title keeps work and slacking separate. A colon followed by a space
separates a category from the activity title, as in `Project A: Review`.

**Search** matches part of a title, including its category, in chronological and grouped views.
In the category view it matches category names. Capitalization matters. Search shows the time
for matching entries. Each entry keeps its original interval and duration and the regular period totals still
cover all entries.

### Footer

Week and month views show work, slacking and averages per day with entries. For the day shown:

- **Work** and **Slacking** of the day, with the sums of its week (Monday to Sunday) and the
  average per day on which there is an entry.
- Only for today:
  - **Time left**: `hours` minus the work of the day, counting the time since the last entry as
    work, and the time at which the day's work is done if you go on working. Once it is done, it
    says when that was and how much overtime there is. A `**` in the field counts the time since
    the last entry as slacking instead.
  - **At office**: the work and slacking of the day plus the time since the last entry, with what
    is left of `office-hours`, or the overtime.
- Daily totals stand above the entry row. Durations use hours and minutes (`2 h 5 min`);
  projected clock times use `HH:MM`. Week and month summaries keep the `H:MM` duration format.
- The time since the last entry stands to the left of the entry field, followed by **Add**
  (**Hinzufügen** in German). Before today’s first entry, the field and button are available
  without a timer. Suggestions open above the field.

It is updated every 5 seconds and whenever you change the text. `hours = 0` hides the time left,
`office-hours = 0` the time at the office.

## Reports

![Categorized daily report with a text preview and Copy and Save controls](images/report.png)

Report preview in the Linux app, using the same sample day as the README.

Choose **Reports…** in the menu to preview the period being viewed, or choose another period or a custom date
range. Both dates of a custom range are included, using your virtual midnight. Reports cover the
whole selected period, regardless of the search in the main window.

**Plain** lists activities and category totals. **Categorized** lists activities under their
categories and summarizes the categories by duration. **Copy** and **Save…** use the preview text.
Saving creates a UTF-8 text file at a new path. Choose a fresh filename if the one you want is
already in use. The selected interface language also controls the report headings and duration
labels. Activity titles, categories, tags and your name are kept as entered.

## Archiving old entries

If your log grows over the years, rs-timelog can move old months out of `timelog.txt` into one
file per month, so that the file stays short in your editor. Archiving is off by default; with it
off, rs-timelog behaves as described elsewhere in this guide. Turn it on with **Archive old
entries** in [Settings](settings.md#settings-dialog). It never archives without your
confirmation.

Archived entries are no longer part of the views, reports, footer totals or suggestions in
rs-timelog, which does not read archive files and cannot move entries back. They stay in the
archive files, which are ordinary gtimelog log files.

### What moves where

- **Which months.** Entries belong to the month of their virtual day, so an entry at 01:30 on
  1 November belongs to October if the virtual midnight is 02:00. A day is never split. The
  current month and the **Months to keep** complete months before it (2 by default) stay in
  `timelog.txt`; everything earlier is archived. On 8 December 2026 with the default, October and
  November stay, and September 2026 and every earlier month are archived.
- **Which lines.** The lines to archive are the start of the file up to the line of the last
  entry of an archived month. Comments and blank lines in that part go with it, those after it
  stay. Lines are copied unchanged, line endings included. A byte order mark stays at the start
  of `timelog.txt`.
- **Where.** Each month goes to `<archive folder>/<YYYY>/timelog_<YYYY>-<MM>.txt`, for example
  `archive/2026/timelog_2026-09.txt`. The archive folder is the folder `archive` next to the log
  file unless you chose another one in the settings. Missing folders are created when you first
  archive. If a month's file already exists, the entries are appended to it, but only if its
  latest entry is earlier than the earliest entry being added. If it already ends with exactly
  these lines, for example from an earlier attempt that did not finish, they are not added again.

### The notice, the menu item and the confirmation

When at least one complete month is due, a bar above the list says, for example, “September 2026
can be archived (412 entries).” or “January 2017 to September 2026 can be archived (34,120
entries).” It offers **Archive…** and
**Later**. **Later** hides the bar until you start rs-timelog again. The bar counts the valid
entries that are due; whether archiving would be refused (see below) only shows when you run it.

You can also choose **Archive old entries…** (**Alte Einträge archivieren…** in German) in the
[menu](#the-header-bar), above **Settings…**. The menu item and the bar open the same dialog. It
names the months and the number of entries, the archive folder, and tells you to close
`timelog.txt` in your editor and in gtimelog first, so that they do not overwrite the shortened
file. **Archive** starts archiving, **Cancel** closes the dialog. If nothing is due, the dialog says
so and names the oldest month that stays in the log file; **Archive** is then disabled. After a
success, a status message at the bottom of the window says how many entries moved and where to.

### What happens while archiving

1. The log file is read, and a full copy of it is written to `timelog-backup.txt` in the archive
   folder.
2. The month files are checked and written.
3. A marker file `archiving-in-progress` is written to the archive folder. It records the path of
   the log file, which part is to be removed and a checksum.
4. The log file is read once more. If it differs in any way from the first reading, for example
   because an editor saved it meanwhile, it is not shortened: rs-timelog removes the marker and the
   backup and says that the file changed. The month files already hold the entries; trying again
   recognises them and does not add them twice.
5. The log file is rewritten in place, so links, permissions and programs that have it open keep
   working.
6. The marker and the backup are removed.

The backup is temporary. It exists only while archiving runs, or after an interruption that needs
your attention (see below). A backup left from such an interruption is replaced by the next
archiving.

### When archiving refuses

Archiving stops before it changes anything, and says why, if

- the log file is UTF-16 text (it starts with a UTF-16 byte order mark), or an archive file it
  would append to is;
- lines among those to archive are not entries (comments and blank lines are fine). The message
  names the line numbers. Correct them in the editor and try again;
- entries are out of order across months: an entry of an archived month stands after an entry of a
  kept month, or an entry stands after an entry of a later month. The message names the line
  numbers. Sort them in the editor and try again. Entries out of order within one month do not
  block archiving; they go to that month's file as they are, still unsorted;
- an existing archive file already holds an entry that is not earlier than the earliest one to add.
  The message names the file and the two times;
- the archive folder cannot be used: it is neither absolute nor starting with `~/`, a file
  cannot be written there, or it holds the marker of an unfinished archiving of another log file
  in the same folder. Use a separate archive folder for each log file;
- the log file changed while archiving (see step 4). It is then not shortened.

### After an interruption

If rs-timelog or the computer stops while the log file is being rewritten, the marker and the
backup stay. While archiving is on, rs-timelog looks for them when it shows the log and before it
adds an entry, in the archive folder of the current settings. If the log file is complete either
way, that is, shortened or still as before, it removes marker and backup and you notice nothing.

Otherwise a red notice says that archiving was interrupted and where the backup of the log file is,
adding entries is refused until you have dealt with it, and archiving does not run. To resolve it:

1. Choose **Open archive folder** and check `timelog.txt` against `timelog-backup.txt`, the copy
   from before. The month files in the archive folder already hold the archived entries, so
   `timelog.txt` should hold the rest of the backup. If it is damaged or lacks entries, restore
   them from the backup.
2. When the log file is as you want it, choose **Dismiss**. This removes the marker. The backup
   stays until you delete it, or until the next archiving replaces it.

## Differences from gtimelog

rs-timelog behaves like gtimelog 0.12 unless this list says otherwise.

- **Order of the suggestions:** the entries used last come first, and there are at most 50.
  gtimelog shows all that fit, with the oldest on top.
- **Suggestion matching:** each typed character needs its own place in the suggestion. gtimelog lets one
  place fit several characters, so there `ll` finds `Mail`.
- **Time correction and suggestions:** a time correction typed in front of the text stays in front
  of a suggestion, and of an entry you page to with Page Up and Page Down. gtimelog does not keep
  it.
- **Digits and white space in a time correction:** only ASCII digits count, and white space is what
  Rust counts as white space. gtimelog takes any digit of Unicode, and Python's white space.
- **Time since the last entry:** if the last entry of today lies in the future, the time since it
  is 0, not negative.
- **Keyboard shortcuts:** on macOS, Command takes the place of Alt and Ctrl. Ctrl+F goes to the
  search field, which is always shown, instead of showing or hiding a search bar, and Ctrl+D opens
  the Reports dialog instead of a report mode.

- **Unusual log syntax:** timestamp fields accept ASCII digits, not Unicode digits
  or numeric underscores. Tag whitespace also excludes Python's U+001C–U+001F control
  separators. Ordinary timestamps and space-separated tags are unaffected.

## Where warnings go

If something fails in the background, for example watching the log file for changes, rs-timelog
writes a warning to `rs-timelog.log` in its log folder:

- Linux: `~/.local/share/io.github.sercxanto.rs-timelog/logs/`
- macOS: `~/Library/Logs/io.github.sercxanto.rs-timelog/`
- Windows: `%LOCALAPPDATA%\io.github.sercxanto.rs-timelog\logs\`

The file holds only warnings and errors, which can name files and folders but never contain your
entries. At about 1 MB it is set aside under a name with the date, a new one is started, and only
one older file is kept. If rs-timelog cannot write there, it starts all the same and the warnings
only go to the terminal it was started from, if any.

## Known limitations

- On Linux, single-instance behavior requires a desktop D-Bus session. Without one,
  multiple instances can run. Starting again within a normal desktop session brings
  the existing window forward and focuses the entry field.

- rs-timelog detects edits and replacements automatically, including changes to the target of a
  symbolic link in another folder. If a folder is missing, disappears or is recreated, or a link
  changes target, further edits may go unnoticed. Once the file is available, refocus the window
  or choose **Reload log** to read the file and restore watching.
- What to do after an error when adding an entry depends on what the message says:
  - Nothing was written: you can try again. The text comes back into the field if it is empty.
    If you have typed something else by then, the message names the text that was not added.
  - Part of the entry may be in the file: look at the end of the file before trying again. With
    new text in the field the message says "Maybe not added" and the text; otherwise the text
    comes back.
  - The system could not confirm that the entry is on the disk, or the entry was added but the file
    could not be read again: the entry counts as added, so do not add it again. These messages stay
    until you add the next entry.

- On Linux, if no program is set up to open the file, **Open in editor** may do nothing without
  saying so.
