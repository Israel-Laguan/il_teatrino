# Extract model I/O and canonical conversion

IT-IMPORT • IT-IMPORT-001 through IT-IMPORT-018 • Step 3 • Requires palm.

Il Teatrino `6309cab4e6bf47d47ec596f73392b9c1f7658693` → scene-cli `1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b`. Preserve this behavior before retirement. The source implementation has no direct path match. Audit overlaps before adding APIs.

## Existing implementation

The loader reads GLB buffers and external resources. Detection handles VRM, Biped and Mixamo aliases. Bake scale, rest frames and inverse binds in metres. Retain native joints under 17 T-pose controls and resample source animation. Start with synthetic tests for unclear rigs and cubic keys between equal endpoints. Coordinate with #9 before changing the scene importer.

- [tools/canonicalize/controls.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/controls.rs) — Controls, aim, node_name, add_node, detach, attach, strays, add, fingers
- [tools/canonicalize/detect.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/detect.rs) — Rig, FINGERS, SEGMENTS, Guess, sided, finger, vrm, biped, mixamo, quaternius, deform, vrm_extension
- [tools/canonicalize/face.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/face.rs) — aliases
- [tools/canonicalize/main.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/main.rs) — USAGE, Options, options, convert, main
- [tools/canonicalize/mod.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/mod.rs) — Summary, claimed, convert, select_scene, canonicalize, tag, round, fmt
- [tools/canonicalize/motion.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/motion.rs) — TOLERANCE, MAX_SAMPLES, add_bind_clip, Baker, goal, bake, rebake
- [tools/canonicalize/normalize.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/normalize.rs) — BIND_TOLERANCE, Space, axis, measure, Frames, apply, name, frames, bake, vertices, extent
- [tools/canonicalize/rocketbox.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/rocketbox.rs) — profile
- [tools/canonicalize/rocketbox_profile.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/canonicalize/rocketbox_profile.rs) — Result, upgrade, main
- [tools/inspect/main.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/inspect/main.rs) — main
- [tools/model/array.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/model/array.rs) — Data, Array, floats, read, len, is_empty, component, get, to_floats, indices, select, overwrite
- [tools/model/document.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/model/document.rs) — COLLECTIONS, DECODED, Image, Model, list, index, list_mut, remove, width, slice, read_accessors, attributes
- [tools/model/files.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/model/files.rs) — reserved, relative, plain, Resolve, beside, resource, encode_uri, Export, files, size, write, windows_devices_and_streams_are_not_files
- [tools/model/lib.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/model/lib.rs) — Result, shown, glb_name
- [tools/model/meshopt_view.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/model/meshopt_view.rs) — decode
- [tools/model/motion.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/model/motion.rs) — PLANT_HEIGHT, PLANT_SPEED, Body, Performance, new, skeleton, with, node, place, rest, hip, leg
- [tools/model/scene.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/model/scene.rs) — numbers, trs, local, uniform_scale, set_local, Tree, new, ancestors, worlds, rest, Path, Track

## Implementation and acceptance

1. Review [#7](https://github.com/Israel-Laguan/scene-cli/issues/7) [#9](https://github.com/Israel-Laguan/scene-cli/issues/9). Extend overlapping work there. Reproduce the source with `cargo test --locked --manifest-path tools/Cargo.toml --test canonicalize` in its own checkout.
2. Use [patches/import.diff](../patches/import.diff) (REFERENCE_DIFF). Read the new-file diff as source evidence only. Extract the named behavior into destination APIs and translate imports, paths and error handling. Target `crates/model-tools (new)`. Review [dependencies](../dependency-map.md) and the [full symbol index](../feature-inventory.json).
3. Add destination tests before wiring consumers. Run synthetic canonicalization tests. Reject conflicting bindings, compare skinned vertices and retargeted keys at rest and mid-clip. Report unsupported interpolation explicitly.
4. Run the affected destination suites and compare results to the pinned source. Reject silent changes to existing scene JSON or CLI behavior.

Inputs and risks include GLB pair in tests/assets. Related tests include canonicalize, models, motion. Use [fixtures](../regression-matrix.md) and report any missing inputs. Keep attribution and avoid distributing external models. No editor dependency in the portable core, repository replacement or speculative anatomy modules.

## Regression evidence

Start with [tools/verification/canonicalize.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/canonicalize.rs) (`cubic_motion_between_equal_keys_is_kept`). Use [the solvers fixture](../fixtures/solvers.json) for context. Fetch the preservation branch or its bundle for the migration files. The source baseline predates those files.
