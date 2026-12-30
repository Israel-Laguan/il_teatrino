# Map Jackdaw operators and editing workflows

IT-EDITOR • IT-EDITOR-001 through IT-EDITOR-011 • Step 13 • Requires stage.

Il Teatrino `6309cab4e6bf47d47ec596f73392b9c1f7658693` → scene-cli `1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b`. Preserve this behavior before retirement. The source implementation has no direct path match. Audit overlaps before adding APIs.

## Existing implementation

Jackdaw panels and acting actions expose the same edits through editor operators. Use docs/MCP_TOOLS.md for names and src/lib.rs for registration. Map actions to destination transactions and history. Leave widgets and editor ABI details in the legacy repository.

- [src/lib.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/lib.rs) — IlTeatrinoCut, sample, IlTeatrinoPose, RestBoneRotation, ActiveCutState, MyExtension, id, label, description, app_plugin, register, unmapped_pose_joints
- [src/ui/acting.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/ui/acting.rs) — Form, default, empty, entries, number, choice, Look, SIDES, SHAPES, Panel, Line, Number
- [src/ui/acting/actions.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/ui/acting/actions.rs) — Action, Call, words, number, calls, live, run, any, note, plain, press
- [src/ui/compare.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/ui/compare.rs) — CAMERA, LINES, Panel, window, Listed, FileList, View, Item, CLOSED, Body, Photo, at
- [src/ui/cut_selector.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/ui/cut_selector.rs) — MANY, CutList, Entry, Hit, Found, Looked, Unread, Wanted, ScopeRow, Scope, Choice, Everywhere
- [src/ui/frame_scrubber.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/ui/frame_scrubber.rs) — FrameRow, Scrubber, last_frame, refresh, scrub
- [src/ui/kit.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/ui/kit.rs) — MUTED, WARNING, ON, OFF, BORDER, REFUSED, window, Band, Gap, close_gaps, small, text
- [src/ui/mod.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/ui/mod.rs) — install, cuts, playhead, poses, slider, dock_tracks_frame_range_and_pose_without_cached_rig, the_note_field_follows_the_cut_but_not_while_someone_types, operator_metadata_describes_typed_arguments
- [src/ui/panel.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/ui/panel.rs) — Panel, window, Status, About, Tools, Only, OpenActing, build, cuts_card, playhead_card, export_card, actor_card
- [src/ui/pose_sliders.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/ui/pose_sliders.rs) — JointSelection, name, AxisRow, Axis, Step, JointLabel, step, angles, refresh, edit
- [src/ui/takes.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/ui/takes.rs) — Do, One, Of, Field, FieldRow, About, TakeList, Now, Progress, NoteRow, NoteField, whole_cuts

## Implementation and acceptance

1. Review [#10](https://github.com/Israel-Laguan/scene-cli/issues/10). Extend overlapping work there. Reproduce the source with `cargo test --locked` in its own checkout.
2. Use [patches/editor.diff](../patches/editor.diff) (REFERENCE_DIFF). Read the new-file diff as source evidence only. Extract the named behavior into destination APIs and translate imports, paths and error handling. Target `crates/ragatta-api and ragatta-cli`. Review [dependencies](../dependency-map.md) and the [full symbol index](../feature-inventory.json).
3. Add destination tests before wiring consumers. Map operator inputs, errors and undo to CLI commands. Record unsupported controls. Keep editor widgets as references only.
4. Run the affected destination suites and compare results to the pinned source. Reject silent changes to existing scene JSON or CLI behavior.

Inputs and risks include Jackdaw workspace. Related tests include onboarding_smoke, test_material_slots. Use [fixtures](../regression-matrix.md) and report any missing inputs. Keep attribution and avoid distributing external models. No editor dependency in the portable core, repository replacement or speculative anatomy modules.

## Regression evidence

Start with [src/performance/reliability.rs](https://github.com/Israel-Laguan/il_teatrino/blob/6309cab4e6bf47d47ec596f73392b9c1f7658693/src/performance/reliability.rs) (`inspecting_changes_nothing_and_says_what_plays`). Use [the phone-react fixture](../fixtures/phone-react.json) for context. Fetch the preservation branch or its bundle for the migration files. The source baseline predates those files.
