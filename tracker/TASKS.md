# il-teatrino Tasks

> **Note:** PR groupings are tracked in [tracker/prs/](prs/). See the PR files for detailed file breakdowns.

## v1.0.0 Tasks

### M-001: Transactional Preview & Capture
> PR-001 to PR-007 are merged and their plans were removed. See [merged plans](prs/README.md#merged-plans).

- [x] **T-001** `[F-001]` [Files: 6] [PR-004] Bind preview writes to stable scene node IDs on an isolated preview layer
- [x] **T-002** `[F-001]` [Files: 5] [PR-004] Invalidate and rebind pose/clip/material state on glTF respawn
- [x] **T-003** `[F-002]` [Files: 7] [PR-004] Expose observable GPU/asset readiness for `cut.capture` (replace fixed tick wait)
- [x] **T-004** `[F-002]` [Files: 8] [PR-004] Couple PNG readback + `.png.sample.json` (planned as `.png.provenance.json`, with asset digests & renderer settings) to one immutable sample
- [ ] **T-005** `[F-002]` [Files: 5] [PR-004] Add save/reopen, undo/redo, and cold-vs-warm capture tests across all 4 Matrix cuts [Open: identical cold captures. One or two pixels differ between editor sessions and the cause is not proven, see [Verification](../docs/VERIFICATION.md#determinism)]

### M-002: Canonical Rigs & Constraints
- [x] **T-006** `[F-003]` [Files: 6] [PR-004] Cache per-root joint entity indices instead of walking descendants every update
- [x] **T-007** `[F-003]` [Files: 7] [PR-004] Support absolute quaternion + hip-unit canonical playback alongside legacy deltas
- [x] **T-008** `[F-003]` [Files: 5] [PR-004] Surface unmapped joints and FK coverage diagnostics in the dock panel
- [x] **T-009** `[F-004]` [Files: 7] [PR-004] Implement socket constraints (fixes floating gun proxy in `AGENT-3SHOT`)
- [x] **T-010** `[F-004]` [Files: 9] [PR-004] Implement `LookAt`, `AimAt`, and contact residual evaluation in dependency order
- [x] **T-023** `[F-013]` Define `extras.il_teatrino` v1 JSON contract (`canonical_humanoid` base skeleton + `garment` / `prop` tags) and Blender export convention
- [x] **T-024** `[F-013]` Add `GltfExtras`/`GltfSceneExtras` detector in `il-teatrino` that tags spawned actors (`CanonicalHumanoidActor`) while leaving untagged glTFs on the standard path
- [x] **T-025** `[F-013]` Build one reference `il_teatrino_humanoid_v1.glb` base skeleton + 2 swappable skinned garment slots and test live slot/mesh/pose swapping in Jackdaw
- [x] **T-026** `[F-013]` Expose slot picker & proportion controls in the `"Il Teatrino"` dock window only when a `CanonicalHumanoidActor` is selected

### M-003: Shared `core` Cut Evaluation
> T-011 was finished in [#21](https://github.com/Israel-Laguan/il_teatrino/pull/21), part 1 of PR-014.

- [x] **T-011** `[F-005]` [Files: 5] [PR-004] Replace sampled tracks with a single cast + sparse per-cut overrides evaluated via `il_teatrino_core::state_at` [Done in [#21](https://github.com/Israel-Laguan/il_teatrino/pull/21), part 1 of PR-014]
- [x] **T-012** `[F-006]` [Files: 5] [PR-004] Compute vertical FOV from `focal_length_mm` + `sensor_height_mm` and support roll/follow/shake
- [x] **T-013** `[F-005]` [Files: 3] [PR-004] Support keyed lights and seeded pose variations per cut
- [ ] **T-014** `[F-005]` [Files: 4] [PR-004] Validate intermediate frame parity across all 12 Matrix cuts [Open: a person has to review the Matrix and CelOutline sheets, `sheet-*.png` in `dist/matrix/`, see [Verification](../docs/VERIFICATION.md#matrix-and-celoutline)]
- [x] **T-095** `[F-005]` [Spike] Test per-cut pose and outfit stored on the cut: one actor in two cuts through undo, redo, save and restart. Steps and pass criteria are in [cut and take findings](CUT_AND_TAKE_FINDINGS.md#spike-t-095) [Passed: [settings go on the cut](CUT_AND_TAKE_FINDINGS.md#spike-t-095)]
- [x] **T-096** `[F-005]` [Spike] Play two objects' Jackdaw clips together on our playhead, read through reflection. Steps and pass criteria are in [cut and take findings](CUT_AND_TAKE_FINDINGS.md#spike-t-096) [Passed: [cuts can refer to Jackdaw clips](CUT_AND_TAKE_FINDINGS.md#spike-t-096)]

### M-004: Crowd Scale & Performance
- [x] **T-015** `[F-007]` [Files: 6] [PR-006] Share immutable animation graphs and material variants across crowd actors
- [x] **T-016** `[F-008]` [Files: 5] [PR-006] Update only dirty poses and release inactive/off-screen rigs
- [x] **T-017** `[F-008]` [Files: 4] [PR-006] Benchmark p50/p95 frame time, VRAM, load time, and draw calls at 92 and 336 visible roots

### M-005: Appearance & Cel Parity
- [x] **T-018** `[F-009]` [Files: 4] [PR-005] Generalize material slot cloning and texture replacement beyond clothing/facade
- [x] **T-019** `[F-010]` [Files: 6] [PR-005] Add depth and semantic-ID offscreen capture passes with local cel compositing [Its Ragatta comparison is reviewed with T-014]

### M-006: Packaging, Repo Split & Distribution
- [x] **T-020** `[F-011]` [Files: 8] [PR-005] Complete standalone packaging using the local `core` crate and the capture integration
- [x] **T-021** `[F-011]` [Files: 5] [PR-005] Add GitHub Actions workflow to build, sign, and release `.jdext` bundles per target & Jackdaw ABI
- [x] **T-022** `[F-012]` [Files: 3] [PR-005] Add cut list selector, frame scrubber, pose sliders, and full `ParamSpec` metadata for `jd mcp`

### M-007: Performance baseline
- [x] **T-027** `[F-014]` [Files: 3] Measure 1/10/25/50/100 actors in isolated Jackdaw and preserve the baseline bundle and raw timings.

### M-008: Asset compression
- [x] **T-028** `[F-015]` [Files: 4] Verify archive hashes, preserve skinning, reduce disk and loading costs and reproduce cached conversion.

### M-009: Automatic LOD
- [x] **T-029** `[F-016]` [Files: 4] Switch four presets with hysteresis, prefetch, stable pose and deterministic capture selection.

### M-010: Animation optimization
- [x] **T-030** `[F-017]` [Files: 3] Share graphs, support layered absolute-time playback and verify FK after reduction.

### M-011: Skeleton-aware fitting
- [x] **T-031** `[F-018]` [Files: 5] [PR-006] Detect anatomy, scale travel, validate contacts and preserve native controls.

### M-012: Materials and facial direction
- [x] **T-032** `[F-019]` [Files: 4] [PR-006] Preserve texture semantics and expose named morph, gaze and blink controls.

### M-013: Resources and crowds
- [x] **T-033** `[F-020]` [Files: 4] [PR-008] Bound resource ownership, vary crowds deterministically and test repeated unloads.

### M-014: Editor and evidence
- [x] **T-034** `[F-021]` [Files: 5] Verify undoable controls, real editor comparisons, MP4s and a signed extension.

### 0.5.0 follow-up
- [x] **T-035** [F-020] [Files: 3] [PR-008] Profile 25/50-actor mixed-tier tail latency and RSS retention over 20+ unloads. [0.5.0: p95 was 35.8 ms at 25 actors and 33.5 ms at 50, and RSS rose from 901 to 1059 MiB over 20 unloads. Now measured on another scene, and the growth is free memory kept by glibc, see [Verification](../docs/VERIFICATION.md#memory-over-repeated-loads)]
- [x] **T-036** [F-018] [Files: 4] [PR-008] Measure stride sliding, interpolated FK, seated surface contact and hand residuals across the complete catalog, including the 53- and 64-joint variants. See [Verification](../docs/VERIFICATION.md#rocketbox-catalog).
- [x] **T-037** [F-019] [Files: 3] [PR-008] Validate transparency, full-only expressions, tint resets and eye direction across all native heads. See [Verification](../docs/VERIFICATION.md#rocketbox-heads).
- [x] **T-038** [F-021] [Files: 5] Verify save/reopen parity across operators and per-character memory diagnostics. [Done in [#21](https://github.com/Israel-Laguan/il_teatrino/pull/21), part 1 of PR-014]
- [ ] **T-118** [F-017] Decide where a one-shot clip with a seed starts. It now starts partway, because the seed shifts it like a loop. A change affects saved scenes

### M-026: Shared model inspection
- [x] **T-039** [F-022] [Files: 5] [PR-007] Extract shared Rust metadata and inspection rules. Preserve scene and node precedence, including the billboard case.
- [x] **T-040** [F-022] [Files: 6] [PR-007] Inventory skins, joints, primitives, materials, textures, animations and morph targets. Report evidence for posing, facial controls, visemes, fingers, sockets and garments.
- [x] **T-041** [F-022] [Files: 4] [PR-007] Add local `inspect` text and JSON output for GLB and glTF. Test both shipped rigs, missing resources, invalid tags and unrigged inputs in CI.

### M-027: Jackdaw inspection
- [x] **T-042** [F-023] [Files: 5] [PR-007] Connect loaded rig bindings to the shared report and show selection-specific diagnostics in the panel. Refresh after model replacement.
- [x] **T-043** [F-023] [Files: 4] [PR-007] Expose `il_teatrino.model.inspect`, `il_teatrino.model.capabilities` and `il_teatrino.model.validate` through MCP. Verify CLI and editor parity.
- [x] **T-115** [F-023] Check the panel and the three `il_teatrino.model.*` operators in a live Jackdaw editor [Done on 2026-12-27 with `acting models`, see [Verification](../docs/VERIFICATION.md#model-report)]

### M-028: Local canonicalization
- [x] **T-044** [F-024] [Files: 6] [PR-007] Generalize the [reference importers](../tools/canonicalize/) into a local `canonicalize` command. Detect supported rigs, allow mapping overrides and flag ambiguous joints.
- [x] **T-045** [F-024] [Files: 5] [PR-007] Normalize coordinates and bind transforms, map the 17 controls, retain native joints and write supported sockets and metadata to a separate output.
- [x] **T-046** [F-024] [Files: 5] [PR-007] Inspect and load exports in regression tests. Check all skins and primitives, inverse binds, five editor poses, finger motion, facial targets and animation playback.
- [ ] **T-117** [F-024] Run the model tools on files exported by Mixamo and a VRM program. Tests use renamed copies of the mannequin

### M-029: Local optimization
- [x] **T-047** [F-025] [Files: 5] [PR-007] Build a standalone `optimize` command using the [Rocketbox packer](../tools/optimize/) as a reference. Define lossless, background, midground and cinematic profiles.
- [x] **T-048** [F-025] [Files: 4] [PR-007] Compare input and output reports, texture semantics, geometry budgets and animation fidelity in CI. Exercise original and canonicalized models.
- [ ] **T-116** [F-025] Review `--simplify` with textures and motion. `background` shades unevenly on collars, necks and mouths

### M-030: Browser application
- [x] **T-049** [F-026] [Files: 4] [PR-008] Benchmark TypeScript and shared Rust/WASM processing in a Web Worker. Compare memory, runtime and output fidelity with local tools.
- [x] **T-050** [F-026] [Files: 2] [PR-008] Add local file selection, 3D preview, mapping corrections, before-and-after reports and downloads. Verify conversion works without uploading assets.

### M-031: Distribution & Documentation Improvements
- [x] **T-051** [F-027] [Files: 13] [PR-001] Add `release.yml` GitHub Actions workflow + platform-specific build scripts for Linux, macOS, and Windows
- [x] **T-052** [F-027] [Files: 8] [PR-001] Create and publish GitHub Release with CI-generated bundles, checksums, changelog-derived notes, and metadata
- [x] **T-053** [F-027] [Files: 3] [PR-001] Update README: new installation section, pre-built vs source paths, quick start guide
- [x] **T-054** [F-028] [Files: 9] [PR-001] Add platform-specific installation guides: Windows guide, macOS guide, Linux guide, each with prerequisites, steps, and verification
- [x] **T-055** [F-028] [Files: 10] [PR-002] Create troubleshooting FAQ: ABI mismatch guide, missing dependencies, publisher keys, common errors, Windows-specific issues, macOS-specific issues
- [x] **T-056** [F-028] [Files: 3] [PR-002] Document ABI version requirement: compatibility table, version pinning, Jackdaw/Bevy matrix
- [x] **T-057** [F-029] [Files: 5] [PR-002] Complete release preparation helpers around the main-branch release workflow: changelog draft and version bump scripts
- [x] **T-058** [F-029] [Files: 6] [PR-004] Validate and update the getting-started, cut, character, capture, MCP and best-practices guides against completed workflows
- [x] **T-059** [F-029] [Files: 5] [PR-002] Create compatibility matrix: Jackdaw versions, Bevy versions, Il Teatrino versions, cross-reference table, upgrade path guide
- [ ] **T-083** [F-027] [PR-004] Record Linux v1.0.0 release verification. Isolated-profile CLI verification passed; live editor loading passed. Windows and macOS runner verification is not required for now. [Open: hosted release check, deferred]
- [ ] **T-084** [F-029] Follow up with a live Linux Jackdaw walkthrough covering extension loading, cut and character tutorials, glTF respawn, `.bsn` save/reopen, undo/redo, and cold-vs-warm rendered capture. [Walkthrough passes. Cold capture is open under T-005]

---

## Cuts, Takes and Jackdaw Updates

> **PR Groupings:** See [PR-015](prs/PR-015.md). PR-014 and PR-016 are [merged](prs/README.md#merged-plans). No release version is assigned yet. The spikes T-095 and T-096 under M-003 have passed.

### M-032: Cuts and Takes
- [x] **T-097** [F-041] [PR-014] Store per-cut settings under permanent ids: position, visibility, pose with finger and wrist offsets, clothes, clip, expression, acting with `look` and `eyes`, and held props. Migrate old scenes [Done in [#21](https://github.com/Israel-Laguan/il_teatrino/pull/21), part 1 of PR-014]
- [x] **T-098** [F-041] [PR-014] Play the whole cast from one playhead, with Jackdaw clips for objects [Done in [#21](https://github.com/Israel-Laguan/il_teatrino/pull/21), part 1 of PR-014]
- [x] **T-099** [F-041] [PR-014] Add `cut.get` and `cut.change`, with a reason on every refusal [Done in [#21](https://github.com/Israel-Laguan/il_teatrino/pull/21), part 1 of PR-014]
- [x] **T-100** [F-041] [PR-014] Clone and erase a cut, each as one undo step [Done in [#22](https://github.com/Israel-Laguan/il_teatrino/pull/22), part 2 of PR-014]
- [x] **T-101** [F-041] [PR-014] Create a take when a photo is taken. Load, choose and retake. Never overwrite a photo [Done in [#22](https://github.com/Israel-Laguan/il_teatrino/pull/22), part 2 of PR-014]
- [x] **T-102** [F-041] [PR-014] Show cuts, playhead, timeline controls and one note field in the panel [Done in [#22](https://github.com/Israel-Laguan/il_teatrino/pull/22), part 2 of PR-014]
- [x] **T-126** [F-041] Start a scene without typing names or JSON: add an actor, choose its clip, put it in a cut, and add a prop, in the Acting window and through MCP [Done on 2026-12-27, see [Verification](../docs/VERIFICATION.md#a-scene-from-start-to-end)]

### M-033: Jackdaw Updates
- [x] **T-103** [F-042] [PR-015] Try a build against Jackdaw `main` and list what breaks [Done [once](prs/PR-015.md#trial-of-2026-12-27), on 2026-12-27. The maintainer decided against a regular one]
- [ ] **T-104** [F-042] [PR-015] Port to the new Jackdaw, Bevy and Rust versions and update the pins and compatibility docs
- [ ] **T-105** [F-042] [PR-015] Check that old scenes open, save and capture the same after the port

### M-034: Compare and Video
- [x] **T-106** [F-043] [PR-016] Compare takes side by side, mark takes whose scene changed, and apply a setting to other cuts [Done, see [compare two takes](../docs/CUTS.md#compare-two-takes)]
- [x] **T-107** [F-043] [PR-016] Add labels and search, note ticks, a contact sheet and file clean-up [Done, see [labels](../docs/CUTS.md#labels-and-search) and [clean up files](../docs/CUTS.md#clean-up-files)]
- [x] **T-108** [F-043] [PR-016] Export a cut as numbered frames through the existing capture path. Encode outside the editor [Done, see [frames for a video](../docs/CUTS.md#frames-for-a-video)]
- [x] **T-109** [F-043] [PR-016] Play cuts in order, then export OpenTimelineIO [Done, see [the order of the cuts](../docs/CUTS.md#the-order-of-the-cuts)]
- [ ] **T-127** [F-043] Search labels and notes in all scenes of the project. That needs reading scenes that are not open. [Proposed in PR-016. The maintainer has not decided yet]
- [ ] **T-129** [F-043] Keep the contact sheet when a scene is renamed without saving it. [Jackdaw then sends `SceneRenamed` and not `SceneSaved`, so the sheet still has the old file name. Seen in the code, not tried. A sheet from before the first save is another case, and is fixed]

---

## Mannequin Quality

No plan or release version is assigned yet.

### M-035: Mannequin Quality
- [ ] **T-110** [F-044] Replace highpoly eyes with fitted eyelid rims, one sclera surface, an embedded iris and pupil, and small highlights. Blink and expression morphs move the lid edge
- [ ] **T-111** [F-044] Replace mouth pieces with one curved opening and connected lips, driven by shared corner and lip controls
- [ ] **T-112** [F-044] Author hair as head-fitting caps and swept locks. Give afro and curly styles surface variation. Keep `hair_length` topology and names equal across LOD0 and LOD1
- [ ] **T-113** [F-044] Fit face pieces to every supported head shape. Render neutral and every expression from the front, three-quarter and side, with room above the hair
- [ ] **T-114** [F-044] Join and weight shoulders, elbows, wrists, hips, knees and ankles. Check the four requested poses with wide-body morphs

---

## v1.1.0 Tasks — Hands, Prop Contact and Silent Acting

> **Roadmap:** See [Silent acting 1.1.0](FEATURES.md#v110-roadmap).
> **PR Groupings:** PR-009 to PR-014 are [merged](prs/README.md#merged-plans)

### M-015: Rig discovery, expressions
- [x] **T-060** [F-033] [PR-011] Implement reusable facial rig profile with channel diagnostics, detailed capability inspection, missing-channel diagnostics [Live check: T-123]
- [x] **T-061** [F-033] [PR-011] Add comprehensive alias handling across ARKit, FACS, SRanipal, and Headbox [Live check: T-123]
- [ ] **T-062** [F-033] [PR-011] Fix visual issues: floating teeth, lip penetration, excessive jaw opening, incorrect tongue positioning, mouth asymmetry, eyelid clipping [Lips, tongue, lids, jaw and asymmetry are limited and [measured](../docs/VERIFICATION.md#faces). No floating teeth were found. PR-012 reduced what was left of lip corners, closed lips and the tongue. Open: the corners in `smirking` still cross by up to 2.1 mm, because every correction showed the teeth, again in PR-013. A person reviewed the faces under T-123]

### M-019: Eyes and hand foundations
- [x] **T-063** [F-030] [Files: 5] [PR-009] Diagnose existing two-handed grip failures: inspect geometry, skeleton, bind poses, skin weights, rendered frames. See [Verification](../docs/VERIFICATION.md#hands). [The review of the hand sheets is T-119]
- [x] **T-064** [F-030] [Files: 8] [PR-009] Develop reusable hand rig profile: measure wrist position, palm center, palm normal, dimensions, knuckle positions, finger lengths
- [x] **T-065** [F-030] [Files: 7] [PR-009] Implement MCP/PIP/DIP finger articulation and thumb opposition with anatomically plausible joint limits. Poses save per actor. Different ones per cut come with T-097
- [x] **T-066** [F-030] [Files: 5] [PR-009] Implement wrist controls: flexion, extension, radial and ulnar deviation, pronation/supination. Poses save per actor. Different ones per cut come with T-097
- [x] **T-067** [F-031] [Files: 5] [PR-009] Implement anatomically plausible arm IK with configurable elbow bend planes and shoulder-aware reaching. [Some grips still ask for more twist than a wrist has, and the panel says so]
- [x] **T-074** [F-035] [PR-012] Implement independent left/right eye controls with convergence and configurable rotation limits [[Measured](../docs/VERIFICATION.md#eyes). Live check: T-125]
- [x] **T-075** [F-035] [PR-012] Add gaze targeting: actor's eyes, held object, world-space target, camera-directed [Live check: T-125]
- [x] **T-076** [F-035] [PR-012] Implement coordinated neck and head movement with eye movement precedence [Live check: T-125]

- [x] **T-119** [F-030] A person reviews the phone, finger and wrist sheets from `hands` and `hand_controls`, and the palm-first grip while the hands move. [Left open by PR-009. PR-013 ran both in the editor, see [Verification](../docs/VERIFICATION.md#hands). Done. The maintainer accepted them on 2026-12-27]
- [ ] **T-120** [F-030] Make `test_rocketbox_pack` pass with `RAGATTA_ROOT` set. [Left open by PR-009: an older local model file has no rig data. Without the variable the test is skipped]
- [ ] **T-121** [F-031] Hold a bar with the palms up. [Only a prototype in `tools/verification/two_hands.py` and `palm_grip.py`]
- [x] **T-122** [F-031] Let a hand reach a prop that the other hand carries with a hanging arm. Without `lift` it ends 2 to 25 cm short and its arm goes through the body. A person reviews `props.png` and `sheet.png`. [Left open by PR-010. PR-013 ran `hands` and `two_hands` in the editor, with undo and redo of the `grip.*` commands, see [Verification](../docs/VERIFICATION.md#shapes-holds-and-handoffs)] [Part 3 of PR-014 adds `lift`, with which `hands` passes. Done. The maintainer accepted the pictures on 2026-12-26]
- [x] **T-123** [F-034] A person reviews the gesture sheets and the faces. [Left open by PR-011. PR-013 ran the gestures of `hand_controls` in the editor, undo and redo of `hand.gesture`, and scores with and without `faceLimits`. Done. The maintainer accepted them on 2026-12-27]
- [ ] **T-124** [F-033] Test the face names on a model that was made with only FACS or SRanipal shapes. [Left open by PR-011. PR-013 fixed the other points: limits and names without a side in `face.set`, and lips in `PP`. Three ARKit heads were also played through only their FACS or SRanipal names, which is no replacement for such a model]
- [x] **T-125** [F-035] A person reviews eyes, lids and head turns. [Left open by PR-012. PR-013 used every control of the Acting window with the packed extension, and saved, closed and opened a scene with `look` and `eyes`, see [Verification](../docs/VERIFICATION.md#acting-in-the-editor). Done. The maintainer accepted them on 2026-12-27]

### M-020: Natural hand gestures
- [x] **T-072** [F-034] [PR-011] Implement gesture library with 12+ presets: relaxed, open palm, fist, pointing, pinching, thumbs up, victory, conversational, presenting, cylindrical grip, precision grip, phone grip, writing grip [Live check: T-123]
- [x] **T-073** [F-034] [PR-011] Add continuous intensity, gesture blending, individual finger corrections, mirroring, smooth transitions, keyframed timing [Live check: T-123]

### M-021: Grip contacts and prop interaction
- [x] **T-068** [F-031] [Files: 8] [PR-010] Build contact-aware grasping system with geometric proxies: boxes, cylinders, capsules, spheres, compound shapes [Live check: T-122]
- [x] **T-069** [F-031] [Files: 7] [PR-010] Implement 10-step grasping sequence: approach, orient palm, position wrist, prepare fingers, establish thumb opposition, close fingers, stabilize, maintain contact, open fingers, release [Live check: T-122]
- [x] **T-070** [F-032] [Files: 10] [PR-010] Implement one-handed and two-handed grip systems with independent grip strength and different grip points on same object [Live check: T-122]
- [x] **T-071** [F-032] [Files: 10] [PR-010] Add prop interaction: hand-driven props, world-driven props, pick up, hold, reposition, release, handoff [Live check: T-122]

### M-023: Timeline, editor and MCP
- [x] **T-077** [F-037] [PR-012] Edit an actor's face, eyes and gaze, hands and grips in a docked window. Jackdaw 0.20.2 has no popover that an extension can extend [Live check: T-125]
- [x] **T-078** [F-037] [PR-012] Add the controls for them: expression presets, sliders, gaze picker, gesture presets, grip controls [Live check: T-125]
- [x] **T-079** [F-038] [Files: 10] [PR-013] Expose equivalent MCP operators for all authoring functionality: facial inspection, hand inspection, grip profile inspection, contact diagnostics, regional resets, expression blending, gesture selection, individual finger articulation, grip assignment, grip release, gaze target assignment, performance import/export/copy. Cut and timeline commands are in PR-014
- [x] **T-080** [F-038] [Files: 7] [PR-013] Ensure all authored edits are undoable, redoable, serializable, compatible with existing scenes, independent between actors and between cuts, stable after asset reload, stable across LOD changes, deterministic during rendering. [Done, see [Verification](../docs/VERIFICATION.md#acting-in-the-editor). Settings per cut came with PR-014]

### M-025: Extended shapes, evidence and benchmarks
- [x] **T-081** [F-039] [Files: 5] [PR-013] Create 10 cinematic demonstration scenes combining body language, facial acting, eye contact, hand gestures, and physical interaction [The [scenes](../docs/SILENT_ACTING.md#example-scenes) are there. The maintainer accepted them on 2026-12-27]
- [x] **T-082** [F-040] [Files: 5] [PR-013] Generate rendered evidence: PNG comparison sheets and silent MP4 demonstrations with adequate camera framing. Videos use the frame export from T-108 [The sheets and videos are made with [demos.py](../tools/rendering/demos.py). The maintainer accepted them on 2026-12-27]

### Silent acting 1.0.0 status
- [x] 67-channel silent performance, 20 emotions and timed cues rendered on both Adult 01 rigs
- [x] 175-target live binding, repeated seek, history, saved text and extended activation checks
- [x] Signed isolated installation, 15 Rust tests, five Python tests and four whole-editor crowd samples
- [x] Calibrate grip contact and thumb opposition against actual skin surfaces and expose residuals. See [Verification](../docs/VERIFICATION.md#hands)
- [x] Regional sliders: brows, mouth, jaw and speech. [Each was moved in the editor with [`acting window`](../docs/VERIFICATION.md#acting-in-the-editor)]
- [x] Capability diagnostics in the panel and through MCP. [Done with T-042 and T-043, checked in the editor with T-115]
- [x] Head coordination. [Done with T-076, [measured](../docs/VERIFICATION.md#eyes) and accepted with T-125]
- [x] Alias coverage. [Done with T-061. A model with only FACS or SRanipal shapes is still open as T-124]
- [x] Cold reopen: every joint and weight is the same after a [restart](../docs/VERIFICATION.md#acting-in-the-editor). [The same pixels are still open as T-005]
- [ ] **T-128** [F-020] Measure the cost of faces and of hands apart, share compiled rig profiles between actors with the same model, and verify that a crowd skips updates while it plays. [Now only one time for the whole animation is measured, every actor has its own profile, and no check covers the skipping. [Deferred in 1.1.0](FEATURES.md#v110-roadmap). 0.6.0: 50 actors had a frame p95 of 50.25 ms, over the 30 Hz budget]
