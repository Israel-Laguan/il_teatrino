# Scene, cut and take findings

Research notes and a design proposal, checked 2026-12-24 against Jackdaw 0.20.2 and Il Teatrino `ecf956d`. The [decisions](#decisions) are approved. What is built since is in [Settings per cut](../docs/CUTS.md). The two spikes, [T-095](#spike-t-095) and [T-096](#spike-t-096), were run on 2026-12-25 against `1b5cf6a` and **both passed**. The [phases](#phases) are built, except for the search across scenes: PR-013, PR-014 and PR-016 are [merged](prs/README.md#merged-plans). The port to the next Jackdaw is open, in [PR-015](prs/PR-015.md), and what else is open is in [TASKS.md](TASKS.md). Notes of 2026-12-27 say what has changed since the research.

**[C]** means confirmed in documentation or source, **[I]** inferred, **[U]** unknown and **[R]** seen in the running editor. No tool was run for the research, so [C] means that a source says so, not that it was seen working.

## Recommendation

1. Make the cut the single place that stores everything a cut changes: cast, pose, clothes, props, lights, camera and script. Store differences from the scene.
2. Make a take a numbered, frozen copy of those settings plus its photos, created when a photo is taken.
3. Keep playback in Il Teatrino. Use Jackdaw's undo, tags and MCP batching instead of building new ones.
4. Start by moving per-cut data off the actors, because today an actor can belong to only one cut.

This would change if a settings map on the cut does not survive save, reopen and undo, or if Jackdaw announces its own cinematics editor.

## What blocked the design

As of 2026-12-24, unless a line says otherwise. PR-014 removed all of it, except that commands still find a cut by its name. The links go to the code of that day.

- Each actor's track names one cut ([stage.rs](https://github.com/Israel-Laguan/il_teatrino/blob/ecf956d/src/stage.rs#L16)), and so does each light key ([core_eval.rs](https://github.com/Israel-Laguan/il_teatrino/blob/ecf956d/src/stage/core_eval.rs#L43)). [C]
- Pose and outfit sit on the actor, so every cut shares them. [C] Material slots are the exception: they already hold a default plus per-cut values ([material_slots.rs](https://github.com/Israel-Laguan/il_teatrino/blob/ecf956d/src/performance/material_slots.rs#L11)). [C]
- The core crate already models sparse per-cut overrides ([model.rs](https://github.com/Israel-Laguan/il_teatrino/blob/ecf956d/crates/core/src/model.rs#L432)), but not per-cut clothes. [C] For imported scenes the editor applies position, visibility and lights from them, but not pose, clip or face values ([core_eval.rs](https://github.com/Israel-Laguan/il_teatrino/blob/ecf956d/src/stage/core_eval.rs#L152)). [C]
- A photo's record holds the camera, materials and file fingerprints, but not the cut's settings, so it cannot restore the cut ([capture.rs](https://github.com/Israel-Laguan/il_teatrino/blob/ecf956d/src/capture.rs#L766)). [C] Capturing to the same path replaces the earlier photo. [C]
- Cuts are found by a name stored inside them. [C] Jackdaw's plain Duplicate leaves two cuts with the same inner name, each with its own node id. The first won, until PR-014 made commands refuse such a name. [R]
- Since PR-013, commands for actors give a reason when they refuse. [R] Commands for cuts, capture, core scenes, materials, lights and `canonical.*` mostly returned only "cancelled". [C] Since PR-014, they [give a reason too](../docs/MCP_TOOLS.md#practical-limits). [R]

## Comparison

| Tool | Scene, shot and take | Inheritance | Playhead | Stills and video | Notes and labels | Borrow | Avoid |
| --- | --- | --- | --- | --- | --- | --- | --- |
| [FrameForge](https://support.frameforge.com/article/70-can-i-modify-an-existing-shot-instead-of-reshooting-it) | Set, scene, shot. A new version replaces the old, which stays [restorable](https://support.frameforge.com/article/210-i-just-accidentally-re-snapped-a-shot-have-i-overwritten-the-old-one) [C] | Full copy, with a manual push to other shots [C] | Two shots act as [keyframes](https://support.frameforge.com/article/72-help-i-created-a-bunch-of-tweens-but-they-dont-show-my-objects-in-motion-between-key-frames) [C] | The shot restores its picture's setup [C] | [U] | Picture and setup stored together | A push that [cannot be undone](https://support.frameforge.com/article/341-swapping-a-new-actor-or-object-for-one-in-already-snapped-shots) [C] |
| [Storyboarder](https://github.com/wonderunit/storyboarder/blob/master/src/js/window/main-window.js#L7097) (unmaintained) | Boards, no takes in this path [C] | Full copy per board [C] | None for 3D [I] | Settings saved with the image [C] | Dialogue, action, notes [C] | Settings and app version beside the image | Reusing one image filename |
| [Unreal](https://dev.epicgames.com/documentation/unreal-engine/sequences-shots-and-takes-in-unreal-engine) 5.9 | A shot is a sequence, a take is a copy that the shot switches to [C] | Nested sequences [C] | One master [C] | File name tokens [C] | Rating, notes, marks [C] | Copy and switch, old take kept | Takes [found by name](https://www.versluis.com/2023/09/working-with-takes-and-shots-in-unreal-engine/) |
| [Unity Live Capture](https://docs.unity3d.com/Packages/com.unity.live-capture@4.0/api/Unity.LiveCapture.Take.html) (support ending) | A take is a recorded performance with a number, rating and screenshot [C] | Timeline plus scene bindings [C] | One Timeline [C] | Screenshot per take [C] | Description, rating [C] | [Iteration Base](https://docs.unity3d.com/Packages/com.unity.live-capture@4.0/manual/ref-window-take-recorder.html), the take to start from | Relying on it |
| [Blender](https://github.com/blender/blender/blob/main/source/blender/editors/scene/scene_edit.cc) 5.3 | Scene copies, no native take [C] | Linked or full copy [C] | Per scene [I] | Render stamps [C] | Markers | Markers | Choosing between scene copies that share too much or too little ([user, 2026](https://blenderartists.org/t/hyper-shot-blender-has-no-native-concept-of-shot-states-so-i-built-one/1641870)) |
| [Cinema 4D Takes](https://help.maxon.net/c4d/2027/en-us/Content/html/54507.html.md) | A take is a set of differences [C] | Live overrides, nested [C] | Shared [I] | Take name in the file name [C] | No per-take note found | Reset a value to its parent | Nesting, automatic overrides |
| [Godot](https://docs.godotengine.org/en/stable/tutorials/animation/introduction.html) 4.8 | No shot or take [C] | RESET pose [C] | One player, many nodes [C] | Fixed-rate movie [C] | None found | Fixed-rate output | |
| [Kitsu](https://github.com/cgwire/zou/blob/main/zou/app/models/preview_file.py) | A take is a numbered media file with a status [C] | None | | Media only [C] | Comments, frame tags [C] | Automatic numbers, archive before delete | Tasks and approvals |
| [Flow Production Tracking](https://developers.shotgridsoftware.com/python-api/reference.html) | A version is media for review [C] | None | | Media only [C] | Open and closed notes [C] | Retire and revive | The whole pipeline |
| [OpenTimelineIO](https://github.com/AcademySoftwareFoundation/OpenTimelineIO/blob/main/src/opentimelineio/clip.h) 0.18.1 | A clip with several media, one active [C] | None | Edit order | Media links [C] | Markers [C] | Export later | Using it as the save format |
| [OpenUSD](https://openusd.org/release/glossary.html) 26.11 | Layers and variants [C] | Strongest layer wins [C] | Time samples | | | Unset means inherited | Overrides [orphaned by renames](https://openusd.org/release/usdfaq.html) [C] |

### Shared patterns

- The old attempt survives, and one attempt is marked as chosen (Unreal, Unity, Kitsu, OpenTimelineIO). [C]
- Removing has two steps, hide first and purge later (FrameForge, Kitsu, Flow). [C]
- Links by name or by a fresh id break: Unreal's name-based takes, FrameForge's [twins](https://support.frameforge.com/article/375-percolation-object-identity-and-twins) and OpenUSD's orphaned overrides. [C]
- No reviewed tool clearly combines a settings snapshot, a still and a rating in one take. [I]

### Disagreements

- **What a take is:** a recorded performance (Unity), a sequence copy (Unreal), a set of overrides (Cinema 4D) or a media file (Kitsu).
- **Full copy or live inheritance:** in a [2016 FrameForge thread](https://forum.frameforge.com/thread-4066.html) a user asked for set, scene and shot inheritance because re-applying changes was tedious. Staff refused, fearing surprise changes to finished shots. [C] This proposal uses both: the working cut inherits, and a take is frozen.

## Proposed design

### Definitions

- **Scene:** one Jackdaw `.bsn` file with the world, models, allowed clothes, story bible and scene script.
- **Cut:** an ordered moment in a scene with a permanent id, a length in frames and its differences from the scene. A new scene starts with one.
- **Take:** a numbered, frozen copy of all the cut's settings. Numbers are automatic and never reused. One take can be chosen.
- **Photo:** an image of one frame of one take. It never overwrites another photo.
- **Note:** text on a scene, cut or take. A "done" tick and an optional frame can come later.
- **Label:** a Jackdaw tag on a cut or scene.

### Ownership and overrides

| Data | Scene | Cut |
| --- | --- | --- |
| World, story bible, models | Owns | Reads only |
| Clothes | Allowed list, default outfit | Outfit worn |
| Actors and props | Available list, home position | In shot or not, position, pose, clip, expression |
| Lights | The lights and their defaults | Brightness, colour |
| Camera | | Owns, start and optional end |
| Script | Scene script | Its own script |

1. An empty value means "from scene" and is shown greyed.
2. A set value wins and has a "Reset to scene" button.
3. Scene changes reach empty values only, and never a take.
4. If a scene asset changes after a take, the take is marked "scene changed since".
5. "Apply to other cuts" is explicit, lists the cuts and is one undo step.
6. A new cut copies the previous cut's differences.

### Refine, retake, clone and erase

| Action | What it does | What is kept | Undo |
| --- | --- | --- | --- |
| Refine | Edits the working cut from where it is | All takes | Each change |
| Retake | Asks which take, or the scene's defaults, to start from and loads it | Unsaved work is first kept as a take | One step |
| Clone | Makes a separate cut with a new id, placed after this one | The original. Labels are copied, takes and notes are not | One step |
| Erase | Removes the cut, or hides the take | Image files and scene assets | One step |

- Photographing unchanged settings adds to the current take. Changed settings start a new take.
- Quick previews create no take, so an agent's trials do not pile up.
- Deleting image files is a separate command that lists them first. Undo does not reach the disk. [C]
- A fingerprint of the cut's settings links a photo to its take, detects "nothing changed" and stops an agent from overwriting newer edits. Image bytes cannot do this, because separate sessions can differ by a pixel ([verification](../docs/VERIFICATION.md#determinism)). [C]
- A still is a cut viewed at one frame. Adding an end state makes it move, so nothing needs converting. The core crate already stores a start and an end. [C]

### Journeys

| Journey | By hand | Through MCP |
| --- | --- | --- |
| Make and refine a cut | Add a cut, tick an actor "In shot", choose pose and coat in a docked window, frame the camera, take a photo. Warm the light, take another, choose take 2 | `cut.get`, `cut.change` with pose, coat and light together, `screenshot`, `cut.capture`, `take.choose` |
| Try three moods and go back | Retake from take 2, change the light, take a photo, repeat. Compare side by side and choose | `take.load`, `cut.change`, `cut.capture`, repeated, then `take.compare`. The agent reports differences and the person chooses |
| Turn a still into a move | Open the chosen take, set the end camera and pose, scrub, photograph start, middle and end | `cut.change` with end values, `cut.apply` at several frames, `cut.capture` |

## MCP operations

The status is that of 2026-12-24. Since 2026-12-27, everything marked "New" exists under these names, see [MCP tools](../docs/MCP_TOOLS.md). Pose and clothes are per cut, `cut.capture` records a take and never overwrites one, and `cut.readiness` reports to its caller.

| Operation | Status |
| --- | --- |
| Create a cut, record start and end, lens, light key, go to frame | Exists |
| Set pose, clothes and material | Exists, but pose and clothes are not per cut |
| `cut.capture` | Exists. Must record the take and refuse to overwrite |
| `cut.readiness` | Exists, but only writes to the log ([capture.rs](https://github.com/Israel-Laguan/il_teatrino/blob/ecf956d/src/capture.rs#L472)) |
| `cut.get`: full state, takes, fingerprint | New |
| `cut.change`: several changes, expected fingerprint, reads back the result | New |
| `cut.clone`, `cut.erase` | New |
| `take.load`, `take.choose`, `take.compare` | New |
| Several calls as one undo step, dry run, all or nothing | Jackdaw [`batch`](https://github.com/jbuehler23/jackdaw/blob/v0.20.2/crates/jackdaw_mcp/src/lib.rs#L901) [C] |
| Preview image, undo, tags, changes since a revision | Jackdaw [C] |

- A dry run cannot show a picture. It rolls back, and atomic or dry-run batches refuse operators that write files. [C] For a visual preview: change, screenshot, undo.
- Return reasons and data with [`warn_caller` and `report_to_caller`](https://github.com/jbuehler23/jackdaw/blob/v0.20.2/crates/jackdaw_api/src/lib.rs#L150), which extensions can already use. [C]
- Agents should send intent, such as "frame these two actors", and people should judge the images:
  - Replacing purpose-built tools with raw scripting raised the average collision rate from 0 to 0.603 in [VULCAN](https://arxiv.org/html/2512.22351). [C]
  - The best model completed 0.206 of scenes over many turns, against 0.763 for people, in [SpatialAct](https://arxiv.org/html/2605.31148). [C]
  - The best overall group scored 34.5 out of 100 on camera matching in [SceneActBench](https://arxiv.org/pdf/2607.22393). [C]
- [rust-blender-mcp](https://github.com/EL4CTEO/rust-blender-mcp) has the best edit shape found: expected revision, dry run and an atomic batch as one undo step. [C] It is three weeks old, so it shows the design, not the reliability.
- No reviewed server treats shot variants as a main feature. [I]

## Build or reuse

The Il Teatrino column is that of 2026-12-24. By 2026-12-27, all of it was built as the last column says, except for the scene list and the search across scenes (T-127 in [TASKS.md](TASKS.md)).

| Part | Jackdaw 0.20.2 | Il Teatrino | Do |
| --- | --- | --- | --- |
| Scene file | Yes | Uses it | Reuse |
| Scene list | No [C] | No | Build |
| Cut entity | Generic entities, stable ids | Camera only | Extend |
| Per-cut overrides | No | Imported scenes: core evaluates position, visibility, pose, clip, face and lights, but the editor applies only position, visibility and lights. Authored scenes: material slots and light keys [C] | Extend, following core |
| Per-cut clothes | No | Missing in core too | Build |
| Takes | No | No | Build |
| Photos | Screenshots | Crash-safe capture | Extend |
| Notes | None found | One text field per cut | Extend |
| Labels | [Tags](https://github.com/jbuehler23/jackdaw/blob/v0.20.2/crates/jackdaw_scene_types/src/lib.rs#L275), open scene only. ASCII, no spaces, 64 characters [C] | No | Reuse, add search across scenes later |
| Grouped undo | [`with_history_span`](https://github.com/jbuehler23/jackdaw/blob/v0.20.2/book/src/developer-guide/editor-tooling.md) | Used since PR-013 by `set_component` and by creating a cut [R] | Reuse |
| Many actors, one playhead | One clip on one object; compiles [position, rotation and scale](https://github.com/jbuehler23/jackdaw/blob/v0.20.2/crates/jackdaw_animation/src/compile.rs#L276) only [C] | Yes | Keep ours |
| Video | None found | No | Build later |

Jackdaw had no release after 0.20.2, and `main` showed no sequencer work as of 2026-12-15. Its docs list cinematics as "Not started". [C] `main` has rewritten the docking, so the next version bump will touch the panel. [I] No mature Bevy cutscene sequencer was found.

## Phases

All three were built by 2026-12-27, except that the search only covers the open scene (T-127 in [TASKS.md](TASKS.md)). A contact sheet is also lost after a rename without saving (T-129).

1. **Smallest useful version:** settings stored on the cut under permanent ids, with old scenes migrated; `cut.get`, `cut.change`, clone and erase; photos that create takes; load and choose a take; one note field; reasons on every refusal.
2. **Next:** side-by-side compare, "scene changed" marks, "Apply to other cuts", labels and search, note ticks, contact sheet, file clean-up.
3. **Video:** numbered frames through the existing capture path, encoded outside the editor; cuts played in order; then OpenTimelineIO export.

**Not doing:** nested takes, automatic overrides, threaded comments, approvals, tasks, ratings, camera blending, one file per shot, a new timeline, our own MCP server, or automatic picking of the best take.

## Decisions

**Approved on 2026-12-25 as recommended.** The recommendation comes first.

1. **Where do per-cut settings live?** On the cut. The alternative is a map on every actor, which makes clone and erase touch every actor. T-095 informs this.
2. **Is one scene one `.bsn` file?** Yes. Searching labels across scenes then needs extra work.
3. **What does retake mean?** Start again from a take you pick, with the chosen take as the default.
4. **Do scene changes reach existing cuts?** Yes for values left "from scene", never for takes.
5. **Who owns playback?** Il Teatrino.

**Approved for PR-014 on 2026-12-25**, and the last one on 2026-12-26:

1. An actor command changes the active cut, or the one in `cut`. `cut=scene` changes the default.
2. Old scenes move to the new form when they open, as one undo step. The old form stays readable.
3. `cut.capture` refuses a path that exists. `preview` makes no take, and replaces only another preview.
4. The fix for T-122, `lift`, is opt-in, so older scores play the same.
5. A light with a light key from an older scene keeps the last values between cuts, as before. One without a key goes back to its own values, and one from a manifest follows the manifest.

**Taken in PR-013**, merged on 2026-12-25:

- **`faceLimits` changed in place.** It was never released. `PP` opens the jaw a little, and one head closes its lips less. All other old scores play exactly the same.
- **The first edit of an imported cut copies its camera to the document.** The cast stays in the manifest.
- **`face.set` keeps saved faces as they are.** Limits are a new field, and a name without a side is written as both sides when the command runs.
- **`smirking` stays as it is (T-062).** Every correction showed the teeth again.
- **Large pictures stay out of git.** The scenes, the tool and a manifest with checksums are in it.

**Approved for PR-016 on 2026-12-27.** [Settings per cut](../docs/CUTS.md) describes them:

1. A cut of one frame keeps showing its end after Play, and an export shows its end too.
2. Ticks on notes go into the text of the note. Old notes stay as they are.
3. An export that stops keeps its frames in a folder ending in `.partial`.
4. The clean-up lists files first, and moves them to a trash folder. Emptying it is a second listed step.
5. The place of a cut in the order gets its own component. A new field of `IlTeatrinoCut` would change the print of every take.
6. Search across scenes is not part of it (T-127).

One choice of the code is not explained there: [otio.rs](../src/cuts/otio.rs) writes the JSON of the timeline itself, so that nothing new is linked.

## Riskiest assumptions

| Assumption | Cheap test |
| --- | --- |
| A settings map on a cut survives save, reopen, undo and redo | **Holds**, see T-095 |
| An extension can read Jackdaw's clips and play several at once | **Holds**, see T-096 |
| Grouped undo works inside our operators | **Holds.** PR-013 creates a cut with its settings in one span, and one undo removes both |
| Loading a take restores the picture | **Holds.** `acting takes` checks it in the editor, see [Verification](../docs/VERIFICATION.md#run-the-checks) |
| Takes do not bloat the scene file or slow undo | **Holds.** 50 cuts with 40 entries of 3.2 KB each, as 20 takes of two actors: 6.6 MB. Opening took 0.4 s, an edit 0.02 to 0.04 s, undo 0.05 s and saving 0.1 s, on 4 virtual cores with software rendering |
| Agents do better with `cut.change` than with small calls | Make the same ten edits both ways. Count errors and calls |

<a id="spike-t-095"></a>
## Spike T-095: per-cut settings stored on the cut

**Status:** passed on 2026-12-25, in Jackdaw 0.20.2 with the packed and signed extension. The code was thrown away.

**Question:** can one actor have a different pose and outfit in two cuts when those settings live on the cut, and do they survive undo, redo, save and a restart?

`MaterialSlots` shows part of this ([verification](../docs/VERIFICATION.md#lifecycle-and-tutorials)). Its default value survives undo, redo, save and reopen in one editor session. Its per-cut values survive cut switches and respawn, but saving and restarting with them is untested. What is new here is a map on the cut, keyed by the actor's `SceneNodeId`, that holds nested values where some are empty.

**Setup**

- Work on a throwaway branch and a copied scene, in the isolated profile that `tools/verification` creates.
- Use one test actor and two cuts, A and B.
- Add one temporary component to the cut entity: a map from actor id to an optional pose and an optional outfit. Write it with the existing `set_component`.
- Store the id as text. It is a 64-bit number, and some JSON clients round numbers that large.
- Make the preview read the active cut's entry first and the actor's own value when it is empty.

**Checks.** Compare the stored values first, then a capture.

- [x] A and B show different poses and outfits on the same actor, and switching back and forth repeats them.
- [x] Editing A leaves B unchanged.
- [x] Undo reverts only the last edit, and redo brings it back.
- [x] After save, quit, restart and reopen, both cuts hold equal values for the right actor.
- [x] Renaming the actor and a cut breaks nothing.
- [x] Clearing a value in A falls back to the actor's own value.

**Result: the settings go on the cut.** The mannequin wore a jacket with one arm out in A, and a tunic with another skin colour in B. All 29 checks of the storage passed, also for an entry that is removed from the map. The pictures of both cuts are equal pixel for pixel after switching and after a restart.

What was learned:

- **`set_component` cannot write an empty value yet.** It takes the `null` of an empty `Option` for a number that is not finite and cancels, without a reason (`has_null` in `src/lib.rs`). With Jackdaw's `component.set` alone, the same value is written, saved and undone correctly. PR-014 stores plain text instead, so it needs no empty values.
- The file writes an empty value as `core::option::Option::None` and reads it back.
- A node id stays the same after undoing a delete. The entry of a deleted actor stays on the cut meanwhile. A scene that has no ids yet gets new ones at each opening, until it is saved.
- **Old scenes can be moved over when they open.** Writing the settings from the `SceneOpened` event works, and is one undo step. The scene then counts as changed. `component.remove` refuses if nothing is selected, so an old track has to be emptied instead of removed.

**Outcome**

- **All pass:** put per-cut settings on the cut, and plan phase 1 with a migration.
- **Storage fails:** record which step lost data, then run the same checks with the map on the actor, as `MaterialSlots` does.
- Either way, write the result here and discard the branch. Migration, takes, UI and MCP operators are out of scope.

<a id="spike-t-096"></a>
## Spike T-096: Jackdaw clips on our playhead

**Status:** passed on 2026-12-25, in Jackdaw 0.20.2 with the packed and signed extension. The code was thrown away.

**Question:** can an extension read Jackdaw's clips and move two objects together from our playhead?

Jackdaw 0.20.2 plays one clip on one object at a time, and its extension crate does not export the clip types. The types are registered for reflection, so reading them by type path may work. This comes from reading the code and has not been run.

**Setup**

- Work on a throwaway branch and a copied scene, in the isolated profile that `tools/verification` creates.
- Give two named cubes one clip each, with position and rotation keys. Check in the `.bsn` that every key is under its track, so this tests reading and not saving.
- Read `Clip`, `AnimationTrack` and the keyframes through the type registry. Sample linear and step tracks and write the result through the existing preview layer.
- Leave cubic tracks out.

**Checks**

- [x] Clip length, track paths, interpolation and all keys read back equal to the file.
- [x] Both cubes move together at the start, middle and end of a cut.
- [x] Each cube matches Jackdaw's own playback at the same times, tested one at a time.
- [x] A key edited in Jackdaw's timeline shows up without a restart.
- [x] Leaving the cut restores both cubes, and saving does not store preview positions.
- [x] The same holds after save, restart and reopen.

**Result: cuts can refer to Jackdaw clips for object movement.** All 22 checks passed, with one linear and one stepped object. The test objects were named nodes without a mesh, and their positions were read as numbers.

What was learned:

- The clip, its tracks and keys can be read by type path. Nothing has to be linked.
- Jackdaw's own playback needs **Play** before it follows its playhead. After **Stop**, the object stays where it was last, until something else moves it. The document is not changed, but our preview takes that place for the authored one.
- **Jackdaw's undo does not take back a key that its keyframe button (`animation.toggle_keyframe`) made**, and the key is saved. A key that is changed with `component.set` is undone. This is Jackdaw's behaviour, so our panel should not offer that button.
- Cubic tracks were left out, as planned. They need the same tangents as Jackdaw, or a refusal.

**Outcome**

- **All pass:** cuts can refer to Jackdaw clips for object movement.
- **Reading fails:** keep our own tracks in Jackdaw's shape, so they can be converted later.
- Either way, write the result here and discard the branch.

## Not checked

- No tool, test or build was run for the research, including Il Teatrino. The two spikes ran only the checks listed there.
- Some documentation was read through a summarising reader. The main FrameForge, Storyboarder, Unity and research paper pages were reopened directly, but not every link.
- Not read: Unreal engine source, undo for Unreal's New Take, Blender's manual and conference talks.
- FrameForge's current version, and the shot models of Previs Pro and Cine Tracer, are unknown. ShotPro's store listing returned 404. Storyboarder's desktop app is [no longer maintained](https://github.com/wonderunit/storyboarder/issues/2509).
- Evidence about people working alone is thin and mostly forum posts.
