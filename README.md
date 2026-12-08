# rs-timelog

A desktop time tracker for Windows, macOS and Linux. Finish an activity, type what
you did, and press Enter. rs-timelog records the time and shows where your day went.

Your history lives in a simple text file that you can read and edit yourself.
rs-timelog uses the same `timelog.txt` as
[gtimelog](https://github.com/gtimelog/gtimelog), so you can keep your existing history
and use either program, one at a time.

![rs-timelog showing a chronological day with categorized work, breaks and totals](docs/images/main-window.png)

The Linux app with an invented example day. The interface is also available in German.

## A few words after each activity

Start the day with an arrival entry. When you finish something, describe it:

```text
arrived
Project Atlas: Review
Mail
Coffee **
```

Each entry ends an interval. `Project Atlas:` gives an activity a category, and
`**` marks a break. Earlier activities appear as suggestions while you type.
If you forgot an entry, give its end time, such as `09:30 Review` or `-15 Mail`.

There is no timer to start before working. You record what you have done and carry
on. The [user guide](docs/usage.md) explains corrections, shortcuts and daily totals.

## What you can do

- **Enter activities quickly.** Reuse suggestions and browse earlier entries from
  the keyboard. English and German interfaces are available.
- **See your day, week or month.** Browse a timeline, group by activity or category,
  and search your history.
- **Keep track of your goals.** See work, breaks and the time left in your day.
  A configurable day boundary keeps late-night entries together.
- **Share a report.** Preview a period or date range, then copy or save the text.
- **Keep control of your file.** The app appends new entries. Correct earlier ones
  in your editor; changes are picked up when you return to the window.

## Installation

The app is in development and has no tagged release yet. Installable development
builds are available from successful
[GitHub Actions runs](https://github.com/sercxanto/rs-timelog/actions/workflows/ci.yml).
A GitHub account is needed to download them.

| System                         | Available formats                 |
| ------------------------------ | --------------------------------- |
| Windows x64                    | Installer or portable executable  |
| macOS, Apple Silicon and Intel | Universal DMG or zipped app       |
| Linux x86_64                   | Debian/Ubuntu package or AppImage |

Follow the [installation instructions](docs/installation.md) for downloads and
platform-specific steps. The packages are unsigned by a publisher certificate;
Windows and macOS may display security warnings. The installation guide explains
these and the required system components.

## Get started

1. Launch rs-timelog and choose your existing gtimelog file, or create a new one.
2. Check the imported settings and choose **Continue**.
3. Type an arrival entry; after each activity, add what you finished.

Use **Settings…** in the menu (☰) at the top right to choose your language, daily goals, log file and desktop behavior.
On Windows and Linux you can keep the app in the system tray; all three platforms
support starting it at login. See [settings](docs/settings.md) for the details.

## Guides

| I want to…                                         | Read                                 |
| -------------------------------------------------- | ------------------------------------ |
| Install or update a build                          | [Installation](docs/installation.md) |
| Enter activities, browse history or export reports | [User guide](docs/usage.md)          |
| Change preferences, file locations or autostart    | [Settings](docs/settings.md)         |
| Compare totals with gtimelog from a terminal       | [Command line tool](docs/cli.md)     |
| Develop or maintain rs-timelog                     | [Contributor guide](CONTRIBUTING.md) |

## Current scope

The core workflow, reports, desktop integration and English/German interfaces are
implemented. Desktop builds have been exercised on all three platforms; remaining
checks and improvements are tracked in [open points](docs/open-points.md).

Entries are edited in an external editor. CSV export, email reports, reminders and
`tasks.txt` support are not available. See the [known limitations](docs/usage.md#known-limitations)
and [differences from gtimelog](docs/usage.md#differences-from-gtimelog) before relying
on an unusual workflow.

This is a separate project from `rtimelog`, which uses an incompatible file format.

## License

[Apache License 2.0](LICENSE). gtimelog is licensed under the GPL-2; rs-timelog is a
separate implementation and contains none of its code or test data.
