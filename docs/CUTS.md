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
- An actor without a track is in every cut. If a cut gives it a way, it stays in all other cuts, where it was. There it plays only if the cut sets a `track`, `clip`, `layer` or `performance` for it. An actor that no cut has given a way yet plays nowhere: set a `track` first, or press **Put in this cut** in the [Acting window](SILENT_ACTING.md#start-a-scene).

**To copy an actor, use `il_teatrino.character.duplicate`.** The copy gets the settings of the first one in every cut, and `offset` also moves its way. Holds, contacts and points to look at stay where they were, and what the cuts set for children of the actor is not copied. With Jackdaw's own Duplicate, the copy of an actor with a track starts out of shot, because no cut has settings for its new id yet.

## Takes

**A photo keeps the whole cut as a take.** `cut.capture` freezes every value that the cut shows, whether it comes from the cut or from the scene, with camera, lens and post-processing. Later changes never reach a take.

| You want to | Use | What happens |
| --- | --- | --- |
| Take a photo | `cut.capture` | The settings become the next take. If a take has the same settings, the photo goes to that one |
| Try something | `cut.capture` with `preview` | No take. A preview may replace another preview |
| Go back to a take | `take.load` | The cut gets its settings, camera and post-processing. Its name, notes and takes stay |
| Pick the good one | `take.choose` | Marks it. The cut stays as it is |
| Start again | `take.retake` | Like loading, from the chosen take or the one in `take`. Settings that are in no take yet are first kept as one, without a photo. `scene=true` starts from the values of the scene |
| Tidy up | `take.hide` | Leaves it out of the panel. Nothing is deleted |
| Look inside | `take.get` | Everything that was frozen, as JSON |

- **A photo never replaces a file.** `cut.capture` refuses a path that exists. Without a `path`, it uses a new name in `photos/SCENE/` of the project, for which the scene must have been saved once.
- An edit of the cut while a photo waits cancels the photo, unless you undo it in time. So photo and take always match.
- Numbers of takes are not used again while the editor runs, also after undo. If you undo a photo, the image file stays. The take goes if this photo made it, and otherwise only the photo leaves the take.
- `cut.get` lists the takes. `saved_as` is the take that has what the cut shows now, or null.
- After loading, `loaded.problems` says what the take cannot bring back: objects that were added, removed or moved in the scene, or another model or detail level.
- Undo does not bring back the post-processing that a take replaced, because it is not in the document.
- Poses from `canonical.apply_pose_json` and `canonical.play_clip` are not part of a take. The photo command says so when an actor has one.
- If a photo is published but its take cannot be written, `cut.readiness` says so in `last_error`. The image stays, and `settings` in its `.sample.json` is the print that its take would have.
- Version 1.0.0 knows nothing about takes and can still replace a photo at the same path. Do not let it write to the same folder.
- Files such as models, textures and clips are not in a take. The `.sample.json` of a photo has their hashes.

## Frames for a video

`cut.export`, or **Export frames** in the panel, writes a cut as numbered pictures. Each frame goes through the same checks as a photo and looks the same, but makes no take.

- **A folder is complete if its name does not end in `.partial`.** It gets its final name last, together with `sequence.json`: size, 30 frames a second, the settings, the files that were used, and a checksum of each frame.
- Without a `path`, it is a new folder in `exports/SCENE/` of the project, for which the scene must have been saved once. An existing folder is never replaced.
- **If the export stops, the frames so far stay** in the folder ending in `.partial`, with the reason in `stopped.json`. After a crash or on a full disk the reason can be missing. An export cannot go on later, so start it again and remove the old folder yourself.
- **An edit that changes the picture stops it.** Notes, labels and the selection do not. Play, moving the playhead, photos, `canonical.apply_pose_json` and `canonical.play_clip` are refused while it runs. Afterwards the playhead goes back to where it was.
- The panel and `cut.readiness` say how far it is, and about how much space it takes.
- `from` and `to` export a part of a cut. A cut of one frame shows its end, as after Play.
- The motion blur of post-processing does not show in photos and frames, because each one is drawn standing still.

The video is made outside of the editor, with ffmpeg and ffprobe. Get a checkout of this repository, run this from its root, and give it the folder that the export named. It checks every frame first, and refuses a folder that is not complete:

```bash
python3 -m tools.rendering.encode /path/to/project/exports/SCENE/CUT-1 cut.mp4
```

The edges in the pictures are not smooth. For a better video, export at twice the size and add `--height 720`.

## Clone and erase

`cut.clone` makes another cut with the same camera, lens, settings and labels. Notes and takes stay with the first. `cut.erase` removes a cut with its settings and takes, and reports the image files that stay. Each is one undo step. A cut of a core scene can be neither cloned nor erased: its cast is found by its name, and the manifest would bring it back.

## In the panel

The **Il Teatrino** window has the cuts, the playhead with Play, Pause and single frames, the takes, the export of frames, and one note for the cut. A click on a take is a retake from it, so unsaved work is kept. The note is written with Enter or when you leave the field. If a button is refused, the reason is below the takes.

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

`il_teatrino::cuts::takes::Takes` on the same node has the takes. A long list of them makes the scene file larger, because each one has every value of every node in the cut.

`canonical.apply_pose_json`, `canonical.play_clip` and post-processing are not saved with the scene, as before, and belong to no cut. Only a take keeps the post-processing.

Clone a cut with `cut.clone`. Jackdaw's own **Duplicate** gives the copy the same name inside, and commands then refuse that name. Use the id of one cut with `cut.change` to give it another name.
