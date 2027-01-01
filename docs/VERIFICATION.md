# Verification

These checks run the real Jackdaw editor on Linux with the built extension. They compare it with Ragatta, follow the tutorials, and measure crowds. They need external models, so CI does not run them.

## Run the checks

You need:

- Jackdaw 0.20.2 with its SDK, and a display.
- A Vulkan driver. Draw counts also need Mesa's `VK_LAYER_MESA_overlay`.
- Python 3 with NumPy and Pillow.
- A [Ragatta](https://github.com/Israel-Laguan/ragatta) checkout with `cargo build -p ragatta-cli`, and the [six models](#assets-and-attribution) of the Matrix scenes. The [tools guide](../tools/README.md) lists the environment variables that locate them.

In the Ragatta checkout, `tools/sketchfab/sketchfab_dl.py UID --out input/sketchfab` downloads each model with a free Sketchfab token, and `python3 -I spikes/s011-matrix-stress/gen_scenes.py` writes the scenes and their library.

Build the extension with `jd build` in the SDK environment first. Then, from the repository root:

```bash
export RAGATTA_ROOT=/path/to/ragatta
python3 -m tools.verification.matrix dist/matrix prepare
python3 -m tools.verification.matrix dist/matrix install
```

| Check | Command after `python3 -m tools.verification.` | Result in `dist/matrix/` |
| --- | --- | --- |
| Ragatta references | `matrix dist/matrix reference` | `ragatta/` |
| Jackdaw captures | `matrix dist/matrix capture` | `jackdaw/` |
| Comparison | `matrix dist/matrix compare` | `sheet-*.png`, `difference/`, `metrics.json` |
| Second cold run | `matrix dist/matrix capture --label second`, then `matrix dist/matrix repeat --label second` | `repeat-second.json` |
| Scene lifecycle and operators | `lifecycle dist/matrix` | `lifecycle/` |
| Tutorials in the dock | `walkthrough dist/matrix` | `walkthrough/` |
| Crowds | `crowd dist/matrix time`, then `draws`, then `report` | `crowd/` |
| Rocketbox crowds at mixed detail | `crowd dist/matrix mixed` | `crowd/mixed.json` |
| Memory over repeated loads | `crowd dist/matrix retention` | `crowd/retention.json` |
| A crowd while it plays | `crowd dist/acting playing`, after `session` | `dist/acting/crowd/playing.json` |
| Rocketbox heads | `heads dist/matrix` | `heads/`, with `sheet.png` to look at |
| Grips, elbows and reach | `hands dist/matrix --label NAME` | `hands/NAME/`, with `sheet.png`, `props.png` and `arms.png` to look at |
| Finger and wrist controls, gestures | `hand_controls dist/matrix` | `hands/controls/`, with sheets of Female_Adult_01, Female_Child_01 and the mannequin to look at, and `*-gestures.png` |

`prepare` creates a separate Jackdaw configuration, project and signing key in `dist/matrix/profile`. Your own profile is not touched, and source models are copied. After a code change, repeat `jd build` and `install`.

The checks of hands and acting need no Ragatta checkout. Prepare them with `session` instead of `matrix`:

```bash
python3 -m tools.verification.session dist/acting
```

| Check | Command after `python3 -m tools.verification.` | Result in `dist/acting/` |
| --- | --- | --- |
| Undo and redo of 34 command cases, inspecting, reasons, saving after all of them, memory | `acting dist/acting commands` | `acting/commands/` |
| Mannequins who come into view with a cut show their own face. It generates their parts first | `acting dist/acting faces` | `acting/faces/`, with a picture of each expression |
| One actor in two cuts, and refused commands | `acting dist/acting cuts` | `acting/cuts/`, with a picture of each cut |
| Photos, takes, clone, erase, and a copy of an actor | `acting dist/acting takes` | `acting/takes/`, with the photos |
| A cut as numbered frames: repeated, edited meanwhile, stopped, after a restart, and as a video | `acting dist/acting export`, on X11 with xdotool | `acting/export/` |
| The order of the cuts, playing all of them, and the timeline for a video editor | `acting dist/acting order`, on X11 with xdotool and `pip install opentimelineio==0.18.1` | `acting/order/` |
| Two takes side by side, takes from an older scene, and settings for other cuts | `acting dist/acting compare`, on X11 with xdotool | `acting/compare/`, with pictures in `profile/project/window/` |
| Labels, notes with ticks, the contact sheet and the clean-up of files | `acting dist/acting files`, on X11 with xdotool and `pip install opentimelineio==0.18.1`. It first empties `profile/project/photos/` and `profile/project/exports/` | `acting/files/`, with pictures in `profile/project/window/` |
| Cuts, takes, playhead and note in the panel with the mouse, and scrolling in a small window | `acting dist/acting panel`, on X11 with xdotool | `acting/panel/`, with pictures in `profile/project/window/` |
| The three windows at 640 and 1000 pixels: what is in sight, a long name, many cuts, an actor and a refusal | `acting dist/acting layout`, on X11 with xdotool | `acting/layout/`, with pictures in `profile/project/window/` |
| Cuts in all saved scenes, and a click that opens one | `acting dist/acting search`, on X11 with xdotool | `acting/search/`, with pictures in `profile/project/window/` |
| The model report in the panel and through MCP, compared with the `inspect` tool | `acting dist/acting models`, on X11 with xdotool | `acting/models/`, with pictures in `profile/project/window/` |
| Creating a cut, changing a model, cuts of a core scene | `acting dist/acting scenes` | `acting/scenes/` |
| Save, close, open, restart, detail levels, two actors | `acting dist/acting replay` | `acting/replay/` |
| A scene from nothing with the mouse: actors, clips and props. The same through MCP on the other bodies | `acting dist/acting cast`, on X11 with xdotool | `acting/cast/`, with pictures in `profile/project/window/` |
| Every control of the Acting window with the mouse | `acting dist/acting window`, on X11 with xdotool | `acting/window/`, with pictures in `profile/project/window/` |
| Hands and grips | `hands dist/acting`, `two_hands dist/acting` and `hand_controls dist/acting` | `hands/` |

The generated mannequins have tests that need no editor. Each runs the generator first, which takes about a minute:

```bash
python3 -m unittest tools.verification.test_face_parts tools.verification.test_body_parts
```

They measure that eyes, mouths, noses, brows and hair lie on the skin in every expression and face shape, and that no joint opens. `python3 -m tools.rendering.mannequin_sheets ASSETS OUT` draws the sheets to look at, and its `compare` puts two versions side by side. It needs a Ragatta checkout.

The checks with the mouse also save pictures of the window for a person to look at, if `import` of ImageMagick is installed. They pass without it.

`old_scores` compares two versions of the extension frame by frame, in a scene of two cuts that a newer version first moves to its own form. It needs no editor and only the avatar in this repository. With several full heads, run it once for each, because every app watches its files and Linux limits how many can:

```bash
python3 -m tools.verification.old_scores dist/scores --base origin/main
```

The last five rows of the first table use the four packaged Rocketbox avatars from the demo project. The hand checks add the mannequin. The checks give their copies today's [rig profile](ROCKETBOX.md#upgrade-existing-glbs) first.

Close other heavy programs before `crowd time` and `crowd mixed`. The report holds the system load at each trial so that a busy run can be recognized.

## Results of 2026-12-22

Environment: Jackdaw 0.20.2, Intel Lunar Lake integrated GPU, Mesa 26.1.4, Linux 7.3.9. The raw reports are generated files. They are in git history: `git show ecf956d:docs/verification/matrix.json`, with `crowd`, `lifecycle`, `walkthrough` and `cold-repeat` beside it.

### Matrix and CelOutline

**The maintainer accepted the comparison sheets of 2026-12-28.** They were made before captures were drawn in the [order of the scene](#determinism). The numbers describe the difference, and no threshold grants acceptance.

Both renderers drew the same evaluated camera, placement, lighting, pose and materials. All 12 cuts were compared at start, quarter, midpoint, three-quarter and end.

| Output | Size | Frames | Worst mean RGB error | Largest channel difference | Most pixels differing by more than 10 |
| --- | --- | --- | --- | --- | --- |
| PBR | 960×402 | 60 | 0.0040 | 113 | 0.0008% |
| PBR | 1920×804 | 12 midpoints | 0.0010 | 112 | 0.0005% |
| CelOutline | 960×402 | 60 | 0.0188 | 178 | 0.0324% |
| CelOutline | 1920×804 | 12 midpoints | 0.0128 | 172 | 0.0168% |

**Repeated on 2026-12-28** on software Vulkan, for both renderers, with models downloaded again:

| Output | Size | Frames | Worst mean RGB error | Largest channel difference | Most pixels differing by more than 10 |
| --- | --- | --- | --- | --- | --- |
| PBR | 960×402 | 60 | 0.0040 | 95 | 0.0104% |
| PBR | 1920×804 | 12 midpoints | 0.0033 | 113 | 0.0069% |
| CelOutline | 960×402 | 60 | 0.0532 | 179 | 0.0425% |
| CelOutline | 1920×804 | 12 midpoints | 0.0344 | 172 | 0.0280% |

The worst frames are all from WALK-WIDE, where single pixels along the edge of the road differ. The editor needs 11 to 45 s for each sample there. Close everything else, because a capture gives up after 30 s.

Errors and differences are in 8-bit channel steps. `metrics.json` lists every frame with its hashes. Its `accepted` field is empty, because the review is not a part of the tool.

### Determinism

- Repeated captures within one session are identical.
- **Captures do not depend on the order of loading** since 2026-12-28, except for transparent meshes. On software Vulkan, all cold sessions were equal: 10 of RED-LOOK, 8 of CROSSWALK and 4 of WALK-WIDE.
- **The cause before:** where two surfaces have the same stored depth in a pixel, the last one drawn wins, and Bevy's order depends on which model loads first. In RED-LOOK a window box cuts through its wall, in CROSSWALK two pedestrians touch, and in WALK-WIDE tiles of the road overlap. There, two sessions differed by up to 131 pixels in a colour or ID picture and 253 in a cel picture. Captures now draw their opaque meshes in the order of the scene.
- **Some pixels changed once** with that. Over all 12 cuts, with 72 pictures of each kind, it was 412 pixels in colour, 256 in ID and 483 in cel pictures, almost all of them in WALK-WIDE. Its frame 48 changed most, by 369 cel pixels. No other cut has a picture with more than 6. The tables above are from before the change.
- **Not tested:** a real GPU, and the other nine cuts in more than one session with the change. Transparent meshes are not sorted, so two at exactly the same distance can still swap.
- Two actors in exactly the same place did the same on a larger scale. On 2026-12-27, before the change, 5,951 pixels of the ID picture went from one actor to the other between two captures of one session.

### Lifecycle and tutorials

- CROSSWALK, BUMP-OTS, RED-LOOK and AGENT-3SHOT keep a pose and a material edit through undo, redo, save and reopen.
- A material override and a cut-specific override keep their colours at low, mid, high and cinematic detail, when switching cuts, and after a respawn.
- All 174 operators are listed and described through MCP.
- All 22 steps of the walkthrough pass. It creates and records a cut, scrubs, drags a pose slider, undoes and redoes, sets the sheen, replaces the base mesh and undoes both, respawns the model, and restarts the editor. Pointer events are synthetic.
- Repeated on 2026-12-24 with the same result, now for 178 operators. A new check makes each of 14 commands the first edit of a scene that leaves out the fields it writes. One undo restores every live value, and redo brings the edit back. Before the fix, 10 of the 14 kept their edit after undo. On 2026-12-25, with the palm-first grip in place, `hand.finger` and `hand.wrist` joined the check, and all 16 pass.
- One earlier walkthrough run missed the **Record End** click. It did not recur in 92 further recordings, and the cause is unknown.

### Crowds

CROSSWALK in cut view, three trials per size, 30 warm-up frames and 600 measured frames. Each cell lists the three trials.

| | 92 actors | 336 actors |
| --- | --- | --- |
| Mean frame, ms | 19.1, 17.8, 18.4 | 44.5, 40.8, 39.4 |
| p50, ms | 17.8, 17.1, 17.5 | 40.4, 39.7, 38.8 |
| p95, ms | 25.1, 22.5, 24.1 | 72.1, 50.3, 46.3 |
| p99, ms | 33.5, 26.0, 29.0 | 115.4, 57.7, 49.9 |
| Scene load, ms | 332, 374, 334 | 612, 948, 591 |
| Shared GPU memory, MiB | 1514, 1268, 1516 | 1526, 1649, 1520 |
| Load average after measurement | 4.1, 3.8, 3.8 | 6.1, 5.1, 4.5 |
| Draw commands per submission | 118 | 123 |
| Animation graphs | 2 | 11 |

- The GPU has no memory of its own. The figure is system memory shared with it, as the driver reports it.
- Draw commands come from a separate run, because the counting layer slows the editor.
- Every actor is in view here, so none is suspended. With the camera turned away, all 92 and all 336 are.
- After each of three unloads, meshes, materials, images, animation graphs and clips returned to the count of an empty scene. Process memory did not. It was 942 MiB after the first load of 92 actors and 1129 to 1295 MiB after the reloads. For 336 actors it went from 1171 to between 1237 and 1299 MiB.
- Other programs were running, and the first 336-actor trial shows it. A run at a load average of about 7 gave means of 19 to 24 ms and 41 to 48 ms.
- The timings are from the build before the last undo fix, which did not touch rendering or animation.
- There is no measurement of the previous version, so these numbers do not show a speedup.

### Rocketbox crowds at mixed detail

Measured on 2026-12-24. 25 and 50 actors use the four packaged avatars, their own seeds, four clips and automatic detail. Three trials per size, 30 warm-up frames and 600 measured frames.

| | 25 actors | 50 actors |
| --- | --- | --- |
| Low, mid and high detail | 10, 7, 8 | 18, 20, 12 |
| p50, ms | 19.5, 18.0, 17.8 | 32.0, 31.1, 32.1 |
| p95, ms | 31.5, 29.6, 26.0 | 50.9, 51.1, 51.8 |
| p99, ms | 48.3, 40.9, 29.0 | 65.7, 59.5, 64.8 |
| Maximum, ms | 58.6, 78.4, 31.0 | 115.7, 63.3, 78.9 |
| Animation p95, ms | 1.8, 1.6, 1.5 | 2.8, 2.9, 2.9 |
| Load average after measurement | 5.4, 5.4, 6.3 | 6.3, 5.4, 4.9 |

- Animation takes under 3 ms of the frame, so the slow frames come from somewhere else. This check does not show where.
- The scene differs from the one measured for 0.5.0, so the numbers cannot be compared with it.
- Other programs were running.

- **These numbers are from before a fix of 2026-12-27.** Until then, an actor near the size where its detail changes made Bevy replace all actors of the same file, every few frames, see below.

<a id="crowds-that-play"></a>
### Crowds that play

Measured on 2026-12-28 with `crowd playing`, on software Vulkan and 4 virtual cores, so only compare the numbers with each other. 50 actors, two avatars, automatic detail, every second one with a score for face, eyes and hands.

| Actor | Frames in which it keeps its pose, wanted | Measured |
| --- | --- | --- |
| Below 100 pixels high | 75% | 75% |
| Below 300 pixels | 50% | 50% |
| Closer | 0% | 0% |
| Behind the camera | Not animated at all after 30 frames | The same |

- Nobody is held still while a cut is scrubbed.
- **An old error was found this way.** To load the next detail level early, the extension asked for its whole file. If the actors were made from that file, Bevy read it again and replaced all of them, about every sixth frame. The pauses were cut short: 40% instead of 75%, and 20% instead of 50%. Now it asks only for the meshes and materials. In three rounds that took turns between both versions, a frame of the playing crowd took 174 to 186 ms before and 148 to 149 ms after. Frame times differ a lot between runs here, so compare versions only in turns on an otherwise idle machine. Run `jd build` before `session`, which only packs the last build.
- **Cost of a frame,** p50: 1.9 ms for the 50 faces without scores, for blinking and `face.set`, and 4.5 ms with 25 scores. Hands take 0.05 ms and 1.7 ms. The animation systems, which include parts of both, take 2.3 and 3.9 ms.
- **Rig profiles are not shared between actors.** One has about 4 KB, and making it takes 0.2 ms at loading, or 9 ms for a full head, in an unoptimized build. After that, nothing in a frame depends on it. For 50 actors, sharing would save 0.2 MB.
- **Known:** with all four avatars at every detail level, 50 actors need a buffer above the 128 MiB that software Vulkan allows, and Bevy then ends the editor. The version before did the same.

### Memory over repeated loads

Each size was loaded and unloaded 24 times. After every unload, all resource counts were those of the empty scene. The table compares process memory after an unload early and late in the run, as medians of 7 unloads.

| Scene and allocator | 25 actors, MiB | 50 actors, MiB |
| --- | --- | --- |
| Mixed detail, default | 1891 to 1783 | 1661 to 1993 |
| Mixed detail, returns large buffers at once | 686 to 712 | 708 to 720 |
| Plain models without Il Teatrino, default | 1091 to 1127 | 1057 to 1097 |

**Il Teatrino does not leak here.** With the default allocator, process memory after 50 actors kept growing. With an allocator setting that returns large buffers at once, it stayed flat and far lower. The growth is free memory that glibc keeps in pieces. Plain models load fewer files per cycle, so they show less of it.

To get the lower memory use on Linux, start Jackdaw with these variables. Their effect on frame time was not measured.

```bash
MALLOC_ARENA_MAX=2 MALLOC_MMAP_THRESHOLD_=65536 MALLOC_TRIM_THRESHOLD_=65536 jackdaw
```

### Rocketbox heads

All 72 checks passed on Adult 01 and Child 01 of both families:

- A tint shows, and clearing it restores the exact picture at all five detail levels, hair included.
- An expression that only the full head has raises the detail from mid to full. Clearing it restores mid detail and the exact picture.
- Four gaze directions move both eyes the same way, and centring them restores the exact picture.

The checks cannot judge appearance, so a person also reviewed the sheet and approved it on 2026-12-24.

### Hands

Measured on 2026-12-25. Each actor holds a baton and a phone in both hands. The check poses the skin with the joints that the editor reports and measures its distance to the prop. The numbers cover both hands. A negative distance means that the skin is inside the prop.

| | Fingers to prop, mm, before | After | Palm to prop, mm, before | After | Hand turned against the forearm, before | After |
| --- | --- | --- | --- | --- | --- | --- |
| Female_Adult_01 | 16.5 to 32.7 | -1.8 to 3.2 | 6.3 to 12.8 | 0.2 to 0.8 | 89° to 161° | 50° to 69° |
| Male_Adult_01 | 19.2 to 39.0 | -1.5 to 1.4 | 9.9 to 19.1 | -2.5 to 0.0 | 85° to 161° | 51° to 70° |
| Female_Child_01 | 28.2 to 49.9 | -4.4 to 1.3 | 20.5 to 28.6 | 0.0 | 92° to 164° | 48° to 68° |
| Male_Child_01 | 24.1 to 41.5 | -2.1 to 0.7 | 16.9 to 28.7 | -2.0 to 0.1 | 83° to 163° | 50° to 70° |
| Mannequin, no finger joints | none | none | -0.3 to 10.2 | -1.5 to -0.3 | 74° to 156° | 63° to 67° |

The baton is held palm first and the phone is not. On the baton, fingers and thumbs end within 0.8 mm of the prop and palms within 0.3 mm.

The wrists were on their targets before and after, so the contact residual was 0 in both cases and did not show the problem. The causes, most important first:

1. When a prop appeared, the rig was indexed again and the already bent fingers were stored as their rest pose. The bend was then applied twice.
2. The hands assumed a handle along the X axis of the prop. The baton and the phone are long along Z, so the fingers ran along them and the left wrist turned about 160°.
3. One palm point and two finger lengths were used for every body. On the children the palm point lay 3 to 4 cm past the knuckles.
4. The thumb only curled with the fingers and did not move in front of the palm.

Other results:

- The measured hand profile matches the models within 1.0 mm at the palm, 0.1 mm at the joints and 1.0 mm at the fingertips.
- Every finger, thumb and wrist control reaches its angle within 0.05°, and values beyond the [limits](MCP_TOOLS.md#example-key-an-actors-performance) stop at the limit.
- An elbow target raises the elbows by 15 to 17 cm while both hands stay on the prop. It lowers the twist of the wrist but bends it further sideways.
- A hand target 5% beyond the arm's length is reached by moving the upper arm 9 to 13% of its length. At 30% beyond, the arm stops at 15% and the hand stays 10 to 12 cm short, which `contact_residuals` reports.
- **Some grips still ask for more than a wrist can do.** The limit is 80° of twist. The phone needs 110° to 119° on the avatars and 88° on the mannequin, and the baton up to 83°. The phone also bends the avatars' wrists up to 8° too far sideways. On the mannequin it is 9° with the baton and 14° with the phone. With the elbows out it is up to 5° on the avatars and 44° on the mannequin. The panel and the provenance file name each angle. The table shows less twist because the forearm takes half of it.

`two_hands` holds a 90 cm baton, 4 cm thick, with both hands. It solves the grip a second time on the skin in Python, and shows it next to the grip of the extension (`current grip`):

```bash
python3 -m tools.verification.two_hands dist/matrix --hold 'palms down' --actor Female_Adult_01 Male_Adult_01 Female_Child_01 Male_Child_01
```

- Every digit and palm touches the baton within 0.7 mm on all four actors, and digits stay 4 mm or more apart.
- No wrist passes its limits. The earlier grip needed a twist of 84° to 91° here, and now it is 61° to 72°.
- Wrists arch by 29° to 38°.
- The sharp edge of the baton cuts up to 2 mm into the skin between the measured points, mostly on the children.
- `palms up` is a prototype. The extension does not hold a baton that way, and it is [not planned](SILENT_ACTING.md#limitations).

The mannequin is a copy with a one-frame clip. The shipped file has no clip, so it gets no rig bindings and does not grip. Not tested in the editor: a prop attached to one hand while the other holds on. The numbers cannot judge appearance, so a person also reviewed the sheets, and accepted them on 2026-12-27.

#### Shapes, holds and handoffs

The grips changed after the measurements above, and `hands` was repeated in the editor on 2026-12-25. On all four avatars the digits and palms are within 0.8 mm of the baton and 1.5 mm of the phone. It now also covers one hand, a carried prop, a round prop, and a pick-up, handoff and release with undo and redo.

**A hand cannot reach a prop that the other one carries with a hanging arm.** It ends 2 to 25 cm short, and its arm goes through the body. Older scores have to play the same, so this stays. `hands` reports it in `carried`, `frame 45` and `frame 60`, and no longer fails for it.

**With `lift`, both hands reach it.** On 2026-12-26, `hands` handed over a baton and added a second hand that way, on all four avatars. Both hands are on the baton to 0.1 mm, and no wrist passes its limits where they meet. On the way there and back, a wrist can pass them by a few degrees.

One adult also did this with a phone and while walking. Both hands stay on the prop there too, but the wrists have to twist more: up to 21° past their limit with the baton while walking, and up to 54° with the phone, on which the hands also overlap by 12 mm. The maintainer accepted `props.png` and `sheet.png` on 2026-12-26.

Without the editor, the solver was run once on the skin of the shipped `Female_Adult_01.low.glb`, the only packaged avatar in this repository. The numbers are the distance of the nearest vertex to the prop in mm, for both hands. Negative is inside. The triangles of this level are large, so a palm can touch between its vertices.

| Prop | Thumb | Fingers | Palm |
| --- | --- | --- | --- |
| Bar, 3 cm square | 0.0 | -0.2 to 0.0 | 1.5 to 2.2 |
| Cylinder, 3 cm thick | 0.0 | -0.3 to 0.2 | 4.0 to 4.1 |
| Cylinder, 4.8 cm thick | 0.1 to 0.2 | -0.3 to -0.1 | 1.3 to 1.6 |
| Phone, by bone lengths as before | -1.8 | 2.3 to 3.8 | 3.3 |
| Phone, on the skin | 0.0 | -0.3 to -0.1 | 0.2 |
| Box, 10 cm wide | 0.0 | -0.3 to 0.4 | 0.2 |
| Ball, 7 cm | 0.1 | -0.3 to -0.2 | 1.7 to 2.1 |
| Tray, 30 by 20 cm, by bone lengths as before for a hand that does not drive it | -1.0 | 4.0 to 6.4 | 5.9 |
| Tray, on the skin | 0.0 | -0.3 to -0.1 | 0.0 |

The thumb was up to 1.7 mm off the cylinders before, measured the same way. Most of that was between the vertices: on the triangles it was at most 0.8 mm, and is now at most 0.3 mm, for bars of 2.4 to 5.4 cm. The report of overlapping hands was compared with the meshes of both hands on a 3 cm bar and a 4.8 cm cylinder, from the same and from opposite sides. It starts and stops within 1 cm of where the skins meet.

Fitting a wide prop took 13 to 182 ms per hand in a release build, once per skin and prop.

An automated test turns the chest once around while a hand holds on to a prop that stays in place. No joint turns more than 6° per half degree, except when the hand is behind the neck. With the previous elbow rule the same test found 10.5°.

#### Gestures

Fitted once to the skin of `Female_Adult_01.low.glb`, for both hands, and rendered outside the editor. `hand_controls` captured them in the editor on 2026-12-25. All 65 finger, wrist and rest states of the five bodies are within 0.05° of what was asked for. A person reviewed the sheets and accepted them on 2026-12-27.

- `fist`, `point` and `victory`: the thumb touches the fingers below it within 0.7 mm.
- `pinch`, `precision`, `write`: the thumb touches what it holds. In `write`, thumb and index finger are about 6 mm apart, around the pen.
- Fingers stop at the palm. A fit took up to 0.15 s per gesture and hand in a release build, once per skin.

### Faces

Measured on 2026-12-25 on the full heads of the [v0.1.5 archives](ROCKETBOX_PIPELINE.md#offline-conversion), without the editor. The playback rules were applied to the vertices. Lips and lids cross if the lower one is above the upper one. The table has the medians and the worst case of 112 heads. Female_Adult_16, Police_Male_02 and Police_Female_01 have no matching lip or lid vertices.

| Case | Measured | Before, mm | With `faceLimits`, mm |
| --- | --- | --- | --- |
| `MouthClose` without an open jaw | Lips cross | 21.2, worst 25.5 | 0.3, worst 0.5 |
| `MouthClose` with `JawOpen` | Lips cross | 3.9, worst 8.3 | 0.1, worst 2.4 |
| `sad` | Lips cross | 2.7, worst 3.6 | 0.3, worst 0.6 |
| `TongueOut` | Tongue inside the upper lip | 7.1, worst 10.3 | 0.0, worst 1.1 |
| Blink with squint | Lids cross | 3.4, worst 4.6 | 0.0 |
| `crying` with a blink | Lids cross | 2.6, worst 3.7 | 0.0 |

- **Asymmetry:** on the four reference heads the left frown moves 2.3 times as far as the right one, and the right lip press 1.6 times as far as the left. With limits, `sad` moves both halves of the face equally far, instead of 1.4 to 1.
- **Jaw:** `surprised` opens the lips by 10 mm. The yawn clip turns the jaw by another 13°, which made it 30 mm. With limits the jaw joint rests.
- **Corners of the lips**, measured again for PR-012 on the 104 heads with enough matching lip vertices. The first number is the median, the second the worst head:

  | | Without limits, mm | Limits of PR-011, mm | Now, mm |
  | --- | --- | --- | --- |
  | `angry` | 1.0, 2.1 | 1.2, 1.9 | 0.7, 1.4 |
  | `determined` | 1.1, 2.4 | 1.3, 2.2 | 0.8, 1.6 |
  | `smirking` | 1.4, 2.1 | 1.4, 2.1 | 1.4, 2.1 |

- **Measured again for PR-013** on 112 heads, with `cargo run --release --manifest-path tools/Cargo.toml --example faces -- HEAD.glb ...`. Pairs of vertices that touch at rest now tell each face how far its lips go. The table has the median and the worst head, in mm:

  | | Lips cross, before | Now | Largest gap, before | Now |
  | --- | --- | --- | --- | --- |
  | `PP` | 0.9, 2.7 | 0.5, 0.6 | 0.4, 1.9 | 0.7, 2.0 |
  | `MouthClose` with `JawOpen` | 0.1, 2.4 | 0.1, 1.4 | 2.1, 6.4 | 2.1, 6.4 |

  At rest, the largest gap is 2.4 mm, so `PP` shows no more teeth than a face at rest. Only Male_Adult_21 closes differently with an open jaw: its lips cross by 1.4 instead of 2.4 mm, and its gap grew from 1.1 to 1.8 mm.
- **Names of other conventions**, on real shapes: three of the heads were played with only their FACS or only their SRanipal names. With FACS names, the correction of the lip corners made `angry` and `determined` worse, by up to 0.9 mm. It is now only for shapes of one side.
- **One blink for both eyes, and the same frown under three names** work on a real head. To test them, the other names were taken out of a copy. No real head with only one eye joint was found. In a copy without one joint, that eye turns only as far as its shape does.

- **Closed lips and an open jaw:** `MouthClose` now uses the shapes of each head. With both at 1, the largest gap went from 3.6 to 2.2 mm (median), and from 10.2 to 6.4 mm on the worst head. In exchange, the lips of Male_Adult_21 crossed by 2.4 instead of 1.6 mm, until PR-013.
- **The tongue** opens the jaw to 0.65 instead of 0.5. Before, it was up to 3.2 mm inside the upper lip in this measurement.
- **Not fixed:** `smirking`. Every correction that was tried parts the lips and shows the teeth, which looks worse in the renders than the hidden overlap. For PR-013, every shape of the mouth was tried as a correction. The two best ones, `MouthUpperUpRight` and `MouthLowerDownRight`, showed a white line of teeth on both heads that were rendered.
- **Not found:** floating teeth. They stayed behind the lips in the renders of two heads.
- `face.set` has these limits only with `limits`.
- The body of the mannequin has no facial morphs. Its expressions are in the separate face parts.

Names of FACS, SRanipal and Headbox were compared with the ARKit shapes of the same heads. The jaw, the tongue, and the blink and eye turns of FACS move the same way (correlation of 0.96 or more). The weakest matches are the chin, the lip press, the lip funnel and the cheeks (0.3 to 0.7), because the conventions define them differently.

**A head with only FACS shapes**, tested on 2026-12-28 in the editor, with the packed and signed extension. The head of [face-shape](https://github.com/sunsided/face-shape) (EUPL-1.2) is not a real person: its author built it from code, with 16 action units named `au01` to `au43`. Its jaw is a joint, so its opening was added as `au26`. The head was put on the CC0 mannequin of the [Universal Animation Library](MODEL_TOOLS.md#files-from-other-programs) and converted.

- 15 of the 17 shapes got a channel by their name alone. `au23` (lips tightened) and `au25` (lips apart) have no close match and keep their names.
- All 20 expressions were played with `face.set`, and moved the right shapes. The pictures were looked at: smile, frown, brows, blink, wide eyes, pucker and jaw go the right way.
- The shapes have no sides, so an expression of one side, such as `smirking`, plays on both sides with half the weight. Channels that the head lacks do nothing: `angry` has no `MouthPress`, and `confused` no `MouthLeft`.
- **Not tested:** a head with only SRanipal shapes. None was found with a licence that allows it. The search covered Sketchfab, GitHub, Hugging Face, OpenGameArt and Quaternius. Poly Pizza, Kenney and itch.io refuse automatic access.

### Eyes

Measured on 2026-12-25 with the systems of the extension, but **outside the editor**: Bevy loaded the full heads, and the direction of each eyeball was fitted to its skinned vertices. 114 of the 115 full heads have eye joints, and Female_Adult_16 has none. The low level of Female_Adult_01, which is packaged here, was measured too. Each head looked at 4 directions at 0.5 and 3 m, without turning the head.

| Target | Off with `gaze`, degrees | Off with `look`, degrees |
| --- | --- | --- |
| Straight ahead | 0.7, worst 1.8 | 0.1, worst 0.2 |
| 15° to the side | 5.6, worst 7.1 | 0.1, worst 0.2 |
| 10° down | 5.7, worst 6.1 | 0.1, worst 0.2 |
| 25° to the side, 10° up | 10.8, worst 14.3 | 0.1, worst 0.2 |

- **Why `gaze` falls short:** it assumes that a shape turns an eye by 31° to the side and 23° up or down. The shapes of these heads turn it by 18° to 24° and by 7° to 11°.
- **Convergence:** at 0.5 m the eyes need 7.4° between them. `gaze` gives 4.2° and `look` 7.1°. At 0.25 m, on two heads, they need 14.1° and get 5.9° or 13.6°.
- **Lids:** at rest, the skin around the eye already lies up to 2.2 mm inside the eyeball (median 1.1 mm). Turning the eye joint beyond the shape changes that by at most 0.2 mm, up to 30° to the side and 25° up or down.
- **Looking down:** the shape of these heads leaves the upper lid where it is, so the top of the eyeball showed. The lids now come down with the eyes. Renders of two heads were looked at.
- **Near the limits** an eye stops, and `head` does the rest.
- **Hands:** a test turns the head as far as it goes and finds the arm in the same place, also on a rig whose arms hang on the neck.
- **Older scores:** 15 scores of versions 1, 2 and 3 were played on the packaged avatar and on a full head, and every second frame was compared with the version before. Joints and weights are equal, with two exceptions. Scores with `faceLimits` differ where the lips, the jaw or the tongue meet. On full heads, `AU_61_EyesTurnLeft` and `AU_62_EyesTurnRight` no longer add a second turn to the eyes, which was an error of unreleased versions.
- **In the editor:** Jackdaw 0.20.2 from crates.io, with the extension linked in instead of packed, on software Vulkan and a virtual display. One scene with two full heads.
  - 12 commands for gaze, faces, gestures and grips were each done, undone and redone. Each was one undo step.
  - The head turned by up to 60° while the actor picked up a prop, passed it on and let it go. No hand, forearm or chest joint moved.
  - In the Acting window, two buttons and one slider were used with the mouse. Each made one undo step. The list of targets opened and named the other actor.
- **Not tested:** the packed extension, saving and opening a scene again, the other controls of the window with the mouse, models with only FACS or SRanipal shapes, with one shape for both eyes, or without eye shapes. Tests with made-up faces cover the last two.

### Acting in the editor

Checked on 2026-12-25 with the **packed and signed extension** in Jackdaw 0.20.2, on software Vulkan and a virtual display.

- **Undo:** 34 command cases were each done, undone and redone. Each is one undo step, and brings back the document and what the scene shows. Inspecting is no undo step.
- **Creating a cut, changing a model and editing the cut of a core scene** are one step each. The edited cut is still there after saving and opening.
- **Saving:** a score with `look`, `eyes`, holds, gestures, speech and `faceLimits` plays the same after closing, opening and a restart. Every joint and weight is equal at 7 frames.
- **Two actors:** editing one does not move a joint of the other.
- **Detail levels:** joints are equal at low, mid, high and cinematic detail. On a prop they may differ by less than 2 cm, because the grip fits the skin of each level.
- **Acting window:** every list, slider, number and button was used with the mouse. Each change was one undo step, and a refused button said why.
- **Older scores:** 25 scores of versions 1, 2 and 3 play exactly as before PR-013, except for the jaw in `PP` with `faceLimits`.
- **Not tested:** other graphics drivers, macOS and Windows.

- **Mannequins that come into view:** four mannequins 40 m apart, each with an expression and a cut of its own. A cut to one gives the same picture as opening the scene on it, for each of them and also when they come back. Before, all eight of these pictures were different by 1,900 to 2,600 of 102,400 pixels, because the face did not move. Rocketbox avatars and the body of the mannequin were not affected.
- **The new mannequin, on 2026-12-29:** all parts of `acting`, the walkthrough, the hand checks and the ten demo sheets were run with it. Its palm is 0.15 mm from where the extension puts it, and was 0.29 mm before. It is thinner, so in a grip the hands are 2.5 cm closer to the prop and the elbows move by up to 1.3 cm. Arms that reach without a prop stand exactly as before. No score of another model changed.
- **A body that is replaced while its parts load** no longer ends the editor: in four starts, quality and styles of four mannequins changed 288 times without a pause. Before, every start crashed after 120.
- **All parts repeated on 2026-12-28**, with the same extension as before. Some failed at first, because the checks opened a scene in the first second after the start. The editor brings its start tab forward in one of its first frames, and a scene opened before that is then behind it. Nothing is lost, and a click shows it. This happened in 3 of 10 starts with the extension, which makes the first frames slower, and in none of 36 starts without it. The checks now wait for 30 frames, and it did not happen in 26 starts.

### Settings per cut

Checked on 2026-12-25 with the **packed and signed extension** in Jackdaw 0.20.2, on software Vulkan and a virtual display. The scene is in its old form, with two cuts added.

- **Older scenes look the same.** All 120 pictures of the ten demo scenes are equal to those of `1b5cf6a`, pixel for pixel. The move to settings per cut is one undo step, and the scene plays the same without it.
- **Older scores play the same.** 25 scores of versions 1, 2 and 3 were compared with `1b5cf6a` on the packaged avatar and on the full heads of the four demo avatars: 20,625 frames, no difference in joints, faces and props. Each score played in a scene of two cuts with their own actors, from the first cut to the second and back.
- **One actor, two cuts:** place, clip, pose, face, performance, contacts and the held prop differ. 20 commands for actors were called in 22 ways in each of the two cuts. Each left the other cut alone, was one undo step and could be redone. Everything is the same after saving, closing, opening and a restart.
- **`cut.change`** wrote settings for three nodes as one undo step. With an old fingerprint or one wrong value it wrote nothing. A light that one cut changes has its own values in the next one.
- **Objects:** a clip with curved keys moves an object within 0.1 mm of Jackdaw's own playback, at six times.
- **Refused commands:** 33 cases of commands for actors, cuts, capture, core scenes, materials, models and mannequins say why.
- **Saving after many commands:** 26 different commands were applied to one scene, which was the same after saving and opening.
- **Hands:** `hands` gives the same numbers and joints as `1b5cf6a`, and fails in [the same places](#shapes-holds-and-handoffs). In some runs all 105 pictures are equal. In the others, one pixel on an edge of the mannequin differs in three pictures and their sheet. All joints are equal in every run, so it comes from drawing and not from the pose. `hand_controls` is within 0.05° as before. `two_hands` ran for four avatars, and the sheet of Male_Adult_01 was looked at.
- **Not tested:** other graphics drivers, macOS and Windows, the Matrix scenes, and settings for the cast of a real core scene in the editor. An automated test covers those.

### A scene from start to end

Tried on 2026-12-26 with the packed and signed extension in Jackdaw 0.20.2, on software Vulkan and a virtual display, starting from an empty scene. Two actors, a baton, three cuts, takes, a lifted handoff, saving and a restart. Once with the mouse and the keyboard, in a window of 1500 by 1050, and once through MCP.

Both scenes were finished. After the restart, the cuts, takes and notes were the same in both. The photos were compared only in the MCP scene, where five pictures were equal pixel for pixel. The third cut by hand is a wide shot instead of a close-up, because the camera is hard to place at 5 frames per second.

What got in the way:

| Problem | By hand | Through MCP |
| --- | --- | --- |
| **An actor needs a track in the cut to play or take a prop.** A `clip`, `layer` or `performance` of the cut is not enough for an actor that never had a track. No button adds one, and the guides do not say so | Add `IlTeatrinoTrack` in the Inspector and type the name of the cut and the place in metres. Without a cut name, the actor disappears | `cut.change` with a `track`. `grip.pick_up` says that the track is missing, but not how to add it |
| A new actor needs `IlTeatrinoCharacter`, with the exact names of avatar, family and clip | Typed in the Inspector, without a list | Written as BSN text |
| A prop starts as a grip in the performance JSON, with its size and grip points | Typed into one line of the Inspector | `performance.load` |
| The panel did not scroll, so takes and note were out of reach with an actor selected | Fixed | |
| The model report takes half of the panel while an actor is selected | Fixed: it is one line | |
| Copies are named `CUT-01-2-2`, and the panel cannot rename a cut | Fixed: the panel has a field for the name | `cut.change` |
| Panel and Acting window open in front of the viewport | Drag them beside it once. Jackdaw 0.20.2 can give a window another place, but its extension crate does not export the type for it, and the places at the sides are too narrow | |
| Jackdaw closed twice while a file name was typed into the search of its Assets. It does the same without Il Teatrino, in two of three runs | Scroll to the file. Save often | |
| Actors cannot pass a prop to each other | [Known limit](SILENT_ACTING.md#limitations) | The same |

**The first three are solved since 2026-12-27.** The Acting window [adds actors and props](SILENT_ACTING.md#start-a-scene) from lists, and MCP has commands for it. `cast` makes such a scene with the mouse: two actors, a cut, a clip, a prop, a pick-up and a lifted handoff. Each button is one undo step. At seven frames, each hand that holds the prop has it within 3 mm of the same place in its palm, and no wrist passes its limits.

How a prop lies at first was measured on the four packaged avatars, with the right hand picking it up at frame 30. The numbers are degrees beyond the limit of the wrist, worst of the four:

| Turn, XYZ degrees | Phone, sideways | Phone, twist |
| --- | --- | --- |
| 0, 0, 0 | 69 | 25 |
| 0, -60, 0 | 0 | 36 |
| -30, -30, 0 | 20 | 59 |
| **-30, -30, 180** | 0 | 0 |

A baton straight across bends the wrist of a child up to 5° too far sideways. Turned by 15° and tilted by 15°, it stays within the limits on all four.

### Demo scenes

Ten [scenes](SILENT_ACTING.md#example-scenes) compare a clip alone with the same clip and acting. The first command downloads about 620 MB, checks it and converts it.

```bash
python3 -m tools.rendering.demos assets dist/assets
export JACKDAW_WORKSPACE=$PWD/dist/assets JACKDAW_HOME=/path/to/jackdaw
jd build
python3 -m tools.verification.session dist/acting
python3 -m tools.rendering.demos capture dist/acting
```

Repeated on 2026-12-27 at `2ef150b`: all ten sheets are equal to the ones in the manifest. The sheets are in `dist/demos/`, which stays out of git. [The manifest](../scenes/demos/manifest.json) has the checksums of the scenes, the downloads and the sheets that were looked at. The tool also prints what `contact.inspect` finds:

- `phone-read` needs 83° of twist while she reads, where a wrist has 80°. That comes from the clip. Taking the phone needed 100° until the phone lay turned and tilted.
- `handoff` bends the wrists up to 2° too far sideways. It was 20° until the baton lay higher, nearer and tilted by 15°. Both stay as they are for now.
- A prop cannot be held from below unless the clip turns the palm up. That is a [known limit](SILENT_ACTING.md#limitations).

**Videos.** This exports every frame of the acting at 1440 by 1440 and makes a silent MP4 of 720 by 720 from it. It needs ffmpeg and ffprobe, about 150 MB for each scene while it runs, and 3 to 4 minutes for each scene on 4 virtual cores with software rendering. The videos are in `dist/demos/`, outside of git.

```bash
python3 -m tools.rendering.demos videos dist/acting
```

### Frames for a video

Checked on 2026-12-27 with `acting export`, in Jackdaw 0.20.2 with the packed and signed extension, on software Vulkan and a virtual display. 34 checks, by hand and through MCP.

- **The same as photos:** 20 frames were exported twice in one session and are equal, byte for byte. Three of them equal a preview of the same frame after a jump, pixel for pixel. The scene is unchanged and has no new take.
- **Another session:** the same 20 frames are equal pixel for pixel. Cameras, settings and file hashes have to be equal too.
- **A camera that follows a moving actor** moves with it, and its frame equals a photo. Before, every photo of such a cut was cancelled, because Jackdaw has the actor at its place in the document between two frames.
- **Edited, stopped or refused:** a changed wrist ends the export and says why, and a note does not. The frames so far stay in the `.partial` folder, and no video is made of them. Play, `cut.apply`, `cut.capture` and a second export are refused while one runs.
- **Not tested:** a full disk, a crash of the editor during an export, other graphics drivers, macOS and Windows.

### Speed of an export

Measured on 2026-12-29 on software Vulkan and 4 virtual cores, so only compare the numbers with each other. People walk on a floor, under a sun with shadows, at 960×402. Each number is the median time from one finished picture to the next, of three rounds with 12 pictures.

| | 1.1.0 | Now |
| --- | --- | --- |
| 1 person | 888 ms | 274 ms |
| 25 people | 2170 ms | 604 ms |
| 100 people | 4288 ms | 1252 ms |
| 100 people, no shadows | 1608 ms | 456 ms |

- **Why:** one picture took 7 to 8 updates of the editor, and takes 3 now. The next frame is set up while pictures come back from the renderer. The view of the editor draws the scene in one of these updates, and no longer in all of them.
- **The same pictures:** 376 pictures of 27 cuts are equal to those of the published 1.1.0, pixel for pixel. They are parts of all Matrix scenes, of the ten [demo scenes](#demo-scenes), and of two acting scenes. These exports were 1.8 to 4 times faster.
- **What the renderer takes:** the scene is compared at the end of each update. During an update, Jackdaw has the actors where the document has them for a while, so a comparison there can miss a change.
- **After a jump from another cut,** an actor can keep its old pose for two updates. The first frame waits for that, and 20 of 20 exports right after a jump equal the photo of their frame.
- **Not tested:** other renderers than software Vulkan and the graphics card below, macOS and Windows.

#### On a graphics card, and against other renderers

Measured on 2026-12-29 with Jackdaw 0.20.2, the published 1.1.0, `main` at `bb93d54`, Ragatta `f666b62` and threers 0.1.8. The computer has an Intel Core Ultra 5 226V with its built-in Arc graphics, Mesa 26.1.4, Linux 7.3.11, X11 and a 60 Hz screen. The same scenes and size as above, but 48 pictures in at least three rounds. All programs ran in turns.

| | 1.1.0 | Now | Ragatta | threers |
| --- | --- | --- | --- | --- |
| 1 person | 148 ms* | 56 ms | 37 ms | 7 ms |
| 25 people | 206 ms | 100 ms | 57 ms | 18 ms |
| 100 people | 467 ms | 217 ms | 113 ms | 43 ms |
| 1 person, no shadows | 149 ms* | 57 ms | 28 ms | 5 ms |
| 25 people, no shadows | 189 ms | 99 ms | 42 ms | 11 ms |
| 100 people, no shadows | 453 ms | 214 ms | 82 ms | 29 ms |

\* 1.1.0 finished none of the exports with one person, and all of the others. The marked times come from the few pictures before each stop.

- **The gain is smaller than on software Vulkan:** 1.9 to 2.2 times with 25 and 100 people, and about 2.6 times with one person.
- **Ragatta is 1.5 to 2.6 times faster** than the export here. **threers is the fastest,** but it ran in a small program without an editor, cuts or checks.
- **1.1.0 cannot export the scenes with one person here.** It stops after 1 to 8 pictures with "scene or material inputs changed". The version now finished every export. The likely cause is the comparison during an update, see above. That is not proved.
- **The same pictures:** every picture that both versions finished is equal, pixel for pixel. Ragatta is almost identical. threers shows the same people, poses, camera and shadows, but is darker.
- **The screen is not the limit.** Without vsync, a frame of the open editor takes 7 to 13 ms instead of 16 to 17 ms, but the export times change by at most 8 ms. What limits them was not examined.
- **Spread:** the medians of the rounds stay within 4% for both versions, except for one of nine rounds of 25 people without shadows. It took 248 ms instead of about 99 ms, for an unknown reason. Ragatta stays within 15%, and the small times of threers vary by up to 3 ms.
- **Not tested:** other graphics cards, larger pictures and CelOutline. The programs of the comparison are in [issue 37](https://github.com/Israel-Laguan/il_teatrino/issues/37).

**The published 1.1.1** was measured on 2027-01-01, on the same computer and in the same way, again in turns with the others. There were three rounds, and eleven for 1.1.0 and 1.1.1 with 25 people. The computer was on battery in the first two runs, one of 1.1.1 and one of 1.1.0, both with 25 people and shadows. The times in the table leave them out, because all others were measured on mains power. The counts of exports below include them.

| | 1.1.0 | 1.1.1 | Ragatta | threers |
| --- | --- | --- | --- | --- |
| 1 person | not measured | 58 ms | 38 ms | 7 ms |
| 25 people | 200 ms | 99 ms | 64 ms | 20 ms |
| 100 people | 454 ms | 206 ms | 123 ms | 46 ms |
| 1 person, no shadows | not measured | 57 ms | 30 ms | 5 ms |
| 25 people, no shadows | 180 ms | 97 ms | 45 ms | 11 ms |
| 100 people, no shadows | 432 ms | 203 ms | 82 ms | 31 ms |

- **1.1.1 is 1.9 to 2.2 times faster than 1.1.0,** like `main` before. It finished all 34 exports, also those with one person.
- **The same pictures:** all exports of a scene with 1.1.1 are equal, pixel for pixel, to each other and to those of `main` above. With 25 and 100 people they also equal those of 1.1.0. With one person, 1.1.0 was not run again, and it finished no such export before.
- **Sometimes an export with 25 people is slow.** 2 of all 22 took about 260 ms for each picture: the one on battery, and one on mains power. That is slower than 1.1.0, which had no slow export. The cause is unknown.

### Photos that stopped

Checked on 2026-12-29 on the graphics card above, with 20 photos of a scene at a time, each at another place of the cut. The table has the photos that finished. The others stopped with "scene or material inputs changed", although nothing had changed.

| | 1.1.0 | 1.1.1 |
| --- | --- | --- |
| 1 person | 14 of 20 | 40 of 40 |
| 25 people | 20 of 20 | 40 of 40 |
| 1 person, no shadows | not measured | 40 of 40 |
| 100 people | not measured | 40 of 40 |

- **Why:** a photo compared the scene during an update, where Jackdaw can have the actors where the document has them. It is compared at the end of each update now, like an export. A change that is really drawn still cancels the photo.
- **The same pictures:** the 34 photos that both versions finished are equal, pixel for pixel.
- **Checks of 1.1.1:** `acting` passes `cuts`, `takes` and `faces`, and `export` without its part with the mouse, which needs a virtual display of its own.
- **Not tested:** macOS, Windows and other graphics cards.

### Order and timeline

Checked on 2026-12-27 with `acting order`, in Jackdaw 0.20.2 with the packed and signed extension, on software Vulkan and a virtual display. 39 checks, by hand and through MCP.

- **Order:** an old scene shows its cuts by name and is not changed. A move is one undo step, is there after a restart, and leaves the fingerprint and the take of a cut as they were.
- **Play all** showed three cuts in their order, through the camera of each, and stopped at the end. Pause and Play end it, and it is refused during an export. The scene is unchanged.
- **Timeline:** the official library, OpenTimelineIO 0.18.1, reads the cuts in their order, one after the other, and finds every frame. A cut that was changed after its export is named. The film from the timeline has all 22 frames.
- **Core scenes:** the cuts have the order of the manifest. The first move copies them to the document with their cameras, as one undo step. `acting scenes` checks that.
- **Not tested:** opening the file in a video editor, projects on another drive than the file, other graphics drivers, macOS and Windows.

### Compare and settings for other cuts

Checked on 2026-12-27 with `acting compare`, in Jackdaw 0.20.2 with the packed and signed extension, on software Vulkan and a virtual display. 42 checks, by hand and through MCP.

- **Compare:** two takes differ in exactly the three settings that were changed. The window and the saved picture show both photos of the same frame, and the saved one has their exact pixels. Nothing is written to the scene.
- **Older scenes:** the marks in the panel and the window say the same as loading the take. The check of the files names a clip with one more byte, a node with another model, and a photo without the list of models.
- **Other cuts:** the list has every old and new value and changes nothing. The code writes them as one undo step, and is refused after any other change. Takes stay as they are. `acting scenes` also does it with cuts of a core scene.
- **Cost:** with 30 actors and 10 takes, looking for scene changes in all takes took less than 80 ms. The panel does it take by take, at most twice a second.
- **Not tested:** cuts with hundreds of takes, other graphics drivers, macOS and Windows.

### Labels, notes, contact sheet and clean-up

Checked on 2026-12-27 with `acting files`, in Jackdaw 0.20.2 with the packed and signed extension, on software Vulkan and a virtual display. 60 checks, by hand and through MCP.

- **Clean-up:** it counts all files of the project before and after each step. Exactly the listed ones go to the trash, and exactly those are deleted. A photo that only another scene names, an export in a timeline, photos of takes and the last exports stay. If a scene starts to use a photo after the list, the move is refused until there is a new list.
- **Labels and ticks** are one undo step each, and no take looks out of date after them. The official OpenTimelineIO library reads a line with a frame as a marker.
- **Contact sheet:** every cut in its order, with its chosen take or newest photo, or an empty tile without one. Nothing else is written. A sheet that was made before the first save of its scene is there again after another scene was open, and so is that of a scene that Jackdaw renamed but could not save.
- **Not tested:** projects with thousands of files, network drives, other graphics drivers, macOS and Windows.
- **Known:** at about ten frames a second, a space typed directly before a key with Shift can get lost in any text field. That is in Bevy 0.20.

### Acting and hands after the rebuild of the windows

On 2026-12-27, all ten demo sheets had the same checksums as in the [manifest](../scenes/demos/manifest.json). `hands`, `hand_controls` and `two_hands` passed.

### The windows

Checked on 2026-12-27 with `acting layout`, `acting panel` and `acting search`, in Jackdaw 0.20.2 with the packed and signed extension, on software Vulkan and a virtual display.

- **At 640 and at 1000 pixels**, in an editor that is 900 high, the cuts, the playhead and **Take photo** are in sight without scrolling: in a plain scene, with an actor selected, and with 43 cuts. The active cut is then in sight too.
- A name of 77 letters is shortened, nothing is wider than its window, and a refusal moves no button. The report of the model is one line, with its problems below it.
- **Every operator of the old panel still has its button.** A test compares the list of all 123.
- **A cut gets another name** with Enter and with the button. Undo gives the old one back, and the cut stays on screen. A name that is taken is refused.
- **All scenes:** cuts of closed scenes are found by name, beat, note and label, by hand and through MCP. A broken file is named. No file is written, and nothing that was not saved is lost: a click opens another scene, and the next click comes back to the edited one.
- **A search in 1,000 small scenes** takes 0.4 s in an unoptimized build. The panel does it in the background. `cut.list` holds the editor for that time.
- **Not tested:** projects with thousands of scenes, a screen with another scale, other graphics drivers, macOS and Windows.

### Model report

Checked on 2026-12-27 with `acting models`, in Jackdaw 0.20.2 with the packed and signed extension, on software Vulkan and a virtual display. 23 checks of four models: an avatar, the mannequin, a crate without a rig, and an avatar without a head joint and with a missing texture.

- **The same report everywhere:** `model.inspect`, `model.capabilities` and `model.validate` say the same as the `inspect` tool. The first and the last were called with a name, and `model.capabilities` for the selected actor. So does the panel, line by line.
- **One known difference:** the 16th digit of a decimal number in the tag of a model can differ, because the tool reads decimals more exactly than the editor.
- **From the scene:** 17 of 17 controls for the avatar, 16 for the one without a head, and none for the two models without a clip, as [documented](MODEL_TOOLS.md#in-jackdaw).
- **Not tested:** replacing a model file while the editor runs, other graphics drivers, macOS and Windows.

## Rocketbox catalog

This check needs no editor. It measures all 115 avatars of the [v0.1.5 archives](ROCKETBOX_PIPELINE.md#offline-conversion) without packaging them. Unpack `mid.zip`, `full.zip` and `animations.zip` into folders of the same names. The second argument is a folder with the packaged clips.

```bash
mkdir -p dist
cargo run --release --manifest-path tools/Cargo.toml --locked --example motion -- RELEASE PACK dist/motion.json
```

The command writes the report and then fails if an avatar or clip could not be measured.

All avatars bind with 17 controls and 10 fingers: 112 with 80 joints, Police_Female_01 and Police_Male_02 with 64, and Female_Adult_16 with 53.

| Measurement | Result |
| --- | --- |
| Slide of a planted foot, walk | median 0.9 cm, worst 4.0 cm (Female_Adult_16) |
| Slide, stroll, start and turns | worst 1.2 to 1.8 cm |
| Slide, stop | median 1.9 cm, worst 2.6 cm (Medical_Female_03) |
| Packaged clip against its source, at keys | at most 0.30 mm |
| Packaged clip against its source, between keys | at most 0.93 mm (male walk_stop) |
| Seated, lowest skin below pelvis | 25 to 56.7 cm above the floor |
| Seated, lowest skin below thighs | 26 to 48 cm above the floor |
| Seated, soles | 2.7 cm below to 2.3 cm above the floor |
| Hand to hand against the source body | at most 2.7 cm off (Female_Child_01, work_table) |
| Hand to head against the source body | at most 1.5 cm off |

- A foot counts as planted within 1.5 cm of the floor and below 0.3 m/s, so a faster slide is not counted.
- Clip errors are measured on each joint and 10 cm away from it, to include turns.
- The body differences come from fitting one clip to different proportions. Nothing corrects them. Use [contact windows](ROCKETBOX_PIPELINE.md#mcp-examples) where a hand, seat or foot has to match.
- Every head has 175 morph targets, 108 of them only at full detail, and conversion keeps transparent materials. All eye targets move the eyes the way their names say on 114 heads. Female_Adult_16 has no eye joints to test.

## Assets and attribution

The repository contains none of the Matrix models or rendered comparisons. Download each model from its page, or with the [tool of Ragatta](#run-the-checks), whose `spikes/s011-matrix-stress/gen_scenes.py` names the sources. The models are under CC Attribution:

| Author | Models |
| --- | --- |
| haykel1993 | [Lowpoly city street pack](https://sketchfab.com/3d-models/lowpoly-city-street-pack-buildings-stylized-8e1ba8a437c4460eaaa643953eaf79d0) |
| manoeldarochadeoliveira | [Business man](https://sketchfab.com/3d-models/business-man-low-polygon-game-character-b6f6740f883b4749abac47af0045a9dd) |
| Loves_Art | [Low poly male](https://sketchfab.com/3d-models/low-poly-male-7d601a034c1c45e68151bddf386e48b3), [low poly female](https://sketchfab.com/3d-models/low-poly-female-07eeb124d210402bbc061e543d0b97a1) |
| abbasyounis214 | [Modular city road pack](https://sketchfab.com/3d-models/modular-city-road-pack-game-ready-d9df5cfa079f4da8a18ef1372c00d01c) |
| jungle_jim | [Background people](https://sketchfab.com/3d-models/background-people-add-on-for-blender-90c6afc1f0374bed98ecf404d9ce228c) |

Credit these authors when you publish a comparison sheet. The Rocketbox characters come from Microsoft Rocketbox. See [Rocketbox](ROCKETBOX.md).
