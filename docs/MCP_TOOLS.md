# Directing Il Teatrino through MCP

Il Teatrino adds filmmaking operators to Jackdaw so a person or an AI agent can direct shots and characters, inspect the result, and capture a frame through the same editor. Jackdaw already provides scene editing, selection, undo, screenshots and an MCP transport. Il Teatrino adds the shot-specific operations needed to apply a cut at a particular frame, control a character's performance, and capture from the cut's camera.

The extension does **not** run its own MCP server or register each operation as a separate MCP tool. Its `il_teatrino.*` operators are called through Jackdaw's `call_operator` MCP tool. The panel uses many of the same operators. This guide describes the 1.0.0 extension; use the running editor's operator list and source as the reference for your installed version.

## Connect and discover

1. [Install Il Teatrino](../README.md#install-and-load-in-jackdaw), restart Jackdaw, and open a Jackdaw project and scene. Use a scene with compatible actors and cuts for character and cut examples; the development scenes are not included here.
2. Configure your MCP client to start Jackdaw's server, substituting your project root:

   ```json
   {
     "mcpServers": {
       "jackdaw": {
         "command": "jd",
         "args": ["mcp", "--project", "/absolute/path/to/project"]
       }
     }
   }
   ```

3. Ask the client to call `status`, then `list_operators` with `{"prefix":"il_teatrino."}`. Use `describe_operator` for an individual ID. Call the desired operation with `call_operator`.

`jd mcp` connects to the running editor for that project. See [Jackdaw's MCP setup and tool reference](https://jbuehler23.github.io/jackdaw/developer-guide/remote-control.html) for client setup, selection, batching, and troubleshooting. Use the typed parameter lists for argument names, defaults and units. Operators without arguments have an empty parameter list. Set `cel` to true on capture to include the [depth, semantic and CelOutline passes](DEPTH_SEMANTIC_PASSES.md).

## Operator families and why they exist

| Need | Operators | Purpose |
| --- | --- | --- |
| Frame a shot | `il_teatrino.cut.create_from_camera`, `cut.record_key`, `cut.record_start`, `cut.record_end`, `cut.apply`, `cut.set_lens`, `cut.set_light_key`, `cut.goto_start`, `cut.goto_mid`, `cut.goto_end`, `cut.get`, `cut.change`, `cut.clone`, `cut.erase`, `core.load_scene` | Create a cut from the viewport, configure optical lens/roll/follow/shake and keyed lights, load a core `scene.json` manifest for sparse `state_at` evaluation, and apply a named cut at a specific time or frame. |
| Find and note cuts | `il_teatrino.cut.list`, `cut.label`, `cut.note`, `cut.contact_sheet` | Find cuts by [label or text](CUTS.md#labels-and-search), also in [all saved scenes](CUTS.md#in-all-scenes) with `all_scenes`, keep [lines to tick](CUTS.md#notes-with-ticks) in their notes, and write [one picture of all cuts](CUTS.md#contact-sheet). |
| Clean up | `il_teatrino.files.list`, `files.clean`, `files.empty_trash` | List [photos and exports that nothing uses](CUTS.md#clean-up-files), move them to a trash folder, and empty it. The last two need the code of a list. |
| Fill a scene | `il_teatrino.character.add`, `cut.add_actor`, `grip.add` | Add an actor from a model, put an actor in a cut, and give it a prop. See the [example](#example-start-a-scene). |
| Keep versions of a shot | `il_teatrino.take.load`, `take.retake`, `take.choose`, `take.hide`, `take.get`, `take.compare`, `take.check` | Every photo keeps the whole cut as a [take](CUTS.md#takes). Go back to one, start again from it, or mark the good one. [Compare two](CUTS.md#compare-two-takes), and find [takes from an older scene](CUTS.md#takes-from-an-older-scene). |
| Capture and audit a shot | `il_teatrino.cut.capture`, `cut.readiness`, `cut.write_provenance` | Render an offscreen PNG and sample sidecar, inspect readiness blockers, or write the standalone `<path>.provenance.json` sidecar. The sample is published last, once every asset is hashed and the whole batch is in place. Wait for it before using the PNG. |
| Pose a named character | `il_teatrino.pose.set_bone`, `pose.apply_preset`, `pose.preset_seated`, `pose.preset_wave`, `pose.reset`, `pose.set_variation`, `canonical.apply_pose_json`, `canonical.play_clip` | Apply joint overrides, deterministic seeded variations, raw-name presets, or absolute-quaternion + hip-unit canonical poses/clips to a particular pose root. |
| Direct motion | `il_teatrino.animation.set`, `animation.layer`, `animation.play`, `animation.pause`, `animation.travel`, `animation.wave`, `animation.upper_wave`, `contact.set`, `contact.inspect` | Select and layer clips, control transport and travel, and set actor-local contact targets. This gives direction at the character level rather than requiring every animation edit to be assembled by hand. A different `seed` on each actor of a crowd keeps them from moving in step, and always gives the same result. |
| Direct a performance | `il_teatrino.performance.set_keyframe`, `performance.load`, `performance.copy`, `performance.export`, `performance.remove_keyframe`, `performance.reset`, `face.inspect`, `face.set`, `face.set_channel`, `face.set_expression`, `face.blend`, `face.set_viseme`, `gaze.look`, `gaze.limits`, `hand.gesture`, `hand.finger`, `hand.wrist`, `hand.inspect`, `grip.inspect`, `grip.pick_up`, `grip.hold`, `grip.reposition`, `grip.release`, `grip.handoff` | Author and inspect timed facial, speech-shape and hand tracks, or move a score between compatible actors. These controls support specific acting beats beyond basic clip playback. `face.inspect` lists authored channels that the current level of detail cannot show under `missing_channels`. Its `face` names the morph behind each channel and what each expression lacks. |
| Configure a canonical actor | `il_teatrino.canonical.apply_pose`, `canonical.set_base_mesh`, `canonical.set_slot`, `canonical.set_prop`, `canonical.set_proportions`, `canonical.set_quality`, `canonical.set_lod`, and appearance setters | Pass a project asset `path` to [set_base_mesh](PROJECT_MODELS.md), e.g. `cast/lead.glb`. Matching skeletons, metadata and asset packages are required; see the [canonical contract](CANONICAL_SKELETON_V1.md). |
| Check a model | `il_teatrino.model.inspect`, `model.capabilities`, `model.validate` | Write what an actor's model contains, can do or needs fixed as JSON. They report the same facts as the [inspect command](MODEL_TOOLS.md#inspect), plus what the scene has bound. |
| Change a material | `il_teatrino.material.set_slot` | Override a [named material slot](MATERIAL_SLOTS.md) on a placement or cut. |
| Tune presentation and measure | `il_teatrino.post.set_preset`, `post.set_params`, `lod.set`, `lod.cinematic`, `performance.sample` | Select post-processing, adjust character detail and collect frame timing data for a shot or population. A sample also has the time for faces and for hands, and `held_frames` for each actor: how often it kept its pose to save time while the cut played. `performance.memory` writes how many bytes the meshes and textures of each actor take, and how much of that it shares. `performance.sample` discards `warmup` frames, then reports p50, p95 and p99 along with actor, graph, clip, mesh, material and image counts. |

Omitting `entity` in `il_teatrino.character.select` cycles through the active cast. For `il_teatrino.cut.set_light_key`, specify a unique light name or select exactly one light before omitting `entity`. The operator cancels if the target is missing or ambiguous.

`il_teatrino.character.duplicate` copies an actor or prop with its [settings in every cut](CUTS.md#who-is-in-shot).

In the table, names after the first fully qualified ID in a cell also start with `il_teatrino.`. There are additional convenience operators for the panel's individual presets and appearance choices. Discover them with the prefix search; the registered list is in [src/lib.rs](../src/lib.rs).

## Which cut a command changes

Commands for an actor change the **active cut**, the one that `cut.apply` showed last. That includes `face.*`, `hand.*`, `grip.*`, `gaze.*`, `performance.*`, `pose.*`, `animation.*`, `contact.set`, the clothes and colours of `canonical.*`, and `performance.reset` with a `region`.

| `cut` | Changes |
| --- | --- |
| left out | The active cut. Without one, the actor itself. If the active cut does not show the actor, the command is refused and says so |
| the name or id of a cut | That cut |
| `scene` | The actor itself. Every cut that sets nothing of its own follows |

- Commands that work at the playhead, such as `face.set_expression`, need the cut on screen. So do `grip.pick_up`, `grip.hold`, `grip.reposition`, `grip.release` and `grip.handoff`, which also refuse `scene`, because the place of a prop is only known in a cut. `cut.set_light_key` refuses `scene` as well.
- The model, body shape, detail level and seed of an actor are the same in every cut.
- `material.set_slot` changes the default without a `cut`, as before.
- `face.inspect`, `hand.inspect`, `grip.inspect` and `contact.inspect` describe what is on screen. `cut` in their files names the cut, and what it sets itself.

## Example: start a scene

Each of these is one undo step. Without a cut on screen, `character.add` only adds the actor to the scene.

```text
call_operator
{"id":"il_teatrino.cut.create_from_camera","history":true,"params":{"name":"shot_01"}}
{"id":"il_teatrino.character.add","history":true,"params":{"model":"models/rocketbox/v2/Female_Adult_01.mid.glb","name":"Ana","clip":"idle_breathe"}}
```

The new actor is selected, so the next command needs no `entity`. Its model takes a moment to load. Until then, `grip.add` is refused with `the actor has no rig bindings yet`. Let some frames pass with Jackdaw's `wait`, and call it again if needed.

```text
wait
{"frames":30}
call_operator
{"id":"il_teatrino.grip.add","history":true,"params":{"path":"models/canonical/prop_baton.glb"}}
```

- `character.add` takes the avatar and the clip family from the tag of the model. It reports the name for later commands, because a taken one gets a number.
- `cut.add_actor` puts an actor in a cut where it stands in the scene. Use it for other cuts, and for a model that was placed without settings. An actor needs this, or a `track` through `cut.change`, before it plays or takes a prop.
- `grip.add` measures the prop and lays it down so that a hand can take it. Then use [`grip.pick_up`](#example-pick-up-a-prop). To change the prop, call `performance.reset` with the region `grip` first.

## Example: read and change a cut

`il_teatrino.cut.get` reports a cut as JSON in `reports`, and writes it to `path` if you give one. `cut.change` changes several things as one undo step and reports the cut as it is then. If one value is wrong, nothing is changed. [Settings per cut](CUTS.md) lists what a cut can set.

```text
call_operator
{"id":"il_teatrino.cut.change","history":true,"params":{"cut":"shot_02","expect":"8c1f0a52b7d94e36","changes":"{\"cut\":{\"notes\":\"warmer\"},\"nodes\":{\"Actor0\":{\"shown\":true,\"track\":{\"start\":[0,0,0],\"end\":[0.5,0,0]},\"character\":{\"clip\":\"walk\"}},\"Key\":{\"light.start_intensity\":4000}}}"}}
```

Name a node by its name or by its id, but only once in a change. `expect` is the `fingerprint` that `cut.get` gave. If anything in the picture has changed since, the command is refused, so you cannot overwrite newer work. That includes the keys of a [Jackdaw clip](CUTS.md#objects-with-a-jackdaw-clip) and the manifest of a core scene. Notes and the beat are not part of the picture, so changes of those do not count. Files such as models, textures and the asset library are not checked.

## Example: apply and capture a cut

The blocks below are **MCP tool calls**, expressed as a tool name and JSON arguments. Send them through an MCP client; they are not shell commands. Replace `CUT-01` with a cut in your open scene and use an output path appropriate to the editor's environment.

1. Apply frame 10:

   ```text
   call_operator
   {"id":"il_teatrino.cut.apply","history":false,"params":{"name":"CUT-01","frame":10.0}}
   ```

2. Request the capture:

   ```text
   call_operator
   {"id":"il_teatrino.cut.capture","history":false,"params":{"path":"/tmp/il-teatrino-shot.png","width":960,"height":402}}
   ```

   This is a photo: it makes a [take](CUTS.md#takes) and refuses a path that exists. Add `"preview":true` for a trial, which makes no take and may replace another preview. Without a `path`, the photo gets a new name in the project, which the command reports. That needs a saved scene.

3. Wait for `/tmp/il-teatrino-shot.png.sample.json` before changing the active cut or frame. The operator returns when the capture is **queued**, not when the PNG is ready. Only one capture can be pending, and a change to the frame, scene, materials or asset files cancels it, as does the readiness timeout. A successful operator call alone is not proof of a complete image. If the sample does not appear, read `last_error` from `il_teatrino.cut.readiness`. For a provenance sidecar, call `il_teatrino.cut.write_provenance` separately with `{"cut":"CUT-01","path":"/tmp/il-teatrino-shot.png"}` in `params` while the intended cut is active.

Frames are zero-based: a 48-frame cut has frames 0–47. `cut.apply` also accepts `t` in the range 0–1 or `which` as `start`, `mid`, or `end`. Capture dimensions default to 960 × 402, are limited to 1–4096 pixels per side, and the path must end in `.png`. See [src/lib.rs](../src/lib.rs) and [src/capture.rs](../src/capture.rs).

## Example: export frames for a video

```text
call_operator
{"id":"il_teatrino.cut.export","history":false,"params":{"cut":"CUT-01","width":1440,"height":1440}}
```

It reports the `folder` and the number of `frames`, and returns at once. Ask `il_teatrino.cut.readiness` for `export` until its `state` is no longer `running`. `complete` means that every frame is in the folder. `stopped` comes with a `reason`, and with the folder ending in `.partial` that has the frames so far. `il_teatrino.cut.export_stop` stops it. Meanwhile, do not edit the cut: a change of the picture ends the export. See [frames for a video](CUTS.md#frames-for-a-video).

## Example: order the cuts and hand them on

```text
call_operator
{"id":"il_teatrino.cut.list","history":false,"params":{}}
{"id":"il_teatrino.cut.move","history":true,"params":{"cut":"CUT-03","to":1}}
{"id":"il_teatrino.cut.export_otio","history":false,"params":{}}
```

`cut.list` and `cut.move` report the cuts in their order, with the frame at which each one starts. `cut.move` takes `to`, a place from 1, or `by`, a number of places. `cut.export_otio` reports its `path`, and in `without_frames` each cut that has no export as it is now. See [the order of the cuts](CUTS.md#the-order-of-the-cuts).

`il_teatrino.animation.play_all` plays them all, `from` a cut if you name one. `play_all` in the report of `cut.list` says what it plays, and is null when it is over. If a cut did not load, `play_all_stopped` says which one.

## Example: use settings in other cuts

`cut.spread` gives settings of one cut to others. Name them as `cut.get` does. Without `to`, all other cuts are meant. The first call changes nothing:

```text
call_operator
{"id":"il_teatrino.cut.spread","history":false,"params":{"cut":"CUT-01","settings":"{\"cut\":[\"start_fov\"],\"nodes\":{\"Actor0\":[\"character.clip\"]}}","to":"[\"CUT-02\",\"CUT-03\"]"}}
```

It reports `changes`, with `old` and `new` for each cut and setting, and a code in `confirm`. Send the same call with `"confirm":"THE-CODE"` and `"history":true` to write them all as one undo step. If something in these cuts has changed since, it is refused. See [settings for other cuts](CUTS.md#settings-for-other-cuts).

## Example: key an actor's performance

With an active cut and a compatible, uniquely named `IlTeatrinoCharacter` actor `Actor0`, key a facial channel at an absolute frame:

```text
call_operator
{"id":"il_teatrino.performance.set_keyframe","history":true,"params":{"entity":"Actor0","channel":"BrowOuterUpLeft","frame":48.0,"weight":0.8}}
```

For a gesture at the current cut frame:

```text
call_operator
{"id":"il_teatrino.hand.gesture","history":true,"params":{"entity":"Actor0","side":"right","gesture":"point","weight":0.9}}
```

`side` can also be `both`, and `ease` sets how many frames the hand needs to get there. See the [list of gestures](SILENT_ACTING.md#gestures). A hand that has gesture tracks from an older score keeps using tracks, and refuses the new gestures with a reason. `performance.remove_keyframe` takes `gestures.L` or `gestures.R` as the `channel`.

Let an actor look at something from the current frame on. `target` is `camera`, `eyes`, `prop`, `object`, `point` or `none`. `eyes`, `prop` and `object` take a `name`, which you leave out for the actor's own prop. A point takes `x`, `y` and `z`. See [eyes and gaze](SILENT_ACTING.md#eyes-and-gaze) for `head`, `ease` and `follow`.

```text
call_operator
{"id":"il_teatrino.gaze.look","history":true,"params":{"entity":"Actor0","target":"eyes","name":"Actor1","head":0.6}}
```

`il_teatrino.gaze.limits` sets `inward`, `outward`, `up` and `down` in degrees, and `converge` from 0 to 1. What you leave out stays. `performance.remove_keyframe` takes `look` as the `channel`. In an older score, both commands raise it to version 3, and `gaze.look` turns its `gaze` into the first look.

Blend several expressions with one call. The others fade out in the same frames, and `neutral=1` fades all of them out. If the weights add up to more than 1, they share it.

```text
call_operator
{"id":"il_teatrino.face.blend","history":true,"params":{"entity":"Actor0","mix":"happy=0.6;surprised=0.3","ease":12.0}}
```

`il_teatrino.face.set` sets a face without a performance. A name without a side, such as `MouthSmile`, is saved as both sides if the face has them. With `limits`, the weights do not push lips and lids through each other. If the actor has a performance, its [`faceLimits`](SILENT_ACTING.md#face-limits) decides instead.

```text
call_operator
{"id":"il_teatrino.face.set","history":true,"params":{"entity":"Actor0","weights":"MouthSmile=0.7;EyeSquint=0.3","limits":true}}
```

For a pose offset on a [mapped finger](CANONICAL_SKELETON_V1.md#optional-rig-bindings), use degrees. Omit all angles to clear that finger’s offset. The operator cancels if the actor lacks the requested chain.

Values beyond what a finger can do are limited, with a warning in the log. The bends of a finger count from a straight finger, so the offset that fits depends on its bend at rest. Bends that a clip adds are not counted, and fingers can still pass through the hand.

| | base | middle | tip | spread | oppose |
| --- | --- | --- | --- | --- | --- |
| Fingers | -20 to 90 | 0 to 100 | 0 to 80 | -30 to 30 | none |
| Thumb | -20 to 50, from its rest | 0 to 60 | 0 to 80 | -30 to 30 | 0 to 45, swings it in front of the palm |

```text
call_operator
{"id":"il_teatrino.hand.finger","history":true,"params":{"entity":"Actor0","side":"right","finger":"index","base":28.0,"middle":60.0,"tip":28.0,"spread":0.0}}
```

`il_teatrino.hand.wrist` bends and turns a wrist, also on the mannequin. `flexion` goes towards the palm (-70 to 80), `deviation` towards the thumb (-30 to 20), and `twist` turns a lowered palm up (-80 to 80). Each call replaces the saved offset of the hand, and omitting all angles clears it. The forearm takes half of the twist and keeps its elbow bend. A later call without a twist takes that half back, but leaves a forearm twist that is 45° or more away from the hand's, because `pose.set_bone` made it. On a held prop, the offset moves the palm off the grip.

```text
call_operator
{"id":"il_teatrino.hand.wrist","history":true,"params":{"entity":"Actor0","side":"left","flexion":20.0,"deviation":-10.0,"twist":45.0}}
```

`il_teatrino.contact.set` also takes `elbow.L` and `elbow.R`, with the same time windows as hands and feet. The elbow bends towards that point and the hand stays on its target or grip. Hand targets just out of reach pull the upper arm along, by at most 15% of its length. Feet get no such help.

```text
call_operator
{"id":"il_teatrino.contact.set","history":true,"params":{"entity":"Actor0","targets":"hand.L@0.2:0.8=0.3,1.2,0.4;elbow.L@0.2:0.8=0.8,1.3,0.2"}}
```

Finger and wrist offsets save into the actor's pose offsets in the [cut that the command changes](#which-cut-a-command-changes). `pose.set_bone` has no limits.

Use `il_teatrino.face.inspect` with `entity` and a `.json` `path` to write available joint names, morph targets, optional rig bindings and current performance data; inspect the destination before copying a performance. Unsupported channel names have no effect. Performance keys use absolute zero-based frames at 30 Hz; viseme intervals use seconds. The [silent acting guide](SILENT_ACTING.md) explains the JSON format, gaze, grips, and known limits. See [src/performance.rs](../src/performance.rs) for parameter validation.

## Example: pick up a prop

First add the prop with [`grip.add`](#example-start-a-scene), or load a [grip](SILENT_ACTING.md#grips) with `performance.load`, without `gripL` and `gripR` tracks and without a `driver`. Then go to a frame with `cut.apply` and call one of these. Each is one undo step.

| Operator | What happens at the playhead |
| --- | --- |
| `grip.pick_up` | The hand (`side`) takes the prop. It reaches for it in the `approach` frames before |
| `grip.hold` | The hand holds on without carrying, for `frames` or until the end. With `lift`, the arm that carries the prop brings it in front of the chest during `approach`, keeps it there while this hand holds on, and lowers it once this hand is off |
| `grip.reposition` | A prop that no hand carries moves to `x`, `y`, `z` in scene metres within `frames`. `rx`, `ry` and `rz` turn it |
| `grip.handoff` | The other hand takes the prop, and the first lets go `overlap` frames later. With `lift`, they meet in front of the chest instead of where the prop is |
| `grip.release` | The hand lets go and moves away within `frames`. A prop that it carried stays where it is |

**Use `lift` when the arm that carries the prop hangs down.** Without it, the other hand can end up short of the prop, with its arm through the body. If both hands already hold the prop, `grip.handoff` with `lift` brings them to the front, or leaves them there.

`pick_up`, `hold` and `handoff` also take `strength`, and a grip point as `x`, `y` and `z` in prop metres. If the hand already holds the prop, `hold` is refused. `pick_up` and `handoff` then keep that hold, and are refused only if you also give `approach`, `strength` or a grip point. A refused command changes nothing. The caller and the log get the reason. An actor that is out of view must be selected first. Commands right after `cut.apply` are refused until the editor has shown that frame.

The first command turns a grip that follows the actor into one that stays in the scene, where the prop is at the playhead. It waits there from frame 0 on, also if the actor walks up to it.

```text
call_operator
{"id":"il_teatrino.cut.apply","history":false,"params":{"name":"shot_01","t":0.25}}
```

Let the editor draw the frame, then call the command. If it is refused with `this frame is not shown yet`, call it again.

```text
call_operator
{"id":"il_teatrino.grip.pick_up","history":true,"params":{"entity":"Actor0","side":"right","approach":20.0}}
```

## Example: look before you change

These commands write a JSON file to `path` and change nothing else. They are no undo step. `hand.inspect`, `grip.inspect` and `contact.inspect` describe the current frame, so call `cut.apply` first. `face.inspect` needs no cut.

| Operator | What it writes |
| --- | --- |
| `face.inspect` | Shapes with their weights, the morph behind each channel, the performance, and what the model cannot play |
| `hand.inspect` | For both hands: palm and fingers as measured, saved angles of fingers, wrist and forearm, the gesture and the grip |
| `grip.inspect` | The prop with its shapes and holds, where it is and what carries it, what each hand does, and problems such as a wrist beyond its limit or hands in each other |
| `contact.inspect` | Contact targets with their time windows, which of them count now, how far each limb is from its target, and what could not be applied |

```text
call_operator
{"id":"il_teatrino.grip.inspect","history":false,"params":{"entity":"Actor0","path":"/tmp/grip.json"}}
```

## Example: reset one region

`il_teatrino.performance.reset` clears the whole performance. With `region`, it clears one part and keeps the rest, as one undo step.

| `region` | Clears |
| --- | --- |
| `face` | Expressions, face channels, blinks and speech, and what `face.set` saved |
| `eyes` | `look`, `eyes`, `gaze` and every track that moves the eyes |
| `left_hand`, `right_hand` | Gestures and tracks of that hand, and what `hand.finger` and `hand.wrist` saved. A hand that mirrored it keeps its poses |
| `grip` | The prop with its holds |

```text
call_operator
{"id":"il_teatrino.performance.reset","history":true,"params":{"entity":"Actor0","region":"left_hand"}}
```

## Example: inspect a model

```text
call_operator
{"id":"il_teatrino.model.validate","history":false,"params":{"entity":"Actor0","path":"/tmp/actor0.json"}}
```

Omit `entity` to use the selected actor. The file always has `model` and `loaded`, where `loaded` is null if the scene has no rig bindings. `loaded.hands` has the palm, knuckles, finger lengths and rest bend of both hands, in the frame of each `hand.*` control. `measured` is false for a hand without at least two finger chains besides the thumb, whose palm is that of the mannequin. The rest depends on the operator.

| Operator | Adds |
| --- | --- |
| `model.inspect` | `report`, the full [report](MODEL_TOOLS.md#inspect) |
| `model.capabilities` | `capabilities` |
| `model.validate` | `passed`, `problems` and `needs_scene` |

`model.validate` finishes for a bad model too, so read `passed`. It covers the file and, once `loaded` is not null, the 17 controls and the finger joints of the rig profile. Everything else that needs the scene is listed in `needs_scene`. While `loaded` is null, a `performance` does not play yet, but `pose.set_bone` still finds a joint by its name. The operators cancel if the target is ambiguous, the model cannot be read or `path` does not end in `.json`.

## Practical limits

- **A refused command says why.** The commands for actors, their performance, face, eyes, hands, grips, contacts, poses and motion return the reason in `warnings`, and the log has it too. For example, `performance.load` names the track or the field that is wrong. So do all commands for cuts, capture, core scenes, mannequins (`canonical.*`), models, materials, lights and post-processing.
- The first edit of a cut from `core.load_scene` copies the camera of that cut into the document, as one undo step. From then on it is saved with the scene, and wins over the cut in the manifest. The cast stays in the manifest. What the cut itself sets for a node wins over it, [field by field](CUTS.md#cuts-of-a-core-scene).
- Actor-specific operations need a matching character or pose root and appropriate rig, joints, morph targets, or canonical assets. If a target is missing or ambiguous, an operation can cancel. Selection is supported by several operators, but a unique `entity` makes automated calls clearer.
- The original Matrix, Rocketbox and CMU test scenes and models are external to this repository. The examples above assume you have prepared an equivalent scene; they do not download or create those assets.
- Preview and capture depend on scene and asset readiness. Save/reopen parity and correctness across arbitrary scenes and hardware have not been established. Verify rendered output and avoid saving unintended preview state.
- `history: true` requests an undo entry for edits supported by Jackdaw's history. Inspection, seeking and capture examples use `history: false`; writing files and asynchronous capture are not undone by editor history.
