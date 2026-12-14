"""Fetch gtimelog's timelog.py, the reference of the compatibility test.

gtimelog is licensed under the GPL-2. It is downloaded at test run time into
the git-ignored directory .cache/ and is never part of this repository.

The release is pinned: the file name, the URL and the SHA-256 of the wheel are
constants below, so nothing that is downloaded decides what is trusted. Only
bytes with that checksum are used. A cached wheel with the right checksum is
used without any network access. Needs the standard library only.
Usage: python3 -I fetch_gtimelog.py

To move to another release, take the file name, URL and SHA-256 of its wheel
from https://pypi.org/project/gtimelog/#files, and check the numbers against
https://pypi.org/pypi/gtimelog/<version>/json.
"""

import hashlib
import http.client
import io
import pathlib
import sys
import time
import urllib.error
import urllib.request
import zipfile

VERSION = "0.12.0"
FILENAME = "gtimelog-0.12.0-py2.py3-none-any.whl"
SHA256 = "829304963720dbb0e8d4634caab42fa21a7ae755b1b4c2495e4e63e7cb1d0911"
URL = (
    "https://files.pythonhosted.org/packages/dc/7b/"
    "328bbf1da13f05b1219e555d87155897dc9c34d7cd8865dbaf2af7de931d/" + FILENAME
)
CACHE_DIR = pathlib.Path(__file__).resolve().parent / ".cache"
MODULE = "gtimelog/timelog.py"

# A download is tried this many times. The pause before the next try doubles.
ATTEMPTS = 3
FIRST_PAUSE_SECONDS = 2
TIMEOUT_SECONDS = 60


class Retry(Exception):
    """A download failed in a way that another try may fix."""


def download(url):
    """Return the body of a plain GET request, or raise Retry."""
    if not url.startswith("https://"):
        sys.exit(f"refusing to download {url!r}: not an https URL")
    try:
        with urllib.request.urlopen(url, timeout=TIMEOUT_SECONDS) as response:
            return response.read()
    except urllib.error.HTTPError as error:
        # 5xx and "too many requests" come and go; the rest (a 404) will not.
        if error.code >= 500 or error.code == 429:
            raise Retry(f"HTTP {error.code} {error.reason}") from error
        sys.exit(f"cannot download {url}: HTTP {error.code} {error.reason}")
    except (OSError, http.client.HTTPException) as error:
        # No network, DNS, refused or reset connections, timeouts, short reads.
        raise Retry(f"{type(error).__name__}: {error}") from error


def download_with_retries(url):
    """Download, trying again after a pause if that may help; exit if it fails."""
    pause = FIRST_PAUSE_SECONDS
    for attempt in range(1, ATTEMPTS + 1):
        try:
            return download(url)
        except Retry as error:
            if attempt == ATTEMPTS:
                sys.exit(
                    f"cannot download {url} after {ATTEMPTS} attempts: {error}\n"
                    "This test needs network access to files.pythonhosted.org, "
                    "unless the wheel is in the cache already."
                )
            print(
                f"download failed ({error}); attempt {attempt} of {ATTEMPTS}, "
                f"trying again in {pause} seconds",
                file=sys.stderr,
            )
            time.sleep(pause)
            pause *= 2


def fetch_archive():
    """Return the wheel with the pinned checksum, downloading it unless cached."""
    path = CACHE_DIR / FILENAME
    if path.is_file():
        data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() == SHA256:
            return data
        print(f"{path}: wrong checksum, downloading again", file=sys.stderr)
    data = download_with_retries(URL)
    actual = hashlib.sha256(data).hexdigest()
    # Never tried again: a complete download that differs is not a network error.
    if actual != SHA256:
        sys.exit(f"sha256 mismatch for {FILENAME}: expected {SHA256}, got {actual}")
    CACHE_DIR.mkdir(exist_ok=True)
    path.write_bytes(data)
    return data


def read_module(data):
    """Return the contents of timelog.py without unpacking anything else."""
    try:
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            return archive.read(MODULE)
    except (zipfile.BadZipFile, KeyError) as error:
        sys.exit(f"{FILENAME}: cannot read {MODULE}: {error}")


def main():
    data = fetch_archive()
    CACHE_DIR.mkdir(exist_ok=True)
    # Always written anew, so it comes from the archive that was just verified.
    (CACHE_DIR / "timelog.py").write_bytes(read_module(data))
    print(f"gtimelog {VERSION}: sha256 of {FILENAME} verified")


if __name__ == "__main__":
    main()
