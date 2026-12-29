# Integrate grip, pickup and constraint evaluation

IT-CONTACT • IT-CONTACT-001 through IT-CONTACT-006 • Step 10 • Requires acting palm score assembly.

Il Teatrino `6309cab4e6bf47d47ec596f73392b9c1f7658693` → scene-cli `1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b`. Preserve this behavior before retirement. The source implementation has no direct path match. Audit overlaps before adding APIs.

## Existing implementation

Grip parsing builds prop shapes, hand targets and hold windows. Resolve moving props at pickup and preserve the meeting pose as ownership changes. Keep the destination lookAt and IK code. Separate the source skin sampler from the runtime query layer and compare limits with tools/verification/two_hands.py.

- [src/constraints.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/constraints.rs) — BeforeContact, ConstraintRig, ContactResidual, ConstraintDiagnostics, restore, solve_bend, world_pose, staged_pose, compute_socket_world, resolve_target_pos, apply_aim_at, SHOULDER
- [src/hands.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/hands.rs) — HandRig, Solved, Fit, measure, rest_in, new, gesture, hand, hold, close, overlap, report
- [src/hands/grip.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/hands/grip.rs) — HANDLE, STANDOFF, OVERLAP, Grip, Place, Timing, Bar, Plan, Carrier, vector, field, number
- [src/hands/interact.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/hands/interact.rs) — Now, Front, meet, HANDS, entries, at, carrier, carry, lift, holding, hold_until, hold
- [src/hands/skin.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/hands/skin.rs) — Parts, Hand, Known, Fits, fit, read, only_the_hand_of_a_mesh_is_read, another_skin_is_solved_again, both_hands_of_a_driven_prop_are_fitted_at_once
- [src/rig.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/rig.rs) — RigProfile, or_empty, from_tag

## Implementation and acceptance

1. Review [#3](https://github.com/Israel-Laguan/scene-cli/issues/3) [#5](https://github.com/Israel-Laguan/scene-cli/issues/5). Extend overlapping work there. Reproduce the source with `cargo test --locked` in its own checkout.
2. Use [patches/contact.diff](../patches/contact.diff) (REFERENCE_DIFF). Read the new-file diff as source evidence only. Extract the named behavior into destination APIs and translate imports, paths and error handling. Target `crates/ragatta-runtime/src/studio/rig.rs`. Review [dependencies](../dependency-map.md) and the [full symbol index](../feature-inventory.json).
3. Add destination tests before wiring consumers. Replay baton, handoff and phone-read. Compare both hand contacts, ownership transitions and release. Keep unreachable targets finite and report misses.
4. Run the affected destination suites and compare results to the pinned source. Reject silent changes to existing scene JSON or CLI behavior.

Inputs and risks include phone and baton, skinned hands. Related tests include constraints/tests, hands, palm_grip, two_hands. Use [fixtures](../regression-matrix.md) and report any missing inputs. Keep attribution and avoid distributing external models. No editor dependency in the portable core, repository replacement or speculative anatomy modules.

## Regression evidence

Start with [src/constraints/tests.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/constraints/tests.rs) (`a_prop_is_picked_up_passed_on_and_put_down`). Use [the handoff fixture](../fixtures/handoff.json) for context. Fetch the preservation branch or its bundle for the migration files. The source baseline predates those files.
