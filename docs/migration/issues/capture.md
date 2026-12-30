# Preserve capture order and diagnostic passes

IT-CAPTURE • IT-CAPTURE-001 through IT-CAPTURE-026 • Step 12 • Requires stage contact.

Il Teatrino `6309cab4e6bf47d47ec596f73392b9c1f7658693` → scene-cli `1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b`. Preserve this behavior before retirement. The source implementation has no direct path match. Audit overlaps before adding APIs.

## Existing implementation

The extension gates capture on loading garments and models, sorts draws and overlaps preparing frames with receiving images. Preserve the 30 second timeout and failure cleanup. Test missing images, out-of-order completion and a cold renderer. Compare pass semantics before transferring shader code.

- [src/capture.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/capture.rs) — PipelineStatus, default, record_report, submit_epoch, submitted_epoch, rendered_epoch, has_report, waiting_count, is_ready_for, CaptureReadiness, ExtractedEpoch, install
- [src/capture/cel.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/capture/cel.rs) — INK, compose, rejects_misaligned_readbacks, shade_uses_luminance_and_preserves_highlights, depth_edges_ignore_slopes_and_mark_both_sides_of_a_step, silhouette_width_scales_and_clips_at_the_image_border
- [src/capture/depth_pass.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/capture/depth_pass.rs) — DEPTH_FAR_M, Depth16, metres, fog, quantize
- [src/capture/draw_order.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/capture/draw_order.rs) — Place, DrawOrder, install, rank, place, OwnKey, of, entity, DrawOrderKey, sort, arrange, drawn
- [src/capture/export.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/capture/export.rs) — PARTIAL, RUNNING, Exporting, Job, Drawn, AHEAD, LATE, next, count, say, running, report
- [src/capture/inputs.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/capture/inputs.rs) — SceneInputs, Followed, of, follow, camera_settings, changed, camera_changed, fingerprint, bindings, is_overlay
- [src/capture/publish.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/capture/publish.rs) — Swap, Journal, journal_path, check_output_ownership, check_free, clean, project_folder, Trashed, has, trashed_names, free_path, write_synced
- [src/capture/semantic_id_pass.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/capture/semantic_id_pass.rs) — mask_rgb, AuxiliaryPasses, for_targets, Proxy, DataCamera, install, spawn, prepare, sync, garment_proxies_wait_for_rebind_and_use_the_base_joints
- [src/detail.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/detail.rs) — Detail, Parts, LEVELS, select, next, parts, update, expressions, capture_has_no_lod_history, the_level_that_is_loaded_early_is_the_one_that_comes, the_next_level_does_not_replace_the_actors_of_its_file
- [src/metrics.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/metrics.rs) — Part, Meter, Clock, clock, drop, new, measure, spent, Probe, advancing, install, sample
- [src/post_process.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/post_process.rs) — IlTeatrinoPostProcess, default, ActivePostProcess, post_process_preset, apply_post_to_camera, sync_viewport_post_process, set_preset, post_set_preset, post_set_params, post_off, post_portrait, post_cinematic
- [src/shaders/mannequin_sheen.wesl](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/shaders/mannequin_sheen.wesl) — MannequinSheenUniform, fragment
- [src/sheen.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/sheen.rs) — SHADER_PATH, MannequinSheenUniform, MannequinSheen, fragment_shader, SheenMaterial, BaseSkinMaterial, sheen_preset, sync_mannequin_sheen, set_sheen, canonical_set_sheen, sheen_off, sheen_studio
- [tools/rendering/encode.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/rendering/encode.py) — read, film, pictures, encode, main
- [tools/rendering/mannequin_sheets.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/rendering/mannequin_sheets.py) — editor_poses, Stage, __init__, body, asset, shot, wear, targets, draw, rows, sheet, compare
- [tools/rendering/render_archetypes_comparison.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/rendering/render_archetypes_comparison.py) — prov, render_sheet, render_height_weight_grid, render_bust_waist_hair_grid, render_hair_and_facial_grid, render_face_and_nose_grid, render_eyes_mouth_expressions_grid, add_head_prop, render_colors_and_skins_grid, add_cell, attach, main
- [tools/rendering/render_canonical_comparison.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/rendering/render_canonical_comparison.py) — prov, build_library, build_scene, stitch, main
- [tools/rendering/render_hair_face_lod_comparison.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/rendering/render_hair_face_lod_comparison.py) — read_glb, read_acc, check_one, inspect, verify_all, main, add_prop, attach
- [tools/rendering/render_highpoly_comparison.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/rendering/render_highpoly_comparison.py) — read_glb, read_acc, verify_highpoly, check_mesh, prov, char_entry, asm_for, run_cuts, get_fonts, render_sheet1, render_sheet2, main
- [tools/rendering/render_highpoly_hands_toggle.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/rendering/render_highpoly_hands_toggle.py) — read_glb, read_acc, verify, prov, main
- [tools/rendering/render_lod_comparison.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/rendering/render_lod_comparison.py) — read_glb, read_accessor, verify_contracts, check_mesh, prov, make_char_entry, asm_for, run_cuts, get_fonts, render_lod_sheet, render_skin_pose_sheet, main
- [tools/rendering/render_midground_comparison.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/rendering/render_midground_comparison.py) — read_glb, read_acc, verify_all, check_mesh, check_acc, prov, char_entry, asm_for, run_cuts, get_fonts, render_sheet1, add_prop
- [tools/rendering/render_postprocess_comparison.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/rendering/render_postprocess_comparison.py) — prov, char_entry, asm_for, main
- [tools/rendering/render_rocketbox.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/rendering/render_rocketbox.py) — load_pose, editor_pose, main
- [tools/rendering/render_sheen_comparison.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/rendering/render_sheen_comparison.py) — apply_sheen, main
- [tools/rendering/render_suit_comparison.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/rendering/render_suit_comparison.py) — prov, choices_for, build_library, build_scene, stitch, main

## Implementation and acceptance

1. Review [#7](https://github.com/Israel-Laguan/scene-cli/issues/7) [#12](https://github.com/Israel-Laguan/scene-cli/issues/12). Extend overlapping work there. Reproduce the source with `cargo test --locked` in its own checkout.
2. Use [patches/capture.diff](../patches/capture.diff) (REFERENCE_DIFF). Read the new-file diff as source evidence only. Extract the named behavior into destination APIs and translate imports, paths and error handling. Target `crates/ragatta-capture`. Review [dependencies](../dependency-map.md) and the [full symbol index](../feature-inventory.json).
3. Add destination tests before wiring consumers. Compare cold and warm captures, depth, semantic labels and frame order. Check pending part loads before export and compare first-frame lighting.
4. Run the affected destination suites and compare results to the pinned source. Reject silent changes to existing scene JSON or CLI behavior.

Inputs and risks include Jackdaw workspace and capture device. Related tests include test_depth_pass, test_encode, model_exports. Use [fixtures](../regression-matrix.md) and report any missing inputs. Keep attribution and avoid distributing external models. No editor dependency in the portable core, repository replacement or speculative anatomy modules.

## Regression evidence

Start with [src/capture/publish.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/capture/publish.rs) (`interrupted_publication_recovers_a_whole_set`). Use [the news fixture](../fixtures/news.json) for context. Fetch the preservation branch or its bundle for the migration files. The source baseline predates those files.
