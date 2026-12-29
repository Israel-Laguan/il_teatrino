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

**An actor with a `seed` starts a clip with `once` partway.** The seed shifts every clip, so that a crowd does not move as one, and a clip that plays once then ends earlier. With a negative `speed`, it starts at its end and plays whole. Set `seed` to 0 to see all of it. Saved scenes depend on this, so it stays.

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
- Files such as models, textures and clips are not in a take. The `.sample.json` of a photo has their checksums, and the model file of each node.

### Compare two takes

The **Compare** window shows two takes side by side, with the settings that differ. It lists the first 40, and `take.compare` reports all. It starts with the chosen take and the current one, and **Left** and **Right** pick others. It shows photos of the same frame if there are any, and otherwise says that the frames differ. **Choose take** below a picture marks the good one. **Save side by side** writes both pictures as one new file to the photos folder.

`take.compare` reports the same for `a` and `b`, and writes the picture to `path`, or to a new name with `save`. Actors that are in shot in neither take are left out. An object such as a chair is only in a take if the cut sets something on it. For the other take, the list then says "nothing", which means the value of the scene.

### Takes from an older scene

A take keeps what a cut can set. If you move an object, delete an actor or change a body shape in the scene, an older photo no longer shows the scene as it is.

- **The panel marks such takes with "scene changed"**, and the Compare window says what changed. These are the same problems that loading the take reports. While a cut plays, the marks wait.
- **Check files** compares the models, pictures and clips of the photos with the files now. It reads all of them in the background, so it runs only on request. It also names photos that are gone or were replaced, and nodes that got another model. Photos from before this feature do not say which model a node had, and the result says so.
- `take.check` reports both. With `files` it starts the check of the files. Call it again without `files` for the result.

## Settings for other cuts

To use settings of the active cut elsewhere, open the **Compare** window:

1. Tick what to use: parts of the camera, or what the cuts set on the selected actor, light or object.
2. Tick the cuts that get it.
3. **List changes** shows every old and new value. Nothing is changed yet.
4. **Change all** writes them as one undo step.

- **A value that this cut has from the scene is cleared in the others too**, so that they follow the scene as well. The list says "from the scene".
- A cut without a lens that gets only lens settings keeps its start and its end as they were, unless you chose a focal length. Between them, a lens zooms a little differently, so the list has its focal lengths too.
- If anything in these cuts changes after the list, the change is refused. Make the list again.
- Takes are never touched. If the picture of a cut changes, a new photo keeps it as a take.
- [`cut.spread`](MCP_TOOLS.md#example-use-settings-in-other-cuts) does the same, in two calls.

## Frames for a video

`cut.export`, or **Export frames** in the **Export** card, writes a cut as numbered pictures. Each frame goes through the same checks as a photo and looks the same, but makes no take.

- **A folder is complete if its name does not end in `.partial`.** It gets its final name last, together with `sequence.json`: size, 30 frames a second, the settings, the files that were used, and a checksum of each frame.
- Without a `path`, it is a new folder in `exports/SCENE/` of the project, for which the scene must have been saved once. An existing folder is never replaced.
- **If the export stops, the frames so far stay** in the folder ending in `.partial`, with the reason in `stopped.json`. After a crash or on a full disk the reason can be missing. An export cannot go on later, so start it again and remove the old folder yourself.
- **While it runs, the view shows each frame once**, so it moves in small steps. Afterwards it is as before.
- **An edit that changes the picture stops it.** Notes, labels and the selection do not. Play, moving the playhead, photos, `canonical.apply_pose_json` and `canonical.play_clip` are refused while it runs. Afterwards the playhead goes back to where it was.
- The panel and `cut.readiness` say how far it is, and about how much space it takes.
- `from` and `to` export a part of a cut. A cut of one frame shows its end, as after Play.
- The motion blur of post-processing does not show in photos and frames, because each one is drawn standing still.

The video is made outside of the editor, with ffmpeg and ffprobe. Get a checkout of this repository, run this from its root, and give it the folder that the export named. It checks every frame first, and refuses a folder that is not complete:

```bash
python3 -m tools.rendering.encode /path/to/project/exports/SCENE/CUT-1 cut.mp4
```

The edges in the pictures are not smooth. For a better video, export at twice the size and add `--height 720`.

## The order of the cuts

Cuts have an order, which the panel shows. **Earlier** and **Later** move the active cut, and `cut.move` moves any cut with `to` or `by`. Each move is one undo step and is saved with the scene.

- **Until you move a cut, the order is by name**, or that of the manifest for a core scene, and nothing is written. The first move gives every cut a place.
- A clone comes right behind its original. Other new cuts come last, by name.
- The order is in no take, so moving a cut never makes a take look out of date.
- The first move in a core scene copies the cameras of its cuts to the document, like [every first change](#cuts-of-a-core-scene).

**Play all** plays the cuts one after the other through their cameras, for as long as their exported frames would. It waits at each cut until its actors are loaded. If they do not load in 30 seconds, it stops and says at which cut. **Pause**, the slider, **Earlier**, **Later** or a click on a cut stop it. **Play** still plays only the active cut, and leaves the viewport where it is.

`cut.list` reports the order with lengths, labels and takes.

### For a video editor

**Export timeline**, or `cut.export_otio`, writes the order as [OpenTimelineIO](https://opentimelineio.readthedocs.io/), with one clip for each cut at 30 frames a second. Video editors that read it can go on from there.

- Each clip points to the newest complete export of its cut in `exports/SCENE/`. So [export the frames](#frames-for-a-video) first, without a `path` of your own.
- An export counts only if it has the whole cut as it is now, with the current post-processing, and every frame with its size. If a file that it uses was replaced since, or a node got another model, it does not count either. The tool that makes the film also compares the checksums. The report and the panel name every cut without one, and that clip has no media.
- The paths are relative, so move the file and the exports together. Only if they are on different drives, the paths are whole, and moving breaks them. A file is never replaced.

To make one film from all cuts, give the timeline to the same tool. All exports need the same size.

```bash
python3 -m tools.rendering.encode /path/to/project/exports/SCENE/SCENE-1.otio film.mp4
```

## Clone and erase

`cut.clone` makes another cut with the same camera, lens, settings and labels, right behind the first. Notes and takes stay with the first. `cut.erase` removes a cut with its settings and takes, and reports the image files that stay. Each is one undo step. A cut of a core scene can be neither cloned nor erased: its cast is found by its name, and the manifest would bring it back.

## Labels and search

`cut.label` adds or removes a label, and so do **New label** and **Remove label** under **Notes and labels** in the panel. Labels are Jackdaw's own tags: ASCII letters, digits, `_`, `-` and `.`, without spaces.

**Find** above the cuts shows only those with these letters in their name, beat, note or labels. The active cut always stays. `cut.list` takes the same as `text`, and a whole label as `label`. The order, **Play all** and the timeline always have all cuts.

### In all scenes

**All scenes** beside **Find** looks in every saved scene of the project, by the same words. `cut.list` does it with `all_scenes`. A click on a cut opens its scene in a tab of its own, at that cut. What you have not saved in another tab stays there.

- **Only saved files are searched**, and the answer says so. If a scene is open with changes that are not saved, the search finds what its file has.
- Nothing is opened or changed by searching. A file that cannot be read is named, with the reason. That includes scenes in Jackdaw's binary form.
- The project is the folder around `assets`, so save the open scene once first. Scenes in linked folders count too, also if the link leads out of the project. Folders whose name starts with a dot are left out, and so are `target` and `node_modules` outside of `assets`.
- If the cut is not in the open tab any more, the panel says so. Then its file is older than the tab.

## Notes with ticks

A line of the note that starts with `[ ]` can be ticked, and `[x]` is done. A frame at its end, as in `[ ] fix the hand @48`, says where. Everything is plain text in the note of the cut, so notes from before stay as they are.

- The panel lists these lines. A click ticks one, **@48** goes to its frame, and **New line to tick** adds one.
- `cut.note` does the same with `add` and `frame`, `tick` and `remove`. It changes one line and no other.
- Notes are in no take, so a tick never makes a take look out of date.
- Lines with a frame are markers in the [timeline for a video editor](#for-a-video-editor), red if they are open and green if they are done.

## Contact sheet

**Make contact sheet** in the **Compare** window, or `cut.contact_sheet`, writes one picture of all cuts in their order. Each has the newest photo of its chosen take, or else its newest photo. A cut without a photo gets an empty tile, because the sheet takes no photos itself. The font has only basic letters, so others become question marks. The report lists which tile is which cut. The sheet stays in the window when you save its scene under another name, or if Jackdaw gives it a new name and cannot save it.

## Clean up files

Photos and exports stay on the disk when you undo, erase a cut or export again. In the **Compare** window, or with `files.list`, `files.clean` and `files.empty_trash`:

1. **List unused files** shows them with the reason and the size. Nothing is changed yet.
2. **Move to trash** moves them to `photos/.trash` and `exports/.trash` in the project. Until the next step, you can move them back by hand.
3. **List trash** shows what is in there, for the whole project. **Delete for good** deletes exactly that. No other step deletes anything, and undo does not bring files back. What a take or a file uses again is listed apart and stays: move it back by hand.

If anything changes after a list, the next step is refused. Make the list again.

**Unused are:**

- photos that no take has, with their other images and `.sample.json`, and previews
- exports that stopped
- complete exports, if there is a newer one of the same cut, frames and size. One that shows a cut or a take as it is now stays, unless the newer one shows the same

**In doubt, a file counts as used:**

- Only the folders of the open scene are looked at, `photos/SCENE` and `exports/SCENE`. If another scene of the project has the same file name, both use the same folders, and nothing is listed.
- A photo or export stays if any saved scene (`.bsn`) or timeline (`.otio`) of the project names it, or a take in the open scene that is not saved yet. If one of these files cannot be read, nothing is listed.
- Files that Il Teatrino did not write or that were edited since stay, and so do saved comparisons and contact sheets. Checksums tell.
- A link in `photos/` or `exports/` stays and is not followed. Links to folders with scenes are followed, but only to read what the scenes name. If a link of the project leads nowhere, nothing is listed.
- After a crash of the editor during an export, its folder ending in `.partial` has no `stopped.json`. It could still be in use by another editor, so remove it by hand. The same goes for folders of exports that were stopped before this feature.
- A timeline outside of the project is not found. Keep it inside, or export again.

If undo brings back a take after its photo went to the trash, the take still works and only the picture is missing.

## In the panel

The **Il Teatrino** window has one card for each step, from top to bottom. A card opens and closes with a click on its header, which says what matters while it is closed.

| Card | What it has |
| --- | --- |
| **Cuts** | The search, the cuts in their order, the name of the active one, and new, clone, erase and move |
| **Playhead** | The frame, Play, Pause, Play all, single frames, and the camera at the start and the end |
| **Takes and photo** | Take photo, the takes, and **Check files** |
| **Notes and labels** | The note, the lines to tick and the labels |
| **Export** | Frames and the timeline |
| **Picture look** | Post-processing |
| **Selected actor** | What the model can do, quick keys, motion, detail, joints, and the body of a mannequin. **Open Acting** opens the [Acting window](SILENT_ACTING.md) |

The **Compare** window has [two takes side by side](#compare-two-takes), [settings for other cuts](#settings-for-other-cuts), the contact sheet and the unused files.

- **To rename a cut,** change **Name** and press Enter or **Rename**. Leaving the field changes nothing. The note is written with Enter or when you leave the field.
- A click on a take is a retake from it, so unsaved work is kept.
- **If a button is refused, the reason stands at the bottom of the window**, until the next button or cut. A button that is dark has nothing to do now.
- In a scene with many cuts, their list scrolls, so that the playhead and the photo stay in place.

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

`il_teatrino::cuts::order::CutOrder` on the same node has the place in the order, from 1.

`il_teatrino::cuts::takes::Takes` on it has the takes. A long list of them makes the scene file larger, because each one has every value of every node in the cut.

`canonical.apply_pose_json`, `canonical.play_clip` and post-processing are not saved with the scene, as before, and belong to no cut. Only a take keeps the post-processing.

Clone a cut with `cut.clone`. Jackdaw's own **Duplicate** gives the copy the same name inside, and commands then refuse that name. Use the id of one cut with `cut.change` to give it another name.
