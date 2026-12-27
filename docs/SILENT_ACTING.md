# Silent acting

Open **Acting** from Jackdaw's Window menu, and dock it beside the viewport. It shows the selected actor at the playhead, in five cards:

| Card | What you can do |
| --- | --- |
| Actor | [Add an actor](#start-a-scene), choose its clip, and put it in the cut or take it out |
| Face | Key an expression or a speech shape. Move the sliders of every shape that this face has. It also lists what the face cannot play |
| Eyes and gaze | Choose what the actor looks at and how far the head turns. Move both eyes or one. Set how far they turn |
| Hands | Key a gesture for one hand or both. Bend single fingers and the wrist |
| Grips | Add a prop. Then pick it up, hold, move, release or hand it over |

Sliders of the actor save when you let them go. The other settings wait for their button. Each change is one undo step, and the same commands are in [MCP](MCP_TOOLS.md). If a command cannot be done, the window says why. In this window, everything changes only the [active cut](CUTS.md). Eye limits and the angles of fingers and wrist apply to that whole cut, and everything else to the current frame.

### Start a scene

1. Choose an **Avatar** and press **Add actor**. The list has every [tagged character](PROJECT_MODELS.md) of the project. The actor stands in a free place and breathes, if its family has a clip for that.
2. Make a cut with **Create Cut from Camera** in the Il Teatrino panel, and select the actor again.
3. Press **Put in this cut**. Until then, the actor stands still in every cut. With a cut on screen, **Add actor** does this for you. A model that you dragged in from Assets gets its settings here too.
4. Choose a **Clip** and press **Set clip**. The list has the clips of its family, or else the one in its own file.
5. Under **Grips**, choose a **Prop** and press **Add prop**. It lies in front of the actor. Go to a frame and press **Pick up**.

**Take out of this cut** hides the actor there and keeps what it does. The list has models with the tag of a prop, and other models up to 2 m without a skin. The shapes that the hands feel are boxes, one for each separate part of the model, or a single one if there are more than six. For a round prop, write its [shapes](#shapes) yourself.

An actor whose model has no clips, such as the mannequin, cannot hold a prop.

In the **Il Teatrino** panel, the buttons under **Quick keys at the playhead** key the current frame, and **Clear tracks** there removes the actor's score. **Open Acting** opens the window with everything else. Use the Inspector performance field or MCP for precise edits.

Ten [example scenes](#example-scenes) show what is possible. The other scenes and helper scripts below belong to an [external workspace](../tools/README.md#external-workspace).

## Authoring

The optional performance string on IlTeatrinoCharacter stores version 1, 2 or 3 JSON. Empty preserves existing controls. Bindings, cached joint rotations and evaluated weights stay outside the document. A [cut](CUTS.md) can have a performance of its own for an actor. Otherwise the one of the actor plays. Copy between compatible named actors with performance.copy using source and entity. Inspect the destination first. Unsupported names have no effect. Existing pose offsets are applied last.

Version 2 supports grips with a project-relative GLB or glTF path such as `props/mug.glb`. Playback reads version 1 and unversioned scores, normalizing redundant slashes and `.` segments in grip paths in memory. Loading, editing, copying or exporting such a score with a grip writes version 2, and version 3 stays version 3. The operators start a new score at version 3 with `faceLimits`. They never add that field to an existing score. Adding one of the new [gestures](#gestures) raises a score to version 3, so keep the original for older builds. Keep the original score for older builds, because they reject versions that they do not know. Other edits of scores without grips retain their version.

Copy and export validate the score. Capture waits for a stored performance to bind to the rig and times out if it cannot bind.

Run from matrix-lab after sourcing env.sh with the scene open.

```bash
python3 mcp.py call_operator '{"id":"il_teatrino.face.inspect","history":false,"params":{"entity":"Actor0","path":"/tmp/actor.json"}}'
python3 mcp.py call_operator '{"id":"il_teatrino.performance.set_keyframe","history":true,"params":{"entity":"Actor0","channel":"BrowOuterUpLeft","frame":48.0,"weight":0.8}}'
python3 mcp.py call_operator '{"id":"il_teatrino.hand.gesture","history":true,"params":{"entity":"Actor0","side":"right","gesture":"point","weight":0.9}}'
python3 mcp.py call_operator '{"id":"il_teatrino.performance.export","history":false,"params":{"entity":"Actor0","path":"/tmp/acting.json"}}'
```

Use performance.load with entity and json (string) to replace the score. Use performance.remove_keyframe with channel and frame, performance.reset with a [region](MCP_TOOLS.md#example-reset-one-region), or performance.reset alone for a complete reset. The face.set_expression, face.set_channel and face.set_viseme operators use preset, channel and viseme respectively, plus weight, at the cursor.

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
- Gaze accepts camera, a unique actor or prop name, or a world point in metres. It is the older field, and [`look`](#eyes-and-gaze) aims better. gazeX and gazeY are signed normalized offsets. EyeBlinkLeft and EyeBlinkRight support winks. autoBlink and saccade use the character seed.
- [Gestures](#gestures) have their own field. The tracks of older scores (open, relaxed, fist, pinch, point, thumbUp, victory and talk with an L or R suffix) still play, with their old angles. Mapped finger joints and `hand.L` or `hand.R` accept signed Z rotation in radians up to one. For pose offsets in degrees, use `il_teatrino.hand.finger`.
- Grips have [their own section](#grips).

## Gestures

`gestures` in a version 3 score lists the poses of each hand and the frame at which each is reached.

```json
{
  "version": 3,
  "gestures": {
    "R": [
      {"frame": 0, "pose": "relaxed"},
      {"frame": 24, "pose": "point", "weight": 0.9, "ease": 8, "fingers": {"index": [5, 0, 0]}},
      {"frame": 60, "pose": {"fist": 0.6, "point": 0.4}}
    ],
    "L": "mirror"
  }
}
```

| Field | Meaning |
| --- | --- |
| `pose` | One gesture, or several that blend by their weights |
| `weight` | From the clip (0) to the gesture (1, the default) |
| `ease` | Frames to get there, before `frame`. 10 by default, and never more than the frames since the pose before |
| `fingers` | Degrees on top for `thumb`, `index`, `middle`, `ring` or `little`: base, middle, tip, spread towards the thumb, and opposition for the thumb. Leave out the last ones if they are 0 |

`"mirror"` instead of a list copies the other hand.

| Gesture | Hand |
| --- | --- |
| `relaxed`, `open`, `talk`, `present` | Loose, spread flat, in conversation, offering something |
| `fist`, `point`, `victory`, `thumbUp` | Fingers fold until they touch the palm. The thumb lies over them, except for `thumbUp` |
| `pinch`, `precision`, `write` | The thumb meets the index finger, holds something small with index and middle finger, or holds a pen |
| `cylinder`, `phone` | Around a bar of about 4 cm, or a cradle for a phone |

- `relaxed`, `open`, `talk`, `present` and `phone` use plain angles. The others are fitted to the skin of a hand with all five digits, so other sizes work too.
- A fist closes the fingers before the thumb and opens the other way around. The result depends only on the frame.
- Gestures turn only the digits. Use `il_teatrino.hand.wrist` for the wrist.
- A grip wins over a gesture. The grip gestures hold nothing. To hold a prop, use [grips](#grips).
- One hand cannot have `gestures` and old gesture tracks.

## Face limits

Morphs are made for a neutral face, and several at once add up. `"faceLimits": true` in a version 3 score reduces how far they work against each other. Without it, faces play as in older versions. To get it in an old score, set `version` to 3 and add the field.

- `MouthClose` and `MouthShrugLower` close the lips only as far as the jaw and the lips are open.
- `TongueOut` opens the jaw as far as the tongue needs.
- A blink takes back `EyeSquint` and `EyeWide`.
- The same movement in an [exclusive group](CANONICAL_SKELETON_V1.md#optional-rig-bindings) is shared, also if an expression uses it.
- Once `JawOpen` opens the mouth, also through an expression or the tongue, the jaw joint of the clip goes to rest.
- Expressions move both sides of a face equally far, if the model has one side weaker.

[Measured results](VERIFICATION.md#faces) show the effect and what is left.

- `MouthPress` pushes the corners of the lips through each other. A little `MouthFrown` takes about half of that back, on faces with a shape for each side.
- The `PP` viseme opens the jaw as far as the lips would go through each other. This is measured on each face.

`il_teatrino.face.set` has the same limits for faces without a performance, if you set `limits`. They do not move the jaw joint.

## Eyes and gaze

`look` in a version 3 score lists what the actor looks at and from which frame on. `eyes` sets how far the eyes turn. Both are optional.

```json
{
  "version": 3,
  "eyes": {"in": 35, "out": 35, "up": 20, "down": 20, "converge": 1},
  "look": [
    {"frame": 0, "at": "camera"},
    {"frame": 30, "at": {"eyes": "Actor1"}, "head": 0.6, "ease": 4, "follow": 10},
    {"frame": 60, "at": {"prop": "Actor1"}},
    {"frame": 90, "at": [0, 1.2, 2]},
    {"frame": 120, "at": "none"}
  ]
}
```

| `at` | Looks at |
| --- | --- |
| `"camera"` | The camera of the cut, also if it follows something |
| `{"eyes": "Actor1"}` | The middle between the eyes of an actor. Two actors can look at each other |
| `"prop"`, `{"prop": "Actor1"}` | The prop of this or of another actor, in the hand and out of it |
| `{"object": "Lamp"}` | An object with this name |
| `[x, y, z]` | A point in the scene, in metres |
| `"none"` | Nothing. Eyes straight ahead, head as in the clip |

| Field | Meaning |
| --- | --- |
| `head` | How much of the turn the head takes, from 0 to 1. 0.5 by default. It stays still for the first 8°, and helps with what the eyes cannot reach. 0 leaves everything to the eyes |
| `ease` | Frames that the eyes take, before `frame`. 4 by default |
| `follow` | Frames after `frame` until the head is there. 10 by default. The eyes stay on the target meanwhile |
| `in`, `out`, `up`, `down` | Most degrees that an eye turns, up to 60 |
| `converge` | How far the eyes turn towards each other for a near target, from 0 to 1 |

- **Each eye aims on its own.** Its shapes turn it as far as they can, and the eye joint does the rest. The upper lids come down with the eyes.
- `eyes` alone, without anything that moves the eyes, leaves them to the clip.
- `gazeX`, `gazeY` and `saccade` move both eyes from there. The tracks `gazeXL`, `gazeYL`, `gazeXR` and `gazeYR` move one eye, from -1 to 1 of its range. Positive is towards the actor's left, and up. They need `look` or `eyes`.
- A key for an `EyeLook` shape itself takes over that eye.
- The head turns after clips and constraints, and pose offsets stay on top. If a `LookAt` constraint already aims the head, it keeps it. Hands and props stay where they are.
- A name must belong to exactly one object. `face.inspect` and the Acting window name those that do not.
- Without these fields, `gaze` plays as in older versions. `eyes` together with `gaze` aims at the old target with the new accuracy. `look` replaces `gaze`.

[Measured results](VERIFICATION.md#eyes) compare both.

## Grips

`grip` in the performance names a prop and says how the hands hold it. A minimal grip needs version 2:

```json
{
  "version": 2,
  "grip": {
    "path": "models/canonical/prop_baton.glb",
    "half": [0.015, 0.015, 0.18],
    "position": [0, 1.2, 0.32], "rotation": [0, 90, 0],
    "L": [0, 0, 0.245], "R": [0, 0, -0.075]
  },
  "tracks": {"gripL": [[0, 1]], "gripR": [[0, 1]]}
}
```

| Field | Meaning |
| --- | --- |
| `path` | Prop model, from the project's `assets/` |
| `position`, `rotation` | Place in actor metres, and XYZ degrees. The prop follows root motion |
| `L`, `R` | Grip point of each hand in prop metres, in the middle of the handle. One hand is enough |
| `half` | Half extents of the prop as one box |
| `shapes` | Several shapes instead of `half`. Needs version 3 |
| `driver` | `L` or `R` attaches the prop to that hand, and `actor` is the default. The hand stays with the clip, and the prop keeps its `rotation` in the hand. Leave `rotation` out to let the hand grip a bar palm first. Other props then have no turn in the hand |

- `gripL` and `gripR` move a hand to the prop and close it. `closeL` and `closeR` are optional and set how far the digits close, for a looser hold.
- **Bars:** a hand with all five digits grips a thin bar palm first, along any axis. The bar crosses the palm and leaves between thumb and index finger, the thumb presses from the other side, and the fingers close until the skin touches.
- **Other props:** the prop moves until it touches the palm, and thumb and fingers close until the skin touches.
- Hands without all five digits close around the prop by the length of their bones, which is less exact.

### Shapes

Shapes let round props and handles with a head touch the hand where the model does. Lengths are in metres and `rotation` is in XYZ degrees. Cylinders and capsules are long along Z, and `length` is the whole length. A hand grips the shape closest to its grip point, and its digits avoid all of them.

```json
"shapes": [
  {"type": "capsule", "radius": 0.012, "length": 0.3},
  {"type": "box", "half": [0.05, 0.03, 0.03], "position": [0, 0, 0.17]},
  {"type": "cylinder", "radius": 0.02, "length": 0.05, "rotation": [90, 0, 0]},
  {"type": "sphere", "radius": 0.03}
]
```

### Pick up, hold, pass on and release

Version 3 can time each hand and say what carries the prop. `holds` and `carry` replace `gripL`, `gripR` and `driver`.

```json
{
  "version": 3,
  "grip": {
    "path": "models/canonical/prop_baton.glb", "half": [0.015, 0.015, 0.18],
    "L": [0, 0, 0.185], "R": [0, 0, -0.015],
    "holds": [
      {"hand": "R", "start": 30, "end": 70, "approach": 20, "strength": 0.9},
      {"hand": "L", "start": 65, "end": 100}
    ],
    "carry": [
      {"frame": 0, "by": "world", "position": [0, 1.1, 0.3], "rotation": [0, 90, 0]},
      {"frame": 30, "by": "R"},
      {"frame": 65, "by": "L", "position": [0, 1.25, 0.3], "rotation": [0, 90, 0]},
      {"frame": 100, "by": "world", "position": [0.1, 1.1, 0.3], "rotation": [0, 90, 0]}
    ]
  }
}
```

- **`holds`:** the hand touches the prop from `start` to `end`. Without `end`, it holds on until the cut ends. It moves there in `approach` frames before (15) and away in `release` frames after (10). `strength` is how far the digits close, from 0 to 1. `point` is a grip point for this hold only. `meet` is described [below](#lift-a-prop-for-the-other-hand). Two holds of one hand cannot overlap, including approach and release.
- **`carry`:** from each `frame` on, a hand has the prop, or it stays in the scene (`world`). The first key is at frame 0. A hand that carries it also needs a hold for that whole time. Without `carry`, the prop stays at `position`.
- **Places in `carry` are in scene metres**, so the prop stays on its table while the actor walks. Between two `world` keys the prop moves, and hands that hold it follow.
- A hand key after a `world` key can have a `position` too. The prop then moves there before the hand takes it.
- **A handoff** is a hand key after another hand key. It needs a `position` where both hands meet.
- While a hand carries the prop, the clip moves the arm. For `settle` frames (10) after it takes the prop and before it gives it away, the arm eases between the clip and that place.

#### Lift a prop for the other hand

An arm that hangs down has the prop beside the hip, where the other hand cannot reach it without going through the body. Give the hold of the other hand a `meet`:

```json
{"hand": "L", "start": 60, "end": 90, "approach": 20, "meet": {"position": [-0.09, 1.2, 0.26], "rotation": [20, 90, 0]}}
```

The arm that carries the prop then brings it to that place while the other hand comes, and goes back to the clip once that hand is off, over 1.5 times its `release` (at least 15 frames). If the next hold comes in that time, the arm moves on to its place. `position` is in metres **from the actor**, not in the scene, so it also works while the actor walks or turns. X is to the left of the actor and Z to the front. `rotation` is in degrees.

After a handoff, the prop stays there until the hand that gave it is off. Write the same place, in scene metres, in the `carry` key of the handoff. The commands `grip.hold` and `grip.handoff` do all of this with `lift`, and choose a place and a turn that suit both wrists on a long prop, if the actor stands. On a small prop such as a phone, or while walking, the wrists can twist too far. `grip.inspect` says so. Then change `meet` by hand. The Acting window has **Hold in front** and **Hand over in front**.

Without `meet`, nothing changes. A prop with a `driver` cannot have one.

Each hold goes through these steps. The result depends only on the frame, so you can jump to any frame.

| Step | When |
| --- | --- |
| Approach, turn the palm, place the wrist | First 60% of the approach, with the palm a little off the prop |
| Open the fingers | 10% to 40% |
| Lay the palm on the prop | 45% to 75% |
| Bring the thumb to the other side | 55% to 80% |
| Close the fingers | 70% to 95% |
| Stabilize | Last 5% |
| Keep contact | `start` to `end` |
| Open the fingers and the thumb | First 40% of the release |
| Lift the palm off and move away | 25% to 100% |

A carried prop follows wrist offsets and hand tracks, but not while the hand takes or leaves it. The [grip commands](MCP_TOOLS.md#example-pick-up-a-prop) write holds and carry keys at the playhead.

## Example scenes

![Two frames of each scene](images/acting-demos.jpg)

[scenes/demos](../scenes/demos) has ten cuts of four seconds. Each one shows something else:

| Scene | Shows |
| --- | --- |
| `wave` | A look, a smile and a wave |
| `walk` | Talking and gesturing on the move |
| `phone-read` | Picking up a phone and reading |
| `phone-react` | Surprise, joy, and a look into the camera |
| `baton` | A prop in both hands |
| `eye-contact` | Two actors talk, and one looks away and back |
| `point` | An adult points, and a child follows the hand |
| `handoff` | A prop goes from hand to hand and down. `world` keys lead it, so that it stays in front of the body and both hands reach it |
| `talk` | Speech shapes in close-up |
| `news` | An expression that changes from joy to grief |

The scenes refer to avatars and props, which are not in this repository. [Get or generate them, and make the pictures,](VERIFICATION.md#demo-scenes) with one tool. Then copy a scene and the `assets/models` folder into your project.

**To let someone read a phone,** lay it on its screen (`"rotation": [0, 0, 180]`), because a hand takes a prop from above. Then let the hand carry it in the `phone_text` clip, which turns the palm and the screen up.

## Limitations

**Two things stay as they are:** nothing holds a bar from below, with the palms up, unless the clip turns the palm up. And in `smirking`, the lips cross by up to 2.1 mm at their corners, because every correction showed the teeth.

Grips use a two-bone arm. Props have no physics: nothing falls, and hands do not collide with anything but their own prop. Only one actor holds a prop, so actors cannot pass it to each other. If two hands on a prop are in each other's way, the panel and the provenance file say how deep. The hands are not moved. A hand without finger joints rests on the prop with straight fingers. The forearm takes half of the twist, and less beyond 120°. If a grip needs more than a wrist can do, the panel and the provenance file name the angle. The hand stays on the prop. An `elbow.L` or `elbow.R` target in `contact.set` can lower the twist, but bends the wrist further sideways. [Measured results](VERIFICATION.md#hands) show both. Props in actor mode follow root motion. Unreachable points clamp to available reach. If a hand cannot reach the place where it takes or leaves the prop, there is a gap between them at that frame, as large as `contact_residuals` reports. It closes and opens within `settle` frames. When a hand reaches back over the shoulder behind the neck, its elbow can swing around within a few frames. The older `gaze` has fixed limits and leaves the head alone. The windows cover common actions. Grip shapes, carry places and blended gestures use JSON or MCP. Repeated presets are independent tracks. Use explicit zero keys to clear previous contributions. The new path requires IlTeatrinoCharacter and a cut track. Existing legacy CMU scenes retain their original path. The shipped mannequin has no finger joints and no clip, and a grip needs a clip in the model file. [canonicalize](MODEL_TOOLS.md#canonicalize) adds one, but refuses models that are already tagged, like the mannequin. Export it from Blender with any clip and with [Custom Properties](CANONICAL_SKELETON_V1.md#blender-io_scene_gltf2-export-rules) on, or it loses its tag.
