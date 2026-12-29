# `il_teatrino_humanoid_v1` & `extras.il_teatrino` v1 Contract

## 1. Overview & glTF 2.0 `extras` Standard

`il-teatrino` uses the official **glTF 2.0 `extras`** field (glTF 2.0 Specification §3.8, *Application-Specific Data*) to identify canonical humanoid rigs, swappable skinned garments, and rigid props.

- **Zero custom `extensionsRequired` / `extensionsUsed`:** Standard glTF viewers, Blender, and game engines load these assets without warnings or extension failures.
- **Progressive enhancement** — Il Teatrino recognizes the v1 humanoid tag described below on a loaded scene or node. Garment slots and sockets depend on its metadata. Ordinary GLB and glTF files work in Jackdaw without the canonical controls.

---

## 2. `extras.il_teatrino` v1 JSON Schema

All tags live under the `il_teatrino` key inside `extras` (`schema: 1`).

### 2.1 Base Skeleton (`kind: "canonical_humanoid"`)

```json
{
  "il_teatrino": {
    "schema": 1,
    "kind": "canonical_humanoid",
    "skeleton": "il_teatrino_humanoid_v1",
    "rest_pose": "t_pose",
    "units": "meters",
    "facing": "+Z",
    "hip_height_m": 0.92,
    "head_size_m": 0.22,
    "bone_naming": "crosswalk",
    "slots": ["top", "bottom"],
    "sockets": {
      "hand_r": {
        "joint": "hand.R",
        "offset_m": [0.0, 0.0, 0.04],
        "rot_deg": [0.0, 0.0, 0.0],
        "offset_mode": "boneLength"
      },
      "hand_l": {
        "joint": "hand.L",
        "offset_m": [0.0, 0.0, 0.04],
        "rot_deg": [0.0, 0.0, 0.0],
        "offset_mode": "boneLength"
      },
      "head_top": {
        "joint": "head",
        "offset_m": [0.0, 0.22, 0.0],
        "rot_deg": [0.0, 0.0, 0.0],
        "offset_mode": "headSize"
      }
    },
    "body_mask_groups": [
      "torso",
      "upper_arms",
      "lower_arms",
      "upper_legs",
      "lower_legs",
      "feet"
    ]
  }
}
```

- **Required:** `schema` (`1`), `kind` (`"canonical_humanoid"`), `skeleton` (`"il_teatrino_humanoid_v1"`).
- **Optional (with defaults):** `rest_pose` (`"t_pose"`), `units` (`"meters"`), `facing` (`"+Z"`), `hip_height_m` (`0.92`), `head_size_m` (`0.22`), `bone_naming` (`"crosswalk"`), `slots` (`[]`), `sockets` (`{}`), `body_mask_groups` (`[]`).

#### Optional rig bindings

Add a `rig` object to the same `extras.il_teatrino` tag as the canonical humanoid. Each field is optional. The plugin reads these bindings from the selected model when it loads. A model without bindings keeps the standard skeleton controls and its original morph names.

For example, a model with one articulated index finger and custom facial targets could include this fragment inside `il_teatrino`.

```json
{
  "rig": {
    "fingers": {"index.R": ["index_base_r", "index_mid_r", "index_tip_r"]},
    "eyes": ["eye_l", "eye_r"],
    "eye_bones": ["lid_l", "lid_r"],
    "mouth_bones": ["jaw"],
    "aliases": {"open_mouth": "JawOpen", "closed_lips": "PP"},
    "exclusive_groups": [["JawOpen", "detail_jaw_drop"]],
    "full_prefixes": ["detail_"],
    "in_place_clips": ["run"],
    "height_m": 1.68
  }
}
```

- **Fingers** use `thumb`, `index`, `middle`, `ring` or `little` with `.L` or `.R`. List three unique, case-sensitive joint names from base to tip. Curl rotates around local Z and spread around local Y. The converter must prepare compatible axes. Empty names, surrounding whitespace, `;`, `=` and repeated joints are invalid. A malformed profile or invalid chain disables the optional bindings for that model.
- **Eyes and mouth** use exact joint names. `eyes` lists the left and right origins for gaze. During facial performance the plugin can restore those joints and additional `eye_bones` to their rest rotations for gaze, or turn the two joints in `eyes` as far as the [new gaze](SILENT_ACTING.md#eyes-and-gaze) needs, and blend `mouth_bones` toward rest for speech.
- **Facial channels** map native morph names to performance channels through `aliases`. Names of ARKit, FACS (`AU_12_L_LipCornerPuller`, `AU12_L`), SRanipal (`Mouth_Smile_Left`), Oculus visemes and the Headbox shapes of Rocketbox need no entry. If a model has a channel in several conventions, an alias comes first, then the channel's own name, Oculus, ARKit, FACS, SRanipal and Headbox. The others play only by their own names. A shape without a side plays the mean of both, but nothing of an expression that has only one side, like `smirking`. A score can use either spelling. Use only one spelling per track. Each entry in `exclusive_groups` lists channel names in priority order. The first positive keyed channel in a group suppresses the others.
- **Packaged assets** can specify `full_prefixes` for facial channels that need full geometry. `height_m` estimates projected size for level selection and defaults to 1.75 metres. For a [named clip in a motion family](PROJECT_MODELS.md#related-assets), `in_place_clips` declares which files have a second animation. In-place playback selects `#Animation1` for these clips. Ordinary playback uses `#Animation0`.

`rig.palm_depth_m` is optional: how far the skin of the palm is from the joint of the hand, for a model without finger joints. A held prop rests there. Without it, the distance is 0.043 m, which was the palm of the older mannequins.

### 2.2 Compatible Skinned Garment (`kind: "garment"`)

```json
{
  "il_teatrino": {
    "schema": 1,
    "kind": "garment",
    "skeleton": "il_teatrino_humanoid_v1",
    "slot": "top",
    "variant": "jacket",
    "hide_body_regions": ["torso", "upper_arms"]
  }
}
```

- **Requirement:** Every joint in the garment's `SkinnedMesh` must exist on the base skeleton with the same crosswalk name and an inverse bind matrix matching within `IBM_TOLERANCE = 1e-3` (per matrix element).

### 2.3 Rigid Prop (`kind: "prop"`)

```json
{
  "il_teatrino": {
    "schema": 1,
    "kind": "prop",
    "socket": "hand_r",
    "offset_m": [0.0, 0.0, 0.04],
    "rot_deg": [0.0, 0.0, 0.0]
  }
}
```

---

## 3. Bevy 0.20 `bevy_gltf` & Blender Export Convention

Verified against `bevy_gltf-0.20.1/src/loader/mod.rs`:
- `scenes[i].extras` -> `GltfSceneExtras { value: String }` attached to the spawned glTF scene root entity (child of Jackdaw's `WorldAssetRoot` entity).
- `nodes[i].extras` -> `GltfExtras { value: String }` attached to each spawned glTF node entity (e.g. `Armature` root node).

### Blender (`io_scene_gltf2`) Export Rules
Enable **Include -> Data -> Custom Properties** in the glTF 2.0 exporter:
1. **Standalone character / garment / prop `.glb` (recommended):** Set a Scene custom property `bpy.context.scene["il_teatrino"] = {...}` -> exports to `scenes[0].extras` -> read by Bevy as `GltfSceneExtras`.
2. **Multi-character pack:** Set an Object custom property `armature_obj["il_teatrino"] = {...}` -> exports to `nodes[i].extras` -> read by Bevy as `GltfExtras`.
3. **UI string fallback:** If an artist pastes JSON as a string custom property in Blender's UI without Python, `il-teatrino` accepts `extras.il_teatrino` as either a JSON object or a JSON-encoded string.

---

## 4. Skeleton & Pose/Animation Compatibility

| Property | `il_teatrino_humanoid_v1` | Ragatta `CanonicalBone` | VRM 1.0 Humanoid | Mixamo / Quaternius UBC |
|---|---|---|---|---|
| **Coordinate frame** | `+X` left, `+Y` up, `+Z` forward, meters | `+X` left, `+Y` up, `+Z` forward, meters | `+X` left, `+Y` up, `+Z` forward, meters | Varies (often `0.01` cm or rotated) |
| **Rest pose** | T-pose, identity `[0,0,0,1]` joints, scale `1.0` | T-pose, identity `[0,0,0,1]` | T-pose | A-pose or T-pose, non-identity rest |
| **Core 17 joints** | `pelvis` -> `spine` -> `chest` -> `neck` -> `head`; `chest` -> `upper_arm.{L,R}` -> `forearm.{L,R}` -> `hand.{L,R}`; `pelvis` -> `thigh.{L,R}` -> `shin.{L,R}` -> `foot.{L,R}` | Identical 17 core (`CORE_BONES`) | 1:1 (`hips`, `spine`, `chest`, `leftUpperArm`, ...) | The RPG characters hang `Foot.{L,R}` on the root. `canonicalize` puts their [controls below the shins](MODEL_TOOLS.md#canonicalize) |
| **`assets/poses/*.json`** | Direct 1:1 VRM->crosswalk mapping, zero sign hacks | Direct via `CanonicalPose::from_s013_json` | Native | Requires `RigProfile` |
| **Garment rebinding** | Identical 17-joint IBMs (`IBM_TOLERANCE = 1e-3`) | `assembly.rs` (`IBM_TOLERANCE = 1e-3`) | N/A | Often mismatched IBMs |
| **Proportion rebake** | Translation-only bone lengths, shear-free | `rebake.rs` (`M_j = newRest_j * oldRest_j^-1`) | N/A | Requires rebake |

**Authoring recommendation:** Use `tools/generators/gen_canonical_v1.py` (Python 3 + NumPy) to deterministically generate the reference CC0 `il_teatrino_humanoid_v1.glb`, 16 additional body archetypes, refitted skinned garments, `prop_baton.glb`, and `catalog.json` in CI without requiring Blender, while artists author custom characters in Blender following §3.

---

## 5. Body-Region Mesh Nodes & `hide_body_regions` Masking

Canonical body GLBs generated by `gen_canonical_v1.py` are split into 8 named skinned mesh nodes under `Armature` (all bound to `skin: 0` with identical 17-joint IBMs):

| Node Name | Joints |
|---|---|
| `body_head` | `neck`, `head` |
| `body_torso` | `pelvis`, `spine`, `chest` |
| `body_upper_arms` | `upper_arm.L`, `upper_arm.R` |
| `body_lower_arms` | `forearm.L`, `forearm.R` |
| `body_hands` | `hand.L`, `hand.R` |
| `body_upper_legs` | `thigh.L`, `thigh.R` |
| `body_lower_legs` | `shin.L`, `shin.R` |
| `body_feet` | `foot.L`, `foot.R` |

The generator puts shared hair and facial hair GLBs in the package’s `hair/` directory. The actor's `head_scale` vector controls accessory scale. See [related assets](PROJECT_MODELS.md#related-assets) for custom file locations.

When a garment is equipped, `il-teatrino` reads its `hide_body_regions` list from `GltfSceneExtras` / `GltfExtras` and `sync_body_region_masks` toggles `Visibility::Hidden` on matching `body_<region>` nodes (and restores `Visibility::Inherited` when unequipped).

---

## 6. Optional generated bodies and controls

The generator writes a development inventory to `models/canonical/catalog.json`. The extension reads compatibility from the loaded model. You can leave the inventory out of your project. The following names describe the sample collection.

- **Standard human lifecycle (9):** `mannequin` (`adult`, 1.75m), `female` (1.66m), `baby` (0.80m), `kid` (1.24m), `young` (1.65m), `female_young` (1.57m), `old` (1.64m, mild kyphosis), `female_old` (1.56m, mild kyphosis), `decrepit` (1.53m, strong kyphosis + frail build).
- **Human edge cases (4):** `dwarfism` (1.28m), `hunchback` (1.64m, translation-only kyphotic spine + dorsal hump), `pot_belly` (1.74m, anterior belly volume), `gigantism` (2.43m).
- **Fantasy / stylized (5):** `chibi` (0.99m, 2.6 heads), `anime_young` (1.71m), `female_anime` (1.62m), `herculean` (1.93m), `female_herculean` (1.83m).
- **Imported canonical meshes (5):** `animated_human`, `cesium_man`, `rigged_figure`, `suit_full`, `suit_body` (sharing the adult baseline IBMs and garments).

### Orthogonal Height, Weight, Hair, Waist & Bust Selectors (`young`, `adult`, `old` M/F)
Instead of duplicating separate `slim`, `fat`, `tall`, and `muscular` GLBs, `young`, `female_young`, `adult`, `female`, `old`, and `female_old` (and their refitted garments) ship with glTF 2.0 morph targets:
- **`body_slim`:** narrower torso and slimmer limbs (shared).
- **`body_heavy`:** wider/deeper torso with anterior belly shift and thicker limbs (shared).
- **`muscularity`:** broader chest/shoulders (V-taper) and thicker arms/thighs/neck (shared).
- **`waist_narrow`:** cinches the `spine` waist region on both body and tops (shared).
- **`hair_length`:** extends `body_hair` back curtain & side locks smoothly downward (`0.0` = short crop, `1.0` = long past shoulders; `< 0.0` hides `body_hair` for bald) (shared).
- **`bust`:** female-only morph target expanding the anterior chest contour box on both `body_torso` and `tunic`/`jacket` garments (`0.0` = subtle/petite, `1.0` = full).
- **Face shapes (`body_head` multi-zone morphs, shared):** `face_round`, `face_pointy_chin`, `face_double_chin`, `face_wide`, `face_square`.
- **Height presets:** `Short` (`0.88x`), `Avg` (`1.00x`), `Tall` (`1.15x`) applied uniformly at the actor root (keeping `min_y = 0.0`).

### Geometric & Contract Guarantees
- All 18 archetypes compute joint positions bottom-up from `y = 0.0` (`min_y = 0.0000`).
- All 17 joint rest rotations remain identity `[0, 0, 0, 1]` with scale `[1, 1, 1]` (even for kyphotic/hunchback builds).
- Shoulder and hip clearances are enforced (`shoulder_x >= chest_w * 0.5 + upper_arm_t * 0.4`, `hip_x >= thigh_t * 0.55`).
- Each archetype ships refitted `tunic`, `jacket`, `shorts`, and `trousers` garments under `archetypes/garments/<id>/` with exact 17-joint IBMs (max diff `0.0 < 1e-3`) and calibrated `hand_r`/`hand_l`/`head_top` socket offsets plus `prop_scale`.

### `il-teatrino` Base Mesh, Height & Weight Operators
- `il_teatrino.canonical.set_base_mesh` takes a required project asset `path`. It checks scene 0 before replacing the current actor. See [project models](PROJECT_MODELS.md) for migration and examples.
- `il_teatrino.canonical.height_child` (`Short`, `0.88x`), `height_std` (`Avg`, `1.00x`), `height_tall` (`Tall`, `1.15x`).
- `il_teatrino.canonical.set_weight` (`preset`: `"slim" | "average" | "heavy" | "muscular"`, or explicit `slim`/`heavy`/`muscular` floats), plus panel buttons `weight_slim`, `weight_avg`, `weight_heavy`, `weight_muscular`.
- `il_teatrino.canonical.set_hair_style` (`style`: `"bald" | "straight" | "semibald" | "ponytail" | "twintails" | "afro" | "curly"`), plus panel buttons (`Bald`, `Straight`, `Semibald`, `Ponytail`, `Twintails`, `Afro`, `Curly`). Each shared `hair_*.glb` carries a `hair_length` morph target and attaches to `head` with `head_scale`.
- `il_teatrino.canonical.set_facial_hair` (`style`: `"none" | "light_stubble" | "mustache" | "goatee" | "chin"`), plus panel buttons (`None`, `Stubble`, `Mustache`, `Goatee`, `Chin`). Each shared `facial_*.glb` attaches to `head` with `head_scale`.
- `il_teatrino.canonical.set_hair` (`preset`: `"bald" | "short" | "medium" | "long"`, or explicit `length` in `-1.0..1.0`), plus panel buttons `hair_bald`, `hair_short`, `hair_med`, `hair_long`.
- `il_teatrino.canonical.set_waist` (`value` in `0.0..1.0`), plus panel buttons `waist_std`, `waist_cinch`.
- `il_teatrino.canonical.set_bust` (`value` in `0.0..1.0`, female archetypes), plus panel buttons `bust_s`, `bust_m`, `bust_l`.
- `il_teatrino.canonical.set_face_shape` (`shape`: `"default" | "round" | "pointy_chin" | "double_chin" | "wide" | "square"`), plus panel buttons (`Default`, `Round`, `Pointy`, `DblChin`, `Wide`, `Square`).
- `il_teatrino.canonical.set_nose_style` (`style`: `"none" | "straight" | "button" | "wide" | "long" | "aquiline" | "flat"`), plus panel buttons (`None`, `Straight`, `Button`, `Wide`, `Long`, `Aquiline`, `Flat`). Each shared `face/nose_*.glb` attaches to `head` with `head_scale`.
- `il_teatrino.canonical.set_eye_style` (`style`: `"standard" | "anime_big" | "almond_asian" | "comic" | "bored" | "round"`), `set_mouth_style` (`style`: `"standard" | "full" | "thin" | "small_anime" | "comic"`), and linked `face/eyebrows.glb` — all carrying independent expression morph targets (`eye_{closed,sleepy,wide,happy,crying}`, `mouth_{smile,sad,open,shout,smirk}`, `brow_{happy,sad,angry,surprised,sleepy}`).
- `il_teatrino.canonical.set_expression` (`preset`: `"neutral" | "happy" | "sad" | "angry" | "surprised" | "sleepy" | "crying" | "embarrassed"`) drives eyes, mouth, eyebrows, and optional FX (`fx_blush.glb`, `fx_tears.glb`, `fx_sweat.glb`) together.
- `il_teatrino.canonical.set_face_fx` (`blush`, `tears`, `sweat` booleans) and toggle buttons (`Blush`, `Tears`, `Sweat`).

---

## 7. Semantic Material Slots & 2×2 Atlas PNG Skin Textures

All generated GLBs emit `TEXCOORD_0` UVs and standardized material names so both `il-teatrino` and `ragatta-cli cuts` `materialOverrides` can recolor or retexture characters uniformly:

| Material Name | Used On |
|---|---|
| `skin` | `body_*` (2×2 atlas UVs), `nose_*.glb`, eye eyelids |
| `hair` | `hair_*.glb`, `eyebrows.glb`, `facial_{mustache,goatee,chin}.glb` |
| `hair_stubble` | `facial_light_stubble.glb` |
| `eye_sclera`, `eye_iris`, `eye_lash` | `eyes_*.glb` |
| `lips`, `mouth_cavity` | `mouth_*.glb` |
| `garment_top`, `garment_bottom` | `garment_top_*.glb`, `garment_bottom_*.glb` |

### 2×2 Skin Atlas (`512×512` PNG)
Every canonical body GLB embeds `textures/skin_default.png` as its `baseColorTexture`:
- Top-left `(0.02, 0.02)–(0.48, 0.48)`: `body_head`
- Top-right `(0.52, 0.02)–(0.98, 0.48)`: `body_torso`
- Bottom-left `(0.02, 0.52)–(0.48, 0.98)`: `body_upper_arms`, `body_lower_arms`, `body_hands`
- Bottom-right `(0.52, 0.52)–(0.98, 0.98)`: `body_upper_legs`, `body_lower_legs`, `body_feet`

The generator places skin presets in the package’s `textures/` directory, including `skin_default.png`, `skin_fair.png`, `skin_tan.png`, `skin_dark.png`, `skin_freckles.png`, `skin_tattoos.png`, `skin_cyber.png`.

### `il-teatrino` Color & Skin Operators
- `il_teatrino.canonical.set_skin_texture` (`preset` or `path` to any `.png`), plus panel buttons (`Default`, `Fair`, `Tan`, `Dark`, `Freckles`, `Tattoos`, `Cyber`).
- `il_teatrino.canonical.set_colors` (`skin`, `hair`, `eyes`, `lips`, `top`, `bottom` hex strings `#RRGGBB`).

### Multi-LOD Support (`LOD0` / `LOD1` / `LOD2`) & `highpoly` Polished Matte Mannequin Package
Every generated archetype in `catalog.json` exposes both a default **`lowpoly`** package and a **`highpoly`** polished matte mannequin package under `packages`, each with `LOD0`/`LOD1`/`LOD2` and identical contract parity (8 `body_*` nodes, 17-joint IBMs, morph targets, UVs, sockets, and refitted garments):
- **`lowpoly` package (default):**
  - **`LOD0`:** Smooth-shaded parametric loft (`2,708` verts) with seam-welded unit normals and 2×2 atlas `TEXCOORD_0` UVs.
  - **`LOD1` (`*_lod1.glb`):** Low-poly box silhouette (`480–528` verts).
  - **`LOD2` (`*_lod2.glb`):** 4-vertex alpha-masked (`alphaMode: "MASK"`, `doubleSided: true`) 2D billboard card (`128×256` RGBA silhouette PNG).
- **`highpoly` package (`highpoly/`):**
  - **`LOD0` (`*_hp_lod0.glb`):** `12,944` verts — polished matte mannequin, satin-matte PBR (`roughnessFactor: 0.44`, `metallicFactor: 0.02`), embedded `textures/skin_mannequin_matte.png`, plus toggleable `body_hands` (ovoid) / `body_hands_fingers` (tilted 5-finger fanned hand) controlled by `has_fingers` (`set_hands`, `hands_ovoid`, `hands_fingers`, `toggle_fingers`).
  - **`LOD1` (`*_hp_lod1.glb`):** Same anatomy & toggleable hand nodes at mid tessellation (`4,158` verts).
  - **`LOD2` (`*_hp_lod2.glb`):** 4-vertex alpha-masked 2D billboard card (`256×512` studio matte silhouette PNG).
  - **Refitted garments:** Smooth high-res `tunic`, `jacket`, `shorts`, and `trousers` under `highpoly/garments/` and `highpoly/archetypes/garments/<id>/`.
  - **Hair & face forms (`highpoly_accessories` in `catalog.json`):** All 31 head-socketed assets (`6 hair`, `4 facial hair`, `6 noses`, `6 eyes`, `5 mouths`, `eyebrows`, `3 face FX`) ship matching `LOD0` and `LOD1` (`*_lod1.glb`) GLBs under `highpoly/hair/` and `highpoly/face/` with the same morph targets in both (and hide automatically on `LOD2`).
- **`midground` package (`midground/`, 5–20m stylized human):**
  - **`LOD0` (`*_mg_lod0.glb`):** `12,192` verts — warm stylized human with integrated facial relief (brow ridge, orbital eye sockets, cheekbones, chin), articulated 5-finger hands (palm + opposing thumb + 4 curled fingers), tucked ears, and embedded `textures/skin_human_midground.png` (`roughnessFactor: 0.56`).
  - **`LOD1` (`*_mg_lod1.glb`):** `3,904` verts — 10–20m crowd human with sculpted face & thumb + finger-cluster hands.
  - **`LOD2` (`*_mg_lod2.glb`):** `4` verts — alpha-masked 2D billboard card (`256×512` warm human silhouette PNG).
  - **Hair, face & garments:** All 31 accessories (`midground_accessories` in `catalog.json`), fitted to its own head and in warmer colours, and refitted garments under `midground/`.
- **How highpoly and midground bodies are joined:** an arm and a leg are one tube each. `body_*` nodes cut it at the elbow, wrist and knee, and both sides of a cut have the same ring, so no pose opens a gap. Shoulders, hips, ankles and the neck flow into each other. Weights and morphs depend only on the place on the body, so regions and garments that touch bend and grow alike, also in a mix of morphs. Lowpoly keeps its simple parts.
- **Face parts and hair follow the face shape:** in these two packages, every accessory also has the targets `face_round`, `face_pointy_chin`, `face_double_chin`, `face_wide` and `face_square`, after its own. The lowpoly parts do not.
- **Operators:** `il_teatrino.canonical.set_quality` (`quality`: `"lowpoly" | "highpoly" | "midground"`), `quality_lowpoly` (`LowPoly`), `quality_highpoly` (`HighPoly`), `quality_midground` (`Midground`), `il_teatrino.canonical.set_lod` (`lod`: `0 | 1 | 2` or `"lod0" | "lod1" | "lod2"`), plus panel buttons `lod_0` (`LOD0`), `lod_1` (`LOD1`), `lod_2` (`LOD2`). Active garments and socket props are automatically hidden on `LOD2`.

### Post-Processing (`il_teatrino.post.*`) & Skin Sheen / Rim (`MaterialExtension`)
`il-teatrino` enables Bevy 0.20's `bevy_post_process` feature and provides live viewport + offscreen `il_teatrino.cut.capture` camera post-processing (`DepthOfField`, `Bloom`, `Vignette`, `ChromaticAberration`, `MotionBlur`):
- **Post-process operators:** `il_teatrino.post.set_preset` (`preset`: `"none" | "studio_portrait" | "cinematic" | "action" | "stylized"`), `il_teatrino.post.set_params` (`dof_focal_distance`, `dof_aperture`, `bloom`, `vignette`, `chromatic_aberration`, `motion_blur`), plus `"Post-Process"` panel buttons (`Off`, `Portrait`, `Cinematic`, `Action`, `Stylized`).
- **Skin sheen / Fresnel rim (`src/sheen.rs` + `src/shaders/mannequin_sheen.wesl`):** Character-level `ExtendedMaterial<StandardMaterial, MannequinSheen>` applied only to `skin` meshes, leaving the background untouched. Operators: `il_teatrino.canonical.set_sheen` (`preset`: `"off" | "studio_matte" | "warm_sss" | "rim_hero"`), plus `"Skin Sheen / Rim"` panel buttons (`Off`, `Studio`, `Warm SSS`, `Hero Rim`).
- **Multi-pass parity:** Verified with `target/debug/ragatta-cli cuts --software --pass pbr --pass cel --pass depth --pass mask` on `highpoly` `LOD0` mannequins and head-socketed hair/face forms.

### Remaining Limitations
- **Third-party garments on non-adult archetypes:** Imported garments authored against the adult baseline IBMs still require offline refit/rebake to match a non-adult archetype's IBMs (`IBM_TOLERANCE = 1e-3`).
- **`SEATED` pose root height:** The `SEATED` preset rotates `thigh`/`shin` without lowering the `pelvis` root Y, so seated characters appear slightly elevated above `y = 0.0`.
- **Procedural `LOD0` geometry:** `LOD0` uses parametric smooth-shaded lofts for deterministic CI generation; hero/production sculpts can still be authored in Blender using the same 17-joint crosswalk and `body_*` node names.
- **Standalone `cargo test` in headless Linux:** Running `cargo test` in `il-teatrino/` requires `alsa.pc` (from `alsa-dev`) due to `jackdaw_extension`'s transitive `alsa-sys` dependency.
