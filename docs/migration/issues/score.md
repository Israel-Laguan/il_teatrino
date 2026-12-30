# Compile silent acting scores and facial cues

IT-SCORE • IT-SCORE-001 through IT-SCORE-010 • Step 9 • Requires acting.

Il Teatrino `6309cab4e6bf47d47ec596f73392b9c1f7658693` → scene-cli `1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b`. Preserve this behavior before retirement. The source implementation has no direct path match. Audit overlaps before adding APIs.

## Existing implementation

check_score parses versions 1 through 3. Preserve original score data while binding. Sample tracks by frame and speech by seconds at 30 fps. Use the maximum per viseme and normalize the total above one. Fade out over 45 ms. Compare the v1 happy track at frame 15 and PP at frame 6 with legacy_grip_binds_without_losing_expression_or_speech.

- [src/performance.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/performance.rs) — Presets, presets, Curves, Score, Face, new, faces, Limited, limit, fresh, num, unit
- [src/performance/channels.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/performance/channels.rs) — missing
- [src/performance/gaze.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/performance/gaze.rs) — TRACKS, LIMITS, TARGETS, Target, read, old, name, Gaze, names, now, parse, key
- [src/performance/gestures.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/performance/gestures.rs) — HANDS, EASE, parse, beats, mix, extra, TRACKS, has_tracks, playing, key, put, gestures_are_read_and_mirrored
- [src/performance/material_slots.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/performance/material_slots.rs) — MaterialSlots, AppliedSlot, describe, core_value, wardrobe_value, apply, set_slot, is_value, write_map
- [src/performance/region.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/performance/region.rs) — NAMES, Region, parse, of, without, reset, clear, a_region_goes_and_the_rest_stays
- [src/performance/reliability.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/performance/reliability.rs) — FILE, everything, ready, scene, seen, FRAMES, film, same, frames_look_the_same_in_any_order_and_in_another_session, a_saved_actor_plays_the_same, editing_one_actor_leaves_the_other_alone, a_reloaded_model_and_another_mesh_play_the_same
- [src/performance/texture_replacement.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/performance/texture_replacement.rs) — Replacement, parse, texture, describe, is_texture, apply, load

## Implementation and acceptance

1. Review [#3](https://github.com/Israel-Laguan/scene-cli/issues/3) [#4](https://github.com/Israel-Laguan/scene-cli/issues/4). Extend overlapping work there. Reproduce the source with `cargo test --locked` in its own checkout.
2. Use [patches/score.diff](../patches/score.diff) (REFERENCE_DIFF). Read the new-file diff as source evidence only. Extract the named behavior into destination APIs and translate imports, paths and error handling. Target `crates/ragatta-core/src/performance.rs (new) and runtime bindings`. Review [dependencies](../dependency-map.md) and the [full symbol index](../feature-inventory.json).
3. Add destination tests before wiring consumers. Parse legacy scores and replay talk at cue boundaries. Compare mouth closure, gaze and expression limits after backward seeks. Preserve PoseKey overlays.
4. Run the affected destination suites and compare results to the pinned source. Reject silent changes to existing scene JSON or CLI behavior.

Inputs and risks include old_scores.json, demo actors. Related tests include performance/tests, old_scores. Use [fixtures](../regression-matrix.md) and report any missing inputs. Keep attribution and avoid distributing external models. No editor dependency in the portable core, repository replacement or speculative anatomy modules.

## Regression evidence

Start with [src/performance/tests.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/performance/tests.rs) (`legacy_grip_binds_without_losing_expression_or_speech`). Use [the talk fixture](../fixtures/talk.json) for context. Fetch the preservation branch or its bundle for the migration files. The source baseline predates those files.
