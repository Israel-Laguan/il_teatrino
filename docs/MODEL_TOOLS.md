# Model tools

Three local commands prepare a skinned character for Il Teatrino. The same tools also run [in a browser](#in-a-browser). They run without Jackdaw, never change the source and never overwrite a file.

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
| `face` | The morphs behind each facial channel and the convention that names them, missing channels, shapes for one side only, morphs without a channel, and whether each expression plays in full, in part or not at all |
| `problems` | Each with a code, a message and a fix |
| `needs_scene` | Facts only the editor can check |

### Files from other programs

Tried on 2026-12-27 with files that can be downloaded without paying. Each has its own terms, so read them before you use or share a file: [Mixamo](https://helpx.adobe.com/creative-cloud/faq/mixamo-faq.html) for its characters, those of VRoid Studio for its sample avatars, and the [VRM Public License 1.0](https://vrm.dev/licenses/1.0/) for the two VRM 1.0 samples. None of the files is in this repository.

| File | Made with | Result |
| --- | --- | --- |
| Xbot, Soldier and Michelle, from the [three.js examples](https://github.com/mrdoob/three.js/tree/dev/examples/models/gltf) | Characters from Mixamo, turned into GLB by others | Converted: 17 controls, 10 fingers, and all 13 clips within 0.1 mm. They play in the editor |
| [AvatarSample_A](https://github.com/madjin/vrm-samples) | VRoid Studio 0.14, as VRM 0 | Converted: 17 controls and 10 fingers. The arms and the head can be posed in the editor. Its face shapes have names of their own, so none is mapped |
| [VRM1_Constraint_Twist_Sample](https://github.com/pixiv/three-vrm) and [Seed-san](https://github.com/vrm-c/vrm-specification) | VRM 1.0 samples | Refused, and rightly: their arms or fingers do not rest in the pose that the skin was bound in. They are off by up to 2° and 72° |

| Cleric, Monk, Ranger, Rogue, Warrior and Wizard of the RPG pack by [Quaternius](https://quaternius.com/), from a [collection of his CC0 models](https://huggingface.co/datasets/codepawl/quaternius-glb), on 2026-12-28 | Blender | Converted: 17 controls, no fingers, because each hand has only a thumb and one block of fingers. All 81 clips play within 0.1 mm. The feet of these rigs hang on the root and not on the shins. Their controls go below the shins, so a posed leg takes its foot along. They walk, sit and stand in the editor. This collection has them without textures |
| Mannequin of the [Universal Animation Library](https://github.com/J-Ponzo/gltf-universal-animation-library) by Quaternius, CC0, on 2026-12-28 | Blender | Converted: 17 controls, 10 fingers, and all 46 clips within 0.1 mm. It walks, sits and stands in the editor |

An FBX as Mixamo itself exports it has to become a GLB first, for example in Blender.

### In Jackdaw

Select an actor to see the same report in the Il Teatrino panel, with the controls and morph targets the scene has bound. **Model** has it in one line, such as `canonical_humanoid, 17 of 17 controls, 2 problems`. A click opens all of it, and the problems are always visible. It refreshes when the model is replaced or its file changes. Rig bindings need an `IlTeatrinoCharacter` component, a skin and an animation player, which any clip in the file adds. If they are absent, the panel says so.

Three [MCP operators](MCP_TOOLS.md#example-inspect-a-model) each write one view of this report to a file: all of it, the capabilities, or the validation result.

## Canonicalize

Supported joint names are the canonical and VRM names, the VRM humanoid extension, 3ds Max Biped (which Rocketbox uses), Mixamo, and the two rigs of Quaternius: his RPG characters, and the `DEF-` joints of his Universal Animation Library. The scene that the file selects is converted, and becomes the first one, because the editor loads that. The model has to stand in a T or A pose that matches its bind pose. Its feet-to-head height tells metres, centimetres and millimetres apart.

The command then:

1. finds the 17 controls and refuses a rig that is incomplete or ambiguous. A foot may hang beside the body instead of below its shin, as in rigs for inverse kinematics
2. bakes up axis, facing and units into the vertices, morph targets and bind matrices
3. adds the 17 controls, unturned in a T pose, and keeps every native joint below them
4. adds finger controls where the native joints do not bend around the [expected axis](CANONICAL_SKELETON_V1.md#optional-rig-bindings), and maps [face names of the known conventions](CANONICAL_SKELETON_V1.md#optional-rig-bindings)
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

**Check `--simplify` by eye.** On the test models it keeps the outline, also while they walk. Shading becomes uneven: with `background` on collars, necks and mouths, and with `midground` on collars, where parts of the inside show as dark patches. So use both for distant characters only. The maintainer reviewed them for that on 2026-12-28, not for close shots.

KTX2 textures lose their largest levels and are not compressed again, so one without smaller levels is refused if it is too large.

## In a browser

The page in [browser](../browser/) runs the same Rust code as the commands, compiled to WebAssembly. It is not hosted anywhere yet. Build it with stable Rust, clang, llvm and Node 24:

```bash
rustup target add wasm32-unknown-unknown
cargo install --locked wasm-bindgen-cli --version 0.2.131
cd browser
npm ci --ignore-scripts
npm run wasm
npm run build
npx vite preview
```

Choose a GLB, a glTF with its files, or a folder. The page shows the model and its report, lets you choose the joint of each of the 17 controls, converts, optimizes, lists every loss and offers the result for download. Optimizing uses the converted actor if there is one.

**Models stay on your computer.** A content security policy allows connections only to the page's own files and to data in memory.

Limits:

- The preview does not show KTX2 textures. The downloaded file keeps them.
- A result with separate textures downloads as a ZIP, which keeps their folders. A single GLB downloads as it is.
- The browser must support module workers and WebGL 2. It was tried in Chrome only.

### Why WebAssembly

Both versions ran in a Web Worker in Chrome on 2026-12-24. The TypeScript one uses [glTF-Transform](https://gltf-transform.dev/) 4.5.1 with similar settings. It has no counterpart to `canonicalize`, which took 378 ms and 247 MiB on the full avatar.

| Model and step | WASM, ms | TypeScript, ms | WASM, MiB | TypeScript, MiB |
| --- | --- | --- | --- | --- |
| Mannequin, inspect | 1 | 9 | 148 | 163 |
| Mannequin, lossless | 15 | 27 | 208 | 210 |
| Mannequin, midground and `--simplify` | 35 | 40 | 181 | 214 |
| Rocketbox low, inspect | 2 | 6 | 163 | 172 |
| Rocketbox low, lossless | 24 | 41 | 212 | 218 |
| Rocketbox low, midground and `--simplify` | 30 | 55 | 207 | 240 |
| Rocketbox full, inspect | 2 | 24 | 140 | 204 |
| Rocketbox full, lossless | 394 | 549 | 267 | 429 |
| Rocketbox full, midground and `--simplify` | 388 | 570 | 262 | 487 |

Times are medians of five runs after a first one. A second run put both versions level on the mannequin with midground, so treat small differences there as noise. Memory is the highest use of the whole page process, about 121 MiB of which an empty page needs. The compressed download is 0.86 MB for WASM and 0.11 MB for TypeScript.

Every model that the WASM version wrote here is byte-identical to that of the local commands. `npm test` compares the bytes on both shipped models, also in CI. `npm run bench -- NAME=MODEL.glb` repeats the timing on Linux.

## Limits

- The automatic tests of the naming conventions use the two [included models](PROJECT_MODELS.md#test-models-included-in-git) and renamed, turned and rescaled copies of them. [Real files](#files-from-other-programs) were tried by hand.
- Rocketbox release archives still go through the [Python pipeline](ROCKETBOX_PIPELINE.md#offline-conversion), which also builds the detail levels and shared motion packages.
