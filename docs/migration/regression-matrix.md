# Regression matrix

Recorded on macOS x86_64 with Rust stable 1.101.0, debug symbols disabled for dev/test, Node 24.24.0 and Python 3.13.18. [Test names and counts](results.json) refer to a single run per suite. A repeat is not an extra pass.

Check | Result | Reproduce from the source root
---|---|---
Core and model | 183 passed, one timing benchmark ignored, same totals on repeat | `cargo test --locked -p core -p il_teatrino_model`
Extension | 304 passed, three ignored | `cargo test --locked`
Offline tools | 38 passed including model conversion, compressed input, cubic motion and optimization | `cargo test --locked --manifest-path tools/Cargo.toml`
Browser | WASM, TypeScript and Vite build passed, five tests passed | In browser run `npm ci`, `npm run wasm`, `npm test`, `npm run build`
Demo inputs | All ten regenerated definitions match. Twelve embedded scores round-trip. | `python3 -m tools.rendering.demos scenes --check` and `python3 docs/migration/verify.py`
Destination | 188 passed and one benchmark ignored after both patches. Patched core and model also compiled for wasm32-unknown-unknown. | [Application checks](patches/README.md), then `cargo check --locked --target wasm32-unknown-unknown -p ragatta-core -p il_teatrino_model`
Reference snapshots | All 12 reconstructed the pinned Git blobs in separate empty indexes. This only verifies source fidelity. | For each diff separately, use an empty GIT_INDEX_FILE via git read-tree --empty, git apply --cached, then compare git ls-files --stage against source git ls-tree -r.

## Behavior checks

- [Solver observations](fixtures/solvers.json) include all 17 name pairs, a partial synthetic rig, a half-second clip sample and retargeted quaternion, finger targets, palm fallback, approach and release, gaze and out-of-range IK. Run `python3 docs/migration/verify.py --solvers`. The same example with the crate import changed to ragatta_core produced byte-identical JSON in the patched clone. Compare floats at an absolute tolerance of 0.00001 for replay. Keep native test tolerances.
- [Editor cases](fixtures/editor.json) preserve the existing test assertions and input subsets for facial cues, garment binding, masking, sockets and two-hand ownership. All five named tests passed. The Rust tests remain authoritative for complete setup. Check grasp::tests for measured skin contact, gaze::tests for eye convergence and limits and constraints::tests for unreachable targets, twisting and handoffs.
- [Demo scores](demo-scenes.md) preserve actor order, clip identifiers and track windows. For differential playback use `python3 -m tools.verification.old_scores OUT --base 6309cab` with the required model workspace. The [legacy corpus](../../tools/verification/old_scores.json) covers earlier score formats. Full live editor and MCP playback were not run.

## Environment and limitations

Install tools/requirements.txt in a virtual environment. Use package-qualified unittest names from the root. The system Python lacked NumPy and Pillow. Initial encoding failures from missing FFmpeg and FFprobe were resolved with local executables. All eight test_encode cases and six test_anatomy cases passed. test_rocketbox and test_rocketbox_motion require both converted Adult_01.mid.canonical.glb models and clips.json. Two test_rocketbox_pack tests skipped without the v2 pack. See [asset inventory](asset-manifest.json) before downloading data.

Apple Clang lacked a wasm32 backend. The successful build used Zig 0.14.1 clang with its standard headers and Zig ar for meshopt, the Rust wasm32-unknown-unknown target and wasm-bindgen 0.2.131. Use LLVM Clang and llvm-ar as in CI. The bundled Node rejected an unsigned native Rolldown module. Stock Node with a fresh locked installation built successfully with a chunk-size warning.

The two default-ignored Matrix tests passed separately with RAGATTA_MATRIX_DIR and all 12 generated cuts. The ignored offscreen GPU test was explicitly attempted and failed at the capture readiness timeout in tests/test_depth_pass.rs:54. The same test then passed on the clean source in 6.01 seconds and on this branch in 5.25 seconds. The initial timeout remains unexplained. This is separate from the default passing depth encoding test. Rerun with `cargo test --locked --test test_depth_pass -- --ignored` on a supported adapter. No assertions were relaxed.

## Final checks

Root and tools formatting passed. Clippy with warnings denied passed for the extension, the core/model pair and native offline tools. The two destination patches passed git apply --check and destination formatting. The core/model WASM check verifies compilation only. The browser suite compares inspection reports, decoded paths, selected scenes, manual joint selection and output bytes.

The initial Python discovery run reported one failure, 29 errors including subtests and two skips in 27 tests. Cargo and FFmpeg were absent from that process. Before asset recovery, the combined evidence was 22 passes (six anatomy, four body, four face, eight encoding), three tests blocked by missing Rocketbox files and two skipped pack cases. Run `python3 -m unittest discover -s tools/verification` with Cargo, FFmpeg and FFprobe on PATH. These are results across runs. No single full discovery run passed.

## External verification follow-up

All 27 original Python tests passed across runs, including the five previously blocked or skipped cases. Both Matrix checks passed. See [asset evidence and reproduction](external-verification.md).

## Local review of the transfer packages

Rechecked the local preservation branch against PR #40 at 47fe19a. The core and model suites passed 183 tests before and after the review changes. The isolated destination passed 160 before patches and 188 after both patches, including the strengthened palm round trip. One timing test remained ignored per run. No failures or regressions appeared in those runs. Formatting and wasm32 checks passed in the patched destination. To reproduce the solver comparison, copy crates/core/examples/preservation.rs into the disposable destination's crates/ragatta-core/examples directory and replace il_teatrino_core with ragatta_core. Compare stdout from the two cargo run commands with --locked -q --example preservation and the respective package names.

The demo check required the Python environment containing Pillow. It passed after switching from system Python. The ten demo inputs and the 115 mid-tier Rocketbox payload matches reproduced. The live SDK comparison, CMU pilot and KTX2 recompression remain unverified. The original extension, GPU, Matrix, Python and browser results above are separate from the portable review rerun.
