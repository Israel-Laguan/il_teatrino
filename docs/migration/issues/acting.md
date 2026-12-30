# Restore gaze, gesture and contact solvers

IT-ACTING • IT-ACTING-001 through IT-ACTING-010 • Step 2 • Requires only the baseline.

Il Teatrino `6309cab4e6bf47d47ec596f73392b9c1f7658693` → scene-cli `1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b`. Preserve this behavior before retirement. The destination omits these six modules.

## Existing implementation

Gaze uses head-local +Z and radians. Gesture::bends supplies digit targets. Shape expresses prop solids in metres. Grasp samples skin to find contact within 0.0003 m. Hold phases and Carry ownership are frame functions. Import all six together because the hand, shape and gesture tests share types. Bind them to actors separately.

- [crates/core/src/gaze.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/crates/core/src/gaze.rs) — EASY, HEAD, COMFORT, NECK, angles, direction, ahead, smooth, EyeLimits, default, range, clamp
- [crates/core/src/gesture.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/crates/core/src/gesture.rs) — Gesture, Contact, FOLD, OVER, ALL, name, parse, bends, contact, Beat, Shown, smooth
- [crates/core/src/grasp.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/crates/core/src/grasp.rs) — TOUCH, DIAGONAL, FORWARD, GRID, THUMB, Joint, Vertex, Point, Skin, Grasp, Handle, local
- [crates/core/src/grasp/pose.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/crates/core/src/grasp/pose.rs) — CELL, gesture, rest_bends, straight_bends, heights, fold, segments, pad, touch, thumb_on
- [crates/core/src/hand.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/crates/core/src/hand.rs) — GRIP, DEPTH, TIPS, FLESH, WRIST_LIMITS, Bends, HandProfile, Digit, measure, with_palm, side, finger_limits
- [crates/core/src/hold.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/crates/core/src/hold.rs) — smooth, Hold, Phase, even, span, lift, phase, Pose, Key, Carried, Carry, new
- [crates/core/src/shape.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/crates/core/src/shape.rs) — Solid, half, is_valid, gap, reach, Part, seen_from, Shape, new, cuboid, nearest, middle

## Implementation and acceptance

1. Review [#3](https://github.com/Israel-Laguan/scene-cli/issues/3) [#5](https://github.com/Israel-Laguan/scene-cli/issues/5). Extend overlapping work there. Reproduce the source with `cargo test --locked -p core` in its own checkout.
2. Use [patches/acting.patch](../patches/acting.patch) (APPLIES_AND_TESTED). Check with git apply --check then apply in an isolated branch. Target `crates/ragatta-core/src`. Review [dependencies](../dependency-map.md) and the [full symbol index](../feature-inventory.json).
3. Add destination tests before wiring consumers. Replay solvers.json. Compare alternating frame seeks, unreachable IK and wide prop contacts. Preserve playback exports.
4. Run the affected destination suites and compare results to the pinned source. Reject silent changes to existing scene JSON or CLI behavior.

Inputs and risks include synthetic shapes and joints. Related tests include core. Use [fixtures](../regression-matrix.md) and report any missing inputs. Keep attribution and avoid distributing external models. No editor dependency in the portable core, repository replacement or speculative anatomy modules.

## Regression evidence

Start with [crates/core/src/grasp.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/crates/core/src/grasp.rs) (`a_handle_lies_in_the_palm_and_every_digit_touches_it`). Use [the solvers fixture](../fixtures/solvers.json) for context. Fetch the preservation branch or its bundle for the migration files. The source baseline predates those files.
