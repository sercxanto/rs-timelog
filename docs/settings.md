# Settings

[Overview](../README.md) · [User guide](usage.md)

## Settings dialog

Choose **Settings…** (**Einstellungen…** in German) in the menu (☰) at the top right. **Save** applies the changes right away.
**Cancel** or Escape discards the draft.

| Field                                                  | What it controls                                                                                                                                                                                                                                      |
| ------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Work per day and office hours per day                  | Work and attendance goals. Use a value from 0 to 24 for each. A zero hides that goal.                                                                                                                                                                 |
| Virtual midnight                                       | The local time when a new day starts for entries, totals and reports.                                                                                                                                                                                 |
| Default view                                           | Chronological, grouped by activity title, or summarized by category.                                                                                                                                                                                  |
| Activity order                                         | Start time, name, duration, or task list. Task list currently sorts by name.                                                                                                                                                                          |
| Report style and name                                  | Start with a plain or categorized report, and optionally include your name in report headings.                                                                                                                                                        |
| Show suggestions while typing                          | Controls the suggestions list. Page Up and Page Down still browse entries.                                                                                                                                                                            |
| Log file                                               | Use the default log from the first-start rules or pick an existing log file. Changing the path changes the entries, suggestions and totals to match that file. Switching to a file with content but no entries asks for **Use anyway** before saving. |
| Archive old entries                                    | Off by default. When ticked, shows **Months to keep** and the archive folder. See [Archiving old entries](usage.md#archiving-old-entries).                                                                                                            |
| Language                                               | English, German, or the system language. English is used for other system languages. Reports follow the same choice.                                                                                                                                  |
| Keep running in the system tray when the window closes | Available on Windows and Linux. See [Desktop controls](#desktop-controls).                                                                                                                                                                            |
| Start rs-timelog when I log in                         | Registers the current app for your account. The dialog also shows the system's registration status.                                                                                                                                                   |

**Archive old entries** shows, when ticked, **Months to keep** (a whole number from 1 to 99, default 2)
and the archive folder. The folder is the default, `archive` next to the log file, until you choose
another one with **Choose folder…**; **Use default folder** goes back. The folder is created when
you first archive, not when you save. An unusable folder does not block saving; archiving then says
what is wrong. Turning the option off hides the notice bar and the menu item.

## Log file location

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

- pick your intended existing time log, or an empty file created for that purpose,
  with **Choose other file…**. The picker shows text files first and can show all files (on
  macOS it shows all files). If the chosen file has content but no time log entries, for
  example a shopping list or a file with only comments, **Continue** asks first: later entries
  would be appended to it. Choose another file, or confirm with **Use anyway**.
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

A leading `~/` is expanded to your home folder; `~otheruser` is not expanded.
Use an absolute path for another user's folder instead.

## Settings taken over from gtimelog

rs-timelog reads gtimelog's settings once and never writes to them. It uses the first of:

1. gtimelog's GSettings (`org.gtimelog`), read with the `gsettings` program, if gtimelog has
   stored its settings there. This is done on Linux and macOS only; on Windows the step is
   skipped. A `gsettings` that does not answer within five seconds is stopped and the next source
   is used.
2. the file `gtimelogrc` in the folder chosen as for the [log file](#log-file-location), except that the
   XDG folder is `$XDG_CONFIG_HOME/gtimelog`, or `~/.config/gtimelog`
3. the defaults

The `gtimelogrc` is read more tolerantly than gtimelog reads it. Keys are the same with `_` or `-`
and in any case, so `Office_Hours` and `office-hours` are one setting. A line that continues the
previous value is not joined to it, and an indented line that looks like `key = value` counts as a
setting of its own.

If rs-timelog's own settings file appears while the first-start dialog is open, **Continue** does
not overwrite it. The dialog asks you to restart, and the file is used from then on.

The dialog says where the settings come from and which ones are taken over, and shows the work
hours, office hours and start of the day that will apply. **Continue** saves the settings file with
the chosen log file. If you close the window instead, no settings are saved. An existing log file is
not changed.

## Desktop controls

- **Windows and Linux.** By default, closing the window quits. Enable **Keep running in the system
  tray when the window closes** to hide the window if a tray is available. The tray menu can
  bring it back, open the active log in your editor, or quit. On Windows, clicking the tray icon
  also brings the window back. Starting rs-timelog again opens the existing window with focus in
  the entry field.
- **GNOME.** Without an AppIndicator extension, GNOME may hide the tray icon. Reopen rs-timelog
  from its desktop launcher to show the existing window, or choose **Quit rs-timelog** in the window's menu (Ctrl+Q).
- **macOS.** The red window button and Cmd+W hide the window. While rs-timelog is active, choose
  **Window → Show Window** (**Fenster → Fenster zeigen**) or press Control+0 to bring it back.
  You can also click the Dock icon or choose **Show window** from the tray menu. Use Cmd+Q or
  **Quit rs-timelog** to stop the app.

### Login startup

**Start rs-timelog when I log in** changes your personal registration immediately.
**Cancel** discards other edits but leaves this change in place. A fresh installation
creates no registration. Login startup opens the usual window.

Each time you open Settings, rs-timelog checks the registration for your account.
The checkbox shows what the system reports, even after a failed change. If the
status is **Unknown**, you can still edit and save other settings. Reopen Settings
to check again. A registration cannot guarantee a successful launch. Keep a
portable executable or AppImage in a fixed location.

Older files may contain `autostart`. The app ignores either value, lists the key
among the unknown settings and removes it the next time you save successfully.

On Linux, rs-timelog manages only `autostart/rs-timelog.desktop` in your XDG
configuration folder. Turning startup off removes that file. A system-wide entry
may still launch the app, including when removal reveals a previously hidden
entry. The checkbox treats `Hidden=true` or `X-GNOME-Autostart-enabled=false`
as off on every desktop. It ignores `OnlyShowIn`, `NotShowIn` and `TryExec`.

On Windows, rs-timelog changes only the Run entry for your account. Task Manager
can keep startup disabled even after the entry is recreated. In that case the
entry stays in place. Enable rs-timelog in **Task Manager → Startup apps**, then
reopen Settings to check the status.

On macOS, move rs-timelog to Applications or another permanent folder and open it
there before enabling login startup. The location check runs only when enabling
startup. A moved app can still appear registered. If macOS blocks activation,
rs-timelog leaves the launch agent unchanged. Allow rs-timelog in **Login Items**,
then try again.

## TOML settings file

The first start creates `settings.toml`. Settings shows the file's location:

| System  | Location                                                                                                                                      |
| ------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| Linux   | `~/.config/io.github.sercxanto.rs-timelog/settings.toml` (below `$XDG_CONFIG_HOME` instead of `~/.config` if that is set to an absolute path) |
| macOS   | `~/Library/Application Support/io.github.sercxanto.rs-timelog/settings.toml`                                                                  |
| Windows | `%APPDATA%\io.github.sercxanto.rs-timelog\settings.toml`                                                                                      |

After editing the file by hand, open Settings and choose **Reload settings**. This discards
unsaved edits in the dialog and reads the current file. **Reload log** in the main window's menu
reads the log file. If the file changes or disappears while the dialog is open, **Save**
keeps your draft and asks you to reload. A replacement with identical contents can be saved.
If the settings file is missing when you start the app, open Settings, or choose **Reload settings**,
the app offers first-run setup again.

All keys are optional and belong at the top of the file, without a `[section]` header.

| Key                | Default           | Meaning and allowed values                                                                       |
| ------------------ | ----------------- | ------------------------------------------------------------------------------------------------ |
| `log-file`         | unset             | absolute path or a path starting with `~/`                                                       |
| `virtual-midnight` | `"02:00"`         | start of the virtual day as `"HH:MM"`                                                            |
| `hours`            | `8.0`             | hours of work per day, from 0 to 24                                                              |
| `office-hours`     | `9.0`             | hours of presence per day including breaks, from 0 to 24                                         |
| `detail-level`     | `"chronological"` | `"chronological"`, `"grouped"` or `"summary"`                                                    |
| `log-order`        | `"start-time"`    | `"start-time"`, `"name"`, `"duration"` or `"task-list"`                                          |
| `report-style`     | `"plain"`         | `"plain"` or `"categorized"`                                                                     |
| `name`             | `""`              | your name for report headings                                                                    |
| `completion`       | `true`            | suggestions while typing, `true` or `false`                                                      |
| `language`         | unset             | system language if omitted, or select `"en"` or `"de"`                                           |
| `close-to-tray`    | `false`           | keep running when closed on Windows and Linux, `true` or `false`                                 |
| `archive`          | `false`           | offer to move old months out of the log file, `true` or `false`                                  |
| `archive-folder`   | unset             | absolute path or a path starting with `~/`; the folder `archive` next to the log file if omitted |
| `archive-months`   | `2`               | complete months before the current one that stay in the log file, a whole number from 1 to 99    |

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
  [Log file](#log-file-location)).
- If the log file does not exist, the window says so, and the first entry creates it. If its folder
  does not exist either, the window says so and adding entries fails: rs-timelog does not create
  the folder. (Only the [first start](#log-file-location) creates folders, along with a new log file.)
- An empty `archive-folder` means the default folder. One that is neither absolute nor starting
  with `~/` does not make the settings file invalid, but archiving then refuses to run and says why.
  A value of `archive-months` outside 1 to 99 does make it invalid (see
  [Invalid settings file](#invalid-settings-file)).
- **Save** writes the complete configuration, removing unknown keys, comments and custom
  formatting. The dialog lists unknown keys before saving. Use the spelling in the table for
  keys rs-timelog understands, such as `virtual-midnight` and `completion`. Opening or
  cancelling the dialog leaves the file untouched.

## Invalid settings file

If the settings file cannot be read or contains invalid TOML, an invalid value or an ambiguous
log key, rs-timelog shows a recovery screen with the path and the reason. The app leaves the
settings file as it is and blocks access to the log until the settings are valid. For the log
path, use only a top-level `log-file` key.

Choose **Open settings file** to edit it in the system editor, then **Retry** to read it again.
If the file still cannot be used, the screen shows the current problem. If the editor cannot
start, the path and **Retry** remain available. **Quit** exits the app.

Opening Settings or choosing **Reload settings** can also uncover an invalid file. In that case
the recovery screen replaces the log view, and any unsent entry text returns when the settings
are usable again.
