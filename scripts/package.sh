#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
bash scripts/sign-bundle.sh "$@"
bash scripts/verify-bundle.sh "$1"
