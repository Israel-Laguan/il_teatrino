# il-teatrino Features

> **Ownership boundary:**
> - **Jackdaw** owns: scene hierarchy, selection, transform/light inspectors, `GltfSource`, `.bsn` storage, `component.set`, `history.undo`/`redo`, `jd mcp`, dock windows.
> - **il-teatrino** owns: reflected cut/pose/actor/track components, scoped operators, preview isolation, readiness checks, offscreen capture + provenance, dock UI.
> - **core** owns: authoritative `state_at` evaluation, `RigProfile` / canonical pose math, and `LookAt`/`AimAt`/socket/IK math. It was ported from Ragatta and remains Bevy-free.
> - **Ragatta capture** provides the reference cel compositor.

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
### F-010 — Depth, semantic-ID passes & shared cel compositor
- **Goal:** Capture metric depth and semantic-ID passes alongside PBR and feed them into Ragatta's cel compositor.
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

## Historical silent acting validation (pre-release 0.6.0)

[Historical implementation notes and evidence](../docs/SILENT_ACTING.md)

- [x] 67-channel silent performance, 20 emotions and timed cues rendered on both Adult 01 rigs
- [x] 175-target live binding, repeated seek, history, saved text and extended activation checks
- [x] Signed isolated installation, 15 Rust tests, five Python tests and four whole-editor crowd samples

## Silent acting 1.1.0 roadmap

- [ ] M-015–018 Rig discovery, expressions, silent mouth cues
- [ ] M-019–021 Eyes, hands and grip contacts
- [ ] M-022–023 Timeline, editor and MCP
- [ ] M-024–025 Extended shapes, evidence and benchmarks

- [ ] Calibrate grip contact and thumb opposition against actual skin surfaces and expose residuals
- [ ] Finish regional slider UI, capability diagnostics, head coordination, alias coverage and cold reopen checks
- [ ] Isolate facial and hand costs, share compiled profiles and verify crowd throttling

## Model tools

<a id="f-022"></a>
### F-022 — Shared model inspection and CLI

Extract a read-only Rust library that can run without Bevy or Jackdaw. Extend the [inspection example](../examples/inspect_model.rs) into a local command with human-readable and JSON reports. Distinguish metadata claims from verified capabilities. Report unsupported and unknown cases with reasons, including missing external resources.

<a id="f-023"></a>
### F-023 — Jackdaw inspection and MCP

Show the selected actor's capabilities, missing controls and suggested fixes in Il Teatrino. Expose the same report to MCP. File and editor reports should agree on shared facts and identify anything that needs a loaded scene to verify.

<a id="f-024"></a>
### F-024 — Local canonicalization

Provide a local command for mapping supported skinned humanoids to the [v1 contract](../docs/CANONICAL_SKELETON_V1.md). Allow explicit mapping corrections. Preserve the source and validate the exported rig, skinning, animations and facial controls. Report incompatible or unrigged inputs before writing a file.

<a id="f-025"></a>
### F-025 — Local optimization

Optimize an existing model independently of canonicalization. Report changes in geometry, textures and file size for each profile. Preserve rig compatibility, materials, animations and morph targets, and disclose any lossy changes before export.

<a id="f-026"></a>
### F-026 — Browser application

After the local workflow is proven, let users inspect, preview, adjust mappings and export models in a browser. Keep model data on the device. Reuse the local contracts and verify results against the same fixtures.
