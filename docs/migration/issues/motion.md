# Preserve Rocketbox and CMU adapters

IT-MOTION • IT-MOTION-001 through IT-MOTION-007 • Step 4 • Requires import.

Il Teatrino `6309cab4e6bf47d47ec596f73392b9c1f7658693` → scene-cli `1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b`. Preserve this behavior before retirement. The source implementation has no direct path match. Audit overlaps before adding APIs.

## Existing implementation

The offline pipeline measures hip and leg dimensions and fits shared motion to supported Rocketbox families. Keep the profile JSON with its adapters. Preserve CMU provenance and the sampler build instructions in docs/CMU.md. Separate downloaded input from generated clips.

- [tools/canonicalize/anatomy.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/anatomy.py) — UnsupportedAnatomy, __init__, hierarchy_problems, ancestors, world_positions, visit, measure, detect_family, fit_motion
- [tools/canonicalize/import_cmu.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/import_cmu.py) — sample, sole_heights, bake, unit
- [tools/canonicalize/import_rocketbox.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/import_rocketbox.py) — expand, read, pack, append, world_matrices, walk, metric_positions, add_controls, main
- [tools/canonicalize/import_rocketbox_motion.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/import_rocketbox_motion.py) — rotation, quaternion, evaluate, visit, accessor, channel, bind_player, bake, preview_scenes
- [tools/canonicalize/retarget_to_canonical_v1.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/retarget_to_canonical_v1.py) — load_asset, read_accessor, node_mat, rot_arc, pad4, write_glb, retarget_multi, walk, main
- [tools/canonicalize/rocketbox_profile.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/rocketbox_profile.py) — run, rig_profile, upgrade
- [tools/canonicalize/sample_cmu.c](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/sample_cmu.c) — module wiring or data

## Implementation and acceptance

1. Review [#9](https://github.com/Israel-Laguan/scene-cli/issues/9). Extend overlapping work there. Reproduce the source with `python3 -m unittest tools.verification.test_anatomy` in its own checkout.
2. Use [patches/motion.diff](../patches/motion.diff) (REFERENCE_DIFF). Read the new-file diff as source evidence only. Extract the named behavior into destination APIs and translate imports, paths and error handling. Target `tools/import (new)`. Review [dependencies](../dependency-map.md) and the [full symbol index](../feature-inventory.json).
3. Add destination tests before wiring consumers. Run the synthetic anatomy cases before converting licensed samples. Compare per-family hip height and foot drift. Reject ambiguous families.
4. Run the affected destination suites and compare results to the pinned source. Reject silent changes to existing scene JSON or CLI behavior.

Inputs and risks include Rocketbox and CMU. Related tests include test_anatomy, test_rocketbox, test_rocketbox_motion. Use [fixtures](../regression-matrix.md) and report any missing inputs. Keep attribution and avoid distributing external models. No editor dependency in the portable core, repository replacement or speculative anatomy modules.

## Regression evidence

Start with [tools/verification/test_anatomy.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/test_anatomy.py) (`test_fit_scales_travel_and_keeps_native_controls`). Use [the walk fixture](../fixtures/walk.json) for context. Fetch the preservation branch or its bundle for the migration files. The source baseline predates those files.
