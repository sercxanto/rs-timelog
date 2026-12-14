"""Compare rs-timelog with gtimelog on the log files in fixtures/.

Usage: python3 -I compare.py <cli> <gtimelog_timelog.py> <fixtures-dir>

<cli> must be a path to the executable, with a directory part (target/debug/x
or ./x). A bare name is refused instead of being looked up in PATH or, on
Windows, in the current directory: the test must run the binary that was built.

gtimelog's timelog.py is loaded as the reference implementation. Three things
are compared, each with a virtual midnight of 02:00 and of 00:00:

* the totals of the day, week and month of every day gtimelog has entries on
  and of days without entries (see EMPTY_PROBES), which must come out as zero,
* what gtimelog reads after rs-timelog has appended entries to a log file,
* the bytes appended for entries that start with a time correction (10:30,
  -15, +N), at a fixed time of day, against gtimelog's parse_correction and
  append.

Exits with 0 if everything matches and with 1 otherwise.

Deliberately not among the fixtures: a byte order mark and invalid UTF-8.
gtimelog drops the first line of a file with a byte order mark and aborts on
invalid UTF-8. rs-timelog is intentionally more robust there.
"""

import datetime
import importlib.util
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import types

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

# Days on which gtimelog has no entry, as offsets in days from the first and the
# last day of a fixture. Besides every gap in between, these reach a day, a week
# and a month with nothing in them, before and after the log. The oracle is
# otherwise asked only about days it knows, so a program that invents or loses
# totals for an empty period would go unnoticed.
EMPTY_PROBES_BEFORE = (-1, -8, -40, -400)
EMPTY_PROBES_AFTER = (1, 8, 40, 400)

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

# A log written for the time corrections: an entry on the day before and two
# on the day of the cases. gtimelog writes LF, so does this.
CORRECTION_LOG = (
    "2026-11-27 17:20: Wrapped up\n"
    "\n"
    "2026-11-28 08:30: Arrived **\n"
    "2026-11-28 09:15: Project: first task\n"
)

# Pairs of "now" and the texts typed at that time. The texts are trimmed, as
# gtimelog's interface trims them. Digits and white space are ASCII only: rs-timelog
# deliberately does not accept the other Unicode ones, unlike gtimelog.
# The latest entry of CORRECTION_LOG is at 09:15, which most boundaries refer to.
CORRECTION_CASES = (
    (
        "2026-11-28 10:00",
        (
            # No correction at all.
            "just a text",
            "Project: 09:30 not at the start",
            "10 x",
            # HH:MM: valid between the latest entry and now, both included.
            "10:00 equal to now",
            "10:01 after now",
            "09:15 equal to the latest entry",
            "09:14 before the latest entry",
            "09:30 Project: second task",
            "09:30  two spaces",
            "09:30\tseparated by a tab",
            "09:30 \u00dcberstunden: \u00e4\u00f6\u00fc",
            "09:30 09:20 only the first counts",
            "23:59 later today",
            "00:00 x",
            # Shapes that are not corrections.
            "9:30 no leading zero",
            "09:5 one digit of minutes",
            "24:00 no such hour",
            "09:60 no such minute",
            "09:30:15 with seconds",
            "09:30x no white space",
            "09:30",
            "0930 no colon",
            # -N: minutes before now.
            "-15 a quarter of an hour ago",
            "-45 as far back as the latest entry",
            "-46 further back than the latest entry",
            "-1 x",
            "-9\tseparated by a tab",
            "-15 -5 only the first counts",
            "-0 x",
            "-05 leading zero",
            "-15",
            "-15x no white space",
            "- 15 x",
            "--15 x",
            # +N: minutes after the latest entry of the day.
            "+15 a quarter of an hour after the latest entry",
            "+45 as far forward as now",
            "+46 further forward than now",
            "+1 x",
            "+9\tseparated by a tab",
            "+15 +5 only the first counts",
            "+0 x",
            "+05 leading zero",
            "+15",
            "+15x no white space",
            "+-15 x",
        ),
    ),
    (
        "2026-11-28 13:00",
        (
            "-19 x",
            "-20 x",
            "-99 x",
            "-100 x",
            "-199 the largest",
            "-200 too large",
            "-1000 much too large",
            "+19 x",
            "+99 x",
            "+100 x",
            "+198 x",
            "+199 the largest",
            "+200 too large",
            "+1000 much too large",
        ),
    ),
    # At 12:34, +199 reaches exactly now and -199 exactly the latest entry. One
    # minute earlier, both just miss.
    ("2026-11-28 12:34", ("+199 x", "-199 x")),
    ("2026-11-28 12:33", ("+199 x", "-199 x")),
    # A new day: nothing yet on it, so +N has nothing to count from, and a
    # correction on another virtual day than the latest entry needs a blank line.
    (
        "2026-11-29 09:00",
        (
            "+15 x",
            "-15 x",
            "08:00 x",
            "09:00 x",
            "09:01 x",
            "02:00 x",
            "01:30 before 02:00, valid only with a virtual midnight of 00:00",
            "00:00 x",
        ),
    ),
    # Before 02:00: the day is still the one before with a virtual midnight of
    # 02:00 and a new one with 00:00. A time before the virtual midnight belongs
    # to the day after.
    (
        "2026-11-29 01:30",
        (
            "01:30 x",
            "01:31 x",
            "01:00 x",
            "00:30 x",
            "23:00 x",
            "02:00 x",
            "09:15 x",
            "09:14 x",
            "+15 x",
            "-15 x",
            "-195 x",
        ),
    ),
    (
        "2026-11-29 02:30",
        (
            "02:30 x",
            "02:00 x",
            "01:59 before the virtual midnight",
            "+15 x",
            "-30 x",
            "-31 x",
            "-45 x",
        ),
    ),
    # Midnight is passed by a relative correction.
    ("2026-11-29 00:10", ("-15 x", "-10 x", "-11 x")),
)


def empty_days(days):
    """Days to ask about that have no entries: gaps and days around the log."""
    first, last = min(days), max(days)
    one_day = datetime.timedelta(days=1)
    gaps = {
        first + n * one_day
        for n in range((last - first).days)
        if first + n * one_day not in days
    }
    before = {first + datetime.timedelta(days=n) for n in EMPTY_PROBES_BEFORE}
    after = {last + datetime.timedelta(days=n) for n in EMPTY_PROBES_AFTER}
    return (gaps | before | after) - days


def resolve_cli(name):
    """Return the absolute path of the executable `name`, which must be a path."""
    if not os.path.dirname(name):
        sys.exit(
            f"{name!r} has no directory part and would be searched for in PATH: "
            f"give a path such as ./{name} or target/debug/{name}"
        )
    # Given a directory part, which() only checks that this very file can run
    # (on Windows it also tries the extensions in PATHEXT).
    found = shutil.which(name)
    if found is None:
        sys.exit(f"{name}: not an executable file")
    return os.path.abspath(found)


def load_gtimelog(path):
    """Load timelog.py on its own, without the package gtimelog."""
    spec = importlib.util.spec_from_file_location("gtimelog_reference", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def clock_at(gtimelog, now):
    """Make `now` the time gtimelog sees, by replacing datetime.datetime.now.

    Only the attribute `datetime` of the loaded module is replaced: by a module
    object whose `datetime` is a subclass with a fixed now, and whose `date`,
    `time` and `timedelta` are the real ones. Returns the module's original
    `datetime` to put back.
    """
    real = gtimelog.datetime

    class Fixed(real.datetime):
        @classmethod
        def now(cls, tz=None):
            return now

    fake = types.ModuleType("datetime")
    fake.datetime = Fixed
    fake.date = real.date
    fake.time = real.time
    fake.timedelta = real.timedelta
    gtimelog.datetime = fake
    return real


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
        # How many windows with no work and no slacking were compared, by kind.
        self.empty = {"day": 0, "week": 0, "month": 0}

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
        try:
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
        except (OSError, subprocess.TimeoutExpired) as error:
            sys.exit(f"{self.cli} {command} on {path} did not run: {error}")
        if result.returncode != 0:
            sys.exit(
                f"{self.cli} {command} failed on {path} "
                f"with exit code {result.returncode}:\n{result.stderr}"
            )
        return result.stdout

    def compare_totals(self, name, path, log):
        """Compare the totals around every day gtimelog has entries on, and
        around days it has none on."""
        vm = log.virtual_midnight
        days = {self.gtimelog.virtual_day(time, vm) for time, _ in log.items}
        for date in sorted(days | empty_days(days)):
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
                if not work and not slack:
                    self.empty[window] += 1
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

    def check_corrections(self, directory):
        """Compare the bytes appended for entries with a time correction."""
        for vm in VIRTUAL_MIDNIGHTS:
            for now, texts in CORRECTION_CASES:
                for text in texts:
                    self.check_correction(directory, vm, now, text)

    def check_correction(self, directory, vm, now, text):
        """Append `text` at `now` with both programs and compare the files."""
        ours = directory / "rs-timelog.txt"
        theirs = directory / "gtimelog.txt"
        for path in (ours, theirs):
            path.write_bytes(CORRECTION_LOG.encode("utf-8"))

        # `--` because the text may start with a minus.
        self.run_cli("append", ours, vm, "--at", now, "--", text)

        at = datetime.datetime.strptime(now, "%Y-%m-%d %H:%M")
        real = clock_at(self.gtimelog, at)
        try:
            log = self.gtimelog.TimeLog(str(theirs), vm)
            entry, timestamp = log.parse_correction(text)
            log.append(entry, timestamp)
        finally:
            self.gtimelog.datetime = real

        self.check(
            f"correction {text!r} at {now}, virtual midnight {vm:%H:%M}",
            theirs.read_bytes(),
            ours.read_bytes(),
            sources=("gtimelog", "rs-timelog"),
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
    cli = resolve_cli(cli)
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

    count_before = comparison.count
    with tempfile.TemporaryDirectory() as directory:
        comparison.check_corrections(pathlib.Path(directory))
    print(f"time corrections: {comparison.count - count_before} comparisons")

    # The probes would check nothing if no window of a kind came out empty.
    uncovered = [kind for kind, n in comparison.empty.items() if n == 0]
    if uncovered:
        print(f"no empty {', '.join(uncovered)} was compared")
        return 1
    print(f"empty windows compared: {comparison.empty}")

    if comparison.failed:
        print(f"{comparison.failed} of {comparison.count} comparisons failed")
        return 1
    print(f"all {comparison.count} comparisons match")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
