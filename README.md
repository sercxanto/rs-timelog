# rs-timelog

rs-timelog is a desktop time tracker for Windows, macOS and Linux. It is compatible with
[gtimelog](https://github.com/gtimelog/gtimelog) and uses the same `timelog.txt`: you can keep
using gtimelog on that file, one program at a time.

As in gtimelog, you write down an activity when you have finished it. Each line of the file holds
the time an activity ended and what it was:

```text
2026-11-26 08:30: arrived
2026-11-26 09:15: Project A: Review
2026-11-26 10:00: Mail
2026-11-26 10:20: Coffee **
```

Not to be confused with `rtimelog`: it also uses a file called `timelog.txt`, but in an
incompatible format (`+project @task`).

## Status

Stage 4 adds desktop integration, live settings and German
localization. There is no release yet. Earlier macOS and Windows test packages were used on
native desktops. See the [outstanding desktop checks](docs/open-points.md) for the current builds.

What works:

- The window shows work and slacking for a day, week or month. You can browse periods, group
  entries by title or category, and search. See [Reviewing entries](#reviewing-entries).
- You can preview, copy and save text reports for a day, week, month or custom date range. See
  [Reports](#reports).
- Typing a text and pressing Enter (or **Add**) appends an entry ending now, or at a time you give
  in front of the text. `**` in the text marks slacking, `***` marks an entry that counts towards
  neither total. While you type, earlier entries are suggested. See
  [Adding entries](#adding-entries).
- An entry is a single line. Pasting or dropping text with a line break between its parts into the
  field inserts nothing and says why. Line breaks at the start or end of such text do no harm.
- rs-timelog changes the log file only by appending to its end. It does not append to a file saved
  as UTF-16 (one starting with a UTF-16 byte order mark): save such a file as UTF-8 first.
- Lines that are not entries, entries out of order, invalid UTF-8 and a byte order mark are
  reported with their line numbers. Blank lines and comments starting with `#` are fine.
- The file is read again when it changes, when the window gets the focus and on **Reload**.
  **Open in editor** opens it in the program your system uses for it. Use that to correct entries.
- At the first start, rs-timelog looks for your gtimelog file and takes over gtimelog's settings
  once.
- rs-timelog runs only once. Starting it a second time brings the window of the first one to the
  front and puts the cursor into the entry field. On Linux this needs a desktop session bus, which
  desktops have; without one, a second start is not prevented.
- The [Settings dialog](#settings) changes the active log, view, reporting and language without
  restarting. The [desktop controls](#desktop-controls) support keeping the app available and
  starting it when you log in.
- A command line tool prints day, week and month totals, to compare them with gtimelog.

CSV export is still pending.

Not planned for version 1: editing entries in rs-timelog, including the last one. Correct them in
your editor.

## Installation

A release will offer the files below. For a test build, sign in to GitHub, open a successful run
under **Actions**, and download the artifact for your system. Unzip that download to get the
listed files. `<version>` stands for the version number.

| System | Actions artifact | File | Kind |
| --- | --- | --- | --- |
| Windows (x64) | `rs-timelog-windows-latest` | `rs-timelog_<version>_x64-setup.exe` | installer |
| Windows (x64) | `rs-timelog-windows-latest` | `rs-timelog_<version>_x64-portable.exe` | runs without installation |
| macOS (Apple Silicon and Intel) | `rs-timelog-macos-latest` | `rs-timelog_<version>_universal.dmg` | disk image |
| macOS (Apple Silicon and Intel) | `rs-timelog-macos-latest` | `rs-timelog_<version>_universal.app.zip` | zipped app |
| Linux (x86_64) | `rs-timelog-ubuntu-22.04` | `rs-timelog_<version>_amd64.deb` | package (Debian, Ubuntu) |
| Linux (x86_64) | `rs-timelog-ubuntu-22.04` | `rs-timelog_<version>_amd64.AppImage` | runs without installation |

The packages are not signed with a publisher certificate, so Windows and macOS warn about them.
The [command line tool](#comparing-totals-with-gtimelog) is not among these files.

### Windows

Run the installer, or start the portable `.exe` from any folder.

If SmartScreen stops it ("Windows protected your PC"), choose **More info**, then **Run anyway**.

rs-timelog needs the Microsoft Edge WebView2 runtime. Windows 11 and current Windows 10 include
it. The installer downloads it if it is missing. To use the portable `.exe` on a system without
it, install Microsoft's WebView2 Runtime first. Both versions use the same [settings](#settings).

### macOS

Open the disk image and drag rs-timelog to Applications, or unzip the `.app.zip` and move the app
where you want it.

The app is not signed with an Apple certificate and not notarized; it only carries an ad-hoc
signature.

- From macOS 15 on, open it once, close the warning, then go to **System Settings →
  Privacy & Security** and choose **Open Anyway**.
- On older versions, Control-click the app, choose **Open**, then confirm with **Open**.

macOS may instead call the downloaded app damaged. In that case remove the quarantine mark that
downloads get, in a terminal (adjust the path if the app is not in Applications), then open the app
again:

```sh
xattr -dr com.apple.quarantine /Applications/rs-timelog.app
```

This switches the check off for the app, so do it only for a download from this project's GitHub
pages.

### Linux

The CI builds these files on Ubuntu 22.04, so they are meant for that release or newer
distributions.

- **`.deb` (recommended):** install it with your software installer, or in the folder of the file
  with `apt`:

  ```sh
  sudo apt install ./rs-timelog_<version>_amd64.deb
  ```

  APT installs GTK 3, WebKitGTK 4.1, Ayatana AppIndicator and `xdg-utils` as needed.
  If APT cannot find WebKitGTK 4.1 on Ubuntu 22.04, check that the `jammy-updates` source includes
  `universe` and run `sudo apt update`. If APT reports that the system already has unmet dependencies
  and asks you to run `apt --fix-broken install`, run `sudo apt --fix-broken install` and review the
  proposed changes before accepting. Then retry the local package install. The app appears in the
  application menu after installation and can be pinned to the dock.
- **AppImage:** make the file executable and start it:

  ```sh
  chmod +x rs-timelog_<version>_amd64.AppImage
  ./rs-timelog_<version>_amd64.AppImage
  ```

  For a GNOME dock favorite that can start the app after it exits, open the AppImage in
  [Gear Lever](https://github.com/mijorus/gearlever) and integrate it. This registers an application
  menu entry that points to the AppImage's saved location. If you previously pinned a window
  started from the raw AppImage, remove that favorite. In the GNOME Activities overview, find the
  integrated entry, launch it, and add that entry to Favorites. Keep the integrated file at the
  location managed by Gear Lever. Both Linux packages use the same name and window class, so use
  one of the packaged versions for dock integration to avoid ambiguous window grouping. See also
  the [known limitations](#known-limitations).

Both packages disable WebKit's accelerated compositing by default to avoid a blank window on
some Linux desktops. To test accelerated compositing on your desktop, launch the executable or
AppImage with `WEBKIT_DISABLE_COMPOSITING_MODE=0` in its environment.

## First start

As long as rs-timelog has no settings file, it starts with a dialog.

### Log file

gtimelog keeps its `timelog.txt` in one folder, which rs-timelog determines the way gtimelog 0.12
does, on every system. `~` is your home folder (on Windows your user profile folder).

- If the variable `GTIMELOG_HOME` is set and not empty, it is the folder the variable names.
- If `GTIMELOG_HOME` is not set and the folder `~/.gtimelog` exists, it is `~/.gtimelog`.
- Otherwise, which includes a `GTIMELOG_HOME` that is set but empty, it is the XDG folder:
  `$XDG_DATA_HOME/gtimelog`, or `~/.local/share/gtimelog` if `XDG_DATA_HOME` is not set or empty.

The dialog offers the `timelog.txt` found in this folder first, followed by those found in
`~/.gtimelog` and in the XDG folder, as far as these are other folders. The first file offered is
preselected. If gtimelog's folder holds no file, the offered ones are not those your gtimelog
uses, so check the selection.

You can also:

- pick any existing file with **Choose other file…**
- select **Create new file at …**, which creates `timelog.txt` in gtimelog's folder, along with the
  folder if it is missing. gtimelog finds the file there, also if you install it later. This choice
  is preselected if nothing was found, and not shown if that file already exists.

rs-timelog needs an absolute path. If a variable names a relative folder, for example
`GTIMELOG_HOME=logs`, using or creating a file there from the list fails with a message. Pick a file
with **Choose other file…** instead; if there is none in that folder yet, create an empty
`timelog.txt` there first.

**macOS:** apps started from the Dock or Finder do not see environment variables set in your shell,
such as `GTIMELOG_HOME` or `XDG_DATA_HOME`, so the dialog does not know a folder named by one of
them. Pick your file there with **Choose other file…**; if there is none yet, create an empty
`timelog.txt` in that folder first.

### Settings taken over from gtimelog

rs-timelog reads gtimelog's settings once and never writes to them. It uses the first of:

1. gtimelog's GSettings (`org.gtimelog`), read with the `gsettings` program, if gtimelog has
   stored its settings there
2. the file `gtimelogrc` in the folder chosen as for the [log file](#log-file), except that the
   XDG folder is `$XDG_CONFIG_HOME/gtimelog`, or `~/.config/gtimelog`
3. the defaults

The dialog says where the settings come from and which ones are taken over, and shows the work
hours, office hours and start of the day that will apply. **Continue** saves the settings file with
the chosen log file. If you close the window instead, no settings are saved. An existing log file is
not changed.

## Adding entries

Type what you have done into the field below the daily totals and press Enter or **Add**. The entry
ends now, and the field is empty at once, so you can go on typing. An entry is one line.

`**` in the text marks slacking, `***` an entry that counts towards neither total.

### Time corrections

If you forgot to enter something, say when it ended at the start of the text:

| You type | The entry ends |
| --- | --- |
| `09:30 Review` | at 09:30 |
| `-15 Mail` | 15 minutes before now |
| `+20 Mail` | 20 minutes after the last entry of the day |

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

| Key | Effect |
| --- | --- |
| ↓ and ↑ | select a suggestion; ↑ goes back to your own text |
| Enter | puts the selected suggestion into the field; Enter again adds it |
| Escape | closes the list until you type again |
| Page Up and Page Down | step back and forward through the earlier entries that start with what you typed (capitals matter here), without the list |

A time correction you typed stays in front of the suggestion you pick. Suggestions come from the
last 1000 different entries. Set `completion = false` in the [settings](#settings) to switch the
list off; Page Up and Page Down still work.

## Reviewing entries

Use **Period** to select a day, week (Monday to Sunday) or calendar month. Use the arrow buttons
to move by one period and **Today** to return to the period containing the current virtual day.
A view following today advances automatically at virtual midnight. You can also use Alt+Left,
Alt+Right and Alt+Home when focus is outside an editable field.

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

Open **Reports…** to preview the period being viewed, or choose another period or a custom date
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

## Settings

Open **Settings** (**Einstellungen** in German). **Save** applies the changes right away.
**Cancel** or Escape discards the draft.

| Field | What it controls |
| --- | --- |
| Work per day and office hours per day | Work and attendance goals. Use a value from 0 to 24 for each. A zero hides that goal. |
| Virtual midnight | The local time when a new day starts for entries, totals and reports. |
| Default view | Chronological, grouped by activity title, or summarized by category. |
| Activity order | Start time, name, duration, or task list. Task list currently sorts by name. |
| Report style and name | Start with a plain or categorized report, and optionally include your name in report headings. |
| Show suggestions while typing | Controls the suggestions list. Page Up and Page Down still browse entries. |
| Log file | Use the default log from the first-start rules or pick an existing log file. Changing the path changes the entries, suggestions and totals to match that file. |
| Language | English, German, or the system language. English is used for other system languages. Reports follow the same choice. |
| Keep running in the system tray when the window closes | Available on Windows and Linux. See [Desktop controls](#desktop-controls). |
| Start rs-timelog when I log in | Registers the current app for your account. The dialog also shows the system's registration status. |

### Desktop controls

- **Windows and Linux.** By default, closing the window quits. Enable **Keep running in the system
  tray when the window closes** to hide the window if a tray is available. The tray menu can
  bring it back, open the active log in your editor, or quit. On Windows, clicking the tray icon
  also brings the window back. Starting rs-timelog again opens the existing window with focus in
  the entry field.
- **GNOME.** Without an AppIndicator extension, GNOME may hide the tray icon. Reopen rs-timelog
  from its desktop launcher to show the existing window, or use **Quit** in the window.
- **macOS.** The red window button and Cmd+W hide the window. While rs-timelog is active, choose
  **Window → Show Window** (**Fenster → Fenster zeigen**) or press Control+0 to bring it back.
  You can also click the Dock icon or choose **Show window** from the tray menu. Use Cmd+Q or
  **Quit** to stop the app.

Login startup opens the usual window. Keep a portable executable or AppImage in a fixed location.
On macOS, move rs-timelog to Applications or another permanent folder before registering it.
Turning off the option in Settings removes or disables its registration. If the saved preference
and the actual registration differ, **Apply the saved preference on Save** makes the operating
system use the saved value.

### TOML settings file

The first start creates `settings.toml`. Settings shows the file's location:

| System | Location |
| --- | --- |
| Linux | `~/.config/io.github.sercxanto.rs-timelog/settings.toml` (below `$XDG_CONFIG_HOME` instead of `~/.config` if that is set to an absolute path) |
| macOS | `~/Library/Application Support/io.github.sercxanto.rs-timelog/settings.toml` |
| Windows | `%APPDATA%\io.github.sercxanto.rs-timelog\settings.toml` |

After editing the file by hand, open Settings and choose **Reload settings**. This discards
unsaved edits in the dialog and reads the current file. **Reload** in the main window reads the
log file. If you delete the settings file, the next start is a first start again.

All keys are optional and belong at the top of the file, without a `[section]` header.

| Key | Default | Meaning and allowed values |
| --- | --- | --- |
| `log-file` | unset | absolute path or a path starting with `~/` |
| `virtual-midnight` | `"02:00"` | start of the virtual day as `"HH:MM"` |
| `hours` | `8.0` | hours of work per day, from 0 to 24 |
| `office-hours` | `9.0` | hours of presence per day including breaks, from 0 to 24 |
| `detail-level` | `"chronological"` | `"chronological"`, `"grouped"` or `"summary"` |
| `log-order` | `"start-time"` | `"start-time"`, `"name"`, `"duration"` or `"task-list"` |
| `report-style` | `"plain"` | `"plain"` or `"categorized"` |
| `name` | `""` | your name for report headings |
| `completion` | `true` | suggestions while typing, `true` or `false` |
| `language` | unset | system language if omitted, or select `"en"` or `"de"` |
| `autostart` | `false` | saved login-startup choice, `true` or `false`. Use the dialog to update the system registration. |
| `close-to-tray` | `false` | keep running when closed on Windows and Linux, `true` or `false` |

Example:

```toml
log-file = "~/timelog/timelog.txt"
virtual-midnight = "03:00"
```

On Windows, put paths in single quotes, so that backslashes are taken literally:

```toml
log-file = 'C:\Users\you\timelog\timelog.txt'
```

- Use an absolute path for `log-file`, or one starting with `~/` for your home folder. Without
  `log-file`, or with an empty one, rs-timelog uses the one place gtimelog would use (see
  [Log file](#log-file)).
- If the log file does not exist, the window says so, and the first entry creates it. If its folder
  does not exist either, the window says so and adding entries fails: rs-timelog does not create
  the folder. (Only the [first start](#log-file) creates folders, along with a new log file.)
- Settings lists unknown keys and preserves them when saving. Use the spelling in the table for
  keys rs-timelog understands. For example, use `virtual-midnight` and `completion` for the
  corresponding gtimelog settings.

### Invalid settings file

The file is invalid if it has a syntax error, or a value of the wrong type or outside the allowed
ones. rs-timelog then leaves it as it is, shows a warning which names the log file in use, and
**uses the defaults for all settings except `log-file`**:

- **The `log-file` entry can still be read** (the rest of the file is the problem): that log file is
  used.
- **There is no `log-file` entry** (commented lines do not count): the default log file is used, as
  with a valid file without one.
- **There is a `log-file` entry that cannot be read,** for example a Windows path in double quotes
  or a value that is not text, or **the settings file cannot be read at all** (for example because
  it is not saved as UTF-8): the window shows the default log file, but **adding entries is
  disabled**. Nothing is written to any log file.

Adding is also disabled if rs-timelog cannot be sure which entry is meant, for example with two
`log-file` lines, or one below a `[section]` header. Settings shows the problem and names the
affected key when it can identify it. Correct the file in an editor, then choose **Reload
settings** in the dialog.

## Comparing totals with gtimelog

`rs-timelog-cli` prints the totals of a day, its week (Monday to Sunday) and its calendar month,
so you can check them against what gtimelog reports for the same periods. It is not part of the
packages or of releases.

### Getting the tool

The CI is set up to build it for every system and to attach it to each run as an artifact of its
own. Open a run on the repository's GitHub Actions page and download the artifact for your system.
This needs a GitHub account, and GitHub deletes artifacts after a while (by default 90 days). The
download is a zip file which holds:

| System | Artifact | File |
| --- | --- | --- |
| Linux (x86_64) | `rs-timelog-cli-ubuntu-22.04` | `rs-timelog-cli_<version>_linux_x86_64.tar.gz` |
| Windows (x64) | `rs-timelog-cli-windows-latest` | `rs-timelog-cli_<version>_x64.exe` |
| macOS (Apple Silicon and Intel) | `rs-timelog-cli-macos-latest` | `rs-timelog-cli_<version>_macos_universal.tar.gz` |

It is a command line program: run it in a terminal.

- **Linux** (Ubuntu 22.04 or newer distributions): unpack it, which gives an executable file.

  ```sh
  tar -xzf rs-timelog-cli_<version>_linux_x86_64.tar.gz
  ./rs-timelog-cli totals
  ```

- **macOS** (these steps are untried): unpack it and run it. The tool is not signed with an Apple
  certificate. If macOS refuses to run it, remove the quarantine mark that downloads get, with the
  `xattr` command.

  ```sh
  tar -xzf rs-timelog-cli_<version>_macos_universal.tar.gz
  xattr -d com.apple.quarantine rs-timelog-cli   # only if macOS refuses to run it
  ./rs-timelog-cli totals
  ```

- **Windows** (these steps are untried): in PowerShell, in the folder of the file. If Windows blocks
  the downloaded file, `Unblock-File` removes the block; if SmartScreen stops it, choose **More
  info**, then **Run anyway**.

  ```powershell
  Unblock-File .\rs-timelog-cli_<version>_x64.exe
  .\rs-timelog-cli_<version>_x64.exe totals
  ```

Instead, you can build and install it yourself. You need a current stable
[Rust](https://rustup.rs/) toolchain; run this in a copy of this repository:

```sh
cargo install --locked --path crates/timelog-cli
```

### Using it

The examples call it `rs-timelog-cli`; use the name and path of your file.

```sh
rs-timelog-cli totals --date 2026-11-26
```

```text
File:             /home/you/.local/share/gtimelog/timelog.txt
Date:             2026-11-26
Virtual midnight: 02:00

         Work  Slacking
Day      1:30      0:20
Week     9:30      0:20
Month    9:30      0:20
```

The tool does **not** read the settings of rs-timelog or gtimelog. It uses the log file in the
place gtimelog would use and a virtual midnight of 02:00. If yours differ, say so:

```sh
rs-timelog-cli totals --date 2026-11-26 --file path/to/timelog.txt --virtual-midnight 03:00
```

- Week and month cover the whole week and month, including days after `--date`.
- Without `--date` it reports today. `--date` takes the form `YYYY-MM-DD` only: `26-11-26` and
  `2026-1-5` are rejected.
- Suspicious lines are listed on standard error. `--json` prints JSON.
- For a file with a byte order mark or invalid UTF-8, results can differ: gtimelog 0.12 drops the
  first line after a byte order mark and cannot read invalid UTF-8, rs-timelog reads both.

The tool can also append entries; see `rs-timelog-cli append --help`. It understands
[time corrections](#time-corrections) too. Put `--` in front of a text that starts with `-`, or
the tool takes it for an option:

```sh
rs-timelog-cli append -- -15 Mail
```

## Known limitations

- Changes to the log file are not noticed by themselves if the file is a symbolic link to a file in
  another folder, or if its folder was missing at start or removed while rs-timelog was running.
  Reading on focus and **Reload** still work; a restart restores watching a folder that is back.
- What to do after an error when adding an entry depends on what the message says:
  - Nothing was written: you can try again. The text comes back into the field if it is empty.
    If you have typed something else by then, the message names the text that was not added.
  - Part of the entry may be in the file: look at the end of the file before trying again. With
    new text in the field the message says "Maybe not added" and the text; otherwise the text
    comes back.
  - The system could not confirm that the entry is on the disk, or the entry was added but the file
    could not be read again: the entry counts as added, so do not add it again. These messages stay
    until you add the next entry.
- **AppImage.** Your editor and the first-start `gsettings` command inherit the AppImage's library
  settings. The Ubuntu Xfce/X11 package test passed with Mousepad and the distribution's gtimelog
  schema. Library conflicts can still affect other desktop setups. The `.deb` uses the system
  libraries.
- On Linux, if no program is set up to open the file, **Open in editor** may do nothing without
  saying so.

## License

[Apache License 2.0](LICENSE). gtimelog is licensed under the GPL-2; rs-timelog is a separate
implementation and contains none of its code or test data.
