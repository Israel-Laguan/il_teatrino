#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
platform=${1:?usage: package.sh PLATFORM [--test-key]}
cargo run --quiet --locked --manifest-path tools/Cargo.toml --bin release -- check-sdk "$platform"
bundle=$(cargo run --quiet --locked --manifest-path tools/Cargo.toml --bin release -- bundle "$platform" | tr -d '\r')
mkdir -p dist
umask 077
key_dir=$(mktemp -d)
trap 'rm -rf "$key_dir"' EXIT
seed="$key_dir/publisher.seed"
key="$key_dir/publisher.pk8"
case "${2:-}" in
  --test-key) jd extension keygen "$key" ;;
  "")
    printf '%s' "${JACKDAW_PUBLISHER_SEED_BASE64:?Missing release Ed25519 seed}" | openssl base64 -d -A > "$seed"
    seed_bytes=$(wc -c < "$seed" | tr -d '[:space:]')
    if [[ "$seed_bytes" != 32 ]]; then
      echo "Invalid release Ed25519 seed: expected 32 decoded bytes, got $seed_bytes" >&2
      exit 1
    fi
    # Jackdaw accepts PKCS#8 v1; prepend its Ed25519 DER wrapper to the raw seed.
    printf '\x30\x2e\x02\x01\x00\x30\x05\x06\x03\x2b\x65\x70\x04\x22\x04\x20' > "$key"
    cat "$seed" >> "$key"
    unset JACKDAW_PUBLISHER_SEED_BASE64
    ;;
  *) echo "Unknown signing option: $2" >&2; exit 1 ;;
esac
jd extension pack --key "$key" --out "$bundle"
bash scripts/verify-bundle.sh "$platform"
cargo run --quiet --locked --manifest-path tools/Cargo.toml --bin release -- checksum "$platform"
