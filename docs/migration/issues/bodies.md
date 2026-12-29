# Preserve archetype, garment and prop generation

IT-BODIES • IT-BODIES-001 through IT-BODIES-008 • Step 7 • Requires palm.

Il Teatrino `6309cab4e6bf47d47ec596f73392b9c1f7658693` → scene-cli `1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b`. Preserve this behavior before retirement. The source implementation has no direct path match. Audit overlaps before adding APIs.

## Existing implementation

The high and midground generators build body regions, shape variants, face parts and hair. Preserve matching positions, weights and morph deltas across cut seams. Generate the garment against its specific archetype. The face regression checks guard against swapped head dimensions and floating features.

- [tools/generators/body_parts.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/generators/body_parts.py) — ease, curve, places, Solid, __init__, find, side, __call__, move, union, carry, slope
- [tools/generators/face_parts.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/generators/face_parts.py) — Face, __init__, z, normal, grid, normals, Part, add, finish, eye_states, eyes, ball
- [tools/generators/gen_canonical_v1.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/generators/gen_canonical_v1.py) — ArchetypeSpec, make_female, morph_box, morph_deltas_for, compute_rig, make_box, merge_boxes, _axis_frame, _encode_joint_weights, make_loft, merge_lofts, _morph_scales
- [tools/generators/gen_highpoly_v1.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/generators/gen_highpoly_v1.py) — generate_mannequin_matte_texture, sample_cubic_profile, _axis_frame, _encode_jw, make_loft_np, merge_lofts_np, morph_deltas, make_mannequin_finger_hand, face_relief, fn, build_hp_regions, torso_shape
- [tools/generators/gen_midground_v1.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/generators/gen_midground_v1.py) — generate_human_midground_texture, _make_five_finger_hand, build_mg_regions, render_mg_billboard_png, _write_mg_body_glb, _write_mg_billboard, generate_archetype_midground, generate_midground_accessories
- [tools/generators/hair_parts.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/generators/hair_parts.py) — Skull, __init__, row, at, hang, smooth, hairline, cap, tube, strands, bumps, build
- [tools/generators/props.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/generators/props.py) — build

## Implementation and acceptance

1. Review [#8](https://github.com/Israel-Laguan/scene-cli/issues/8). Extend overlapping work there. Reproduce the source with `python3 -m unittest tools.verification.test_body_parts tools.verification.test_face_parts` in its own checkout.
2. Use [patches/bodies.diff](../patches/bodies.diff) (REFERENCE_DIFF). Read the new-file diff as source evidence only. Extract the named behavior into destination APIs and translate imports, paths and error handling. Target `tools/generators`. Review [dependencies](../dependency-map.md) and the [full symbol index](../feature-inventory.json).
3. Add destination tests before wiring consumers. Generate low and high detail bodies. Validate slot names, masks and garment bind matrices. Check palm depth within 0.002 m against the mesh.
4. Run the affected destination suites and compare results to the pinned source. Reject silent changes to existing scene JSON or CLI behavior.

Inputs and risks include generated catalog. Related tests include test_body_parts, test_face_parts. Use [fixtures](../regression-matrix.md) and report any missing inputs. Keep attribution and avoid distributing external models. No editor dependency in the portable core, repository replacement or speculative anatomy modules.

## Regression evidence

Start with [tools/verification/test_body_parts.py](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/tools/verification/test_body_parts.py) (`test_the_tag_says_where_the_palm_is`). Use [the solvers fixture](../fixtures/solvers.json) for context. Fetch the preservation branch or its bundle for the migration files. The source baseline predates those files.
