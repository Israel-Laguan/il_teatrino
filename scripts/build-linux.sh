#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo run --quiet --locked --manifest-path tools/Cargo.toml --bin release -- check-sdk linux
jd build
