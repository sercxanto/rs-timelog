# Command line tool

[Overview](../README.md) · [User guide](usage.md)

`rs-timelog-cli` prints the totals of a day, its week (Monday to Sunday) and its calendar month,
so you can check them against what gtimelog reports for the same periods. It is not part of the
packages or of releases.

## Getting the tool

The CI is set up to build it for every system and to attach it to each run as an artifact of its
own. Open a run on the repository's GitHub Actions page and download the artifact for your system.
This needs a GitHub account, and GitHub deletes artifacts after a while (by default 90 days). The
download is a zip file which holds:

| System                          | Artifact                        | File                                              |
| ------------------------------- | ------------------------------- | ------------------------------------------------- |
| Linux (x86_64)                  | `rs-timelog-cli-ubuntu-22.04`   | `rs-timelog-cli_<version>_linux_x86_64.tar.gz`    |
| Windows (x64)                   | `rs-timelog-cli-windows-latest` | `rs-timelog-cli_<version>_x64.exe`                |
| macOS (Apple Silicon and Intel) | `rs-timelog-cli-macos-latest`   | `rs-timelog-cli_<version>_macos_universal.tar.gz` |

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

## Using it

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
[time corrections](usage.md#time-corrections) too. Put `--` in front of a text that starts with `-`, or
the tool takes it for an option:

```sh
rs-timelog-cli append -- -15 Mail
```
