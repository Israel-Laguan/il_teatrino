# Settings per cut

A cut stores what differs from the scene. One actor can stand elsewhere, wear something else, act differently or hold another prop in each cut, and changing one cut never changes another.

**A value that is not set comes from the scene.** If you change the actor itself, every cut without a value of its own follows. A cut with its own value keeps it, also if that value is an empty text. In `cut.change`, `null` takes a value from the scene again, as in `{"character": {"performance": null}}`.

## What a cut can set

| Group | Fields |
| --- | --- |
| `shown` | Whether the node is in shot. Works for props and lights too |
| `track` | `start`, `via` and `end` in metres, `via_t` for when the way bends at `via` (0 to 1), `start_sec` and `end_sec` of the clip, `clip` for actors without a character, `clothing` tint |
| `pose` | `preset`, and `bone_overrides` with the offsets of joints, fingers and wrists |
| `variation` | `seed`, `max_deg`, `joints`, `group_seed`, `group_max_deg` |
| `character` | `clip`, `previous`, `transition`, `fade`, `speed`, `once`, `in_place`, `layer`, `mask`, `weight`, `face`, `face_limits`, `blink`, `gaze_x`, `gaze_y`, `tint`, `contacts`, and the whole `performance` with holds, carry, gestures, look and eyes |
| `wardrobe` | Garments, the prop in the hand, colours, skin texture, sheen, and the expression of a mannequin |
| `material` | The colour or texture of a [material slot](MATERIAL_SLOTS.md), by the name of the slot |
| `light` | `start_intensity`, `end_intensity`, `start_color`, `end_color` |
| `clip` | `name` and `start_sec` of a [clip of the object](#objects-with-a-jackdaw-clip) |

A light goes back to its own values in a cut that sets none. One with a light key from an older scene keeps the last values, as before.

Camera, lens, length and notes are on the cut itself. The model, body shape, detail level and `seed` of an actor are the same everywhere. The seed of its `variation` is another one.

Use the [commands of an actor](MCP_TOOLS.md#which-cut-a-command-changes) while the cut is active, or [`cut.change`](MCP_TOOLS.md#example-read-and-change-a-cut) for several things at once.

## Who is in shot

- An actor with a track is in shot where a cut sets `shown`. Without a way of its own it stands where the scene has it, and its clip plays from the start.
- An actor without a track is in every cut. If a cut gives it a way, it stays in all other cuts, where it was. There it plays only if the cut sets a `track`, `clip`, `layer` or `performance` for it.

**A copy of an actor with a track starts out of shot.** Jackdaw's Duplicate gives it a new id, so no cut has settings for it yet. Set `shown` and a `track` for it.

## Older scenes

Before, the track of an actor named its one cut, and so did light keys and the `cuts` of `MaterialSlots`. **When you open such a scene, these settings move to their cuts** as one undo step. The picture stays the same. The scene then counts as changed, and the file stays as it is until you save.

- If you undo the move, the scene still plays. The next opening moves it again.
- A track that names a cut that is not in the scene stays as it is. A core scene can bring that cut later.
- Older versions of Il Teatrino cannot read the settings of a cut. Keep a copy of the file for them.

## Cuts of a core scene

The cast of a cut from `core.load_scene` stays in its manifest. What the cut sets in the document wins over it, field by field. If it sets only the start or the end of a way or of a light, the other one is that of the manifest at the first or last frame. The first change copies the camera of the cut to the document. Such a cut keeps its name, because the manifest finds its cast by it. In a scene with nodes from a manifest, load it before you rename any cut.

## Objects with a Jackdaw clip

An object can follow a clip that you made in Jackdaw's timeline. Set `clip.name` to the name of the clip, or to its node id, and `clip.start_sec` to the time in the clip at the first frame. The object then moves with the playhead of the cut, like the cast. Position, turn and size can play, with linear, curved and stepped keys. Without `clip.name`, clips play only in the timeline.

Jackdaw leaves an object where its own playback stopped, until you open the scene again. Its undo does not take back a key that the diamond button of the timeline made.

## How it is stored

`il_teatrino::cuts::CutSettings` on the node of the cut has one entry for each node, by its `SceneNodeId`, so names can change. Each entry maps a field such as `character.clip` to its value as JSON. Settings of a node that was deleted stay, because undo can bring it back with the same id. `cut.get` lists them under `problems`.

`canonical.apply_pose_json`, `canonical.play_clip` and post-processing are not saved, as before, and belong to no cut.

Jackdaw's own **Duplicate** gives the copy of a cut the same name inside. Commands then refuse that name. Use the id of one cut with `cut.change` to give it another name.
