# Model tools

Three local commands prepare a skinned character for Il Teatrino. They run without Jackdaw, never change the source and never overwrite a file.

| Command | Use it to |
| --- | --- |
| `inspect` | See what a file contains, what it can do and what to fix |
| `canonicalize` | Turn a skinned humanoid into a [v1 actor](CANONICAL_SKELETON_V1.md) |
| `optimize` | Make a model smaller, with every loss listed |

Run them from the extension repository. They need stable Rust and a C++ compiler, for the mesh library.

```bash
cargo run --manifest-path tools/Cargo.toml --locked --bin inspect -- hero.glb
cargo run --manifest-path tools/Cargo.toml --locked --bin canonicalize -- --out converted hero.glb
cargo run --manifest-path tools/Cargo.toml --locked --bin optimize -- --profile midground --out small converted/hero.glb
```

Each accepts several GLB or glTF files. The exit code is 1 if any file failed and 2 for wrong arguments. `inspect` only prints its report. `canonicalize` and `optimize` write GLB files, and copy textures stored beside a model to the same place beside the output. Both refuse a model that names files outside its own directory, but follow symbolic links that you keep there. `inspect` reads every file that the model names, as the editor does, but never prints what they contain.

## Inspect

The report keeps the tag's claims apart from what the file proves. Each capability (posing, fingers, face, visemes, gaze, sockets, garments and animation) has a status, evidence, missing items and a fix.

| Status | Meaning |
| --- | --- |
| `verified` | The file proves it |
| `claimed` | The tag says so, but the file cannot prove it, or it has only a part |
| `missing` | The file does not have it |
| `unsupported` | The file has something Il Teatrino cannot use as it is |
| `unknown` | There is not enough information |

`--json` prints a list of `{"file", "report"}`. A report has these fields.

| Field | Content |
| --- | --- |
| `passed` | True for a canonical humanoid without problems |
| `claim` | The tag, its kind and whether it was on the scene or a node |
| `inventory` | Skins, joints, meshes, triangles, materials, textures, clips, morph targets and extensions |
| `capabilities` | The table above |
| `problems` | Each with a code, a message and a fix |
| `needs_scene` | Facts only the editor can check |

### In Jackdaw

Select an actor to see the same report in the Il Teatrino panel, with the controls and morph targets the scene has bound. It refreshes when the model is replaced or its file changes. Rig bindings need an `IlTeatrinoCharacter` component, a skin and an animation player, which any clip in the file adds. If they are absent, the panel says so.

Three [MCP operators](MCP_TOOLS.md#example-inspect-a-model) each write one view of this report to a file: all of it, the capabilities, or the validation result.

## Canonicalize

Supported joint names are the canonical and VRM names, the VRM humanoid extension, 3ds Max Biped (which Rocketbox uses) and Mixamo. The scene that the file selects is converted, and becomes the first one, because the editor loads that. The model has to stand in a T or A pose that matches its bind pose. Its feet-to-head height tells metres, centimetres and millimetres apart.

The command then:

1. finds the 17 controls and refuses a rig that is incomplete or ambiguous
2. bakes up axis, facing and units into the vertices, morph targets and bind matrices
3. adds the 17 controls, unturned in a T pose, and keeps every native joint below them
4. adds finger controls where the native joints do not bend around the [expected axis](CANONICAL_SKELETON_V1.md#optional-rig-bindings), and maps ARKit, Oculus and Rocketbox face names
5. converts each clip, and refuses one that would move a joint by more than 0.1 mm
6. writes the tag, the hand and head sockets, and a `bind` clip if there was none

`--dry-run` does all of this without writing. When a name is ambiguous or missing, the error lists the candidates. Choose one by name or number:

```bash
cargo run --manifest-path tools/Cargo.toml --locked --bin canonicalize -- --map 'chest=Spine2' --map 'head=#12' --out converted hero.glb
```

`canonicalize` and `optimize` also unpack meshopt compression, quantized meshes and WebP textures, which Bevy cannot load. The output can then be larger than the source. Draco, Basis Universal textures and GPU instancing have to be removed in the program that exported the file.

A model that already has a humanoid tag is refused. Garment slots are not detected, so add them by hand if the character has [separate clothes](CANONICAL_SKELETON_V1.md).

## Optimize

| Profile | Largest texture | Clip error | `--simplify` keeps, body | `--simplify` keeps, head and hands |
| --- | --- | --- | --- | --- |
| `lossless` | unchanged | none | not allowed | not allowed |
| `cinematic` | 2048 px | 0.1 mm | 75% | 100% |
| `midground` | 1024 px | 0.5 mm | 50% | 85% |
| `background` | 512 px | 2 mm | 20% | 50% |

Every profile removes unused and duplicate data. The others also shrink large textures and drop animation keys. Clip error is measured on every joint of the posed skeleton, and 10 cm away from it to include its turn and scale. The limits need the size of the model, which is measured on humanoid rigs. For any other model one unit counts as a metre, and the command says so.

The mesh changes only with `--simplify`. It reduces mostly the body, and the seams between body, head and hands stay in place. Normals, texture coordinates and morph targets all count towards the surface error, morph targets approximately. If the head and hands cannot be recognized, the whole mesh uses their gentler share.

```text
il_teatrino_humanoid_v1_mg_lod0.glb — midground
  size: 2.16 MB to 0.80 MB, textures included
  triangles: 21496 to 12540
  lossy: mesh: body 16376 to 8188 triangles, head and hands 5120 to 4352, about 0.9 mm
```

Use `--dry-run` to see the losses first and `--json` for the full reports before and after. The export is refused if:

- a capability, morph target, clip or texture slot would be lost, or a capability would be worse
- a texture would change its format or color space, or stay above the limit
- a clip would exceed its error
- `--simplify` would miss its triangle budget by more than 10%. This happens on meshes that are already small. For example, the Rocketbox test character cannot use `cinematic --simplify`

**Check `background --simplify` by eye.** On the two test models it keeps the outline, but shading becomes uneven on collars, necks and mouths. Use it for distant characters only.

KTX2 textures lose their largest levels and are not compressed again, so one without smaller levels is refused if it is too large.

## Limits

- The naming conventions are tested on the two [included models](PROJECT_MODELS.md#test-models-included-in-git) and on renamed, turned and rescaled copies of them. No file downloaded from Mixamo and no VRM file has been tested.
- Rocketbox release archives still go through the [Python pipeline](ROCKETBOX_PIPELINE.md#offline-conversion), which also builds the detail levels and shared motion packages.
