# il-teatrino Tasks

> **Note:** PR groupings are tracked in [tracker/prs/](prs/). See the PR files for detailed file breakdowns.

## v1.0.0 Tasks

### M-001: Transactional Preview & Capture
> PR-003 merged as [#9](https://github.com/Israel-Laguan/il_teatrino/pull/9). These open tasks are assigned to PR-004.

- [ ] **T-001** `[F-001]` [Files: 6] [PR-004] Bind preview writes to stable scene node IDs on an isolated preview layer
- [ ] **T-002** `[F-001]` [Files: 5] [PR-004] Invalidate and rebind pose/clip/material state on glTF respawn
- [ ] **T-003** `[F-002]` [Files: 7] [PR-004] Expose observable GPU/asset readiness for `cut.capture` (replace fixed tick wait)
- [x] **T-004** `[F-002]` [Files: 8] [PR-004] Couple PNG readback + `.png.sample.json` (planned as `.png.provenance.json`, with asset digests & renderer settings) to one immutable sample
- [ ] **T-005** `[F-002]` [Files: 5] [PR-004] Add save/reopen, undo/redo, and cold-vs-warm capture tests across all 4 Matrix cuts [PR-006: only cold capture is open, see [Verification](../docs/VERIFICATION.md#determinism)]

### M-002: Canonical Rigs & Constraints
- [ ] **T-006** `[F-003]` [Files: 6] [PR-004] Cache per-root joint entity indices instead of walking descendants every update
- [ ] **T-007** `[F-003]` [Files: 7] [PR-004] Support absolute quaternion + hip-unit canonical playback alongside legacy deltas
- [ ] **T-008** `[F-003]` [Files: 5] [PR-004] Surface unmapped joints and FK coverage diagnostics in the dock panel
- [ ] **T-009** `[F-004]` [Files: 7] [PR-004] Implement socket constraints (fixes floating gun proxy in `AGENT-3SHOT`)
- [ ] **T-010** `[F-004]` [Files: 9] [PR-004] Implement `LookAt`, `AimAt`, and contact residual evaluation in dependency order
- [x] **T-023** `[F-013]` Define `extras.il_teatrino` v1 JSON contract (`canonical_humanoid` base skeleton + `garment` / `prop` tags) and Blender export convention
- [x] **T-024** `[F-013]` Add `GltfExtras`/`GltfSceneExtras` detector in `il-teatrino` that tags spawned actors (`CanonicalHumanoidActor`) while leaving untagged glTFs on the standard path
- [x] **T-025** `[F-013]` Build one reference `il_teatrino_humanoid_v1.glb` base skeleton + 2 swappable skinned garment slots and test live slot/mesh/pose swapping in Jackdaw
- [x] **T-026** `[F-013]` Expose slot picker & proportion controls in the `"Il Teatrino"` dock window only when a `CanonicalHumanoidActor` is selected

### M-003: Shared `core` Cut Evaluation
> PR-003 delivered the local evaluator and adapter. Editor integration and parity are assigned to PR-004.

- [ ] **T-011** `[F-005]` [Files: 5] [PR-004] Replace sampled tracks with a single cast + sparse per-cut overrides evaluated via `il_teatrino_core::state_at`
- [ ] **T-012** `[F-006]` [Files: 5] [PR-004] Compute vertical FOV from `focal_length_mm` + `sensor_height_mm` and support roll/follow/shake
- [ ] **T-013** `[F-005]` [Files: 3] [PR-004] Support keyed lights and seeded pose variations per cut
- [ ] **T-014** `[F-005]` [Files: 4] [PR-004] Validate intermediate frame parity across all 12 Matrix cuts [PR-006: compared, manual review open]

### M-004: Crowd Scale & Performance
- [x] **T-015** `[F-007]` [Files: 6] [PR-006] Share immutable animation graphs and material variants across crowd actors
- [x] **T-016** `[F-008]` [Files: 5] [PR-006] Update only dirty poses and release inactive/off-screen rigs
- [x] **T-017** `[F-008]` [Files: 4] [PR-006] Benchmark p50/p95 frame time, VRAM, load time, and draw calls at 92 and 336 visible roots

### M-005: Appearance & Cel Parity
- [x] **T-018** `[F-009]` [Files: 4] [PR-005] Generalize material slot cloning and texture replacement beyond clothing/facade
- [x] **T-019** `[F-010]` [Files: 6] [PR-005] Add depth and semantic-ID offscreen capture passes with local cel compositing [PR-006: Ragatta comparison awaits manual review]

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
- [ ] **T-033** `[F-020]` [Files: 4] [PR-008] Bound resource ownership, vary crowds deterministically and test repeated unloads.

### M-014: Editor and evidence
- [x] **T-034** `[F-021]` [Files: 5] Verify undoable controls, real editor comparisons, MP4s and a signed extension.

### 0.5.0 follow-up
- [ ] **T-035** [F-020] [Files: 3] [PR-008] Profile 25/50-actor mixed-tier tail latency and RSS retention over 20+ unloads.
- [ ] **T-036** [F-018] [Files: 4] [PR-008] Measure stride sliding, interpolated FK, seated surface contact and hand residuals across the complete catalog.
- [ ] **T-037** [F-019] [Files: 3] [PR-008] Validate transparency, full-only expressions, tint resets and eye direction across all native heads.
- [ ] **T-038** [F-021] [Files: 5] [PR-008] Verify save/reopen parity across operators and per-character memory diagnostics.

### M-026: Shared model inspection
- [ ] **T-039** [F-022] [Files: 5] [PR-007] Extract shared Rust metadata and inspection rules. Preserve scene and node precedence, including the billboard case.
- [ ] **T-040** [F-022] [Files: 6] [PR-007] Inventory skins, joints, primitives, materials, textures, animations and morph targets. Report evidence for posing, facial controls, visemes, fingers, sockets and garments.
- [ ] **T-041** [F-022] [Files: 4] [PR-007] Add local `inspect` text and JSON output for GLB and glTF. Test both shipped rigs, missing resources, invalid tags and unrigged inputs in CI.

### M-027: Jackdaw inspection
- [ ] **T-042** [F-023] [Files: 5] [PR-007] Connect loaded rig bindings to the shared report and show selection-specific diagnostics in the panel. Refresh after model replacement.
- [ ] **T-043** [F-023] [Files: 4] [PR-007] Expose `il_teatrino.model.inspect`, `il_teatrino.model.capabilities` and `il_teatrino.model.validate` through MCP. Verify CLI and editor parity.

### M-028: Local canonicalization
- [ ] **T-044** [F-024] [Files: 6] [PR-007] Generalize the [reference importers](../tools/canonicalize/) into a local `canonicalize` command. Detect supported rigs, allow mapping overrides and flag ambiguous joints.
- [ ] **T-045** [F-024] [Files: 5] [PR-007] Normalize coordinates and bind transforms, map the 17 controls, retain native joints and write supported sockets and metadata to a separate output.
- [ ] **T-046** [F-024] [Files: 5] [PR-007] Inspect and load exports in regression tests. Check all skins and primitives, inverse binds, five editor poses, finger motion, facial targets and animation playback.

### M-029: Local optimization
- [ ] **T-047** [F-025] [Files: 5] [PR-007] Build a standalone `optimize` command using the [Rocketbox packer](../tools/optimize/) as a reference. Define lossless, background, midground and cinematic profiles.
- [ ] **T-048** [F-025] [Files: 4] [PR-007] Compare input and output reports, texture semantics, geometry budgets and animation fidelity in CI. Exercise original and canonicalized models.

### M-030: Browser application
- [ ] **T-049** [F-026] [Files: 4] [PR-008] Benchmark TypeScript and shared Rust/WASM processing in a Web Worker. Compare memory, runtime and output fidelity with local tools.
- [ ] **T-050** [F-026] [Files: 2] [PR-008] Add local file selection, 3D preview, mapping corrections, before-and-after reports and downloads. Verify conversion works without uploading assets.

### M-031: Distribution & Documentation Improvements
> **PR Groupings:** See [PR-001](prs/PR-001.md) (merged) and [PR-002](prs/PR-002.md) (merged; T-058 and T-083 continue in PR-004)

- [x] **T-051** [F-027] [Files: 13] [PR-001] Add `release.yml` GitHub Actions workflow + platform-specific build scripts for Linux, macOS, and Windows
- [x] **T-052** [F-027] [Files: 8] [PR-001] Create and publish GitHub Release with CI-generated bundles, checksums, changelog-derived notes, and metadata
- [x] **T-053** [F-027] [Files: 3] [PR-001] Update README: new installation section, pre-built vs source paths, quick start guide
- [x] **T-054** [F-028] [Files: 9] [PR-001] Add platform-specific installation guides: Windows guide, macOS guide, Linux guide, each with prerequisites, steps, and verification
- [x] **T-055** [F-028] [Files: 10] [PR-002] Create troubleshooting FAQ: ABI mismatch guide, missing dependencies, publisher keys, common errors, Windows-specific issues, macOS-specific issues
- [x] **T-056** [F-028] [Files: 3] [PR-002] Document ABI version requirement: compatibility table, version pinning, Jackdaw/Bevy matrix
- [x] **T-057** [F-029] [Files: 5] [PR-002] Complete release preparation helpers around the main-branch release workflow: changelog draft and version bump scripts
- [x] **T-058** [F-029] [Files: 6] [PR-004] Validate and update the getting-started, cut, character, capture, MCP and best-practices guides against completed workflows
- [x] **T-059** [F-029] [Files: 5] [PR-002] Create compatibility matrix: Jackdaw versions, Bevy versions, Il Teatrino versions, cross-reference table, upgrade path guide
- [ ] **T-083** [F-027] [PR-004] Record Linux v1.0.0 release verification. Isolated-profile CLI verification passed; live editor loading is deferred to T-084. Windows and macOS runner verification is not required for now. [PR-006: live loading verified, hosted release check deferred]
- [ ] **T-084** [F-029] Follow up with a live Linux Jackdaw walkthrough covering extension loading, cut and character tutorials, glTF respawn, `.bsn` save/reopen, undo/redo, and cold-vs-warm rendered capture. [PR-006: walkthrough passes, cold capture is open under T-005]

---

## v1.1.0 Tasks — Hands, Prop Contact and Silent Acting

> **Source:** Extracted from `tracker/SILENT_ACTING_0.7.0.md` (now deleted). See [docs/SILENT_ACTING.md#v110-roadmap](../docs/SILENT_ACTING.md#v110-roadmap) for full roadmap.
> **PR Groupings:** See [PR-009](prs/PR-009.md) through [PR-013](prs/PR-013.md)

### M-015: Rig discovery, expressions
- [ ] **T-060** [F-033] [Files: 8] [PR-011] Implement reusable facial rig profile with channel diagnostics, detailed capability inspection, missing-channel diagnostics
- [ ] **T-061** [F-033] [Files: 4] [PR-011] Add comprehensive alias handling across ARKit, FACS, SRanipal, and Headbox
- [ ] **T-062** [F-033] [Files: 6] [PR-011] Fix visual issues: floating teeth, lip penetration, excessive jaw opening, incorrect tongue positioning, mouth asymmetry, eyelid clipping

### M-019: Eyes and hand foundations
- [ ] **T-063** [F-030] [Files: 5] [PR-009] Diagnose existing two-handed grip failures: inspect geometry, skeleton, bind poses, skin weights, rendered frames
- [ ] **T-064** [F-030] [Files: 8] [PR-009] Develop reusable hand rig profile: measure wrist position, palm center, palm normal, dimensions, knuckle positions, finger lengths
- [ ] **T-065** [F-030] [Files: 7] [PR-009] Implement MCP/PIP/DIP finger articulation and thumb opposition with anatomically plausible joint limits
- [ ] **T-066** [F-030] [Files: 5] [PR-009] Implement wrist controls: flexion, extension, radial and ulnar deviation, pronation/supination
- [ ] **T-067** [F-031] [Files: 5] [PR-009] Implement anatomically plausible arm IK with configurable elbow bend planes and shoulder-aware reaching
- [ ] **T-074** [F-035] [Files: 5] [PR-012] Implement independent left/right eye controls with convergence and configurable rotation limits
- [ ] **T-075** [F-035] [Files: 6] [PR-012] Add gaze targeting: actor's eyes, held object, world-space target, camera-directed
- [ ] **T-076** [F-035] [Files: 5] [PR-012] Implement coordinated neck and head movement with eye movement precedence

### M-020: Natural hand gestures
- [ ] **T-072** [F-034] [Files: 6] [PR-011] Implement gesture library with 12+ presets: relaxed, open palm, fist, pointing, pinching, thumbs up, victory, conversational, presenting, cylindrical grip, precision grip, phone grip, writing grip
- [ ] **T-073** [F-034] [Files: 4] [PR-011] Add continuous intensity, gesture blending, individual finger corrections, mirroring, smooth transitions, keyframed timing

### M-021: Grip contacts and prop interaction
- [ ] **T-068** [F-031] [Files: 8] [PR-010] Build contact-aware grasping system with geometric proxies: boxes, cylinders, capsules, spheres, compound shapes
- [ ] **T-069** [F-031] [Files: 7] [PR-010] Implement 10-step grasping sequence: approach, orient palm, position wrist, prepare fingers, establish thumb opposition, close fingers, stabilize, maintain contact, open fingers, release
- [ ] **T-070** [F-032] [Files: 10] [PR-010] Implement one-handed and two-handed grip systems with independent grip strength and different grip points on same object
- [ ] **T-071** [F-032] [Files: 10] [PR-010] Add prop interaction: hand-driven props, world-driven props, pick up, hold, reposition, release, handoff

### M-023: Timeline, editor and MCP
- [ ] **T-077** [F-037] [Files: 8] [PR-012] Organize editor UI into collapsible sections: Face, Eyes and Gaze, Hands, Grips, Performance Timeline
- [ ] **T-078** [F-037] [Files: 8] [PR-012] Add comprehensive controls: expression presets, sliders, gaze picker, gesture presets, grip controls, timeline controls
- [ ] **T-079** [F-038] [Files: 8] [PR-013] Expose equivalent MCP operators for all authoring functionality: facial inspection, hand inspection, grip profile inspection, contact diagnostics, regional resets, expression blending, gesture selection, individual finger articulation, grip assignment, grip release, gaze target assignment, timeline editing, performance import/export/copy
- [ ] **T-080** [F-038] [Files: 7] [PR-013] Ensure all authored edits are undoable, redoable, serializable, compatible with existing scenes, independent between actors, stable after asset reload, stable across LOD changes, deterministic during rendering

### M-025: Extended shapes, evidence and benchmarks
- [ ] **T-081** [F-039] [Files: 5] [PR-013] Create 10 cinematic demonstration scenes combining body language, facial acting, eye contact, hand gestures, and physical interaction
- [ ] **T-082** [F-040] [Files: 5] [PR-013] Generate rendered evidence: PNG comparison sheets and silent MP4 demonstrations with adequate camera framing

### Silent acting 1.0.0 status
- [x] 67-channel silent performance, 20 emotions and timed cues rendered on both Adult 01 rigs
- [x] 175-target live binding, repeated seek, history, saved text and extended activation checks
- [x] Signed isolated installation, 15 Rust tests, five Python tests and four whole-editor crowd samples
- [ ] Calibrate grip contact and thumb opposition against actual skin surfaces and expose residuals
- [ ] Finish regional slider UI, capability diagnostics, head coordination, alias coverage and cold reopen checks
- [ ] Isolate facial and hand costs, share compiled profiles and verify crowd throttling
