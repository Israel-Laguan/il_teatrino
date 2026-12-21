# il-teatrino Tracker Board

_Tracks features (`F-###`), tasks (`T-###`), and milestones (`M-###`) for the `il-teatrino` Jackdaw extension._
_See [FEATURES.md](FEATURES.md) for feature specs and [TASKS.md](TASKS.md) for implementation tasks._

## Milestones

- **M-001** Transactional Preview & Capture (preview isolation, observable readiness, atomic PNG + provenance)
- **M-002** Canonical Rigs & Constraints (`RigProfile`, canonical pose playback, sockets, `LookAt`/`AimAt`)
- **M-003** Shared `ragatta-core` Cut Evaluation (`state_at`, sparse cut overrides, optical lens, camera paths)
- **M-004** Crowd Scale & Performance (shared graphs/materials, dirty-only pose updates, LOD & benchmarks)
- **M-005** Appearance & Cel Parity (material slots, depth/semantic-ID passes, shared cel compositor)
- **M-006** Packaging, Repo Split & Distribution (standalone repo, multi-OS `.jdext` CI, dock UI & `ParamSpec` polish)
- **M-031** Distribution & Documentation Improvements (CI/CD build pipeline, platform guides, release automation)

## Rocketbox 0.5.0 — verified build and follow-up

- **M-007** F-014 / T-027 Performance baseline
- **M-008** F-015 / T-028 Asset compression
- **M-009** F-016 / T-029 Automatic LOD
- **M-010** F-017 / T-030 Animation optimization
- **M-011** F-018 / T-031 Skeleton-aware fitting
- **M-012** F-019 / T-032 Materials and facial direction
- **M-013** F-020 / T-033 Resources and crowds
- **M-014** F-021 / T-034 Editor and evidence

The signed build passed 13 Rust tests, five Python checks and 31 live preview bindings. Benchmarking is complete for paired idle crowds. Remaining validation includes the mixed-tier p95 regression, RSS growth, continuous contacts and full-catalog coverage. Only completed acceptance checks are marked in TASKS.

See [Rocketbox implementation and evidence](../docs/ROCKETBOX_PIPELINE.md). Related work includes M-001, M-002, M-004, M-005 and M-006.

## Backlog

### M-001: Transactional Preview & Capture
- **F-001** `feature` Isolated preview layer (keep `.bsn` clean on save while scrubbing cuts)
- **F-002** `feature` Observable asset/GPU readiness & atomic capture + provenance
- **T-001** `task` [M-001] Bind preview writes to stable scene node IDs on an isolated preview layer
- **T-002** `task` [M-001] Invalidate and rebind pose/clip/material state on glTF respawn
- **T-003** `task` [M-001] Expose observable GPU/asset readiness for `cut.capture` (replace fixed tick wait)
- **T-004** `task` [M-001] Couple PNG readback + `.png.provenance.json` (with asset digests & renderer settings) to one immutable sample
- **T-005** `task` [M-001] Add save/reopen, undo/redo, and cold-vs-warm capture tests across all 4 Matrix cuts

### M-002: Canonical Rigs & Constraints
- **F-003** `feature` Shared `RigProfile` / canonical pose playback & FK diagnostics
- **F-004** `feature` Sockets, `LookAt`, `AimAt`, and contact residual display
- **F-013** `feature` "Optimized for `il-teatrino`" base skeleton & glTF `extras` capability detection
- **T-006** `task` [M-002] Cache per-root joint entity indices instead of walking descendants every update
- **T-007** `task` [M-002] Support absolute quaternion + hip-unit canonical playback alongside legacy deltas
- **T-008** `task` [M-002] Surface unmapped joints and FK coverage diagnostics in the dock panel
- **T-009** `task` [M-002] Implement socket constraints (fixes floating gun proxy in `AGENT-3SHOT`)
- **T-010** `task` [M-002] Implement `LookAt`, `AimAt`, and contact residual evaluation in dependency order
- **T-023** `task` [M-002] Define `extras.il_teatrino` v1 JSON contract (`canonical_humanoid`, `garment`, `prop`) and Blender export convention
- **T-024** `task` [M-002] Add `GltfExtras`/`GltfSceneExtras` detector in `il-teatrino` tagging `CanonicalHumanoidActor` (untagged models unchanged)
- **T-025** `task` [M-002] Build reference `il_teatrino_humanoid_v1.glb` base skeleton + 2 swappable skinned garment slots and test live swapping
- **T-026** `task` [M-002] Expose slot picker & proportion controls in `"Il Teatrino"` dock window for `CanonicalHumanoidActor`

### M-003: Shared `ragatta-core` Cut Evaluation
- **F-005** `feature` Sparse per-cut overrides (placement, visibility, pose, lights) via `state_at`
- **F-006** `feature` Optical lens (focal length + sensor height) & full camera motion (roll, paths, follow, shake)
- **T-011** `task` [M-003] Replace sampled tracks with a single cast + sparse per-cut overrides evaluated via `ragatta-core::state_at`
- **T-012** `task` [M-003] Compute vertical FOV from `focal_length_mm` + `sensor_height_mm` and support roll/follow/shake
- **T-013** `task` [M-003] Support keyed lights and seeded pose variations per cut
- **T-014** `task` [M-003] Validate intermediate frame parity across all 12 Matrix cuts

### M-004: Crowd Scale & Performance
- **F-007** `feature` Shared animation graphs / material variants & dirty-only pose updates
- **F-008** `feature` Crowd LOD / inactive-rig release & frame-time/VRAM benchmarks
- **T-015** `task` [M-004] Share immutable animation graphs and material variants across crowd actors
- **T-016** `task` [M-004] Update only dirty poses and release inactive/off-screen rigs
- **T-017** `task` [M-004] Benchmark p50/p95 frame time, VRAM, load time, and draw calls at 92 and 336 visible roots

### M-005: Appearance & Cel Parity
- **F-009** `feature` Generalized material slots & texture replacement
- **F-010** `feature` Depth + semantic-ID passes and shared cel compositor
- **T-018** `task` [M-005] Generalize material slot cloning and texture replacement beyond clothing/facade
- **T-019** `task` [M-005] Add depth and semantic-ID offscreen capture passes wired to `ragatta-runtime` cel compositor

### M-006: Packaging, Repo Split & Distribution
- **F-011** `feature` Standalone repo & CI `.jdext` builds (Linux/macOS/Windows per Jackdaw ABI)
- **F-012** `feature` Dock window polish (cut selector, frame scrubber, pose sliders, `ParamSpec` metadata)
- **T-020** `task` [M-006] Split `il-teatrino` into its own repository with `ragatta-core`/`ragatta-capture` path/git deps
- **T-021** `task` [M-006] Add GitHub Actions workflow to build, sign, and release `.jdext` bundles per target & Jackdaw ABI
- **T-022** `task` [M-006] Add cut list selector, frame scrubber, pose sliders, and full `ParamSpec` metadata for `jd mcp`

## Blocked (3)

- **B-001** Cleric and Monk rigs (`input/quaternius-ubc/{Cleric,Monk}.glb`): `Foot.L`/`Foot.R` are root children rather than shin children (178.35° FK error); gated pending hierarchy-aware handling or rebake.
- **B-002** `input/quaternius-ubc/Mannequin.glb`: 14-byte HTTP 404 error body; needs valid source asset.
- **B-003** `IlTeatrinoCut` entities not persisted to `.bsn`: `create_from_camera` spawns entities without `Transform`, omitted from scene save. Authoring cuts as scene nodes is an unverified workaround. The generated `#Shot` node also lacks `Transform`. Check that edits survive a save and reopen before relying on it. Affects v0.6.0 + Jackdaw 0.20.2.

## Done (v0.1.0 – v0.3.1 Baseline)

- **D-001** `v0.1.0` Signed `.jdext` extension scaffold, `IlTeatrinoCut` component, `"Il Teatrino"` dock window, `jd mcp` operator discovery
- **D-002** `v0.2.0` Start/end keyframe cuts (`IlTeatrinoCut`), `N-1` frame interpolation, `create_from_camera`, `record_start`/`record_end`, `goto_start`/`mid`/`end`, `write_provenance`
- **D-003** `v0.3.0` Character-scoped posing, `RestBoneRotation` cache, `IlTeatrinoPose` undo/redo via `component.set`
- **D-004** `v0.3.1` Deterministic clip sampling, clothing material overrides, fixed-resolution offscreen PBR capture (`cut.capture`), Matrix 996-actor parity test (`MAE <= 0.0003/255`, 32/32 frames verified)
- **D-005** `v0.4.0` `F-013` (`T-023`–`T-026`): `extras.il_teatrino` v1 contract, `il_teatrino_humanoid_v1.glb` + 4 skinned garments + `prop_baton.glb`, auto-detection (`CanonicalHumanoidActor`), live IBM-validated garment rebinding, prop socket, proportions, and conditional dock UI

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

## Deferred to the new repository

- [ ] [0.7.0 silent acting follow-up](SILENT_ACTING_0.7.0.md) — Fix the two-handed grip first. Crowd optimization and audio remain deferred.

### M-031: Distribution & Documentation Improvements
- **F-027** `feature` CI/CD Extension Build Pipeline (automated `.jdext` builds on tag push)
- **F-028** `feature` Platform-Specific Installation Documentation (Windows/macOS/Linux guides, troubleshooting, ABI notes)
- **F-029** `feature` Release Automation & User Onboarding (automated GitHub Releases, visual guides, compatibility matrix)
- **PRs:** [PR-001](../prs/PR-001.md) (34 files: T-051-T-054), [PR-002](../prs/PR-002.md) (36 files: T-055-T-059)
- **T-051** `task` [M-031] [Files: 13] [PR-001] Add `release.yml` GitHub Actions workflow + platform-specific build scripts for Linux, macOS, and Windows
- **T-052** `task` [M-031] [Files: 9] [PR-001] Create and publish GitHub Release with v0.6.0 bundles: release notes, checksums, Linux bundle, Windows bundle, macOS bundle
- **T-053** `task` [M-031] [Files: 3] [PR-001] Update README: new installation section, pre-built vs source paths, quick start guide
- **T-054** `task` [M-031] [Files: 9] [PR-001] Add platform-specific installation guides: Windows guide, macOS guide, Linux guide, each with prerequisites, steps, and verification
- **T-055** `task` [M-031] [Files: 10] [PR-002] Create troubleshooting FAQ: ABI mismatch guide, missing dependencies, publisher keys, common errors, Windows-specific issues, macOS-specific issues
- **T-056** `task` [M-031] [Files: 3] [PR-002] Document ABI version requirement: compatibility table, version pinning, Jackdaw/Bevy matrix
- **T-057** `task` [M-031] [Files: 5] [PR-002] Set up automated GitHub Releases: release workflow, tag trigger, artifact upload, changelog generator, version bump script
- **T-058** `task` [M-031] [Files: 13] [PR-002] Add "Getting Started" guide: main guide, screenshots directory, animated GIFs, first cut tutorial, first character tutorial, capture example, MCP example, best practices
- **T-059** `task` [M-031] [Files: 5] [PR-002] Create compatibility matrix: Jackdaw versions, Bevy versions, Il Teatrino versions, cross-reference table, upgrade path guide

## Model tools roadmap

Build shared inspection first. Keep canonicalization and optimization independently runnable from a local checkout. The browser interface follows the local tools.

| Milestone | Feature | Open tasks |
| --- | --- | --- |
| M-026 | [F-022 — Shared model inspection and CLI](FEATURES.md#f-022--shared-model-inspection-and-cli) | [T-039–041](TASKS.md#m-026--shared-model-inspection) |
| M-027 | [F-023 — Jackdaw inspection and MCP](FEATURES.md#f-023--jackdaw-inspection-and-mcp) | [T-042–043](TASKS.md#m-027--jackdaw-inspection) |
| M-028 | [F-024 — Local canonicalization](FEATURES.md#f-024--local-canonicalization) | [T-044–046](TASKS.md#m-028--local-canonicalization) |
| M-029 | [F-025 — Local optimization](FEATURES.md#f-025--local-optimization) | [T-047–048](TASKS.md#m-029--local-optimization) |
| M-030 | [F-026 — Browser application](FEATURES.md#f-026--browser-application) | [T-049–050](TASKS.md#m-030--browser-application) |
| M-031 | [F-027 — CI/CD Extension Build Pipeline](FEATURES.md#f-027--cicd-extension-build-pipeline) | [T-051–053](TASKS.md#m-031--distribution--documentation-improvements) |
| M-031 | [F-028 — Platform-Specific Installation Documentation](FEATURES.md#f-028--platform-specific-installation-documentation) | [T-054–056](TASKS.md#m-031--distribution--documentation-improvements) |
| M-031 | [F-029 — Release Automation & User Onboarding](FEATURES.md#f-029--release-automation--user-onboarding) | [T-057–059](TASKS.md#m-031--distribution--documentation-improvements) |
