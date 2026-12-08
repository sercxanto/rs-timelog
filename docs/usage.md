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

rs-timelog changes the file only by appending to its end. Correct existing entries
with **Open in editor** (in the [menu](#the-header-bar)); editing inside rs-timelog is not
available. The file is read again when it changes, when the window gets focus, and on
**Reload log** in the menu, subject to the
[file-watching limitations](#known-limitations).

Invalid lines, out-of-order entries, invalid UTF-8 and a byte order mark are reported
with line numbers. Blank lines and comments starting with `#` are allowed. A file
starting with a UTF-16 byte order mark cannot be appended to; save it as UTF-8 first.

## Adding entries

Type what you have done into the field below the daily totals and press Enter or **Add**. The entry
ends now, and the field is empty at once, so you can go on typing. An entry is one line.
Pasting text with a line break between its parts inserts nothing and explains why.
Line breaks at the start or end are trimmed. Text dropped into the field uses the same
validation when the platform delivers it. Native text dropping on Windows and macOS
is still [unverified](open-points.md#unverified-checks).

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
  Alt+Left, Alt+Home and Alt+Right when focus is outside an editable field.
- **Next** is disabled, and Alt+Right does nothing, when the next period would start after
  today. In a week or month view whose next period has already begun, **Next** goes to today
  instead of a later date, so the view never shows the future.
- The menu button opens a menu with **Reload log**, **Open in editor**, **Reports…**,
  **Settings…**, **About rs-timelog** and **Quit rs-timelog** (Ctrl+Q). Open it with a click, or
  with Enter, Space or ↓ on the focused button; move with ↑, ↓, Home and End, choose with Enter,
  and close it with Esc or a click outside. **About rs-timelog** shows the version, the project
  and gtimelog websites and the licence. The tray menu is unchanged.
- On Linux and Windows there is no separate menu bar; the menu button holds every action. On
  macOS the system menu bar stays as well, and the menu button is shown there too.

A view following today advances automatically at virtual midnight.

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

- **Unusual log syntax:** timestamp fields accept ASCII digits, not Unicode digits
  or numeric underscores. Tag whitespace also excludes Python's U+001C–U+001F control
  separators. Ordinary timestamps and space-separated tags are unaffected.

## Known limitations

- On Linux, single-instance behavior requires a desktop D-Bus session. Without one,
  multiple instances can run. Starting again within a normal desktop session brings
  the existing window forward and focuses the entry field.

- Changes to the log file are not noticed by themselves if the file is a symbolic link to a file in
  another folder, or if its folder was missing at start or removed while rs-timelog was running.
  Reading on focus and **Reload log** still work; a restart restores watching a folder that is back.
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
