"""Tests of the compatibility harness itself, not of rs-timelog.

They check the policies of fetch_gtimelog.py and compare.py that the comparison
relies on: the pinned download, what happens when the network fails, how the
program under test is found, and which empty days are probed. Nothing here uses
the network.

Usage: python3 -I test_harness.py
"""

import contextlib
import datetime
import hashlib
import http.client
import importlib.util
import io
import os
import pathlib
import stat
import sys
import tempfile
import unittest
import urllib.error
from unittest import mock

# Loading the modules below must not leave __pycache__ in the repository.
sys.dont_write_bytecode = True
HERE = pathlib.Path(__file__).resolve().parent


def load(name):
    """Load a module of this directory; -I leaves it out of sys.path."""
    spec = importlib.util.spec_from_file_location(name, HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


fetch = load("fetch_gtimelog")
compare = load("compare")


class Response(io.BytesIO):
    """What urlopen returns, usable in a with statement."""


def http_error(code):
    return urllib.error.HTTPError(fetch.URL, code, "reason", {}, io.BytesIO())


class FetchTest(unittest.TestCase):
    def setUp(self):
        # The messages about tries and wrong checksums are expected here.
        stderr = contextlib.redirect_stderr(io.StringIO())
        stderr.__enter__()
        self.addCleanup(stderr.__exit__, None, None, None)
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.cache = pathlib.Path(directory.name) / ".cache"
        self.patches = [
            mock.patch.object(fetch, "CACHE_DIR", self.cache),
            mock.patch.object(fetch.time, "sleep"),
        ]
        for patch in self.patches:
            patch.start()
            self.addCleanup(patch.stop)
        # Stand-in for the pinned wheel: its checksum is the pinned one.
        self.data = b"the wheel"
        patch = mock.patch.object(
            fetch, "SHA256", hashlib.sha256(self.data).hexdigest()
        )
        patch.start()
        self.addCleanup(patch.stop)

    def urlopen(self, *outcomes):
        """Patch urlopen to give each outcome in turn: an exception or bytes."""
        calls = []

        def fake(url, timeout):
            calls.append(url)
            outcome = outcomes[len(calls) - 1]
            if isinstance(outcome, BaseException):
                raise outcome
            return Response(outcome)

        patch = mock.patch.object(fetch.urllib.request, "urlopen", fake)
        patch.start()
        self.addCleanup(patch.stop)
        return calls

    def test_cached_wheel_with_the_pinned_checksum_needs_no_network(self):
        self.cache.mkdir()
        (self.cache / fetch.FILENAME).write_bytes(self.data)
        calls = self.urlopen()
        self.assertEqual(fetch.fetch_archive(), self.data)
        self.assertEqual(calls, [])

    def test_cached_wheel_with_another_checksum_is_replaced(self):
        self.cache.mkdir()
        (self.cache / fetch.FILENAME).write_bytes(b"tampered")
        calls = self.urlopen(self.data)
        self.assertEqual(fetch.fetch_archive(), self.data)
        self.assertEqual(calls, [fetch.URL])
        self.assertEqual((self.cache / fetch.FILENAME).read_bytes(), self.data)

    def test_download_is_tried_again_after_a_network_error(self):
        errors = (
            urllib.error.URLError("no route"),
            TimeoutError("timed out"),
            http.client.IncompleteRead(b"x"),
        )
        for first in errors:
            with self.subTest(first=type(first).__name__):
                calls = self.urlopen(first, http_error(503), self.data)
                self.assertEqual(fetch.fetch_archive(), self.data)
                self.assertEqual(len(calls), 3)
                (self.cache / fetch.FILENAME).unlink()

    def test_pauses_double(self):
        self.urlopen(OSError("x"), OSError("x"), self.data)
        fetch.fetch_archive()
        pauses = [call.args[0] for call in fetch.time.sleep.call_args_list]
        self.assertEqual(pauses, [fetch.FIRST_PAUSE_SECONDS, 2 * fetch.FIRST_PAUSE_SECONDS])

    def test_gives_up_with_a_message_and_no_traceback(self):
        calls = self.urlopen(*[OSError("down")] * fetch.ATTEMPTS)
        with self.assertRaises(SystemExit) as raised:
            fetch.fetch_archive()
        self.assertEqual(len(calls), fetch.ATTEMPTS)
        # sys.exit with a string: the text is printed, no traceback.
        message = str(raised.exception)
        self.assertIn(f"after {fetch.ATTEMPTS} attempts", message)
        self.assertIn("down", message)
        self.assertFalse((self.cache / fetch.FILENAME).exists())

    def test_a_missing_file_is_not_tried_again(self):
        calls = self.urlopen(http_error(404), self.data)
        with self.assertRaises(SystemExit) as raised:
            fetch.fetch_archive()
        self.assertEqual(len(calls), 1)
        self.assertIn("404", str(raised.exception))

    def test_checksum_mismatch_fails_at_once_and_is_not_cached(self):
        calls = self.urlopen(b"something else", self.data)
        with self.assertRaises(SystemExit) as raised:
            fetch.fetch_archive()
        self.assertEqual(len(calls), 1)
        self.assertIn("sha256 mismatch", str(raised.exception))
        self.assertFalse((self.cache / fetch.FILENAME).exists())

    def test_only_https_is_downloaded(self):
        calls = self.urlopen()
        with self.assertRaises(SystemExit):
            fetch.download("http://example.org/gtimelog.whl")
        self.assertEqual(calls, [])


class PinTest(unittest.TestCase):
    def test_pin_is_a_sha256_and_the_url_ends_with_the_file_name(self):
        self.assertRegex(fetch.SHA256, r"^[0-9a-f]{64}$")
        self.assertTrue(fetch.URL.startswith("https://"))
        self.assertTrue(fetch.URL.endswith("/" + fetch.FILENAME))


class ResolveCliTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.directory = pathlib.Path(directory.name)

    def executable(self, name="tool", mode=0o755):
        path = self.directory / name
        path.write_text("#!/bin/sh\n")
        path.chmod(mode)
        return path

    def test_a_bare_name_is_refused_even_if_it_is_in_path(self):
        self.executable()
        with mock.patch.dict(os.environ, {"PATH": str(self.directory)}):
            with self.assertRaises(SystemExit) as raised:
                compare.resolve_cli("tool")
        self.assertIn("PATH", str(raised.exception))

    def test_a_path_is_made_absolute(self):
        path = self.executable()
        cwd = os.getcwd()
        os.chdir(self.directory)
        try:
            self.assertEqual(
                pathlib.Path(compare.resolve_cli("./tool")).resolve(), path.resolve()
            )
            self.assertTrue(os.path.isabs(compare.resolve_cli("./tool")))
        finally:
            os.chdir(cwd)

    @unittest.skipIf(os.name == "nt", "no executable bit on Windows")
    def test_a_file_that_cannot_run_is_refused(self):
        path = self.executable(mode=stat.S_IRUSR | stat.S_IWUSR)
        with self.assertRaises(SystemExit):
            compare.resolve_cli(str(path))

    def test_a_missing_file_and_a_directory_are_refused(self):
        for name in (self.directory / "missing", self.directory):
            with self.subTest(name=name.name):
                with self.assertRaises(SystemExit):
                    compare.resolve_cli(str(name))


class EmptyDaysTest(unittest.TestCase):
    def test_gaps_and_days_around_the_log_without_the_days_it_has(self):
        day = datetime.date(2026, 3, 10)
        days = {day, day + datetime.timedelta(days=3)}
        empty = compare.empty_days(days)
        self.assertFalse(empty & days)
        self.assertIn(day + datetime.timedelta(days=1), empty)
        self.assertIn(day + datetime.timedelta(days=2), empty)
        self.assertIn(day - datetime.timedelta(days=1), empty)
        self.assertIn(day + datetime.timedelta(days=3 + 400), empty)

    def test_reaches_an_empty_week_and_month_on_both_sides(self):
        day = datetime.date(2026, 3, 10)
        empty = compare.empty_days({day})
        self.assertTrue(any(d < day - datetime.timedelta(days=40) for d in empty))
        self.assertTrue(any(d > day + datetime.timedelta(days=40) for d in empty))


if __name__ == "__main__":
    unittest.main()
