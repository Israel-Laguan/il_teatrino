# il-teatrino Features

> **Ownership boundary:**
> - **Jackdaw** owns: scene hierarchy, selection, transform/light inspectors, `GltfSource`, `.bsn` storage, `component.set`, `history.undo`/`redo`, `jd mcp`, dock windows.
> - **il-teatrino** owns: reflected cut/pose/actor/track components, scoped operators, preview isolation, readiness checks, offscreen capture, cel compositing and provenance, dock UI.
> - **core** owns: authoritative `state_at` evaluation, `RigProfile` / canonical pose math, and `LookAt`/`AimAt`/socket/IK math. It was ported from Ragatta and remains Bevy-free.

---

## M-001: Transactional Preview & Capture

### F-001 — Isolated preview layer
- **Goal:** Scrubbing or applying a cut must never dirty or corrupt the authored `.bsn` document on save.
- **Acceptance criteria:** Saving a scene while previewing `CUT-02` at `t=0.5` writes the original authored transforms/visibility, not the previewed state.

### F-002 — Observable asset/GPU readiness & atomic capture
- **Goal:** Replace fixed-tick waits with observable readiness (glTF spawn, animation graph, material slots, GPU pipelines) and bind each PNG + `.png.provenance.json` to one immutable sample.
- **Acceptance criteria:** Cold and warm captures produce identical PNG hashes; `cut.capture` never returns sky-only or unposed frames.

---

## M-002: Canonical Rigs & Constraints

### F-003 — Shared `RigProfile` / canonical pose playback & FK diagnostics
- **Goal:** Play 12-joint canonical poses (`assets/poses/*.json`) and absolute-quaternion + hip-unit poses across any validated rig, with per-root cached joint indices.
- **Acceptance criteria:** `CITIZEN-M`, `CITIZEN-F`, `SUIT`, and `Animated-Human` pass FK within 1°; unmapped joints are surfaced in the `"Il Teatrino"` panel.

<a id="f-004"></a>
### F-004 — Sockets, `LookAt`, `AimAt`, and contact residuals
- **Goal:** Evaluate sockets, gaze, aim, and two-bone IK contacts in `il_teatrino_core::rig::order` after clip/pose evaluation.
- **Acceptance criteria:** `AGENT-3SHOT` gun proxy attaches to the wrist socket with zero visible gap; contact residuals are reported in provenance.

<a id="f-013"></a>
### F-013 — "Optimized for `il-teatrino`" base skeleton & glTF `extras` tag
- **Standard glTF 2.0 identifier:** Use the official glTF 2.0 `extras` field (Section 3.8, Application-Specific Data — exported natively by Blender Custom Properties and read natively by Bevy's `bevy_gltf` as `GltfExtras` / `GltfSceneExtras`, with no custom `extensionsRequired` that could break other engines):
  - Base skeleton tag: `extras.il_teatrino = { "schema": 1, "kind": "canonical_humanoid", "skeleton": "il_teatrino_humanoid_v1", "slots": [...], "sockets": [...] }`
  - Garment/prop tag: `extras.il_teatrino = { "schema": 1, "kind": "garment", "skeleton": "il_teatrino_humanoid_v1", "slot": "top" }`
- **Progressive enhancement / fallback:**
  - Models carrying `extras.il_teatrino.kind == "canonical_humanoid"` unlock full canonical features: zero-config pose/clip playback, live skinned garment slot rebinding (`IBM_TOLERANCE = 1e-3`), scaled rigid sockets, and proportion rebaking (`T-093`).
  - Any glTF without the tag continues working as today (raw bone transforms + optional `RigProfile` retargeting).
- **Acceptance criteria:** Auto-detection via `GltfExtras`/`GltfSceneExtras` with zero manual setup; 1 canonical skeleton drives 2+ swappable meshes/garment slots + poses/clips; untagged models (e.g. Sketchfab/Quaternius) remain unaffected.

---

## M-003: Shared `core` Cut Evaluation

### F-005 — Sparse per-cut overrides via `state_at`
- **Goal:** Keep a single cast in `.bsn` and evaluate sparse per-cut placement, visibility, pose, and light overrides via `il_teatrino_core::state_at`.
- **Acceptance criteria:** 4-cut Matrix scene no longer duplicates 996 actor roots per cut; intermediate frames match Ragatta across all 12 cuts.

### F-006 — Optical lens & full camera motion
- **Goal:** Compute vertical FOV from `focal_length_mm` + `sensor_height_mm` and support roll, nonlinear paths, follow, and camera shake.
- **Acceptance criteria:** `AGENT-3SHOT` zoom/lens changes and curved camera paths match Ragatta's `CameraDef`.

---

## M-004: Crowd Scale & Performance

### F-007 — Shared graphs/materials & dirty-only pose updates
- **Goal:** Share immutable animation graphs and material variants across crowd actors, and only update bones when pose state changes.
- **Acceptance criteria:** Eliminates per-frame descendant walks and redundant graph rebuilds on cut switches.

### F-008 — Crowd LOD, inactive-rig release & benchmarks
- **Goal:** Release inactive/off-screen rigs and benchmark p50/p95 frame time, VRAM, load time, and draw calls at 92 and 336 visible roots.
- **Acceptance criteria:** Reproducible benchmark report in `matrix-lab/` with p50/p95 and VRAM numbers.

---

<a id="m-005"></a>
## M-005: Appearance & Cel Parity

<a id="f-009"></a>
### F-009 — Generalized material slots & texture replacement
- **Goal:** Support arbitrary material slot overrides and texture replacement per placement/cut without mutating shared handles.
- **Acceptance criteria:** Per-instance slot clones survive glTF respawns and undo/redo.

<a id="f-010"></a>
### F-010 — Depth, semantic-ID passes & local cel compositor
- **Goal:** Capture metric depth and semantic-ID passes alongside PBR and compose the three images in the local capture module.
- **Acceptance criteria:** Cel-shaded output matches Ragatta's `CelOutline` pass at multiple resolutions.

---

<a id="m-006"></a>
## M-006: Packaging, Repo Split & Distribution

<a id="f-011"></a>
### F-011 — Standalone repo & CI `.jdext` builds
- **Goal:** Host `il-teatrino` in its own repository with automated GitHub Actions builds producing signed `.jdext` bundles for Linux, macOS, and Windows per Jackdaw SDK ABI.
- **Acceptance criteria:** `jd extension install https://.../il-teatrino-<ver>-<target>.jdext` succeeds cleanly.

<a id="f-012"></a>
### F-012 — Dock window & `jd mcp` `ParamSpec` polish
- **Goal:** Add cut list selector, frame scrubber, pose sliders, and full `ParamSpec` metadata on all `il_teatrino.*` operators so `describe_operator` is self-documenting for AI agents.
- **Acceptance criteria:** Every `il_teatrino.*` operator reports typed `params` in `jd mcp` `list_operators`/`describe_operator`.

## M-007 — Performance baseline

### F-014 — Performance baseline

Measure 1/10/25/50/100 actors in isolated Jackdaw and preserve the baseline bundle and raw timings.

## M-008 — Asset compression

### F-015 — Asset compression

Verify archive hashes, preserve skinning, reduce disk and loading costs and reproduce cached conversion.

## M-009 — Automatic LOD

### F-016 — Automatic LOD

Switch four presets with hysteresis, prefetch, stable pose and deterministic capture selection.

## M-010 — Animation optimization

### F-017 — Animation optimization

Share graphs, support layered absolute-time playback and verify FK after reduction.

## M-011 — Skeleton-aware fitting

<a id="f-018"></a>
### F-018 — Skeleton-aware fitting

Detect anatomy, scale travel, validate contacts and preserve native controls.

## M-012 — Materials and facial direction

<a id="f-019"></a>
### F-019 — Materials and facial direction

Preserve texture semantics and expose named morph, gaze and blink controls.

## M-013 — Resources and crowds

<a id="f-020"></a>
### F-020 — Resources and crowds

Bound resource ownership, vary crowds deterministically and test repeated unloads.

## M-014 — Editor and evidence

<a id="f-021"></a>
### F-021 — Editor and evidence

Verify undoable controls, real editor comparisons, MP4s and a signed extension.

---

## M-031 — Distribution & Documentation Improvements

### F-027 — CI/CD Extension Build Pipeline

**Goal:** Automate the build and distribution of pre-compiled `.jdext` extension bundles so users don't need to compile from source.
- **Acceptance criteria:** `jd extension install https://github.com/Israel-Laguan/il_teatrino/releases/download/v1.0.0/il-teatrino-1.0.0-<target>.jdext` succeeds on Linux, macOS, and Windows; release-relevant source changes on `main` trigger validation, platform builds, automatic version tagging, and publication.

### F-028 — Platform-Specific Installation Documentation

**Goal:** Provide clear, platform-specific guides so users can install Il Teatrino regardless of their OS or experience level.
- **Acceptance criteria:** Separate guides for Windows, macOS, and Linux with prerequisites, troubleshooting, and ABI compatibility notes; all installation paths (pre-built and source) are documented.

### F-029 — Release Automation & User Onboarding

**Goal:** Automate releases and improve onboarding with visual aids and compatibility information.
- **Acceptance criteria:** GitHub Releases are created automatically from CI; a "Getting Started" guide with visual aids exists; compatibility matrix is maintained and accurate.

## Cuts, takes and Jackdaw updates

Design, open decisions and spikes are in [cut and take findings](CUT_AND_TAKE_FINDINGS.md).

<a id="f-041"></a>
### F-041 — Cut settings and takes

- **Goal:** Store everything a cut changes on the cut, play the cast from one playhead, and keep each photographed attempt as a frozen take.
- **Acceptance criteria:** One actor holds different settings in two cuts through undo, save and restart; loading a take restores its settings; old scenes migrate without visible change.

<a id="f-042"></a>
### F-042 — Jackdaw updates

- **Goal:** Move to each new stable Jackdaw without losing scenes, and see breakage early.
- **Acceptance criteria:** Scenes from the previous version open with equal values, and their captures match or each difference is explained.

<a id="f-043"></a>
### F-043 — Compare and video

- **Goal:** Compare takes, find cuts by label and export cuts as frames for video.
- **Acceptance criteria:** Two takes can be compared and one chosen; a cut exports as a complete frame sequence.

---

<a id="v110-roadmap"></a>
## Silent acting 1.1.0 roadmap

Tasks are under M-015 to M-025 in [TASKS.md](TASKS.md). The current behavior is in the [silent acting guide](../docs/SILENT_ACTING.md).

**Objective:** Make il-teatrino capable of directing believable digital actors with anatomically convincing hands, reliable physical interaction, expressive facial animation and accessible cinematic authoring controls. Prioritize visible animation quality, anatomical correctness, deterministic behavior and artistic control.

#### Core Focus Areas

1. **Anatomically Correct Hands** — Reusable hand rig profile with measured anatomy, proper joint axes, and natural finger articulation
2. **Reliable Grasping** — Contact-aware system with geometric proxies, dimension-aware fingers, and stable two-handed interaction
3. **Facial Refinement** — Complete facial rig with channel diagnostics, alias handling, and visual polish
4. **Eye & Head Coordination** — Natural gaze behavior with convergence, independent controls, and coordinated movement
5. **Editor Integration** — Controls for face, eyes, hands and grips in a docked window. The cut timeline is in the Il Teatrino panel, see [Settings per cut](../docs/CUTS.md#in-the-panel)
6. **MCP Completeness** — Full operator coverage for all authoring functionality with undo/redo and serialization
7. **Cinematic Demonstrations** — 10 example scenes showcasing integrated body language, facial acting, and physical interaction

#### Validation Requirements

- **Visual acceptance:** Before-and-after gripping comparisons, hand anatomy sheets, gesture comparison sheets, thumb opposition demonstrations
- **Technical acceptance:** Contact diagnostics, wrist/elbow behavior, facial expression refinements, deterministic timeline replay
- **Editor acceptance:** All documented controls work as described, cross-references between guides are accurate
- **Evidence:** PNG comparison sheets and silent MP4 demonstrations with adequate camera framing
- **Critical:** Do not consider a grip successful simply because the wrist reaches the target — palm, thumb, fingers, wrist, elbow and prop must form a visually believable interaction

#### Execution Order

1. Audit current implementation and visual evidence
2. Diagnose existing two-handed grip failure
3. Implement anatomically correct hand controls
4. Improve arm IK and physical contact
5. Validate gripping through actual rendered close-ups
6. Complete remaining facial and gaze functionality
7. Complete editor and MCP integration
8. Verify serialization, undo, redo, and deterministic replay
9. Produce integrated cinematic demonstrations
10. Build, sign, install, and verify the extension

#### Engineering Requirements

- Follow existing Rust, Bevy, and Jackdaw architecture
- Keep generic rig logic separate from Rocketbox mappings
- Reuse existing pose, constraint, socket, timeline, and operator infrastructure
- Preserve mannequin and custom character functionality
- Preserve existing scene compatibility
- Avoid unrelated rewrites
- Preserve licenses and attribution
- Add meaningful automated tests
- Document limitations honestly
- Update tracker with progress

#### Explicitly Deferred (v1.1.0)

- Crowd optimization
- Crowd benchmarks
- Background-character evaluation frequency
- Large-population memory optimization
- Audio playback, analysis, recognition
- Speech recognition, text-to-speech
- Forced alignment
- Cloud services
- New character acquisition
- Unrelated rendering changes
- Ragatta modifications

## Mannequin quality

<a id="f-044"></a>
### F-044 — Generated mannequin shapes

- **Goal:** Make the generated bodies, faces and hair hold up in close shots.
- **Current state:** Eyes and mouths are stacked rounded forms that read as overlays up close. Hair is a set of rounded volumes. Limb joins pinch, and the arms are separate capped lofts. Face pieces use fixed head-local sizes, so larger head shapes can open gaps.
- **Acceptance criteria:** Front, three-quarter and profile renders at close range pass a person's review for every expression and supported head shape. The asset contract checker only covers structure and names, so passing it is not enough.

## Model tools

<a id="f-022"></a>
### F-022 — Shared model inspection and CLI

Extract a read-only Rust library that can run without Bevy or Jackdaw. Provide a local [inspect command](../tools/inspect/main.rs) with human-readable and JSON reports. Distinguish metadata claims from verified capabilities. Report unsupported and unknown cases with reasons, including missing external resources. Done in PR-007, see [Model tools](../docs/MODEL_TOOLS.md#inspect).

<a id="f-023"></a>
### F-023 — Jackdaw inspection and MCP

Show the selected actor's capabilities, missing controls and suggested fixes in Il Teatrino. Expose the same report to MCP. File and editor reports should agree on shared facts and identify anything that needs a loaded scene to verify. Done in PR-007, and [checked in the live editor](../docs/VERIFICATION.md#model-report) with T-115.

<a id="f-024"></a>
### F-024 — Local canonicalization

Provide a local command for mapping supported skinned humanoids to the [v1 contract](../docs/CANONICAL_SKELETON_V1.md). Allow explicit mapping corrections. Preserve the source and validate the exported rig, skinning, animations and facial controls. Report incompatible or unrigged inputs before writing a file. Done in PR-007, see [Model tools](../docs/MODEL_TOOLS.md#canonicalize). Files from Mixamo and VRM exporters are untested, see T-117.

<a id="f-025"></a>
### F-025 — Local optimization

Optimize an existing model independently of canonicalization. Report changes in geometry, textures and file size for each profile. Preserve rig compatibility, materials, animations and morph targets, and disclose any lossy changes before export. Done in PR-007, see [Model tools](../docs/MODEL_TOOLS.md#optimize). A person still has to review the look of `--simplify` under T-116.

<a id="f-026"></a>
### F-026 — Browser application

After the local workflow is proven, let users inspect, preview, adjust mappings and export models in a browser. Keep model data on the device. Reuse the local contracts and verify results against the same fixtures. Done in PR-008, see [Model tools](../docs/MODEL_TOOLS.md#in-a-browser). The page is not hosted yet.
