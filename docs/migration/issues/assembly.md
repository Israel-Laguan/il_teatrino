# Bind bodies, garments and sockets at runtime

IT-ASSEMBLY • IT-ASSEMBLY-001 through IT-ASSEMBLY-012 • Step 8 • Requires bodies.

Il Teatrino `6309cab4e6bf47d47ec596f73392b9c1f7658693` → scene-cli `1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b`. Preserve this behavior before retirement. The source implementation has no direct path match. Audit overlaps before adding APIs.

## Existing implementation

Slots advertised by metadata are claims. Validate the actual joint names and inverse binds before rebinding. Transfer drop_parts_of_old_bodies before adopting async model swaps. Preserve base transforms between clip samples and check the hand visibility switch with and without fingers.

- [src/canonical.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/canonical.rs) — IBM_TOLERANCE, expression_preset_values, parse_hex_color, CanonicalHumanoidActor, IlTeatrinoWardrobe, default, GarmentSlotRoot, PendingGarmentRebind, PropSocketRoot, BaseActorScale, RestBoneTranslation, CanonicalControlsSection
- [src/canonical/diagnostics.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/canonical/diagnostics.rs) — DEFAULT_FK_THRESHOLD_DEG, FkDiagnostics, coverage_pct, summary_line, compute_fk_report, update, fk_report_measures_angular_error_and_missing_core_bones
- [src/canonical/model.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/canonical/model.rs) — inspect, ModelRoots, detect_canonical_actors, redetect, detect, Target, PendingSwitch, cancel_switch, switch_model, commit_model, clothes_in_cuts, switch_with_commit
- [src/canonical/playback.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/canonical/playback.rs) — CanonicalRigProfile, CanonicalPlayback, sample_pose, BeforeCanonicalPlayback, identity_core_profile, restore, apply, apply_pose_json, play_clip, canonical_quaternion_and_hip_unit_playback_restores_cleanly, rig_profile_retargeting_conjugates_non_identity_rest_frames
- [src/canonical/poses.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/canonical/poses.rs) — canonical_pose_spec, parse_bone_overrides
- [src/canonical/presets.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/canonical/presets.rs) — Package, from_actor, from_mesh, variant, garment, garment_variant, baton, skin, accessory, follow_model, style_path
- [src/humanoid.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/humanoid.rs) — IlTeatrinoCharacter, default, path, phase, seeds_give_every_actor_its_own_repeatable_phase, RigBindings, AtRest, index_rigs, stale_joint_invalidates_cached_rig, hierarchy_change_invalidates_cached_rig, pose_index_excludes_nested_pose_roots, a_new_index_keeps_the_rest_of_posed_joints
- [src/model_report.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/model_report.rs) — ModelReportText, ReportLine, ReportProblems, Inspected, Loaded, Models, read, loaded, morph_names, summary, brief, refresh
- [src/morph_slots.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/morph_slots.rs) — Buffers, install, fill, correct, a_mesh_that_comes_into_view_gets_its_own_weights

## Implementation and acceptance

1. Review [#7](https://github.com/Israel-Laguan/scene-cli/issues/7) [#8](https://github.com/Israel-Laguan/scene-cli/issues/8). Extend overlapping work there. Reproduce the source with `cargo test --locked` in its own checkout.
2. Use [patches/assembly.diff](../patches/assembly.diff) (REFERENCE_DIFF). Read the new-file diff as source evidence only. Extract the named behavior into destination APIs and translate imports, paths and error handling. Target `crates/ragatta-runtime/src/studio/assembly.rs`. Review [dependencies](../dependency-map.md) and the [full symbol index](../feature-inventory.json).
3. Add destination tests before wiring consumers. Swap a body while parts load. Discard stale bindings, reject incompatible garments and restore uncovered regions on removal. Check socket transforms after posing.
4. Run the affected destination suites and compare results to the pinned source. Reject silent changes to existing scene JSON or CLI behavior.

Inputs and risks include generated catalog and compatible garments. Related tests include canonical/tests, model_report/tests. Use [fixtures](../regression-matrix.md) and report any missing inputs. Keep attribution and avoid distributing external models. No editor dependency in the portable core, repository replacement or speculative anatomy modules.

## Regression evidence

Start with [src/canonical/model.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/canonical/model.rs) (`a_body_can_be_replaced_while_its_parts_load`). Use [the editor fixture](../fixtures/editor.json) for context. Fetch the preservation branch or its bundle for the migration files. The source baseline predates those files.
