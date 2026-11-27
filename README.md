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

rs-timelog is at stage 1 of 4 and does much less than gtimelog. There is no release yet, and it
has not been run on Windows or macOS yet.

What works:

- The window shows one day: each entry with its end time and duration, and the totals of work and
  slacking. You can go to other days.
- Typing a text and pressing Enter (or **Add**) appends an entry ending now. `**` in the text marks
  slacking, `***` marks an entry that counts towards neither total.
- rs-timelog changes the log file only by appending to its end.
- Lines that are not entries, entries out of order, invalid UTF-8 and a byte order mark are
  reported with their line numbers. Blank lines and comments starting with `#` are fine.
- The file is read again when it changes, when the window gets the focus and on **Reload**.
  **Open in editor** opens it in the program your system uses for it. Use that to correct entries.
- At the first start, rs-timelog looks for your gtimelog file and takes over gtimelog's settings
  once.
- A command line tool prints day, week and month totals, to compare them with gtimelog.

Not there yet:

- **Time corrections.** `10:30 Mail`, `-15 Mail` or `+5 Mail` are not interpreted: the whole text
  is saved as it is, with the current time.
- Auto-completion
- Editing entries in rs-timelog, including the last one
- Grouped and category views, week and month views, search, reports
- Remaining work time and the week summary in the window
- Tray icon, autostart, a settings dialog
- Translations (the interface is English only)
- Limiting rs-timelog to one running instance

## Installation

There is no release yet. A release will offer these files on the project's GitHub releases page;
`<version>` stands for the version number. The CI is set up to attach the same files to its runs as
artifacts.

| System | File | Kind |
| --- | --- | --- |
| Windows (x64) | `rs-timelog_<version>_x64-setup.exe` | installer |
| Windows (x64) | `rs-timelog_<version>_x64-portable.exe` | runs without installation |
| macOS (Apple Silicon and Intel) | `rs-timelog_<version>_universal.dmg` | disk image |
| macOS (Apple Silicon and Intel) | `rs-timelog_<version>_universal.app.zip` | zipped app |
| Linux (x86_64) | `rs-timelog_<version>_amd64.deb` | package (Debian, Ubuntu) |
| Linux (x86_64) | `rs-timelog_<version>_amd64.AppImage` | runs without installation |

The packages are not signed with a publisher certificate, so Windows and macOS warn about them.

### Windows

Run the installer, or start the portable `.exe` from any folder.

If SmartScreen stops it ("Windows protected your PC"), choose **More info**, then **Run anyway**.

rs-timelog needs the Microsoft Edge WebView2 runtime. Windows 11 and current Windows 10 include
it. The installer downloads it if it is missing; the portable `.exe` does not. The portable
version keeps its settings in the same [place](#settings) as the installed one.

### macOS

Open the disk image and drag rs-timelog to Applications, or unzip the `.app.zip` and move the app
where you want it.

The app is not signed with an Apple certificate and not notarized; it only carries an ad-hoc
signature. From macOS 15 on, open it once, close the warning, then go to **System Settings →
Privacy & Security** and choose **Open Anyway**.

### Linux

The CI builds these files on Ubuntu 22.04, so they are meant for that release or newer
distributions.

- **`.deb` (recommended):** install it with your software installer or with `apt`. The app then
  appears in the application menu and can be pinned to the dock.
- **AppImage:** make the file executable and start it:

  ```sh
  chmod +x rs-timelog_<version>_amd64.AppImage
  ./rs-timelog_<version>_amd64.AppImage
  ```

  To add it to the application menu or dock, use a tool such as Gear Lever. See also the
  [known limitation](#known-limitations) of the AppImage.

## First start

As long as rs-timelog has no settings file, it starts with a dialog.

### Log file

rs-timelog looks for an existing `timelog.txt` in these places, on every system. `~` is your home
folder (on Windows your user profile folder).

1. `$GTIMELOG_HOME/timelog.txt`, if the variable `GTIMELOG_HOME` is set
2. `~/.gtimelog/timelog.txt`
3. `$XDG_DATA_HOME/gtimelog/timelog.txt`, or `~/.local/share/gtimelog/timelog.txt` if
   `XDG_DATA_HOME` is not set

The files found are offered in this order, with the first one preselected. gtimelog itself uses
only one of the places: `$GTIMELOG_HOME` if set, otherwise `~/.gtimelog` if that folder exists,
otherwise the third. Check that the selected file is the one you use.

You can also:

- pick any existing file with **Choose other file…**
- select **Create new file at …**, which is preselected if nothing was found. It is not shown if
  that file already exists.

**If you use `GTIMELOG_HOME` or `~/.gtimelog` with gtimelog:** a new file is always created at the
third place, where your gtimelog does not look. If you do not have a log file yet and want to
share one, create an empty `timelog.txt` in the folder gtimelog uses and choose that file.

**macOS:** apps started from the Dock or Finder do not see environment variables set in your shell,
such as `GTIMELOG_HOME` or `XDG_DATA_HOME`. If your log file is in a folder named by one of them,
pick it with **Choose other file…**.

### Settings taken over from gtimelog

rs-timelog reads gtimelog's settings once and never writes to them. It uses the first of:

1. gtimelog's GSettings (`org.gtimelog`), read with the `gsettings` program, if gtimelog has
   stored its settings there
2. the file `gtimelogrc` in `$GTIMELOG_HOME` if set, otherwise in `~/.gtimelog` if that folder
   exists, otherwise in `$XDG_CONFIG_HOME/gtimelog` or `~/.config/gtimelog`
3. the defaults

The dialog says where the settings come from and which ones are taken over, and shows the work
hours, office hours and start of the day that will apply. **Continue** saves the settings file with
the chosen log file. If you close the window instead, no settings are saved. An existing log file is
not changed.

## Settings

There is no settings dialog yet. Edit the file `settings.toml` by hand:

| System | Location |
| --- | --- |
| Linux | `~/.config/io.github.sercxanto.rs-timelog/settings.toml` (below `$XDG_CONFIG_HOME` instead of `~/.config` if that is set to an absolute path) |
| macOS | `~/Library/Application Support/io.github.sercxanto.rs-timelog/settings.toml` |
| Windows | `%APPDATA%\io.github.sercxanto.rs-timelog\settings.toml` |

The first start creates it. rs-timelog reads it when it starts, so restart it after a change. If
you delete the file, the next start is a first start again.

All keys are optional and belong at the top of the file, without a `[section]` header.

| Key | Default | Meaning and allowed values | Effect in this version |
| --- | --- | --- | --- |
| `log-file` | not set | path of the log file | yes |
| `virtual-midnight` | `"02:00"` | time at which a new day starts, `"HH:MM"` in quotes | yes |
| `hours` | `8.0` | hours of work per day, 0 to 24 | no, only shown at the first start |
| `office-hours` | `9.0` | hours of presence per day including breaks, 0 to 24 | no, only shown at the first start |
| `detail-level` | `"chronological"` | `"chronological"`, `"grouped"` or `"summary"` | no, stored for later |
| `log-order` | `"start-time"` | `"start-time"`, `"name"`, `"duration"` or `"task-list"` | no, stored for later |
| `report-style` | `"plain"` | `"plain"` or `"categorized"` | no, stored for later |
| `name` | `""` | your name for report headings | no, stored for later |
| `completion` | `true` | auto-completion, `true` or `false` | no, stored for later |
| `language` | not set | language of the interface | no, stored for later |
| `autostart` | `false` | start at login, `true` or `false` | no, stored for later |
| `close-to-tray` | `false` | keep running in the tray when closed, `true` or `false` | no, stored for later |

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
- **Unknown and misspelled keys are ignored without a message.** Write them exactly as above:
  gtimelog's `virtual_midnight` or `gtk-completion` have no effect here.
- **If the file is invalid** (a syntax error, or a value of the wrong type or outside the allowed
  ones), rs-timelog ignores all of it and uses the defaults, **including the default log file**.
  New entries then go there, which may not be your log. The window shows a warning; fix the file
  and restart before adding entries. rs-timelog leaves the invalid file as it is.

## Comparing totals with gtimelog

`rs-timelog-cli` prints the totals of a day, its week (Monday to Sunday) and its calendar month,
so you can check them against what gtimelog reports for the same periods. It is not part of the
packages. To build and install it, you need a current stable [Rust](https://rustup.rs/) toolchain;
run this in a copy of this repository:

```sh
cargo install --locked --path crates/timelog-cli
```

Then:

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
- Without `--date` it reports today. Write the year with four digits: `26-11-26` is read as the
  year 26 and gives zeros.
- Suspicious lines are listed on standard error. `--json` prints JSON.
- For a file with a byte order mark or invalid UTF-8, results can differ: gtimelog 0.12 drops the
  first line after a byte order mark and cannot read invalid UTF-8, rs-timelog reads both.

The tool can also append entries; see `rs-timelog-cli append --help`.

## Known limitations

- A window showing today does not switch to a new day on its own. It does so the next time it reads
  the file: after a change of the file, when it gets the focus, or with **Reload**. **Today** always
  shows the current day.
- Changes to the log file are not noticed by themselves if the file is a symbolic link to a file in
  another folder, or if its folder was missing at start or removed while rs-timelog was running.
  Reading on focus and **Reload** still work; a restart restores watching a folder that is back.
- If adding an entry reports an error, look into the log file before trying again: the entry may
  already be there.
- **AppImage:** programs that rs-timelog starts (your editor, and `gsettings` at the first start)
  inherit the AppImage's library settings. On some distributions this may keep the editor from
  starting, or make the import skip GSettings. The `.deb` does not do this.
- On Linux, if no program is set up to open the file, **Open in editor** may do nothing without
  saying so.

## License

[Apache License 2.0](LICENSE). gtimelog is licensed under the GPL-2; rs-timelog is a separate
implementation and contains none of its code or test data.
