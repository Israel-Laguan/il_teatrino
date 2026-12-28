# Cut and take findings

Why cuts, takes and labels work as they do. How to use them is in [Settings per cut](../docs/CUTS.md). All phases of the design are built. The search in all scenes was the last one, on 2026-12-27.

The research of 2026-12-24 is in git: `git show 19db29e:tracker/CUT_AND_TAKE_FINDINGS.md`. It compares eleven tools with links, and has the proposed design, the journeys, the tables of what to build or reuse, the setup of both spikes, and what was not checked.

## Decisions

**Approved on 2026-12-25:**

1. **Settings live on the cut**, as differences from the scene. A map on every actor would make clone and erase touch every actor.
2. **One scene is one `.bsn` file.** So a search in all scenes has to read files.
3. **A retake starts from a take that you pick**, with the chosen one as the default.
4. **Changes of the scene reach a cut** where it has no value of its own, and never a take.
5. **Il Teatrino owns playback.** Undo, tags and batches are Jackdaw's.

**For PR-014:**

1. An actor command changes the active cut, or the one in `cut`. `cut=scene` changes the default.
2. Old scenes move to the new form when they open, as one undo step. The old form stays readable.
3. `cut.capture` refuses a path that exists. `preview` makes no take, and replaces only another preview.
4. `lift`, for a hand that reaches a prop in a hanging hand (T-122), is opt-in, so older scores play the same.
5. A light with a light key from an older scene keeps the last values between cuts, as before. One without a key goes back to its own values, and one from a manifest follows the manifest.

**In PR-013:**

- `faceLimits` changed in place, because it was never released. `PP` opens the jaw a little, and one head closes its lips less. All other old scores play exactly the same.
- The first edit of an imported cut copies its camera to the document. The cast stays in the manifest.
- `face.set` keeps saved faces as they are. Limits are a new field, and a name without a side is written as both sides when the command runs.
- `smirking` stays as it is, because every correction showed the teeth (T-062).
- Large pictures stay out of git. The scenes, the tool and a manifest with checksums are in it.

**For PR-016, on 2026-12-27:**

1. A cut of one frame keeps showing its end after Play, and an export shows its end too.
2. Ticks on notes go into the text of the note. Old notes stay as they are.
3. An export that stops keeps its frames in a folder ending in `.partial`.
4. The clean-up lists files first, and moves them to a trash folder. Emptying it is a second listed step.
5. The place of a cut in the order gets its own component. A new field of `IlTeatrinoCut` would change the print of every take.
6. [otio.rs](../src/cuts/otio.rs) writes the JSON of the timeline itself, so that nothing new is linked.

**For the search in all scenes, on 2026-12-27:** it only reads, and only saved files. Jackdaw does not hand its reader of `.bsn` files to extensions, so [scenes.rs](../src/cuts/scenes.rs) reads the text form itself. A file in Jackdaw's binary form is named as one that cannot be read.

<a id="not-doing"></a>
**Not doing:** nested takes, automatic overrides, threaded comments, approvals, tasks, ratings, camera blending, one file per shot, a new timeline, our own MCP server, or automatic picking of the best take.

## What other tools taught

- The old attempt survives, and one attempt is marked as chosen (Unreal, Unity, Kitsu, OpenTimelineIO).
- Removing has two steps, hide first and purge later (FrameForge, Kitsu, Flow).
- Links by name break: Unreal's name-based takes, FrameForge's [twins](https://support.frameforge.com/article/375-percolation-object-identity-and-twins) and OpenUSD's overrides that lose their target. So cuts and nodes have permanent ids.
- Users of FrameForge [asked for inheritance](https://forum.frameforge.com/thread-4066.html), and its staff feared surprise changes to finished shots. Here the working cut inherits, and a take is frozen.
- Agents do better with purpose-built tools than with raw scripting ([VULCAN](https://arxiv.org/html/2512.22351)), and are much weaker than people at judging scenes ([SpatialAct](https://arxiv.org/html/2605.31148), [SceneActBench](https://arxiv.org/pdf/2607.22393)). So agents send intent, and people judge the pictures.

## What the spikes showed

Both ran on 2026-12-25 in Jackdaw 0.20.2 with the packed extension.

<a id="spike-t-095"></a>
**Settings on the cut (T-095)** survive undo, redo, save and a restart, also after renames:

- A node id stays the same after undoing a delete. The entry of a deleted actor stays on the cut meanwhile. A scene that has no ids yet gets new ones at each opening, until it is saved.
- Writing from the `SceneOpened` event works, and is one undo step. The scene then counts as changed.
- `component.remove` refuses if nothing is selected, so an old track has to be emptied instead of removed.
- `set_component` takes the `null` of an empty `Option` for a number that is not finite, and cancels. Settings are stored as text, so they need no empty values.

<a id="spike-t-096"></a>
**Jackdaw's clips on our playhead (T-096)** can be read by type path, without linking anything:

- Jackdaw's own playback needs **Play** before it follows its playhead. After **Stop**, the object stays where it was last, until something else moves it.
- **Jackdaw's undo does not take back a key that its keyframe button (`animation.toggle_keyframe`) made**, so our panel does not offer that button.

**Takes do not bloat a scene.** 50 cuts with 20 takes of two actors make 6.6 MB. Opening took 0.4 s, an edit 0.02 to 0.04 s, undo 0.05 s and saving 0.1 s, on 4 virtual cores with software rendering.

**Never tested:** whether agents do better with one `cut.change` than with many small calls.
