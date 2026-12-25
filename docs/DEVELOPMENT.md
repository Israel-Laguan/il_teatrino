# Development

Use Rust stable with rustup, Git and the [platform build dependencies](INSTALLATION.md#build-from-source). On Ubuntu install `pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`. From the repository root run `bash scripts/setup.sh` to install formatting and lint tools and fetch locked dependencies. On Windows use Git Bash or run the Cargo commands in the script directly.

The root workspace contains the editor extension and the GPU-free [core](../crates/core/) and [model](../crates/model/) crates. The model crate holds the inspection rules that the editor and the [model tools](MODEL_TOOLS.md) share. The extension owns the [capture pipeline](../src/capture.rs) and its [cel compositor](../src/capture/cel.rs). The [sequence module](../src/sequence.rs) holds the maths of playhead, ways and keys, and knows only Bevy. `tests/sequence.rs` fails if it imports anything else. No sibling checkout is required. The [portable tools](../tools/README.md) have their own lockfile. A Jackdaw SDK is needed for [native bundles](BUILDING.md).

```bash
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --all-targets
cargo test --locked --workspace --doc
cargo fmt --manifest-path tools/Cargo.toml --all --check
cargo clippy --manifest-path tools/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path tools/Cargo.toml --locked --all-targets
```

Set `CARGO_PROFILE_DEV_DEBUG=0` for smaller Bevy test binaries. To render a headless cube at two resolutions on a machine with a rendering adapter, run the following test.

```bash
cargo test --locked --test test_depth_pass -- --ignored --nocapture
```

For a manual dock check, create two cuts with different durations. Switch cuts and drag the frame control to the last frame. Select a pose root and use the arrows to choose a named joint. Adjust one XYZ offset in degrees and verify that undo restores the original value. Check `describe_operator` for `il_teatrino.cut.capture` and `il_teatrino.material.set_slot` through [MCP](MCP_TOOLS.md).
