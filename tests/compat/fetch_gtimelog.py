"""Fetch gtimelog's timelog.py, the reference of the compatibility test.

gtimelog is licensed under the GPL-2. It is downloaded at test run time into
the git-ignored directory .cache/ and is never part of this repository.

Needs the standard library only. Usage: python3 -I fetch_gtimelog.py
"""

import hashlib
import io
import json
import pathlib
import sys
import tarfile
import urllib.request
import zipfile

VERSION = "0.12.0"
METADATA_URL = f"https://pypi.org/pypi/gtimelog/{VERSION}/json"
CACHE_DIR = pathlib.Path(__file__).resolve().parent / ".cache"
MODULE = "gtimelog/timelog.py"
TIMEOUT_SECONDS = 60


def download(url):
    """Return the body of a plain GET request."""
    if not url.startswith("https://"):
        sys.exit(f"refusing to download {url!r}: not an https URL")
    with urllib.request.urlopen(url, timeout=TIMEOUT_SECONDS) as response:
        return response.read()


def choose_release_file(files):
    """Pick the wheel from the files of a release, or else the sdist."""
    for package_type in ("bdist_wheel", "sdist"):
        for file in files:
            if file["packagetype"] == package_type:
                return file
    sys.exit(f"gtimelog {VERSION} has neither a wheel nor an sdist")


def fetch_archive(release):
    """Return the verified archive, downloading it unless it is cached."""
    name = release["filename"]
    if pathlib.PurePath(name).name != name:
        sys.exit(f"unexpected file name in the metadata: {name!r}")
    path = CACHE_DIR / name
    expected = release["digests"]["sha256"]
    if path.is_file():
        data = path.read_bytes()
        if hashlib.sha256(data).hexdigest() == expected:
            return data
    data = download(release["url"])
    actual = hashlib.sha256(data).hexdigest()
    if actual != expected:
        sys.exit(f"sha256 mismatch for {name}: expected {expected}, got {actual}")
    path.write_bytes(data)
    return data


def read_module(name, data):
    """Return the contents of timelog.py without unpacking anything else."""
    if name.endswith(".whl"):
        with zipfile.ZipFile(io.BytesIO(data)) as archive:
            return archive.read(MODULE)
    with tarfile.open(fileobj=io.BytesIO(data)) as archive:
        # An sdist has the package below a top-level directory, maybe in src/.
        found = [
            member
            for member in archive.getmembers()
            if member.isfile() and member.name.endswith("/" + MODULE)
        ]
        if len(found) != 1:
            sys.exit(f"expected one {MODULE} in {name}, found {len(found)}")
        return archive.extractfile(found[0]).read()


def main():
    metadata = json.loads(download(METADATA_URL))
    release = choose_release_file(metadata["urls"])
    CACHE_DIR.mkdir(exist_ok=True)
    data = fetch_archive(release)
    # Always written anew, so it comes from the archive that was just verified.
    (CACHE_DIR / "timelog.py").write_bytes(read_module(release["filename"], data))
    print(f"gtimelog {VERSION}: sha256 of {release['filename']} verified")


if __name__ == "__main__":
    main()
