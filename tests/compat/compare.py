"""Compare rs-timelog with gtimelog on the log files in fixtures/.

Usage: python3 -I compare.py <cli> <gtimelog_timelog.py> <fixtures-dir>

gtimelog's timelog.py is loaded as the reference implementation. Two things are
compared, each with a virtual midnight of 02:00 and of 00:00:

* the totals of the day, week and month of every day gtimelog has entries on,
* what gtimelog reads after rs-timelog has appended entries to a log file.

Exits with 0 if everything matches and with 1 otherwise.

Deliberately not among the fixtures: a byte order mark and invalid UTF-8.
gtimelog drops the first line of a file with a byte order mark and aborts on
invalid UTF-8. rs-timelog is intentionally more robust there.
"""

import datetime
import importlib.util
import json
import pathlib
import shutil
import subprocess
import sys
import tempfile

VIRTUAL_MIDNIGHTS = (datetime.time(2, 0), datetime.time(0, 0))

# More may be added, but without one of these the test would check less.
REQUIRED_FIXTURES = {
    "basic.txt",
    "crlf.txt",
    "invalid-lines.txt",
    "month-year.txt",
    "no-final-newline.txt",
    "slack-ignored.txt",
    "unsorted.txt",
    "virtual-midnight.txt",
}

# Appended through the CLI first, a minute after the last entry of a fixture.
# Without a new day there is no blank line to cover for a missing terminator of
# the old last line.
SAME_DAY_TEXT = "Right after **"

# Appended next, batch after batch, on the calendar day after the last entry of
# a fixture. Each batch comes with the minutes of work and of slacking that day
# must then add up to.
NEXT_DAY_BATCHES = (
    (
        "append",
        (
            (datetime.time(9, 0), "arrived"),
            (datetime.time(10, 30), "Projekt: Test"),
            (datetime.time(10, 45), "Pause **"),
        ),
        (90, 15),
    ),
    # str.splitlines() breaks lines at these characters, reading a text file
    # line by line does not. The second entry is slacking only if its tags are
    # split at them.
    (
        "append of unusual separators",
        (
            (datetime.time(11, 15), "Odd: a\u2028b\x85c\x0bd\x0ce **"),
            (datetime.time(12, 0), "Odd\u2028one -- x\x85**\x0by\x0cz"),
        ),
        (90, 90),
    ),
)


def load_gtimelog(path):
    """Load timelog.py on its own, without the package gtimelog."""
    spec = importlib.util.spec_from_file_location("gtimelog_reference", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def minutes(duration):
    """A timedelta in minutes, as an integer unless that would lose something."""
    value = duration / datetime.timedelta(minutes=1)
    return int(value) if value.is_integer() else value


class Comparison:
    """Runs both programs and counts what has been compared."""

    def __init__(self, cli, gtimelog):
        self.cli = cli
        self.gtimelog = gtimelog
        self.count = 0
        self.failed = 0

    def check(self, where, expected, actual, sources=("expected", "got")):
        self.count += 1
        if expected != actual:
            self.failed += 1
            print(
                f"mismatch: {where}: "
                f"{sources[0]} {expected!r}, {sources[1]} {actual!r}"
            )

    def load(self, path, vm):
        log = self.gtimelog.TimeLog(str(path), vm)
        # gtimelog is silent about a file it cannot open.
        if not log.items:
            sys.exit(f"{path}: gtimelog reads no entries, nothing to compare")
        return log

    def run_cli(self, command, path, vm, *arguments):
        result = subprocess.run(
            [
                self.cli,
                command,
                "--file",
                str(path),
                "--virtual-midnight",
                f"{vm:%H:%M}",
                *arguments,
            ],
            capture_output=True,
            encoding="utf-8",
            timeout=60,
        )
        if result.returncode != 0:
            sys.exit(
                f"{self.cli} {command} failed on {path} "
                f"with exit code {result.returncode}:\n{result.stderr}"
            )
        return result.stdout

    def compare_totals(self, name, path, log):
        """Compare the totals around every day gtimelog has entries on."""
        vm = log.virtual_midnight
        days = {self.gtimelog.virtual_day(time, vm) for time, _ in log.items}
        for date in sorted(days):
            output = self.run_cli(
                "totals", path, vm, "--date", date.isoformat(), "--json"
            )
            report = json.loads(output)
            windows = (
                ("day", log.window_for_day(date)),
                ("week", log.window_for_week(date)),
                ("month", log.window_for_month(date)),
            )
            for window, entries in windows:
                work, slack = entries.totals()
                self.check(
                    f"{name}, virtual midnight {vm:%H:%M}, date {date}, "
                    f"{window} (work, slack)",
                    (minutes(work), minutes(slack)),
                    (report[window]["work_minutes"], report[window]["slack_minutes"]),
                    sources=("gtimelog", "rs-timelog"),
                )

    def check_appends(self, fixture, vm, directory):
        """Check what gtimelog reads after entries were appended to a copy."""
        path = directory / fixture.name
        shutil.copyfile(fixture, path)
        last = self.load(path, vm).items[-1][0]
        soon = last + datetime.timedelta(minutes=1)
        if self.gtimelog.different_days(last, soon, vm):
            sys.exit(f"{fixture.name}: the last entry is the last minute of its day")
        name = f"{fixture.name} after an append on the same day"
        self.check_append(name, path, vm, [(soon, SAME_DAY_TEXT)])

        day = last.date() + datetime.timedelta(days=1)
        for batch, entries, day_totals in NEXT_DAY_BATCHES:
            appended = [
                (datetime.datetime.combine(day, time), text) for time, text in entries
            ]
            name = f"{fixture.name} after {batch}"
            log = self.check_append(name, path, vm, appended)
            self.check(
                f"{name}, virtual midnight {vm:%H:%M}, date {day}, "
                "day (work, slack) according to gtimelog",
                day_totals,
                tuple(map(minutes, log.window_for_day(day).totals())),
            )

    def check_append(self, name, path, vm, appended):
        """Append (time, text) pairs and return what gtimelog reads then."""
        bytes_before = path.read_bytes()
        before = self.load(path, vm).items
        for timestamp, text in appended:
            at = f"{timestamp:%Y-%m-%d %H:%M}"
            self.run_cli("append", path, vm, "--at", at, text)

        log = self.load(path, vm)
        date = appended[0][0].date()
        where = f"{name}, virtual midnight {vm:%H:%M}, date {date}"
        self.check(
            f"{where}, old content of the file kept",
            True,
            path.read_bytes().startswith(bytes_before),
        )
        self.check(
            f"{where}, number of entries", len(before) + len(appended), len(log.items)
        )
        self.check(f"{where}, old entries", before, log.items[: len(before)])
        self.check(f"{where}, new entries", appended, log.items[-len(appended) :])
        self.compare_totals(name, path, log)
        return log


def check_fixtures(fixtures):
    """Fail if fixtures are missing or no longer test what they are meant to."""
    by_name = {fixture.name: fixture for fixture in fixtures}
    missing = REQUIRED_FIXTURES - by_name.keys()
    if missing:
        sys.exit(f"missing fixtures: {', '.join(sorted(missing))}")
    # A checkout could convert line endings, see .gitattributes.
    crlf = by_name["crlf.txt"].read_bytes()
    if not crlf.count(b"\r\n") == crlf.count(b"\n") > 0:
        sys.exit("crlf.txt: not every line ends with CRLF")
    if by_name["no-final-newline.txt"].read_bytes().endswith((b"\r", b"\n")):
        sys.exit("no-final-newline.txt: ends with a newline")


def main(arguments):
    if len(arguments) != 3:
        sys.exit("usage: compare.py <cli> <gtimelog_timelog.py> <fixtures-dir>")
    cli, module_path, fixtures_dir = arguments
    fixtures = sorted(pathlib.Path(fixtures_dir).glob("*.txt"))
    check_fixtures(fixtures)

    comparison = Comparison(cli, load_gtimelog(module_path))
    for fixture in fixtures:
        count_before = comparison.count
        for vm in VIRTUAL_MIDNIGHTS:
            log = comparison.load(fixture, vm)
            comparison.compare_totals(fixture.name, fixture, log)
            with tempfile.TemporaryDirectory() as directory:
                comparison.check_appends(fixture, vm, pathlib.Path(directory))
        print(f"{fixture.name}: {comparison.count - count_before} comparisons")

    if comparison.failed:
        print(f"{comparison.failed} of {comparison.count} comparisons failed")
        return 1
    print(f"all {comparison.count} comparisons match")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
