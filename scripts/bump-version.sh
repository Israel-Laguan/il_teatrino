#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

version=${1:?usage: scripts/bump-version.sh X.Y.Z}
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "Version must use numeric X.Y.Z form: $version" >&2
  exit 2
fi

python3 - "$version" <<'PY'
import pathlib
import re
import sys

path = pathlib.Path("Cargo.toml")
text = path.read_text()
pattern = r'(?m)^(\[package\]\n(?:(?!^\[).*(?:\n|$))*?version\s*=\s*)"[^"]+"'
updated, count = re.subn(pattern, lambda match: f'{match.group(1)}"{sys.argv[1]}"', text, count=1)
if count != 1:
    raise SystemExit("Could not find [package].version in Cargo.toml")
path.write_text(updated)
PY

echo "Updated Cargo.toml to $version. Refresh Cargo.lock and add a dated ## [v$version] entry to CHANGELOG.md before tagging."
