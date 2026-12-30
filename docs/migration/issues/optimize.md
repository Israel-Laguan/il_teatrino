# Port mesh and texture optimization

IT-OPTIMIZE • IT-OPTIMIZE-001 through IT-OPTIMIZE-007 • Step 5 • Requires import motion.

Il Teatrino `6309cab4e6bf47d47ec596f73392b9c1f7658693` → scene-cli `1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b`. Preserve this behavior before retirement. The source implementation has no direct path match. Audit overlaps before adding APIs.

## Existing implementation

Geometry, animation and texture transforms share model_tools. Compare the original with the decoded output before publishing a tier. Keep meshoptimizer and KTX processing outside the scene runtime. The packer imports import_rocketbox_motion at startup. Port the [motion adapters](motion.md) before running the packer, including for PNG output. The pack needs an external decoder. Only KTX2 conversion requires toktx.

- [tools/optimize/clips.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/optimize/clips.rs) — Change, fmt, keys, error, joint_error, needed, constant, thin, reduce
- [tools/optimize/compare.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/optimize/compare.rs) — Slot, slots, rank, check
- [tools/optimize/geometry.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/optimize/geometry.rs) — SLACK, Change, to_json, fmt, detail_joints, User, stretch, detail_vertices, simplify, SHAPE, MIXED, sign
- [tools/optimize/main.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/optimize/main.rs) — USAGE, Options, options, convert, main
- [tools/optimize/mod.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/optimize/mod.rs) — Profile, Reduction, PROFILES, Outcome, measured, optimize, to_json, fmt
- [tools/optimize/rocketbox_pack.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/optimize/rocketbox_pack.py) — digest, profile, compact, store, textures, convert, reduce_clip, export_clips, add, bake_family, main
- [tools/optimize/textures.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/optimize/textures.rs) — Role, role, roles, shrink, each_slot, separate, linear, srgb, resize, drop_levels, signature, drop_unused_images

## Implementation and acceptance

1. Review [#7](https://github.com/Israel-Laguan/scene-cli/issues/7) [#8](https://github.com/Israel-Laguan/scene-cli/issues/8). Extend overlapping work there. Reproduce the source with `cargo test --locked --manifest-path tools/Cargo.toml --test optimize` in its own checkout.
2. Use [patches/optimize.diff](../patches/optimize.diff) (REFERENCE_DIFF). Read the new-file diff as source evidence only. Extract the named behavior into destination APIs and translate imports, paths and error handling. Target `crates/model-tools/optimize`. Review [dependencies](../dependency-map.md) and the [full symbol index](../feature-inventory.json).
3. Add destination tests before wiring consumers. Compare decoded geometry, morph counts, clip names and texture dimensions. Respect the comparison thresholds and refuse unsupported compression.
4. Run the affected destination suites and compare results to the pinned source. Reject silent changes to existing scene JSON or CLI behavior.

Inputs and risks include GLBs, KTX and meshoptimizer. Related tests include optimize, compressed, test_rocketbox_pack. Use [fixtures](../regression-matrix.md) and report any missing inputs. Keep attribution and avoid distributing external models. No editor dependency in the portable core, repository replacement or speculative anatomy modules.

## Regression evidence

Start with [tools/verification/optimize.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/optimize.rs) (`simplify_spares_head_and_hands_and_leaves_no_cracks`). Use [the walk fixture](../fixtures/walk.json) for context. Fetch the preservation branch or its bundle for the migration files. The source baseline predates those files.
