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

rs-timelog is at stage 1 of 4 and does much less than gtimelog. There is no release yet. On macOS
it has only had a short trial, and it has not been run on Windows yet.

What works:

- The window shows one day: each entry with its end time and duration, and the totals of work and
  slacking. You can go to other days.
- Typing a text and pressing Enter (or **Add**) appends an entry ending now. `**` in the text marks
  slacking, `***` marks an entry that counts towards neither total.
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
- A command line tool prints day, week and month totals, to compare them with gtimelog.

Not there yet:

- **Time corrections.** `10:30 Mail`, `-15 Mail` or `+5 Mail` are not interpreted: the whole text
  is saved as it is, with the current time.
- Auto-completion
- Grouped and category views, week and month views, search, reports
- Remaining work time and the week summary in the window
- Tray icon, autostart, a settings dialog
- Translations (the interface is English only)
- Limiting rs-timelog to one running instance

Not planned for version 1: editing entries in rs-timelog, including the last one. Correct them in
your editor.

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
The [command line tool](#comparing-totals-with-gtimelog) is not among these files.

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

  The app then appears in the application menu and can be pinned to the dock.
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
| `hours` | `8.0` | hours of work per day, 0 to 24 | no, stored for later |
| `office-hours` | `9.0` | hours of presence per day including breaks, 0 to 24 | no, stored for later |
| `detail-level` | `"chronological"` | `"chronological"`, `"grouped"` or `"summary"` | no, stored for later |
| `log-order` | `"start-time"` | `"start-time"`, `"name"`, `"duration"` or `"task-list"` | no, stored for later |
| `report-style` | `"plain"` | `"plain"` or `"categorized"` | no, stored for later |
| `name` | `""` | your name for report headings | no, stored for later |
| `completion` | `true` | auto-completion, `true` or `false` | no, stored for later |
| `language` | not set | language of the interface | no, stored for later |
| `autostart` | `false` | start at login, `true` or `false` | no, stored for later |
| `close-to-tray` | `false` | keep running in the tray when closed, `true` or `false` | no, stored for later |

The work and office hours that the first-start dialog shows are the ones taken over from gtimelog
(or the defaults). They do not come from `settings.toml`, which does not exist yet then.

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
- **Unknown and misspelled keys are ignored without a message.** Write them exactly as above:
  gtimelog's `virtual_midnight` or `gtk-completion` have no effect here.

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
`log-file` lines, or one below a `[section]` header. Fix the file and restart rs-timelog.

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
