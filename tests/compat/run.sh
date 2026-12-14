#!/usr/bin/env bash
# Compatibility test against gtimelog. Needs network access to files.pythonhosted.org
# unless the pinned gtimelog wheel is cached in tests/compat/.cache already.
set -euo pipefail

if [ "$#" -ne 1 ]; then
    echo "usage: $0 <path-to-rs-timelog-cli>" >&2
    exit 2
fi
# The binary is relative to the caller's directory, everything else to this one.
here="$(dirname -- "${BASH_SOURCE[0]}")"

python3 -I "$here/test_harness.py" &&
    python3 -I "$here/fetch_gtimelog.py" &&
    python3 -I "$here/compare.py" "$1" "$here/.cache/timelog.py" "$here/fixtures"
