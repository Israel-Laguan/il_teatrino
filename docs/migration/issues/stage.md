# Translate staged cuts and camera sequences

IT-STAGE • IT-STAGE-001 through IT-STAGE-024 • Step 11 • Requires assembly score.

Il Teatrino `6309cab4e6bf47d47ec596f73392b9c1f7658693` → scene-cli `1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b`. Preserve this behavior before retirement. The source implementation has no direct path match. Audit overlaps before adding APIs.

## Existing implementation

The editor stores per-cut settings, takes and clip tracks and can export OTIO. Translate names to stable scene IDs, keep camera and actor time offsets and preserve sequence ordering. Test cuts against imported assets before changing lookup. Editor reflection cannot be copied into portable state.

- [src/asset_paths.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/asset_paths.rs) — project_asset, project_model, directory, tier_paths, tier_and_clip_paths_follow_the_actor
- [src/camera.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/camera.rs) — IlTeatrinoLens, default, of_cut, CameraSample, to_transform, focal_from_fov_deg, sample_cut_camera, beats_active_or_exact, lerp_camera, set_lens, check_lens, optical_fov_matches_core_camera_def
- [src/cast.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cast.rs) — LEVELS, FILES, APART, Shelf, clips_of, names, own_clip, Library, is_model, text, stem, look
- [src/cuts.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cuts.rs) — Values, SHOWN, MATERIAL, EVERYWHERE, NOWHERE, CutSettings, Group, TRACK, POSE, VARIATION, CHARACTER, WARDROBE
- [src/cuts/change.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cuts/change.rs) — check, of, exists, field, flat, node, check_name, from_manifest, old_form, needs_track, Changes, plan
- [src/cuts/clips.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cuts/clips.rs) — CLIP, START, TYPES, TRANSFORM, Clip, pose, part, field, variant, children, keys, read
- [src/cuts/compare.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cuts/compare.rs) — Photo, place, photos, pair, differences, compare, report, join, GAP, picture, take_compare, since
- [src/cuts/copy.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cuts/copy.rs) — undone, remove, along, free_name, cut_clone, cut_erase, duplicate
- [src/cuts/files.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cuts/files.rs) — TRASH, KINDS, Thing, Place, of, SAVE, folder, is_shared_with, inside, name, json_file, about
- [src/cuts/labels.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cuts/labels.rs) — Search, finds, cut_label
- [src/cuts/notes.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cuts/notes.rs) — Tick, read, frame, ticks, report, with_line, cut_note, only_lines_with_a_mark_are_ticks, one_line_changes_and_the_others_stay
- [src/cuts/order.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cuts/order.rs) — CutOrder, sort, Placed, rows, all, Order, names, arrange, behind, list, cut_list, cut_move
- [src/cuts/otio.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cuts/otio.rs) — Media, exports, Now, new, same_files, media, escape, relative, time, range, markers, clip
- [src/cuts/scenes.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cuts/scenes.rs) — Saved, Read, Library, Found, look, find, problems, count, project, SAVE, inside, same
- [src/cuts/sheet.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cuts/sheet.rs) — WIDTH, GAP, LINE, BACK, EMPTY, Sheet, Made, shown, on_scene_saved, on_scene_renamed, on_scene_opened, follow
- [src/cuts/spread.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cuts/spread.rs) — Plan, Node, changes, WHAT, with_lens, shown, plan, others, cut_spread
- [src/cuts/state.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cuts/state.rs) — read, fingerprint, short, effective, part
- [src/cuts/takes.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/cuts/takes.rs) — Takes, ABOUT, get, put, all, with, has, keep, keep_in, add_photo, summary, split
- [src/ragatta.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/ragatta.rs) — evaluate_cut, frame_evaluation_preserves_source_and_interpolates_sparse_override, evaluates_all_original_matrix_cuts
- [src/sequence.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/sequence.rs) — FPS, last_frame, frame, at_frame, advance, way, shot, wrap, fade, Between, Keyed, mix
- [src/stage.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/stage.rs) — IlTeatrinoTrack, sample, seconds, BoundTrack, test, GraphKey, GraphCache, stage_tracks, PendingClip, restore, ResolvedPose, resolve_pose
- [src/stage/core_eval.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/stage/core_eval.rs) — CoreSceneSource, CoreFrameState, print, CorePlacementBinding, CoreLightBinding, IlTeatrinoLightKey, default, IlTeatrinoPoseVariation, offsets, evaluate_active_cut, CorePreview, sync_core_placements
- [src/stage/preview.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/stage/preview.rs) — PreviewPose, empty, PreviewRecord, PreviewLayer, record_for, is_empty, rebind_entity, bump_epoch, authored, restore, restore_world, restore_world_one
- [src/stage/suspend.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/stage/suspend.rs) — GRACE_FRAMES, InView, meshes, Offscreen, Suspended, update, release_inactive, app, actor, show, cascade, load_clip

## Implementation and acceptance

1. Review [#2](https://github.com/Israel-Laguan/scene-cli/issues/2) [#7](https://github.com/Israel-Laguan/scene-cli/issues/7). Extend overlapping work there. Reproduce the source with `cargo test --locked` in its own checkout.
2. Use [patches/stage.diff](../patches/stage.diff) (REFERENCE_DIFF). Read the new-file diff as source evidence only. Extract the named behavior into destination APIs and translate imports, paths and error handling. Target `crates/ragatta-runtime/src/studio and ragatta-api`. Review [dependencies](../dependency-map.md) and the [full symbol index](../feature-inventory.json).
3. Add destination tests before wiring consumers. Resolve imported actors in photo, cuts and sequence. Check order, camera timing, takes and undo after a save and reload. Preserve CLI asset IDs.
4. Run the affected destination suites and compare results to the pinned source. Reject silent changes to existing scene JSON or CLI behavior.

Inputs and risks include demo-project. Related tests include cuts/tests, sequence, matrix_lifecycle. Use [fixtures](../regression-matrix.md) and report any missing inputs. Keep attribution and avoid distributing external models. No editor dependency in the portable core, repository replacement or speculative anatomy modules.

## Regression evidence

Start with [crates/core/tests/motion.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/crates/core/tests/motion.rs) (`follow_frames_are_deterministic_in_any_order_and_leave_the_input_alone`). Use [the point fixture](../fixtures/point.json) for context. Fetch the preservation branch or its bundle for the migration files. The source baseline predates those files.
