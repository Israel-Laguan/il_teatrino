# Verification

These checks run the real Jackdaw editor on Linux with the built extension. They compare it with Ragatta, follow the tutorials, and measure crowds. They need external models, so CI does not run them.

## Run the checks

You need:

- Jackdaw 0.20.2 with its SDK, and a display.
- A Vulkan driver. Draw counts also need Mesa's `VK_LAYER_MESA_overlay`.
- Python 3 with NumPy and Pillow.
- A Ragatta checkout with `ragatta-cli` built, the Matrix spike, and its reference models. The [tools guide](../tools/README.md) lists the environment variables that locate them.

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

`prepare` creates a separate Jackdaw configuration, project and signing key in `dist/matrix/profile`. Your own profile is not touched, and source models are copied. After a code change, repeat `jd build` and `install`.

Close other heavy programs before `crowd time`. The report holds the system load at each trial so that a busy run can be recognized.

## Results of 2026-12-22

Environment: Jackdaw 0.20.2, Intel Lunar Lake integrated GPU, Mesa 26.1.4, Linux 7.3.9. The raw reports are generated files. They are in git history: `git show ecf956d:docs/verification/matrix.json`, with `crowd`, `lifecycle`, `walkthrough` and `cold-repeat` beside it.

### Matrix and CelOutline

**Not accepted yet. A person has to review the comparison sheets.** The numbers describe the difference, and no threshold grants acceptance.

Both renderers drew the same evaluated camera, placement, lighting, pose and materials. All 12 cuts were compared at start, quarter, midpoint, three-quarter and end.

| Output | Size | Frames | Worst mean RGB error | Largest channel difference | Most pixels differing by more than 10 |
| --- | --- | --- | --- | --- | --- |
| PBR | 960×402 | 60 | 0.0040 | 113 | 0.0008% |
| PBR | 1920×804 | 12 midpoints | 0.0010 | 112 | 0.0005% |
| CelOutline | 960×402 | 60 | 0.0188 | 178 | 0.0324% |
| CelOutline | 1920×804 | 12 midpoints | 0.0128 | 172 | 0.0168% |

Errors and differences are in 8-bit channel steps. `metrics.json` lists every frame with its hashes. Its `accepted` field is empty until the review.

### Determinism

- Repeated captures within one session are identical.
- **Cold runs are not always identical.** Between two editor sessions, 2 to 5 of 120 files differed across three comparisons. The differences come from one pixel of RED-LOOK frame 0 and, once, one pixel of CROSSWALK frame 24. The semantic ID of the RED-LOOK pixel can change too, so a different surface wins it. Surfaces at equal depth drawn in a different order would explain this, but the cause is not proven.

### Lifecycle and tutorials

- CROSSWALK, BUMP-OTS, RED-LOOK and AGENT-3SHOT keep a pose and a material edit through undo, redo, save and reopen.
- A material override and a cut-specific override keep their colours at low, mid, high and cinematic detail, when switching cuts, and after a respawn.
- All 174 operators are listed and described through MCP.
- All 22 steps of the walkthrough pass. It creates and records a cut, scrubs, drags a pose slider, undoes and redoes, sets the sheen, replaces the base mesh and undoes both, respawns the model, and restarts the editor. Pointer events are synthetic.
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

## Assets and attribution

The repository contains none of the Matrix models or rendered comparisons. Download each model from its page, or use a Ragatta checkout that already holds them; its `spikes/s011-matrix-stress/library.json` records the sources. The models are under CC Attribution:

| Author | Models |
| --- | --- |
| haykel1993 | [Lowpoly city street pack](https://sketchfab.com/3d-models/lowpoly-city-street-pack-buildings-stylized-8e1ba8a437c4460eaaa643953eaf79d0) |
| manoeldarochadeoliveira | [Business man](https://sketchfab.com/3d-models/business-man-low-polygon-game-character-b6f6740f883b4749abac47af0045a9dd) |
| Loves_Art | [Low poly male](https://sketchfab.com/3d-models/low-poly-male-7d601a034c1c45e68151bddf386e48b3), [low poly female](https://sketchfab.com/3d-models/low-poly-female-07eeb124d210402bbc061e543d0b97a1) |
| abbasyounis214 | [Modular city road pack](https://sketchfab.com/3d-models/modular-city-road-pack-game-ready-d9df5cfa079f4da8a18ef1372c00d01c) |
| jungle_jim | [Background people](https://sketchfab.com/3d-models/background-people-add-on-for-blender-90c6afc1f0374bed98ecf404d9ce228c) |

Credit these authors when you publish a comparison sheet. The Rocketbox characters come from Microsoft Rocketbox. See [Rocketbox](ROCKETBOX.md).
