# Silent acting

> Development record: the demo project, assets, isolated environment and evidence paths below are not included in this repository. See the [README](../README.md#install-and-load-in-jackdaw) for current installation instructions.

## Historical pre-release 0.6.0 validation

> The first public release is now targeted as v1.0.0. The measurements below used a pre-release 0.6.0 build and are historical development evidence, not verification of the v1.0.0 release artifacts.

Open scenes/rocketbox/lab/acting0mid.bsn in the demo project and apply acting0mid. Select Actor0. The Performance buttons key the current frame. Clear tracks removes the actor's score. Use the Inspector performance field or MCP for precise edits. The two Full scenes are acting0full and acting1full. The hold_baton and hold_phone scenes use actor-relative grip points. The acting_wave, acting_walk and acting_cmu scenes combine hand and mouth animation with body clips.

### Authoring

The optional performance string on IlTeatrinoCharacter stores version 1 or 2 JSON. Empty preserves existing controls. Bindings, cached joint rotations and evaluated weights stay outside the document. The performance belongs to the actor's cut track. Copy between compatible named actors with performance.copy using source and entity. Inspect the destination first. Unsupported names have no effect. Existing pose offsets are applied last.

Version 2 supports grips with a project-relative GLB or glTF path such as `props/mug.glb`. Playback reads version 1 and unversioned scores, normalizing redundant slashes and `.` segments in grip paths in memory. Loading, editing, copying or exporting a score with a grip writes version 2. Keep the original score for older builds because they reject version 2. Scores without grips retain their version.

Copy and export validate the score. Capture waits for a stored performance to bind to the rig and times out if it cannot bind.

Run from matrix-lab after sourcing env.sh with the scene open.

```bash
python3 mcp.py call_operator '{"id":"il_teatrino.face.inspect","history":false,"params":{"entity":"Actor0","path":"/tmp/actor.json"}}'
python3 mcp.py call_operator '{"id":"il_teatrino.performance.set_keyframe","history":true,"params":{"entity":"Actor0","channel":"BrowOuterUpLeft","frame":48.0,"weight":0.8}}'
python3 mcp.py call_operator '{"id":"il_teatrino.hand.gesture","history":true,"params":{"entity":"Actor0","side":"right","gesture":"point","weight":0.9}}'
python3 mcp.py call_operator '{"id":"il_teatrino.performance.export","history":false,"params":{"entity":"Actor0","path":"/tmp/acting.json"}}'
```

Use performance.load with entity and json (string) to replace the score. Use performance.remove_keyframe with channel and frame or performance.reset for a complete reset. The face.set_expression, face.set_channel and face.set_viseme operators use preset, channel and viseme respectively, plus weight, at the cursor.

```json
{
  "version": 1,
  "durationSec": 4,
  "gaze": "camera",
  "tracks": {
    "happy": [[0,0],[30,0.7],[90,0]],
    "autoBlink": [[0,1]],
    "pointR": [[0,0],[24,1],[60,0]]
  },
  "visemes": [
    {"startSec":0.1,"endSec":0.22,"viseme":"PP","weight":0.9},
    {"startSec":0.22,"endSec":0.38,"viseme":"aa","weight":0.8}
  ]
}
```

Frames are zero based at 30 Hz, independent of clip phase. Keys must increase. Interpolation uses smoothstep and holds the first and last values outside the range. Add explicit zero keys for releases. Viseme intervals are non-overlapping seconds. Optional offsetSec shifts the speech, anticipation defaults to 40 ms, release is 45 ms and intensity scales cues. Future aligners can emit these cues. No audio is processed.

- Use a morph target's exact name or its channel alias. The actor's [rig bindings](CANONICAL_SKELETON_V1.md#optional-rig-bindings) specify which channels need full geometry and which shapes are mutually exclusive.
- Gaze accepts camera, a unique actor or prop name, or a world point in metres. gazeX and gazeY are signed normalized offsets. EyeBlinkLeft and EyeBlinkRight support winks. autoBlink and saccade use the character seed.
- Hand names use L or R suffixes with open, relaxed, fist, pinch, point, thumbUp, victory, talk and grip. Mapped finger joints and `hand.L` or `hand.R` accept signed Z rotation in radians up to one. For pose offsets in degrees, use `il_teatrino.hand.finger`.
- Grip JSON uses path, position in actor metres, rotation in XYZ degrees, half extents, and L or R prop-local points. Default driver is actor. L or R attaches the prop to that wrist and targets the other hand. gripL and gripR control reach and curl. See tools/experiments/silent_lab.py for the reference poses. Hand drivers stay attached when curl is released.

### Verification

Use the [isolated environment](../../matrix-lab/README.md). With 0.6.0 already installed, leave LAB_BUNDLE unset. Run from il-teatrino.

```bash
source ../matrix-lab/env.sh
cargo test --locked --lib --offline -j1
python3 -m unittest discover -s tools/verification -t . -p 'test_rocketbox*.py'
python3 -m tools.experiments.silent_lab
python3 -m tools.verification.silent_verify
```

The drivers use dedicated scene names and temporary Jackdaw projects. Results live in [silent](../../demo-project/renders/rocketbox/silent/). The original sheets and close-up videos were captured during development. The verification pass retests the final bundle, compares face weights at frame 38 after seeking to 98 and 0, checks undo, redo and saved BSN text, and captures extended shapes. This does not establish cold reopen parity. Crowd figures are single-process whole-editor samples, 30 warmup and 120 sampled updates per population. Animation wall time includes concurrent work. GTT is shared GPU residency. No isolated face or grip GPU timings are available.

### Limitations

Grip fitting uses analytical two-bone reach, wrist anchors and approximate curl based on handle width. It does not resolve skinned surface collisions. Wrists and thumbs need tuning, especially on the phone. Props in actor mode follow root motion. Unreachable points clamp to available reach. There is no object handoff simulation. Gaze limits are fixed and head motion still uses pose controls. UI buttons cover common actions only. Numeric tracks, detailed grips and combined expressions use JSON or MCP. Repeated presets are independent tracks. Use explicit zero keys to clear previous contributions. The new path requires IlTeatrinoCharacter and a cut track. Existing legacy CMU scenes retain their original path. No new mannequin articulation is implied.

#### Final live run

Intel LNL Vulkan, isolated Jackdaw 0.20.2, 0.6.0 signed Linux bundle. The demo population alternates adult rigs with idle body clips, timed mouth cues, smile, gaze and hand tracks. Timings are milliseconds. Memory is MiB. Raw samples are in silent/verify/crowd*.json.

| Actors | Frame p50 | Frame p95 | Animation p50 | RSS | GTT |
|---:|---:|---:|---:|---:|---:|
|1|16.78|20.92|0.38|1201|1002|
|10|16.12|22.14|0.81|1058|745|
|25|20.61|27.37|1.42|1078|874|
|50|32.11|50.25|2.83|1125|876|

The 50-actor p95 exceeds the 30 Hz frame budget. This test does not establish consistent real-time playback for that population.

---

<a id="v110-roadmap"></a>

## v1.1.0 Roadmap — Hands, Prop Contact and Silent Acting

**Objective:** Make il-teatrino capable of directing believable digital actors with anatomically convincing hands, reliable physical interaction, expressive facial animation and accessible cinematic authoring controls. Prioritize visible animation quality, anatomical correctness, deterministic behavior and artistic control.

### Core Focus Areas

1. **Anatomically Correct Hands** — Reusable hand rig profile with measured anatomy, proper joint axes, and natural finger articulation
2. **Reliable Grasping** — Contact-aware system with geometric proxies, dimension-aware fingers, and stable two-handed interaction
3. **Facial Refinement** — Complete facial rig with channel diagnostics, alias handling, and visual polish
4. **Eye & Head Coordination** — Natural gaze behavior with convergence, independent controls, and coordinated movement
5. **Editor Integration** — Collapsible UI sections with comprehensive controls for face, eyes, hands, grips, and performance
6. **MCP Completeness** — Full operator coverage for all authoring functionality with undo/redo and serialization
7. **Cinematic Demonstrations** — 10 example scenes showcasing integrated body language, facial acting, and physical interaction

### Validation Requirements

- **Visual acceptance:** Before-and-after gripping comparisons, hand anatomy sheets, gesture comparison sheets, thumb opposition demonstrations
- **Technical acceptance:** Contact diagnostics, wrist/elbow behavior, facial expression refinements, deterministic timeline replay
- **Editor acceptance:** All documented controls work as described, cross-references between guides are accurate
- **Evidence:** PNG comparison sheets and silent MP4 demonstrations with adequate camera framing
- **Critical:** Do not consider a grip successful simply because the wrist reaches the target — palm, thumb, fingers, wrist, elbow and prop must form a visually believable interaction

### Execution Order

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

### Engineering Requirements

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

### Explicitly Deferred (v1.1.0)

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

### Task Tracking

See [TASKS.md](../tracker/TASKS.md) for v1.1.0 implementation tasks grouped into PRs:
- [PR-009](../tracker/prs/PR-009.md): Hand Rig & Diagnostics
- [PR-010](../tracker/prs/PR-010.md): Grasping & Interaction  
- [PR-011](../tracker/prs/PR-011.md): Facial & Eye Controls
- [PR-012](../tracker/prs/PR-012.md): Editor & MCP Integration
- [PR-013](../tracker/prs/PR-013.md): Demonstrations & Evidence

Target: v1.1.0, subject to concurrent development.
