#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

from_ref=${1:-}
if [[ -z "$from_ref" ]]; then
  from_ref=$(git describe --tags --abbrev=0 2>/dev/null) || {
    echo "No previous tag found; pass a starting ref explicitly." >&2
    exit 2
  }
fi
git rev-parse --verify --quiet "$from_ref^{commit}" >/dev/null || {
  echo "Unknown starting ref: $from_ref" >&2
  exit 2
}

printf '# Draft changes since %s\n\n' "$from_ref"
git log --no-merges --format='- %s (%h)' "$from_ref..HEAD"
