# Reproduce scenes and verification procedures

IT-VERIFICATION • IT-VERIFICATION-001 through IT-VERIFICATION-037 • Step 14 • Requires capture editor web motion.

Il Teatrino `6309cab4e6bf47d47ec596f73392b9c1f7658693` → scene-cli `1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b`. Preserve this behavior before retirement. The source implementation has no direct path match. Audit overlaps before adding APIs.

## Existing implementation

The source compares 121 frames of acting plus a second cut and uses assets resolved by tools/paths.py. Preserve the score corpus, frame checks and scene manifests. Run portable checks separately from live MCP sessions and use fresh profiles for the latter. Experimental scripts are evidence only.

- [tools/experiments/rocketbox_draws.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/experiments/rocketbox_draws.py) — module wiring or data
- [tools/experiments/rocketbox_evidence.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/experiments/rocketbox_evidence.py) — capture, sheet, shoot
- [tools/experiments/rocketbox_lab.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/experiments/rocketbox_lab.py) — vec, scene, profile, showcase, cast, generate, memory, Editor, __init__, close, measure, open
- [tools/experiments/rocketbox_report.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/experiments/rocketbox_report.py) — summarize, disk
- [tools/experiments/silent_lab.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/experiments/silent_lab.py) — generate, run, load
- [tools/paths.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/paths.py) — module wiring or data
- [tools/release/main.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/release/main.rs) — Result, PLATFORMS, target, Config, load, bundle, check_tag, changelog_notes, inspect, check_sdk, install_sdk, run
- [tools/verification/acting.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/acting.py) — Stage, __init__, check, history, document, read, show, joints, weights, apart, prepare, commands
- [tools/verification/canonicalize.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/canonicalize.rs) — convert, gltf, same_motion, fingers_curl, native_rocketbox_matches_the_shipped_conversion, mannequin_survives_other_names_axes_units_and_joint_frames, clips_with_steps_and_weights_are_kept, compressed_input_is_unpacked, run, fails, save, unclear_rigs_are_refused_before_anything_is_written
- [tools/verification/compressed.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/compressed.rs) — RANGE, encode_vertices, compress
- [tools/verification/crowd.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/crowd.py) — scenes, brief, timing, draws, report, copy_rocketbox, rocketbox_scene, crowd_scenes, settle, mixed, playing, growth
- [tools/verification/documents.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/documents.rs) — parse, picture, a_model_reads_only_files_beside_it, webp_and_its_png_fallback_stay_apart, a_failed_write_leaves_no_files, unusual_file_names, missing_textures_are_not_renumbered, damaged_entries_are_errors
- [tools/verification/exports.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/exports.rs) — main
- [tools/verification/faces.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/faces.rs) — NEAR, Head, Player, read, Case, new, weights, posed, of, pairs, crossing, CASES
- [tools/verification/fixtures.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/fixtures.rs) — PROFILE_TOOL, jackdaw_versions, mannequin_bind_pose, neck_and_spine_isolation, editor_pose_limb_directions, hand_profiles_match_the_skin, hit, textures_and_credits, rocketbox_profile, upgrade_only_adds_rig_to_a_copy
- [tools/verification/grip_solver.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/grip_solver.py) — turn, arc, unscaled, euler, Hand, __init__, straight, pose, level, skin, contact, Prop
- [tools/verification/hand_controls.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/hand_controls.py) — apart, moved, check, main, show
- [tools/verification/hands.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/hands.py) — model_path, copy_mannequin, Body, __init__, parts, skinned, skin, check_profile, grip, depth, bend, curl
- [tools/verification/heads.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/heads.py) — check, shot, state, sheet
- [tools/verification/lifecycle.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/lifecycle.py) — operators, lifecycle, shot, history, materials, tint, first_edits, live
- [tools/verification/matrix.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/matrix.py) — sha, sizes, shots, prepare, generate, reference, check_state, capture, difference, sheet, compare, repeat
- [tools/verification/matrix_scenes.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/matrix_scenes.py) — evaluate, rgb, vec, transform, yaw, box, prepare_model, generate
- [tools/verification/mcp.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/mcp.py) — Client, __init__, send, request, call, op, close
- [tools/verification/models.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/models.rs) — MANNEQUIN, AVATAR, shipped, run, inspect_prints_text_and_the_shared_json
- [tools/verification/motion.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/motion.rs) — RATE, WALKS, SEATED, HANDS, FAMILIES, LOOKS, clip, below, range, reach, motion, blend
- [tools/verification/old_scores.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/old_scores.py) — git, prop, build, migrate, play, compare, main
- [tools/verification/old_scores.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/old_scores.rs) — FRAMES, SECOND, stage, actor, world, ready, play, dump
- [tools/verification/optimize.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/optimize.rs) — record, stored, models, shrink, weights, primitives, drift, every_profile_keeps_its_clip_promise, vertices, open_edges, simplify_spares_head_and_hands_and_leaves_no_cracks, picture
- [tools/verification/palm_grip.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/palm_grip.py) — raise_palm, run, look, main
- [tools/verification/rocketbox_verify.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/rocketbox_verify.py) — snapshot
- [tools/verification/session.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/session.py) — memory, environment, create_profile, install_extension, Session, __init__, __enter__, __exit__, close, op, editor_op, wait_file
- [tools/verification/silent_verify.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/silent_verify.py) — state, seek
- [tools/verification/support.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/support.rs) — MANNEQUIN, AVATAR, POSES, model, world_matrices, visit, node, bind_worlds, keys, add_clip, native_rocketbox, Storage
- [tools/verification/two_hands.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/two_hands.py) — long_baton, rotvec, rotation, Arms, __init__, angles, reach, spin, clearance, baton, Grasp, wrist
- [tools/verification/verify_canonical_mcp.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/verify_canonical_mcp.py) — op, main
- [tools/verification/walkthrough.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/walkthrough.py) — Walk, __init__, find, press, slider, pointer, click, drag, look, history, document, field
- [tools/rendering/demos.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/rendering/demos.py) — mix, talk, look, score, actor, vec, turned, bsn, sheet, prepare, capture, videos

## Implementation and acceptance

1. Review [#5](https://github.com/Israel-Laguan/scene-cli/issues/5) [#8](https://github.com/Israel-Laguan/scene-cli/issues/8). Extend overlapping work there. Reproduce the source with `python3 -m tools.rendering.demos scenes --check` in its own checkout.
2. Use [patches/verification.diff](../patches/verification.diff) (REFERENCE_DIFF). Read the new-file diff as source evidence only. Extract the named behavior into destination APIs and translate imports, paths and error handling. Target `tests/migration and tools/verification`. Review [dependencies](../dependency-map.md) and the [full symbol index](../feature-inventory.json).
3. Add destination tests before wiring consumers. Replay all ten scenes from clean inputs and check score equality, missing assets and frame checkpoints. Keep experiments separate from release checks.
4. Run the affected destination suites and compare results to the pinned source. Reject silent changes to existing scene JSON or CLI behavior.

Inputs and risks include all demo assets. Related tests include tools/verification, browser/test. Use [fixtures](../regression-matrix.md) and report any missing inputs. Keep attribution and avoid distributing external models. No editor dependency in the portable core, repository replacement or speculative anatomy modules.

## Regression evidence

Start with [tools/verification/old_scores.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/old_scores.rs) (`FRAMES`). Use [the eye-contact fixture](../fixtures/eye-contact.json) for context. Fetch the preservation branch or its bundle for the migration files. The source baseline predates those files.
