# il-teatrino Tracker Board

_Tracks features (`F-###`), tasks (`T-###`), and milestones (`M-###`) for the `il-teatrino` Jackdaw extension._
_See [FEATURES.md](FEATURES.md) for feature specs and [TASKS.md](TASKS.md) for implementation tasks._
_See [prs/](prs/) for PR groupings with file estimates._

## Milestones

- **M-001** Transactional Preview & Capture (preview isolation, observable readiness, atomic PNG + provenance)
- **M-002** Canonical Rigs & Constraints (`RigProfile`, canonical pose playback, sockets, `LookAt`/`AimAt`)
- **M-003** Shared `core` Cut Evaluation (`state_at`, sparse cut overrides, optical lens, camera paths)
- **M-004** Crowd Scale & Performance (shared graphs/materials, dirty-only pose updates, LOD & benchmarks)
- **M-005** Appearance & Cel Parity (material slots, depth/semantic-ID passes, local cel compositor)
- **M-006** Packaging, Repo Split & Distribution (standalone repo, multi-OS `.jdext` CI, dock UI & `ParamSpec` polish)
- **M-015** Rig discovery, expressions, silent mouth cues
- **M-019** Eyes and hand foundations
- **M-020** Natural hand gestures
- **M-021** Grip contacts (grasping system, prop interaction)
- **M-022** Timeline, editor and MCP
- **M-023** Editor and MCP (comprehensive controls)
- **M-025** Extended shapes, evidence and benchmarks
- **M-031** Distribution & Documentation Improvements (CI/CD build pipeline, platform guides, release automation)
- **M-032** Cuts and Takes (per-cut settings, one playhead, takes with photos)
- **M-033** Jackdaw Updates (trial builds, port, scene compatibility)
- **M-034** Compare and Video (compare takes, labels, frame export)
- **M-035** Mannequin Quality (eyes, mouth, hair, face fit, joints)

## Rocketbox 0.5.0 — verified build and follow-up

- **M-007** F-014 / T-027 Performance baseline
- **M-008** F-015 / T-028 Asset compression
- **M-009** F-016 / T-029 Automatic LOD
- **M-010** F-017 / T-030 Animation optimization
- **M-011** F-018 / T-031 Skeleton-aware fitting
- **M-012** F-019 / T-032 Materials and facial direction
- **M-013** F-020 / T-033 Resources and crowds
- **M-014** F-021 / T-034 Editor and evidence

The signed build passed 13 Rust tests, five Python checks and 31 live preview bindings. Benchmarking is complete for paired idle crowds. PR-008 added mixed-tier timing, repeated loads and full-catalog measurements, see [Verification](../docs/VERIFICATION.md). Remaining validation includes continuous contacts. Only completed acceptance checks are marked in TASKS.

See [Rocketbox packaging](../docs/ROCKETBOX_PIPELINE.md). Related work includes M-001, M-002, M-004, M-005 and M-006.

## Backlog

### M-001: Transactional Preview & Capture
PR-001 to PR-007 are merged and their plans were removed. See [merged plans](prs/README.md#merged-plans).

- **F-001** `feature` Isolated preview layer (keep `.bsn` clean on save while scrubbing cuts)
- **F-002** `feature` Observable asset/GPU readiness & atomic capture + provenance
- **T-001** `task` [M-001] [Files: 6] [PR-004] Bind preview writes to stable scene node IDs on an isolated preview layer [Done]
- **T-002** `task` [M-001] [Files: 5] [PR-004] Invalidate and rebind pose/clip/material state on glTF respawn [Done]
- **T-003** `task` [M-001] [Files: 7] [PR-004] Expose observable GPU/asset readiness for `cut.capture` (replace fixed tick wait) [Done]
- **T-004** `task` [M-001] [Files: 8] [PR-004] Couple PNG readback + `.png.sample.json` (planned as `.png.provenance.json`, with asset digests & renderer settings) to one immutable sample [Done]
- **T-005** `task` [M-001] [Files: 5] [PR-004] Add save/reopen, undo/redo, and cold-vs-warm capture tests across all 4 Matrix cuts [Open: identical cold captures]

### M-002: Canonical Rigs & Constraints
- **F-003** `feature` Shared `RigProfile` / canonical pose playback & FK diagnostics
- **F-004** `feature` Sockets, `LookAt`, `AimAt`, and contact residual display
- **F-013** `feature` "Optimized for `il-teatrino`" base skeleton & glTF `extras` capability detection
- **T-006** `task` [M-002] [Files: 6] [PR-004] Cache per-root joint entity indices instead of walking descendants every update [Done]
- **T-007** `task` [M-002] [Files: 7] [PR-004] Support absolute quaternion + hip-unit canonical playback alongside legacy deltas [Done]
- **T-008** `task` [M-002] [Files: 5] [PR-004] Surface unmapped joints and FK coverage diagnostics in the dock panel [Done]
- **T-009** `task` [M-002] [Files: 7] [PR-004] Implement socket constraints (fixes floating gun proxy in `AGENT-3SHOT`) [Done]
- **T-010** `task` [M-002] [Files: 9] [PR-004] Implement `LookAt`, `AimAt`, and contact residual evaluation in dependency order [Done]
- **T-023** `task` [M-002] Define `extras.il_teatrino` v1 JSON contract (`canonical_humanoid`, `garment`, `prop`) and Blender export convention [Done]
- **T-024** `task` [M-002] Add `GltfExtras`/`GltfSceneExtras` detector in `il-teatrino` tagging `CanonicalHumanoidActor` (untagged models unchanged) [Done]
- **T-025** `task` [M-002] Build reference `il_teatrino_humanoid_v1.glb` base skeleton + 2 swappable skinned garment slots and test live swapping [Done]
- **T-026** `task` [M-002] Expose slot picker & proportion controls in `"Il Teatrino"` dock window for `CanonicalHumanoidActor` [Done]

### M-003: Shared `core` Cut Evaluation
T-011 was finished in [#21](https://github.com/Israel-Laguan/il_teatrino/pull/21), part 1 of PR-014.

- **F-005** `feature` Sparse per-cut overrides (placement, visibility, pose, lights) via `state_at`
- **F-006** `feature` Optical lens (focal length + sensor height) & full camera motion (roll, paths, follow, shake)
- **T-011** `task` [M-003] [Files: 5] [PR-004] Replace sampled tracks with a single cast + sparse per-cut overrides evaluated via `il_teatrino_core::state_at` [Done in [#21](https://github.com/Israel-Laguan/il_teatrino/pull/21), part 1 of PR-014]
- **T-012** `task` [M-003] [Files: 5] [PR-004] Compute vertical FOV from `focal_length_mm` + `sensor_height_mm` and support roll/follow/shake [Done]
- **T-013** `task` [M-003] [Files: 3] [PR-004] Support keyed lights and seeded pose variations per cut [Done]
- **T-014** `task` [M-003] [Files: 4] [PR-004] Validate intermediate frame parity across all 12 Matrix cuts [Open: manual review of the sheets]
- **T-095** `task` [M-003] [Spike] Test per-cut pose and outfit stored on the cut: one actor in two cuts through undo, redo, save and restart. Steps and pass criteria are in [cut and take findings](CUT_AND_TAKE_FINDINGS.md#spike-t-095) [Passed: [settings go on the cut](CUT_AND_TAKE_FINDINGS.md#spike-t-095)] [Done]
- **T-096** `task` [M-003] [Spike] Play two objects' Jackdaw clips together on our playhead, read through reflection. Steps and pass criteria are in [cut and take findings](CUT_AND_TAKE_FINDINGS.md#spike-t-096) [Passed: [cuts can refer to Jackdaw clips](CUT_AND_TAKE_FINDINGS.md#spike-t-096)] [Done]

### M-004: Crowd Scale & Performance
- **F-007** `feature` Shared animation graphs / material variants & dirty-only pose updates
- **F-008** `feature` Crowd LOD / inactive-rig release & frame-time/VRAM benchmarks
- **T-015** `task` [M-004] [Files: 6] [PR-006] Share immutable animation graphs and material variants across crowd actors [Done]
- **T-016** `task` [M-004] [Files: 5] [PR-006] Update only dirty poses and release inactive/off-screen rigs [Done]
- **T-017** `task` [M-004] [Files: 4] [PR-006] Benchmark p50/p95 frame time, VRAM, load time, and draw calls at 92 and 336 visible roots [Done]

### M-005: Appearance & Cel Parity
- **F-009** `feature` Generalized material slots & texture replacement
- **F-010** `feature` Depth + semantic-ID passes and local cel compositor
- **T-018** `task` [M-005] [Files: 4] [PR-005] Generalize material slot cloning and texture replacement beyond clothing/facade [Done]
- **T-019** `task` [M-005] [Files: 6] [PR-005] Add depth and semantic-ID offscreen capture passes with local cel compositing [Comparison is reviewed with T-014] [Done]

### M-006: Packaging, Repo Split & Distribution
- **F-011** `feature` Standalone repo & CI `.jdext` builds (Linux/macOS/Windows per Jackdaw ABI)
- **F-012** `feature` Dock window polish (cut selector, frame scrubber, pose sliders, `ParamSpec` metadata)
- **T-020** `task` [M-006] [Files: 8] [PR-005] Complete standalone packaging using the local `core` crate and the capture integration [Done]
- **T-021** `task` [M-006] [Files: 5] [PR-005] Add GitHub Actions workflow to build, sign, and release `.jdext` bundles per target & Jackdaw ABI [Done]
- **T-022** `task` [M-006] [Files: 3] [PR-005] Add cut list selector, frame scrubber, pose sliders, and full `ParamSpec` metadata for `jd mcp` [Done]

## Performance & Validation Backlog

<a id="m-007-m-014"></a>
### M-007-M-014: Completed & Follow-up
- **M-007** Performance baseline: **T-027** [Files: 3] [Done]
- **M-008** Asset compression: **T-028** [Files: 4] [Done]
- **M-009** Automatic LOD: **T-029** [Files: 4] [Done]
- **M-010** Animation optimization: **T-030** [Files: 3] [Done]
- **M-011** Skeleton-aware fitting: **T-031** [Files: 5] [Done]
- **M-012** Materials and facial direction: **T-032** [Files: 4] [Done]
- **M-013** Resources and crowds: **T-033** [Files: 4] [PR-008] [Done]
- **M-014** Editor and evidence: **T-034** [Files: 5] [Done]

### 0.5.0 follow-up tasks
- **T-035** [F-020] [Files: 3] [PR-008] Profile 25/50-actor mixed-tier tail latency and RSS retention over 20+ unloads [Done]
- **T-036** [F-018] [Files: 4] [PR-008] Measure stride sliding, interpolated FK, seated surface contact and hand residuals across the complete catalog [Done]
- **T-037** [F-019] [Files: 3] [PR-008] Validate transparency, full-only expressions, tint resets and eye direction across all native heads [Done]
- **T-038** [F-021] [Files: 5] Verify save/reopen parity across operators and per-character memory diagnostics [Done in [#21](https://github.com/Israel-Laguan/il_teatrino/pull/21), part 1 of PR-014]
- **T-118** [F-017] Decide where a one-shot clip with a seed starts. It now starts partway
- **T-128** [F-020] Measure the cost of faces and of hands apart, share compiled rig profiles, and verify that a crowd skips updates while it plays. [Left open by silent acting 1.0.0]

## v1.0.0 Model Tools

<a id="m-026-m-029"></a>
### M-026-M-029: Model Tools Roadmap
- **PRs:** PR-007 (T-039-T-048), see [merged plans](prs/README.md#merged-plans). T-116 and T-117 are open and have no plan
- **T-039** [F-022] [Files: 5] [PR-007] Extract shared Rust metadata and inspection rules. Preserve scene and node precedence, including the billboard case. [Done]
- **T-040** [F-022] [Files: 6] [PR-007] Inventory skins, joints, primitives, materials, textures, animations and morph targets. Report evidence for posing, facial controls, visemes, fingers, sockets and garments. [Done]
- **T-041** [F-022] [Files: 4] [PR-007] Add local `inspect` text and JSON output for GLB and glTF. Test both shipped rigs, missing resources, invalid tags and unrigged inputs in CI. [Done]
- **T-042** [F-023] [Files: 5] [PR-007] Connect loaded rig bindings to the shared report and show selection-specific diagnostics in the panel. Refresh after model replacement. [Done]
- **T-043** [F-023] [Files: 4] [PR-007] Expose `il_teatrino.model.inspect`, `il_teatrino.model.capabilities` and `il_teatrino.model.validate` through MCP. Verify CLI and editor parity. [Done]
- **T-044** [F-024] [Files: 6] [PR-007] Generalize the [reference importers](../tools/canonicalize/) into a local `canonicalize` command. Detect supported rigs, allow mapping overrides and flag ambiguous joints. [Done]
- **T-045** [F-024] [Files: 5] [PR-007] Normalize coordinates and bind transforms, map the 17 controls, retain native joints and write supported sockets and metadata to a separate output. [Done]
- **T-046** [F-024] [Files: 5] [PR-007] Inspect and load exports in regression tests. Check all skins and primitives, inverse binds, five editor poses, finger motion, facial targets and animation playback. [Done]
- **T-047** [F-025] [Files: 5] [PR-007] Build a standalone `optimize` command using the [Rocketbox packer](../tools/optimize/) as a reference. Define lossless, background, midground and cinematic profiles. [Done]
- **T-048** [F-025] [Files: 4] [PR-007] Compare input and output reports, texture semantics, geometry budgets and animation fidelity in CI. Exercise original and canonicalized models. [Done]
- **T-115** [F-023] Check the panel and the three `il_teatrino.model.*` operators in a live Jackdaw editor [Done on 2026-12-27, see [Verification](../docs/VERIFICATION.md#model-report)]
- **T-116** [F-025] Review `--simplify` with textures and motion. `background` shades unevenly on collars, necks and mouths
- **T-117** [F-024] Run the model tools on files exported by Mixamo and a VRM program. Tests use renamed copies of the mannequin

<a id="m-030"></a>
### M-030: Browser Application
- **PRs:** [PR-008](https://github.com/Israel-Laguan/il_teatrino/pull/15) (T-033, T-035-T-037, T-049-T-050)
- **T-049** [F-026] [Files: 4] [PR-008] Benchmark TypeScript and shared Rust/WASM processing in a Web Worker. Compare memory, runtime and output fidelity with local tools. [Done]
- **T-050** [F-026] [Files: 2] [PR-008] Add local file selection, 3D preview, mapping corrections, before-and-after reports and downloads. Verify conversion works without uploading assets. [Done]

## Cuts, Takes and Jackdaw Updates

The spikes T-095 and T-096 under M-003 have passed. No release version is assigned yet.

<a id="m-032"></a>
### M-032: Cuts and Takes
- **PRs:** PR-014 as [#21](https://github.com/Israel-Laguan/il_teatrino/pull/21), [#22](https://github.com/Israel-Laguan/il_teatrino/pull/22) and [#23](https://github.com/Israel-Laguan/il_teatrino/pull/23), see [merged plans](prs/README.md#merged-plans)
- **F-041** `feature` Cut settings and takes
- **T-097** [F-041] [PR-014] Store per-cut settings under permanent ids: position, visibility, pose with finger and wrist offsets, clothes, clip, expression, acting with `look` and `eyes`, and held props. Migrate old scenes [Done in [#21](https://github.com/Israel-Laguan/il_teatrino/pull/21), part 1 of PR-014]
- **T-098** [F-041] [PR-014] Play the whole cast from one playhead, with Jackdaw clips for objects [Done in [#21](https://github.com/Israel-Laguan/il_teatrino/pull/21), part 1 of PR-014]
- **T-099** [F-041] [PR-014] Add `cut.get` and `cut.change`, with a reason on every refusal [Done in [#21](https://github.com/Israel-Laguan/il_teatrino/pull/21), part 1 of PR-014]
- **T-100** [F-041] [PR-014] Clone and erase a cut, each as one undo step [Done in [#22](https://github.com/Israel-Laguan/il_teatrino/pull/22), part 2 of PR-014]
- **T-101** [F-041] [PR-014] Create a take when a photo is taken. Load, choose and retake. Never overwrite a photo [Done in [#22](https://github.com/Israel-Laguan/il_teatrino/pull/22), part 2 of PR-014]
- **T-102** [F-041] [PR-014] Show cuts, playhead, timeline controls and one note field in the panel [Done in [#22](https://github.com/Israel-Laguan/il_teatrino/pull/22), part 2 of PR-014]
- **T-126** [F-041] Start a scene without typing names or JSON: add an actor, choose its clip, put it in a cut, and add a prop, in the Acting window and through MCP [Done on 2026-12-27, see [Verification](../docs/VERIFICATION.md#a-scene-from-start-to-end)]

<a id="m-033"></a>
### M-033: Jackdaw Updates
- **PR:** [PR-015](prs/PR-015.md)
- **F-042** `feature` Jackdaw updates
- **T-103** [F-042] [PR-015] Try a build against Jackdaw `main` and list what breaks [Done [once](prs/PR-015.md#trial-of-2026-12-27), on 2026-12-27. The maintainer decided against a regular one]
- **T-104** [F-042] [PR-015] Port to the new Jackdaw, Bevy and Rust versions and update the pins and compatibility docs
- **T-105** [F-042] [PR-015] Check that old scenes open, save and capture the same after the port

<a id="m-034"></a>
### M-034: Compare and Video
- **PRs:** PR-016 as [#26](https://github.com/Israel-Laguan/il_teatrino/pull/26), [#27](https://github.com/Israel-Laguan/il_teatrino/pull/27), [#28](https://github.com/Israel-Laguan/il_teatrino/pull/28) and [#29](https://github.com/Israel-Laguan/il_teatrino/pull/29), see [merged plans](prs/README.md#merged-plans)
- **F-043** `feature` Compare and video
- **T-106** [F-043] [PR-016] Compare takes side by side, mark takes whose scene changed, and apply a setting to other cuts [Done, see [compare two takes](../docs/CUTS.md#compare-two-takes)]
- **T-107** [F-043] [PR-016] Add labels and search, note ticks, a contact sheet and file clean-up [Done, see [labels](../docs/CUTS.md#labels-and-search) and [clean up files](../docs/CUTS.md#clean-up-files)]
- **T-108** [F-043] [PR-016] Export a cut as numbered frames through the existing capture path. Encode outside the editor [Done, see [frames for a video](../docs/CUTS.md#frames-for-a-video)]
- **T-109** [F-043] [PR-016] Play cuts in order, then export OpenTimelineIO [Done, see [the order of the cuts](../docs/CUTS.md#the-order-of-the-cuts)]
- **T-127** [F-043] Search labels and notes in all scenes of the project. That needs reading scenes that are not open. [Proposed in PR-016. The maintainer has not decided yet]
- **T-129** [F-043] Keep the contact sheet when a scene is renamed without saving it. [Jackdaw then sends `SceneRenamed` and not `SceneSaved`, so the sheet still has the old file name. Seen in the code, not tried. A sheet from before the first save is another case, and is fixed]

## Mannequin Quality

<a id="m-035"></a>
### M-035: Mannequin Quality
- **F-044** `feature` Generated mannequin shapes. No plan or release version is assigned yet
- **T-110** [F-044] Replace highpoly eyes with fitted eyelid rims, one sclera surface, an embedded iris and pupil, and small highlights. Blink and expression morphs move the lid edge
- **T-111** [F-044] Replace mouth pieces with one curved opening and connected lips, driven by shared corner and lip controls
- **T-112** [F-044] Author hair as head-fitting caps and swept locks. Give afro and curly styles surface variation. Keep `hair_length` topology and names equal across LOD0 and LOD1
- **T-113** [F-044] Fit face pieces to every supported head shape. Render neutral and every expression from the front, three-quarter and side, with room above the hair
- **T-114** [F-044] Join and weight shoulders, elbows, wrists, hips, knees and ankles. Check the four requested poses with wide-body morphs

## v1.1.0 Silent Acting

> **Roadmap:** See [Silent acting 1.1.0](FEATURES.md#v110-roadmap).

<a id="m-015"></a>
### M-015: Rig discovery, expressions
- **F-033** `feature` Facial performance refinement (reusable rig profile, channel diagnostics, alias handling, visual fixes)
- **T-060** [F-033] [PR-011] Implement reusable facial rig profile with channel diagnostics, detailed capability inspection, missing-channel diagnostics [Done. Live check: T-123]
- **T-061** [F-033] [PR-011] Add comprehensive alias handling across ARKit, FACS, SRanipal, and Headbox [Done. Live check: T-123]
- **T-062** [F-033] [PR-011] Fix visual issues: floating teeth, lip penetration, excessive jaw opening, incorrect tongue positioning, mouth asymmetry, eyelid clipping [Open: lip corners in `smirking`]

<a id="m-019"></a>
### M-019: Eyes and hand foundations
- **F-030** `feature` Hand rig & diagnostics (anatomy, articulation, wrist controls)
- **F-031** `feature` Arm IK
- **F-035** `feature` Eye & head coordination (independent eyes, gaze targeting, coordination)
- **T-063** [F-030] [Files: 5] [PR-009] Diagnose existing two-handed grip failures: inspect geometry, skeleton, bind poses, skin weights, rendered frames [Done]
- **T-064** [F-030] [Files: 8] [PR-009] Develop reusable hand rig profile: measure wrist position, palm center, palm normal, dimensions, knuckle positions, finger lengths [Done]
- **T-065** [F-030] [Files: 7] [PR-009] Implement MCP/PIP/DIP finger articulation and thumb opposition with anatomically plausible joint limits [Done]
- **T-066** [F-030] [Files: 5] [PR-009] Implement wrist controls: flexion, extension, radial and ulnar deviation, pronation/supination [Done]
- **T-067** [F-031] [Files: 5] [PR-009] Implement anatomically plausible arm IK with configurable elbow bend planes and shoulder-aware reaching [Done]
- **T-119** [F-030] Review by a person: the phone, finger and wrist sheets, and the palm-first grip while the hands move [Done. The maintainer accepted them on 2026-12-27]
- **T-120** [F-030] Make `test_rocketbox_pack` pass with `RAGATTA_ROOT` set [Left open by PR-009]
- **T-121** [F-031] Hold a bar with the palms up [Prototype only]
- **T-122** [F-031] Let a hand reach a prop that the other hand carries with a hanging arm, and a person reviews `props.png` and `sheet.png` [Left open by PR-010. Found in the live check of PR-013] [Part 3 of PR-014 adds `lift`, with which `hands` passes. Done. The maintainer accepted the pictures on 2026-12-26]
- **T-123** [F-034] A person reviews the gesture sheets and the faces [Done. The maintainer accepted them on 2026-12-27]
- **T-124** [F-033] Test the face names on a model that was made with only FACS or SRanipal shapes [The other points were fixed in PR-013]
- **T-125** [F-035] A person reviews eyes, lids and head turns [Done. The maintainer accepted them on 2026-12-27]
- **T-074** [F-035] [PR-012] Implement independent left/right eye controls with convergence and configurable rotation limits [Done. Live check: T-125]
- **T-075** [F-035] [PR-012] Add gaze targeting: actor's eyes, held object, world-space target, camera-directed [Done. Live check: T-125]
- **T-076** [F-035] [PR-012] Implement coordinated neck and head movement with eye movement precedence [Done. Live check: T-125]

<a id="m-020"></a>
### M-020: Hands
- **F-034** `feature` Natural hand gestures (gesture library, continuous intensity, blending)
- **T-072** [F-034] [PR-011] Implement gesture library with 12+ presets: relaxed, open palm, fist, pointing, pinching, thumbs up, victory, conversational, presenting, cylindrical grip, precision grip, phone grip, writing grip [Done. Live check: T-123]
- **T-073** [F-034] [PR-011] Add continuous intensity, gesture blending, individual finger corrections, mirroring, smooth transitions, keyframed timing [Done. Live check: T-123]

<a id="m-021"></a>
### M-021: Grip contacts
- **F-031** `feature` Contact-aware grasping system
- **F-032** `feature` One/Two-handed interaction & prop manipulation
- **T-068** [F-031] [Files: 8] [PR-010] Build contact-aware grasping system with geometric proxies: boxes, cylinders, capsules, spheres, compound shapes [Done. Live check: T-122]
- **T-069** [F-031] [Files: 7] [PR-010] Implement 10-step grasping sequence: approach, orient palm, position wrist, prepare fingers, establish thumb opposition, close fingers, stabilize, maintain contact, open fingers, release [Done. Live check: T-122]
- **T-070** [F-032] [Files: 10] [PR-010] Implement one-handed and two-handed grip systems with independent grip strength and different grip points on same object [Done. Live check: T-122]
- **T-071** [F-032] [Files: 10] [PR-010] Add prop interaction: hand-driven props, world-driven props, pick up, hold, reposition, release, handoff [Done. Live check: T-122]

<a id="m-022-m-023"></a>
### M-022-M-023: Timeline, editor and MCP
- **F-037** `feature` Actor editing in a docked window (face, eyes, hands, grips)
- **F-038** `feature` MCP serialization & reliability (full operator coverage, undo/redo, serialization)
- **T-077** [F-037] [PR-012] Edit an actor's face, eyes and gaze, hands and grips in a docked window [Done. Live check: T-125]
- **T-078** [F-037] [PR-012] Add the controls for them: expression presets, sliders, gaze picker, gesture presets, grip controls [Done. Live check: T-125]
- **T-079** [F-038] [Files: 10] [PR-013] Expose equivalent MCP operators for all authoring functionality: facial inspection, hand inspection, grip profile inspection, contact diagnostics, regional resets, expression blending, gesture selection, individual finger articulation, grip assignment, grip release, gaze target assignment, performance import/export/copy. Cut and timeline commands are in PR-014 [Done]
- **T-080** [F-038] [Files: 7] [PR-013] Ensure all authored edits are undoable, redoable, serializable, compatible with existing scenes, independent between actors and between cuts, stable after asset reload, stable across LOD changes, deterministic during rendering [Done. Settings per cut came with PR-014]

<a id="m-025"></a>
### M-025: Extended shapes, evidence and benchmarks
- **F-039** `feature` Integrated cinematic demonstrations
- **F-040** `feature` Validation & rendered evidence
- **T-081** [F-039] [Files: 5] [PR-013] Create 10 cinematic demonstration scenes combining body language, facial acting, eye contact, hand gestures, and physical interaction [Done. The maintainer accepted the scenes on 2026-12-27]
- **T-082** [F-040] [Files: 5] [PR-013] Generate rendered evidence: PNG comparison sheets and silent MP4 demonstrations with adequate camera framing. Videos use the frame export from T-108 [Done. The maintainer accepted the sheets and videos on 2026-12-27]

## Distribution & Documentation

### M-031: Distribution & Documentation Improvements
- **T-051** `task` [M-031] [Files: 13] [PR-001] Add `release.yml` GitHub Actions workflow + platform-specific build scripts for Linux, macOS, and Windows [Done]
- **T-052** `task` [M-031] [Files: 8] [PR-001] Create and publish GitHub Release with CI-generated bundles, checksums, changelog-derived notes, and metadata [Done]
- **T-053** `task` [M-031] [Files: 3] [PR-001] Update README: new installation section, pre-built vs source paths, quick start guide [Done]
- **T-054** `task` [M-031] [Files: 9] [PR-001] Add platform-specific installation guides: Windows guide, macOS guide, Linux guide, each with prerequisites, steps, and verification [Done]
- **T-055** `task` [M-031] [Files: 10] [PR-002] Create troubleshooting FAQ: ABI mismatch guide, missing dependencies, publisher keys, common errors, Windows-specific issues, macOS-specific issues [Done]
- **T-056** `task` [M-031] [Files: 3] [PR-002] Document ABI version requirement: compatibility table, version pinning, Jackdaw/Bevy matrix [Done]
- **T-057** `task` [M-031] [Files: 5] [PR-002] Complete release preparation helpers around the main-branch release workflow: changelog draft and version bump scripts [Done]
- **T-058** `task` [M-031] [Files: 6] [PR-004] Validate and update the getting-started, cut, character, capture, MCP and best-practices guides against completed workflows [Done]
- **T-059** `task` [M-031] [Files: 5] [PR-002] Create compatibility matrix: Jackdaw versions, Bevy versions, Il Teatrino versions, cross-reference table, upgrade path guide [Done]
- **T-083** `task` [M-031] [PR-004] Record Linux release verification. Windows and macOS runner verification is not required for now. [Open: hosted release check, deferred]
- **T-084** `task` [M-031] Follow up with a live Linux Jackdaw walkthrough, including extension loading, tutorials, respawn, save/reopen, undo/redo, and cold-vs-warm rendered capture. [Open: identical cold captures]

## Blocked (2)

- **B-001** Cleric and Monk rigs (`input/quaternius-ubc/{Cleric,Monk}.glb`): `Foot.L`/`Foot.R` are root children rather than shin children (178.35° FK error); gated pending hierarchy-aware handling or rebake.
- **B-002** `input/quaternius-ubc/Mannequin.glb`: 14-byte HTTP 404 error body; needs valid source asset.

## Done (v0.1.0 - v0.3.1 Baseline)

- **D-001** `v0.1.0` Signed `.jdext` extension scaffold, `IlTeatrinoCut` component, `"Il Teatrino"` dock window, `jd mcp` operator discovery
- **D-002** `v0.2.0` Start/end keyframe cuts (`IlTeatrinoCut`), `N-1` frame interpolation, `create_from_camera`, `record_start`/`record_end`, `goto_start`/`mid`/`end`, `write_provenance`
- **D-003** `v0.3.0` Character-scoped posing, `RestBoneRotation` cache, `IlTeatrinoPose` undo/redo via `component.set`
- **D-004** `v0.3.1` Deterministic clip sampling, clothing material overrides, fixed-resolution offscreen PBR capture (`cut.capture`), Matrix 996-actor parity test (`MAE <= 0.0003/255`, 32/32 frames verified)
- **D-005** `v0.4.0` `F-013` (`T-023`–`T-026`): `extras.il_teatrino` v1 contract, `il_teatrino_humanoid_v1.glb` + 4 skinned garments + `prop_baton.glb`, auto-detection (`CanonicalHumanoidActor`), live IBM-validated garment rebinding, prop socket, proportions, and conditional dock UI
