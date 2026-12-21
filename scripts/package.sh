#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
platform=${1:?usage: package.sh PLATFORM [--test-key]}
"${PYTHON:-python3}" scripts/release.py check-sdk "$platform"
bundle=$("${PYTHON:-python3}" scripts/release.py bundle "$platform" | tr -d '\r')
mkdir -p dist
umask 077
key_dir=$(mktemp -d)
trap 'rm -rf "$key_dir"' EXIT
key="$key_dir/publisher.pk8"
case "${2:-}" in
  --test-key) jd extension keygen "$key" ;;
  "")
    printf '%s' "${JACKDAW_PUBLISHER_KEY_BASE64:?Missing release signing key}" | openssl base64 -d -A > "$key"
    unset JACKDAW_PUBLISHER_KEY_BASE64
    ;;
  *) echo "Unknown signing option: $2" >&2; exit 1 ;;
esac
jd extension pack --key "$key" --out "$bundle"
bash scripts/verify-bundle.sh "$platform"
"${PYTHON:-python3}" scripts/release.py checksum "$platform"
