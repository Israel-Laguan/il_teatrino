#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
rustup show active-toolchain
rustup component add rustfmt clippy
cargo fetch --locked
cargo fetch --locked --manifest-path tools/Cargo.toml
if command -v jd >/dev/null; then
    jd extension abi
else
    echo 'Cargo is ready. Install Jackdaw and its matching SDK for jd build.'
fi
