# Il Teatrino

**A small stage for directing characters and shots in [Jackdaw](https://github.com/jbuehler23/jackdaw).** Il Teatrino is a Jackdaw extension for composing cuts, posing humanoids and exploring character performance. It grew out of the [Ragatta](https://github.com/Israel-Laguan/ragatta) scene compositor.

## Project status

**Mostly complete, and in maintenance.** The planned features are done. From the maintainer, expect repairs and updates for new stable Jackdaw versions, and no large new features.

**Contributions are welcome,** also larger ones, and it is fine to make them with AI. Start with [Contributing](CONTRIBUTING.md) and the [open work](tracker/TASKS.md).

Its scene, acting and model code was also carried over to [scene-cli](https://github.com/Israel-Laguan/scene-cli), which works without an editor. See the [migration documents](docs/migration/README.md).

## What it does

- Create cuts from a camera, record start and end keys, and preview frames.
- Pose characters, work with canonical humanoid controls and compatible garments, and direct animation and expressions.
- Direct faces, eyes, head turns, hand gestures and prop grips in the Acting window, the Inspector or through operators.
- Override [material slots](docs/MATERIAL_SLOTS.md) by placement or cut and capture [depth, semantic IDs and CelOutline](docs/DEPTH_SEMANTIC_PASSES.md).
- Apply post-processing presets and capture a shot with provenance. Operators can also be called through Jackdaw's MCP interface.

Features depend on the rig and scene setup. The repository includes [two test models](docs/PROJECT_MODELS.md#test-models-included-in-git). The full demo scenes and asset packs remain external. The [silent acting guide](docs/SILENT_ACTING.md#limitations) describes important limitations.

## Install and load in Jackdaw

Use **Jackdaw 0.20.2 with Bevy 0.20**. Run `jd extension abi` to see your editor's target and SDK ABI. Both must match the bundle. Start with the [installation guide](docs/INSTALLATION.md) or choose your platform.

| Platform | Target | Guide |
| --- | --- | --- |
| Linux x64 | `x86_64-unknown-linux-gnu` | [Linux](docs/install/INSTALL_LINUX.md) |
| Windows x64 | `x86_64-pc-windows-msvc` | [Windows](docs/install/INSTALL_WINDOWS.md) |
| Apple Silicon macOS | `aarch64-apple-darwin` | [macOS](docs/install/INSTALL_MACOS.md) |

The macOS build targets Apple Silicon and uses the matching Jackdaw 0.20.2 SDK.

**Do you have projects from 1.0.0?** Copy them before you open them in 1.1.1. Version 1.0.0 cannot read the new settings of scenes that 1.1.1 has saved. See the [upgrade guide](docs/compatibility/UPGRADE_PATH.md#from-100-to-110).

### Install a prebuilt bundle

Look for **v1.1.1** in [Releases](https://github.com/Israel-Laguan/il_teatrino/releases). If the matching asset isn't available yet, use the source instructions below. Download the `.jdext` and your platform's checksum file. Follow the platform guide to check the SHA-256 digest before installing. No compiler is needed for this path.

For example, on Linux x64, run these commands in the download directory. Stop on any error. Use `--trust-publisher` only after checking the source and deciding to trust the signing key for native code.

```bash
sha256sum -c checksums-linux.txt
jd extension verify ./il-teatrino-1.1.1-x86_64-unknown-linux-gnu.jdext
jd extension install ./il-teatrino-1.1.1-x86_64-unknown-linux-gnu.jdext --trust-publisher
jd extension list
```

### Build from source

Install Git, Rust via rustup and the [platform build tools](docs/INSTALLATION.md#build-from-source). Use the SDK that came with your editor.

```bash
git clone https://github.com/Israel-Laguan/il_teatrino.git
cd il_teatrino
jd doctor
jd extension keygen  # Only once. Skip if you already have a publisher key.
jd build
jd extension pack
```

Verify and install the file printed by `pack` using the commands above with your filename. Your locally signed build has its own checksum and publisher key. Keep that key private for future updates.

### Quick start

Restart Jackdaw after either installation. Open a scene and choose **Il Teatrino** from the editor's window controls. Under **Cuts**, choose **Create Cut from Camera**, move the viewport camera and choose **Record End**. Choose a cut and drag **Frame** to preview the move. Select a pose actor and use the joint arrows and XYZ sliders to edit offsets in degrees. See [Quick start](docs/QUICK_START.md) for a walkthrough.

### Developing the extension

Open the cloned extension project in Jackdaw with `jd open .`. Jackdaw builds it against its SDK; **Rebuild Project** or `jd build` rebuilds it after changes. Il Teatrino's startup plugin requires a restart for plugin changes. `cargo check` provides standalone IDE support; the editor's extension build goes into the ignored `.jackdaw/` directory. See Jackdaw's [runtime extension documentation](https://jbuehler23.github.io/jackdaw/developer-guide/extending-the-editor.html#runtime-extensions).

The [standalone workspace](docs/DEVELOPMENT.md) includes the editor extension with built-in capture and the local core crate. See [building](docs/BUILDING.md) and [extension signing](docs/EXTENSION_BUILD.md). The [development tools](tools/README.md) run separately from Jackdaw.

### Running the checks

The [CI workflow](.github/workflows/ci.yml) runs on pull requests, pushes to `main` and manual dispatches. Every run checks the workflow, Rust formatting, Jackdaw and Bevy versions in `Cargo.lock`, and the two shipped models. It also builds the browser model tools and compares them with the local commands. Pull requests limited to the README, docs, tracker, browser or Python tools skip the Bevy build. Pushes to `main` also publish an LCOV artifact and a coverage summary.

The [release workflow](.github/workflows/release.yml) runs on `main` for source, build, and release changes, but skips documentation-only changes. After validation and successful Linux, Apple Silicon macOS, and Windows builds, it creates the version tag and GitHub Release automatically.

Run the portable tests from the repository root with stable Rust and a C++ compiler. The standalone tools crate uses its own lockfile and needs no editor, Bevy build, Python environment or external model collection.

```bash
cargo fmt --manifest-path tools/Cargo.toml --all --check
cargo clippy --manifest-path tools/Cargo.toml --locked --all-targets -- -D warnings
cargo test --manifest-path tools/Cargo.toml --locked --all-targets
```

For the extension checks, install rustfmt and Clippy plus the platform build dependencies. On Ubuntu, install `pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev`.

```bash
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace --all-targets
cargo test --locked --workspace --doc
cargo run --manifest-path tools/Cargo.toml --locked --bin inspect -- tests/assets/models/*/*/*.glb
```

Both files should report `canonical humanoid v1`. The portable suite checks the mannequin's bind pose, limb movement against the five editor presets, rig metadata upgrades, textures and credits. The five [conversion checks](tools/README.md#external-workspace) are manual and require external assets.

## Using the tools

Il Teatrino extends Jackdaw's MCP workflow with operators for directing cuts, characters, performances and capture. Start with the **[MCP tools guide](docs/MCP_TOOLS.md)** for setup, operator families, why they were added and example calls.

Open a scene in your Jackdaw project, frame the viewport, and use **Create Cut from Camera** in the **Il Teatrino** panel to initialize a shot from the current viewport camera. Use the cut controls to record and preview it. Character controls require suitably configured characters; select an actor before using actor-specific actions. The Inspector exposes component fields for precise edits, and Jackdaw's [remote-control documentation](https://jbuehler23.github.io/jackdaw/developer-guide/remote-control.html) explains how to discover and call operators via MCP.

A cut's frames are zero-based: a 48-frame cut ends at frame 47. Capture is asynchronous; wait for the output before changing the shot. The extension's test scenes, full model collection and helper environment were kept in a separate local development workspace, so the named demo scenes and commands in the guides below require that workspace or equivalent assets.

## Bring your own character

Load a GLB or glTF file in Jackdaw and select its root. Il Teatrino checks the scene and its nodes for the [canonical humanoid contract](docs/CANONICAL_SKELETON_V1.md). Compatible characters get canonical controls automatically. You can use any project folder and filename.

The plugin reads [optional rig bindings](docs/CANONICAL_SKELETON_V1.md#optional-rig-bindings) for features such as finger poses and gaze. It works without Python or a particular model collection. See [project models](docs/PROJECT_MODELS.md) to inspect a file, switch actors by path or try the [test models](tests/assets/models).

For source rigs that need preparation, run the local [canonicalization](tools/canonicalize/) and [optimization](tools/optimize/) tools from a checkout. Each converter supports specific inputs. The [tools guide](tools/README.md) describes those inputs and the available examples.

## Documentation

- [Contributing](CONTRIBUTING.md) — what is open, how to send a change, and the use of AI.
- [Getting started](docs/GETTING_STARTED.md) — first cut, character and capture walkthroughs.
- [MCP tools](docs/MCP_TOOLS.md) — connect an agent to Jackdaw and call Il Teatrino's filmmaking operators.
- [Compatibility matrix](docs/COMPATIBILITY_MATRIX.md) — current SDK pins and platform evidence.
- [Troubleshooting](docs/TROUBLESHOOTING.md) — installation, ABI, publisher key and platform issues.
- [Verification](docs/VERIFICATION.md) — live editor checks, Ragatta comparisons and crowd benchmarks.
- [Silent acting](docs/SILENT_ACTING.md) — performance tracks, face, gaze, hands and verification limits.
- [Canonical skeleton and glTF contract](docs/CANONICAL_SKELETON_V1.md) — rig metadata, garments and sockets.
- [Example conversion using Rocketbox](docs/ROCKETBOX.md) — prepare an avatar locally and try the finger controls.
- [CMU motion import](docs/CMU.md) — convert CMU motion capture for the example avatars.

The guides describe specific development versions and local test paths; they are not a self-contained sample project. Respect the licenses of any models or motion data you add.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE), at your option. Models and motion data have their own licenses, see their credits.
