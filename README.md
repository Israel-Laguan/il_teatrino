# Il Teatrino

**A small stage for directing characters and shots in [Jackdaw](https://github.com/jbuehler23/jackdaw).** Il Teatrino is an experimental Jackdaw extension for composing cuts, posing humanoids and exploring character performance. It grew out of the [Ragatta](https://github.com/Israel-Laguan/ragatta) scene compositor.

![A Rocketbox character with a facial expression, captured during an Il Teatrino test](docs/images/rocketbox-expression.png)

*Facial-expression test captured in Jackdaw. The character is from Microsoft Rocketbox; see [image credits](docs/images/README.md).*

## What it does

- Create cuts from a camera, record start and end keys, and preview frames.
- Pose characters, work with canonical humanoid controls and compatible garments, and direct animation and expressions.
- Explore facial channels, visemes, gaze, hand gestures and prop grips using the panel, Inspector or operators.
- Apply post-processing presets and capture a shot with provenance. Operators can also be called through Jackdaw's MCP interface.

This is a work in progress. Features depend on the rig and scene setup. The repository includes [two test models](docs/PROJECT_MODELS.md#test-models-included-in-git). The full demo scenes and asset packs remain external. The [silent acting guide](docs/SILENT_ACTING.md#limitations) describes important limitations.

## Install and load in Jackdaw

The extension was developed with **Jackdaw 0.20.2 and Bevy 0.20**. Install the matching Jackdaw editor and `jd` CLI using the [Jackdaw installation guide](https://jbuehler23.github.io/jackdaw/getting-started/installation.html). You also need Rust and the platform's C/C++ build tools; `jd doctor` can help diagnose setup issues. Extension bundles must match the editor's SDK ABI and target platform.

Clone the repository and build a signed extension bundle:

```bash
git clone https://github.com/Israel-Laguan/il_teatrino.git
cd il_teatrino

# Once per publisher: keep this key private and reuse it for updates.
jd extension keygen
jd build
jd extension pack
```

`pack` prints the path to the generated `.jdext` file. For Linux x86-64, verify and install it as follows; on another platform, substitute the filename printed by `pack`:

```bash
jd extension verify ./il-teatrino-0.6.0-x86_64-unknown-linux-gnu.jdext
jd extension install ./il-teatrino-0.6.0-x86_64-unknown-linux-gnu.jdext
jd extension list
```

Follow the publisher trust prompt when installing. Restart Jackdaw after installation: Il Teatrino registers a Bevy plugin at editor startup. Then open your Jackdaw project and select the **Il Teatrino** window from the editor's window controls. The panel offers cuts, poses, character direction, performance and post-processing controls. Some controls require a compatible actor or a cut in the scene.

If you already have a compatible signed bundle, start at `jd extension verify` and `jd extension install`. No prebuilt bundle is required for the source-build path above. For the full workflow, troubleshooting and ABI details, see Jackdaw's [extension guide](https://jbuehler23.github.io/jackdaw/developer-guide/extending-the-editor.html).

### Developing the extension

Open the cloned extension project in Jackdaw with `jd open .`. Jackdaw builds it against its SDK; **Rebuild Project** or `jd build` rebuilds it after changes. Il Teatrino's startup plugin requires a restart for plugin changes. `cargo check` provides standalone IDE support; the editor's extension build goes into the ignored `.jackdaw/` directory. See Jackdaw's [runtime extension documentation](https://jbuehler23.github.io/jackdaw/developer-guide/extending-the-editor.html#runtime-extensions).

The [development tools](tools/README.md) include the original model importers, generators, comparison renders and editor experiments.

### Running the checks

The [CI workflow](.github/workflows/ci.yml) runs on pull requests, pushes to `main` and manual dispatches. Every run checks the workflow, Rust formatting, Python syntax, Jackdaw and Bevy versions in `Cargo.lock`, and the two shipped models. Pull requests limited to the README, docs, tracker or tools skip the Bevy build. Pushes to `main` also publish an LCOV artifact and a coverage summary.

Use stable Rust with rustfmt and Clippy, and Python 3.12 or 3.13. On Ubuntu, install `pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev python3-venv`. Run these commands from the repository root in a Python virtual environment.

```bash
python -m pip install -r tools/requirements-ci.txt
python -m compileall -q tools
python -m unittest -v tools.verification.test_fixtures
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo test --locked --doc
cargo run --locked --example inspect_model -- tests/assets/models/{canonical/midground,rocketbox/v2}/*.glb
```

Both files should report `canonical humanoid v1`. The portable suite checks the mannequin's bind pose, Rocketbox limb movement against the five editor presets, and the texture files and credits. The full Rocketbox conversion tests, rendering and signed bundle verification require the external assets or Jackdaw setup described above.

## Using the tools

Il Teatrino extends Jackdaw's MCP workflow with operators for directing cuts, characters, performances and capture. Start with the **[MCP tools guide](docs/MCP_TOOLS.md)** for setup, operator families, why they were added and example calls.

Open a scene in your Jackdaw project, frame the viewport, and use **Create Cut from Camera** in the **Il Teatrino** panel to initialize a shot from the current viewport camera. Use the cut controls to record and preview it. Character controls require suitably configured characters; select an actor before using actor-specific actions. The Inspector exposes component fields for precise edits, and Jackdaw's [remote-control documentation](https://jbuehler23.github.io/jackdaw/developer-guide/remote-control.html) explains how to discover and call operators via MCP.

A cut's frames are zero-based: a 48-frame cut ends at frame 47. Capture is asynchronous; wait for the output before changing the shot. The extension's test scenes, full Rocketbox collection and helper environment were kept in a separate local development workspace, so the named demo scenes and commands in the guides below require that workspace or equivalent assets.

## Bring your own character

Load a GLB or glTF file in Jackdaw and select its root. Il Teatrino checks the scene and its nodes for the [canonical humanoid contract](docs/CANONICAL_SKELETON_V1.md). Compatible characters get canonical controls automatically. You can use any project folder and filename.

See [project models](docs/PROJECT_MODELS.md) to check a file from the command line, switch actors by path, or try the [mannequin and Rocketbox fixtures](tests/assets/models).

## Test images

![Rocketbox pose comparison showing five poses for two characters](docs/images/rocketbox-poses.png)

*Pose comparison generated during the Rocketbox pilot. [Image credits and license](docs/images/README.md).*

## Documentation

- [MCP tools](docs/MCP_TOOLS.md) — connect an agent to Jackdaw and call Il Teatrino's filmmaking operators.
- [Silent acting](docs/SILENT_ACTING.md) — performance tracks, face, gaze, hands and verification limits.
- [Rocketbox cinematic pipeline](docs/ROCKETBOX_PIPELINE.md) and [adult pilot](docs/ROCKETBOX.md) — asset conversion and development experiments.
- [Canonical skeleton and glTF contract](docs/CANONICAL_SKELETON_V1.md) — rig metadata, garments and sockets.
- [CMU motion pilot](docs/CMU.md) and [mesh anatomy findings](docs/MESH_ANATOMY_FINDINGS.md) — research notes.

The guides describe specific development versions and local test paths; they are not a self-contained sample project. Respect the licenses of any models or motion data you add.
