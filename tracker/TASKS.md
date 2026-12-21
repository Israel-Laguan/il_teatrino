# il-teatrino Tasks

## M-001: Transactional Preview & Capture
- [ ] **T-001** `[F-001]` Bind preview writes to stable scene node IDs on an isolated preview layer
- [ ] **T-002** `[F-001]` Invalidate and rebind pose/clip/material state on glTF respawn
- [ ] **T-003** `[F-002]` Expose observable GPU/asset readiness for `cut.capture` (replace fixed tick wait)
- [ ] **T-004** `[F-002]` Couple PNG readback + `.png.provenance.json` (with asset digests & renderer settings) to one immutable sample
- [ ] **T-005** `[F-002]` Add save/reopen, undo/redo, and cold-vs-warm capture tests across all 4 Matrix cuts

## M-002: Canonical Rigs & Constraints
- [ ] **T-006** `[F-003]` Cache per-root joint entity indices instead of walking descendants every update
- [ ] **T-007** `[F-003]` Support absolute quaternion + hip-unit canonical playback alongside legacy deltas
- [ ] **T-008** `[F-003]` Surface unmapped joints and FK coverage diagnostics in the dock panel
- [ ] **T-009** `[F-004]` Implement socket constraints (fixes floating gun proxy in `AGENT-3SHOT`)
- [ ] **T-010** `[F-004]` Implement `LookAt`, `AimAt`, and contact residual evaluation in dependency order
- [x] **T-023** `[F-013]` Define `extras.il_teatrino` v1 JSON contract (`canonical_humanoid` base skeleton + `garment` / `prop` tags) and Blender export convention
- [x] **T-024** `[F-013]` Add `GltfExtras`/`GltfSceneExtras` detector in `il-teatrino` that tags spawned actors (`CanonicalHumanoidActor`) while leaving untagged glTFs on the standard path
- [x] **T-025** `[F-013]` Build one reference `il_teatrino_humanoid_v1.glb` base skeleton + 2 swappable skinned garment slots and test live slot/mesh/pose swapping in Jackdaw
- [x] **T-026** `[F-013]` Expose slot picker & proportion controls in the `"Il Teatrino"` dock window only when a `CanonicalHumanoidActor` is selected

## M-003: Shared `ragatta-core` Cut Evaluation
- [ ] **T-011** `[F-005]` Replace sampled tracks with a single cast + sparse per-cut overrides evaluated via `ragatta-core::state_at`
- [ ] **T-012** `[F-006]` Compute vertical FOV from `focal_length_mm` + `sensor_height_mm` and support roll/follow/shake
- [ ] **T-013** `[F-005]` Support keyed lights and seeded pose variations per cut
- [ ] **T-014** `[F-005]` Validate intermediate frame parity across all 12 Matrix cuts

## M-004: Crowd Scale & Performance
- [ ] **T-015** `[F-007]` Share immutable animation graphs and material variants across crowd actors
- [ ] **T-016** `[F-008]` Update only dirty poses and release inactive/off-screen rigs
- [ ] **T-017** `[F-008]` Benchmark p50/p95 frame time, VRAM, load time, and draw calls at 92 and 336 visible roots

## M-005: Appearance & Cel Parity
- [ ] **T-018** `[F-009]` Generalize material slot cloning and texture replacement beyond clothing/facade
- [ ] **T-019** `[F-010]` Add depth and semantic-ID offscreen capture passes wired to `ragatta-runtime` cel compositor

## M-006: Packaging, Repo Split & Distribution
- [ ] **T-020** `[F-011]` Split `il-teatrino` into its own repository with `ragatta-core`/`ragatta-capture` path/git deps
- [ ] **T-021** `[F-011]` Add GitHub Actions workflow to build, sign, and release `.jdext` bundles per target & Jackdaw ABI
- [ ] **T-022** `[F-012]` Add cut list selector, frame scrubber, pose sliders, and full `ParamSpec` metadata for `jd mcp`

## M-007 — Performance baseline

- [x] **T-027** `[F-014]` Measure 1/10/25/50/100 actors in isolated Jackdaw and preserve the baseline bundle and raw timings.

## M-008 — Asset compression

- [x] **T-028** `[F-015]` Verify archive hashes, preserve skinning, reduce disk and loading costs and reproduce cached conversion.

## M-009 — Automatic LOD

- [x] **T-029** `[F-016]` Switch four presets with hysteresis, prefetch, stable pose and deterministic capture selection.

## M-010 — Animation optimization

- [x] **T-030** `[F-017]` Share graphs, support layered absolute-time playback and verify FK after reduction.

## M-011 — Skeleton-aware fitting

- [ ] **T-031** `[F-018]` Detect anatomy, scale travel, validate contacts and preserve native controls.

## M-012 — Materials and facial direction

- [ ] **T-032** `[F-019]` Preserve texture semantics and expose named morph, gaze and blink controls.

## M-013 — Resources and crowds

- [ ] **T-033** `[F-020]` Bound resource ownership, vary crowds deterministically and test repeated unloads.

## M-014 — Editor and evidence

- [x] **T-034** `[F-021]` Verify undoable controls, real editor comparisons, MP4s and a signed extension.


### 0.5.0 follow-up
- [ ] **T-035** [F-020] Profile 25/50-actor mixed-tier tail latency and RSS retention over 20+ unloads.
- [ ] **T-036** [F-018] Measure stride sliding, interpolated FK, seated surface contact and hand residuals across the complete catalog.
- [ ] **T-037** [F-019] Validate transparency, full-only expressions, tint resets and eye direction across all native heads.
- [ ] **T-038** [F-021] Verify save/reopen parity across operators and per-character memory diagnostics.

## Silent acting 0.6.0 (in progress)

- [ ] M-015–018 Rig discovery, expressions, silent mouth cues
- [ ] M-019–021 Eyes, hands and grip contacts
- [ ] M-022–023 Timeline, editor and MCP
- [ ] M-024–025 Extended shapes, evidence and benchmarks

[0.6.0 implementation notes and evidence](../docs/SILENT_ACTING.md)

- [x] 67-channel silent performance, 20 emotions and timed cues rendered on both Adult 01 rigs
- [x] 175-target live binding, repeated seek, history, saved text and extended activation checks
- [x] Signed isolated installation, 15 Rust tests, five Python tests and four whole-editor crowd samples
- [ ] Calibrate grip contact and thumb opposition against actual skin surfaces and expose residuals
- [ ] Finish regional slider UI, capability diagnostics, head coordination, alias coverage and cold reopen checks
- [ ] Isolate facial and hand costs, share compiled profiles and verify crowd throttling

## M-026 — Shared model inspection

- [ ] **T-039** [F-022] Extract shared Rust metadata and inspection rules. Preserve scene and node precedence, including the billboard case.
- [ ] **T-040** [F-022] Inventory skins, joints, primitives, materials, textures, animations and morph targets. Report evidence for posing, facial controls, visemes, fingers, sockets and garments.
- [ ] **T-041** [F-022] Add local `inspect` text and JSON output for GLB and glTF. Test both shipped rigs, missing resources, invalid tags and unrigged inputs in CI.

## M-027 — Jackdaw inspection

- [ ] **T-042** [F-023] Connect loaded rig bindings to the shared report and show selection-specific diagnostics in the panel. Refresh after model replacement.
- [ ] **T-043** [F-023] Expose `il_teatrino.model.inspect`, `il_teatrino.model.capabilities` and `il_teatrino.model.validate` through MCP. Verify CLI and editor parity.

## M-028 — Local canonicalization

- [ ] **T-044** [F-024] Generalize the [reference importers](../tools/canonicalize/) into a local `canonicalize` command. Detect supported rigs, allow mapping overrides and flag ambiguous joints.
- [ ] **T-045** [F-024] Normalize coordinates and bind transforms, map the 17 controls, retain native joints and write supported sockets and metadata to a separate output.
- [ ] **T-046** [F-024] Inspect and load exports in regression tests. Check all skins and primitives, inverse binds, five editor poses, finger motion, facial targets and animation playback.

## M-029 — Local optimization

- [ ] **T-047** [F-025] Build a standalone `optimize` command using the [Rocketbox packer](../tools/optimize/) as a reference. Define lossless, background, midground and cinematic profiles.
- [ ] **T-048** [F-025] Compare input and output reports, texture semantics, geometry budgets and animation fidelity in CI. Exercise original and canonicalized models.

## M-030 — Browser application

- [ ] **T-049** [F-026] Benchmark TypeScript and shared Rust/WASM processing in a Web Worker. Compare memory, runtime and output fidelity with local tools.
- [ ] **T-050** [F-026] Add local file selection, 3D preview, mapping corrections, before-and-after reports and downloads. Verify conversion works without uploading assets.

## M-031 — Distribution & Documentation Improvements

> **PR Groupings:** See [PR-001](../prs/PR-001.md) (T-051-T-054, 34 files) and [PR-002](../prs/PR-002.md) (T-055-T-059, 36 files)

- [ ] **T-051** [F-027] [Files: 13] [PR-001] Add `release.yml` GitHub Actions workflow + platform-specific build scripts for Linux, macOS, and Windows
- [ ] **T-052** [F-027] [Files: 9] [PR-001] Create and publish GitHub Release with v0.6.0 bundles: release notes, checksums, Linux bundle, Windows bundle, macOS bundle
- [ ] **T-053** [F-027] [Files: 3] [PR-001] Update README: new installation section, pre-built vs source paths, quick start guide
- [ ] **T-054** [F-028] [Files: 9] [PR-001] Add platform-specific installation guides: Windows guide, macOS guide, Linux guide, each with prerequisites, steps, and verification
- [ ] **T-055** [F-028] [Files: 10] [PR-002] Create troubleshooting FAQ: ABI mismatch guide, missing dependencies, publisher keys, common errors, Windows-specific issues, macOS-specific issues
- [ ] **T-056** [F-028] [Files: 3] [PR-002] Document ABI version requirement: compatibility table, version pinning, Jackdaw/Bevy matrix
- [ ] **T-057** [F-029] [Files: 5] [PR-002] Set up automated GitHub Releases: release workflow, tag trigger, artifact upload, changelog generator, version bump script
- [ ] **T-058** [F-029] [Files: 13] [PR-002] Add "Getting Started" guide: main guide, screenshots directory, animated GIFs, first cut tutorial, first character tutorial, capture example, MCP example, best practices
- [ ] **T-059** [F-029] [Files: 5] [PR-002] Create compatibility matrix: Jackdaw versions, Bevy versions, Il Teatrino versions, cross-reference table, upgrade path guide
