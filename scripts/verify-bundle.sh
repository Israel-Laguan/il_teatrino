#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
platform=${1:?usage: verify-bundle.sh PLATFORM [--install]}
bundle=$(cargo run --quiet --locked --manifest-path tools/Cargo.toml --bin release -- bundle "$platform" | tr -d '\r')
jd extension verify "$bundle"
cargo run --quiet --locked --manifest-path tools/Cargo.toml --bin release -- verify-bundle "$platform"
if [[ ${2:-} == --install ]]; then
  # Only use this option on a disposable runner or with an isolated profile.
  jd extension install "$bundle" --trust-publisher
  jd extension list | grep $'^il-teatrino\t'
fi
