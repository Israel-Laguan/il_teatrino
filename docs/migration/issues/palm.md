# Read optional palm depth from model tags

IT-PALM • IT-PALM-001 • Step 1 • Requires only the baseline.

Il Teatrino `6309cab4e6bf47d47ec596f73392b9c1f7658693` → scene-cli `1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b`. Preserve this behavior before retirement. The destination ignores the optional depth.

## Existing implementation

RigProfile::from_tag deserializes rig.palm_depth_m as optional metres. The generator measures the underside of the hand. HandProfile::with_palm only adjusts an unmeasured hand at 0.002 through 0.1 m inclusive. Keep the 0.043 m fallback and prefer measured fingers. This patch adds storage and a tag test. Wire the consumer during contact integration.

- [crates/model/src/rig.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/crates/model/src/rig.rs) — RigProfile, Bone, DIGITS, from_tag, conflicts, finger, bone, channel, learn, needs_full, mappings_are_local_to_each_model, invalid_chains_cannot_write_ambiguous_pose_overrides

## Implementation and acceptance

1. Review [#5](https://github.com/Israel-Laguan/scene-cli/issues/5). Extend overlapping work there. Reproduce the source with `cargo test --locked -p il_teatrino_model` in its own checkout.
2. Use [patches/palm.patch](../patches/palm.patch) (APPLIES_AND_TESTED). Check with git apply --check then apply in an isolated branch. Target `crates/model/src/rig.rs`. Review [dependencies](../dependency-map.md) and the [full symbol index](../feature-inventory.json).
3. Add destination tests before wiring consumers. Round-trip 0.036 m and accept an absent field. Check old consumers that distinguish missing keys from null.
4. Run the affected destination suites and compare results to the pinned source. Reject silent changes to existing scene JSON or CLI behavior.

Inputs and risks include synthetic rig tags. Related tests include model. Use [fixtures](../regression-matrix.md) and report any missing inputs. Keep attribution and avoid distributing external models. No editor dependency in the portable core, repository replacement or speculative anatomy modules.

## Regression evidence

Start with [crates/core/src/hand.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/crates/core/src/hand.rs) (`a_model_can_say_how_deep_its_palm_is`). Use [the solvers fixture](../fixtures/solvers.json) for context. Fetch the preservation branch or its bundle for the migration files. The source baseline predates those files.
