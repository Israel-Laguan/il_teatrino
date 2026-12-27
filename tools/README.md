# Development tools

For any character, start with `inspect`, `canonicalize` and `optimize` in the [model tools guide](../docs/MODEL_TOOLS.md). The other tools here build the example assets and run the labs. A converter translates a source rig into the [canonical skeleton and optional rig bindings](../docs/CANONICAL_SKELETON_V1.md#optional-rig-bindings). An optimizer can then package geometry, textures and animation clips. Source-specific joint names, morph aliases and clip conventions belong here.

Run Python modules from the repository root with `python3 -m tools.<group>.<module>`. This lets the tools share imports without installing a package or setting `PYTHONPATH`.

| Directory | Purpose | Guide |
| --- | --- | --- |
| [inspect](inspect/) | Report what a model contains and can do | [Model tools](../docs/MODEL_TOOLS.md#inspect) |
| [model](model/) | Read, change and write glTF files and measure motion, shared by the commands and the [browser page](../docs/MODEL_TOOLS.md#in-a-browser) | |
| [canonicalize](canonicalize/) | Convert skinned humanoids. Retarget the reference suit, add canonical controls and rig metadata, and import motion | [Model tools](../docs/MODEL_TOOLS.md#canonicalize), [example avatar conversion](../docs/ROCKETBOX.md), [CMU](../docs/CMU.md) |
| [optimize](optimize/) | Shrink any model with a checked profile. Build level-of-detail packages, textures and shared clips for the example avatars | [Model tools](../docs/MODEL_TOOLS.md#optimize), [offline conversion](../docs/ROCKETBOX_PIPELINE.md#offline-conversion) |
| [generators](generators/) | Generate canonical mannequins, garments and props | [Skeleton contract](../docs/CANONICAL_SKELETON_V1.md) |
| [rendering](rendering/) | Render comparison sheets using the Ragatta CLI, the [demo scenes](../docs/VERIFICATION.md#demo-scenes) in the editor, and [videos](../docs/CUTS.md#frames-for-a-video) from exported frames | [Rocketbox comparisons](../docs/ROCKETBOX.md) |
| [experiments](experiments/) | Run Jackdaw labs, capture evidence and summarize benchmarks | [Labs](#labs) |
| [verification](verification/) | Run portable Rust tests or manual checks of generated packages and editor behavior | [Running the checks](../README.md#running-the-checks) |

## Try from a clean checkout

Run the [portable tests](verification/) with stable Rust and a C++ compiler. CI runs them on every pull request, including changes limited to the tools or docs.

```bash
cargo test --manifest-path tools/Cargo.toml --locked --all-targets
```

The optional Python importer and packer use Cargo to run the [Rust rig profile tool](canonicalize/rocketbox_profile.rs). To view their options, use Python 3.12 or 3.13 in a virtual environment.

```bash
python3 -m pip install -r tools/requirements.txt
python3 -m tools.canonicalize.import_rocketbox --help
python3 -m tools.optimize.rocketbox_pack --help
```

The example importer and packer above expect the Rocketbox release archives described in the [tutorial](../docs/ROCKETBOX.md). For older converted assets, see [upgrading existing GLBs](../docs/ROCKETBOX.md#upgrade-existing-glbs).

## External workspace

[paths.py](paths.py) finds everything outside this repository. By default the checkout sits next to `demo-project` and `matrix-lab`, under `ragatta/input/jackdaw-explore/`. Set these variables for any other layout.

| Variable | Meaning | Default |
| --- | --- | --- |
| `RAGATTA_ROOT` | Ragatta checkout with its CLI built, the Matrix spike and reference models | three levels above this repository |
| `JACKDAW_WORKSPACE` | Folder with `demo-project`, `matrix-lab` and the release | `$RAGATTA_ROOT/input/jackdaw-explore` when `RAGATTA_ROOT` is set, otherwise the parent of this repository |
| `JACKDAW_HOME` | Unpacked Jackdaw 0.20.2 release | `release/jackdaw-x86_64-unknown-linux-gnu` in the workspace |

Check the relevant guide before generating assets. The five Python conversion tests are manual. Run them only when validating the example conversion with the original pose files, converted models, motion files, scenes and v2 catalog available.

```bash
python3 -m unittest discover -s tools/verification -t . -p 'test_rocketbox*.py'
```

`test_rocketbox_pack.py` needs a pack with `rig` tags. If it fails with `KeyError: 'rig'`, the pack is older than those tags. [Upgrade it](../docs/ROCKETBOX.md#upgrade-existing-glbs) or generate it again. `test_anatomy.py` needs no external files, and `test_encode.py` needs Pillow, ffmpeg and ffprobe. The live check `acting order` also needs `opentimelineio`.

## Labs

These drivers open real Jackdaw editors with a temporary configuration and copied scenes. They need the external workspace and the installed extension bundle. Close other lab processes first, because they share MCP port 15740. Results go to `demo-project/renders/rocketbox`. The report compares two builds, so run both phases first, each with its own bundle. `LAB_BUNDLE` can point to the bundle to install. The evidence command also needs the `before100` scene that the baseline phase generates.

**Back up edited lab scenes first.** `rocketbox_lab`, `rocketbox_evidence`, `silent_lab` and `silent_verify` rewrite their named scenes in `demo-project/assets/scenes/rocketbox/lab` before they copy them.

```bash
# Finds the workspace the same way as the tools
source "$(python3 -c 'from tools.paths import WORKSPACE; print(WORKSPACE)')/matrix-lab/env.sh"
# Baseline build installed
python3 -m tools.experiments.rocketbox_lab before
python3 -m tools.experiments.rocketbox_draws before
# Current build installed
python3 -m tools.experiments.rocketbox_lab after
python3 -m tools.experiments.rocketbox_draws after
python3 -m tools.experiments.rocketbox_report
python3 -m tools.verification.rocketbox_verify
python3 -m tools.experiments.rocketbox_evidence --movies
python3 -m tools.experiments.silent_lab
python3 -m tools.verification.silent_verify
```

## Live editor checks

These modules start the real editor with its own configuration, project and signing key under the output folder. Nothing in an existing Jackdaw profile is touched, and source models are copied. The [verification guide](../docs/VERIFICATION.md) explains the steps and the results.

| Module | Purpose |
| --- | --- |
| [session.py](verification/session.py) | Run it to create the profile without the Matrix scenes and install the built extension. The other modules use it to start the editor, wait, measure and capture |
| [matrix.py](verification/matrix.py) | Render all 12 Matrix cuts in Ragatta and Jackdaw and compare them |
| [lifecycle.py](verification/lifecycle.py) | Undo, redo, save and reopen real scenes, change detail levels, and describe every operator |
| [walkthrough.py](verification/walkthrough.py) | Follow the cut and character tutorials by clicking in the dock |
| [heads.py](verification/heads.py) | Check tint, full-only expressions and gaze on the packaged Rocketbox heads |
| [hands.py](verification/hands.py) | Measure the skin of both hands against a held prop, and check elbows and reach |
| [hand_controls.py](verification/hand_controls.py) | Check every finger and wrist angle and capture the hands |
| [acting.py](verification/acting.py) | Undo, save, reload and replay acting, one actor in two cuts, and use the whole Acting window with the mouse |
| [mcp.py](verification/mcp.py) | A small client for `jd mcp`, which the other checks use |
| [crowd.py](verification/crowd.py) | Measure 92 and 336 actors, Rocketbox crowds at mixed detail, a crowd while it plays, and memory over repeated loads |
