# Example conversion using Rocketbox

This tutorial uses two adult avatars from one glTF release to show how a source rig can supply [canonical controls and optional rig bindings](CANONICAL_SKELETON_V1.md#optional-rig-bindings). You can use any model that meets the contract. The extension has no dependency on this collection.

## Try the included model

From the repository root, check the [converted example](../tests/assets/models/rocketbox/v2/).

```bash
cargo run --manifest-path tools/Cargo.toml --locked --bin inspect -- tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb
```

Expect `canonical humanoid v1`. Copy the whole `v2` folder into your Jackdaw project's `assets/` directory, including the seven KTX2 textures, credits and license. [Load the GLB](PROJECT_MODELS.md) and select its root to try a pose. This fixture includes only the low detail level. Leave `IlTeatrinoCharacter.avatar` empty for a standalone model.

## Convert static avatars

Run the following Bash commands from a checkout on Linux. Use a Python virtual environment with NumPy and Pillow with WebP support. Install stable Rust with Cargo, Git, unzip and a C++ compiler. Download the [v0.1.5 mid archive](https://github.com/ch-bas/rocketbox-threejs/releases/download/v0.1.5/rocketbox-threejs-mid.zip) to `/tmp/rbmid.zip`. Choose an empty output folder in your project's assets. The example uses the original demo layout.

```bash
python3 -m pip install -r tools/requirements.txt
git clone --depth 1 --branch v0.25 https://github.com/zeux/meshoptimizer /tmp/rbmeshopt
g++ -O2 -shared -fPIC /tmp/rbmeshopt/src/{vertexcodec,indexcodec,vertexfilter}.cpp -o /tmp/librbmesh.so
unzip /tmp/rbmid.zip '*_Adult_01.mid.glb' LICENSE-ROCKETBOX.md CREDITS.md -d /tmp/rbdata
out=../demo-project/assets/models/rocketbox
mkdir -p "$out"
python3 -m tools.canonicalize.import_rocketbox --decoder /tmp/librbmesh.so --out "$out" /tmp/rbdata/*.glb
cp /tmp/rbdata/*.md "$out/"
cargo run --manifest-path tools/Cargo.toml --locked --bin inspect -- "$out"/*.canonical.glb
```

The importer adds 17 rotation controls using each body's measured segment lengths. Skin weights and face targets stay in the GLB. The new hierarchy requires retargeted animation. Each avatar has its own clothes and bind matrices, so the mannequin garments do not fit.

The [source mapping](../tools/canonicalize/rocketbox_profile.rs) records finger chains, gaze joints, facial aliases and related controls in `extras.il_teatrino.rig`. For another source, supply equivalent bindings using its own joint and morph names. Keep the original license and credits with converted files.

For multiple detail levels, shared clips and optimized textures, follow the [offline packaging example](ROCKETBOX_PIPELINE.md#offline-conversion). The packer reads the original archives and runs canonicalization itself.

## Upgrade existing GLBs

Previously converted avatars still load. Regenerate them or add the bindings to enable mapped fingers, facial aliases, gaze and packaged clip variants. From a checkout with stable Rust, pass one or more converted avatar files. For example, to upgrade every avatar tier for one actor, run the following command with your package path.

```bash
cargo run --locked --manifest-path tools/Cargo.toml --bin rocketbox-profile -- --out /tmp/updated-avatars \
  /path/to/v2/Female_Adult_01.*.glb
```

The command writes GLBs to a separate directory and refuses to overwrite files. Copy the resulting GLBs into a **copy** of the original package, keeping the textures, motion folders, licenses and credits in their original relative locations. Rebuild with the packer if you need updated catalog hashes. Update automation from `il_teatrino.rocketbox.finger` to `il_teatrino.hand.finger`. The degree parameters are unchanged.

## Optional motion example

The following steps assume the original `../demo-project` layout. The editor, Ragatta CLI, original pose files and Matrix helper environment are external. See [workspace paths](../tools/README.md#external-workspace).

### Regenerate motion

Download [v0.1.5 animations](https://github.com/ch-bas/rocketbox-threejs/releases/download/v0.1.5/rocketbox-threejs-animations.zip) to /tmp/rbanim.zip. Run after generating both static avatars. Rerun after any avatar rebuild to restore the tiny bind clip that enables the Bevy animation player.

```bash
unzip /tmp/rbanim.zip -d /tmp/rbanim
python3 -m tools.canonicalize.import_rocketbox_motion /tmp/rbanim /tmp/librbmesh.so
```

One shared motion GLB per adult rig contains all 25 original clips and four in-place variants. The variants subtract linear horizontal travel and keep vertical bob and lateral sway. They share all original sampler data except the pelvis position. The importer checks animated world matrices against the original on every source keyframe. This covers the two adult pilots only. Different proportions need their own validation. The runtime consumes expanded glTF, so the two motion files total about 25 MB. The original compressed delivery size does not carry over.

### Test a finger pose

Build with `jd build` and load the updated extension in Jackdaw. In demo-project open `scenes/rocketbox/wave.bsn`. Apply the cut named `wave` at a frame or a normalized time. Each of the 29 files uses its filename stem as the cut name. Both actors span the same cut, so clips of different durations run at different rates. Use the durations in `models/rocketbox/clips.json` for native timing on a single actor. The scenes contain motion only. Props and furniture are separate.

Example calls from matrix-lab with the scene open and the rebuilt extension active

```bash
python3 mcp.py call_operator '{"id":"il_teatrino.cut.apply","history":false,"params":{"name":"wave","t":0.5}}'
python3 mcp.py call_operator '{"id":"il_teatrino.hand.finger","history":true,"params":{"entity":"RocketboxMale","side":"right","finger":"index","base":28.0,"middle":60.0,"tip":28.0,"spread":0.0}}'
```

Use left or right and thumb, index, middle, ring or little. Each call replaces that digit's local Euler offsets in degrees. Missing angles default to zero. Omitting all angles clears the edit for that digit. The extension adds curl around local Z and base spread around local Y after animation evaluation. For the thumb, `oppose` swings it in front of the palm. [Limits](MCP_TOOLS.md#example-key-an-actors-performance) apply. For fine three-axis control without limits, use `il_teatrino.pose.set_bone` with raw names such as `Bip01 R Finger0`, `Bip01 R Finger01`, `Bip01 R Finger02`. Digit numbering starts at thumb 0 and ends at little 4. These are joint controls without automatic collision avoidance.

## Original pilot images

![Expression test in Jackdaw](images/rocketbox-expression.png)

![Five poses on two actors rendered with the Ragatta CLI](images/rocketbox-poses.png)

[Image credits and license](images/README.md). The expression test used Jackdaw. The comparison sheet used the Ragatta CLI. To reproduce the pose checks and comparison sheets in the original workspace, run the following commands after converting both avatars.

```bash
python3 -m tools.verification.test_rocketbox
python3 -m tools.rendering.render_rocketbox
python3 -m tools.rendering.render_rocketbox --editor
```

The tests compare limb directions against control axes and check spine and neck isolation. They do not measure surface contact. Close-up prop interactions and seating still require placement and calibration.
