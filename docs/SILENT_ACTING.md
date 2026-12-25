# Silent acting

Select an actor that is in the current cut. The **Performance** buttons key the current frame, and **Clear tracks** removes the actor's score. Use the Inspector performance field or MCP for precise edits.

The scenes and helper scripts in the examples belong to an [external workspace](../tools/README.md#external-workspace). Planned work is in the [1.1.0 roadmap](../tracker/FEATURES.md#v110-roadmap).

## Authoring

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
- Grip JSON uses path, position in actor metres, rotation in XYZ degrees, half extents, and L or R prop-local points. Default driver is actor. L or R attaches the prop to that wrist and targets the other hand. gripL and gripR control reach and curl. The points lie in the middle of the handle. A hand with at least two mapped fingers besides the thumb is measured, so its palm rests on the surface and its fingers and thumb close until they touch the box of the half extents. With the default driver, two hands with all five digits grip a bar along Z palm first if it is thin enough to wrap: the bar crosses the palm and leaves between thumb and index finger, the thumb presses from the other side, and the fingers close until the skin touches. See tools/experiments/silent_lab.py for the reference poses. Hand drivers stay attached when curl is released.

## Limitations

Grip fitting uses analytical two-bone reach and treats the prop as one box. Only a bar in two hands is fitted to the skin. Thumbs can sink into props that are wide for the hand, and two hands close together can touch. A hand without finger joints rests on the prop with straight fingers. The forearm takes half of the twist, and less beyond 120°. If a grip needs more than a wrist can do, the panel and the provenance file name the angle. The hand stays on the prop. An `elbow.L` or `elbow.R` target in `contact.set` can lower the twist, but bends the wrist further sideways. [Measured results](VERIFICATION.md#hands) show both. Props in actor mode follow root motion. Unreachable points clamp to available reach. There is no object handoff simulation. Gaze limits are fixed and head motion still uses pose controls. UI buttons cover common actions only. Numeric tracks, detailed grips and combined expressions use JSON or MCP. Repeated presets are independent tracks. Use explicit zero keys to clear previous contributions. The new path requires IlTeatrinoCharacter and a cut track. Existing legacy CMU scenes retain their original path. The shipped mannequin has no finger joints and no clip, and a grip needs a clip in the model file. [canonicalize](MODEL_TOOLS.md#canonicalize) adds one, but refuses models that are already tagged, like the mannequin. Export it from Blender with any clip and with [Custom Properties](CANONICAL_SKELETON_V1.md#blender-io_scene_gltf2-export-rules) on, or it loses its tag.
