# Capability register

Each ID maps to evidence and group acceptance checks in [JSON](feature-inventory.json). Identical means the file bytes match. Other runtime equivalents need behavioral checks.

ID | Capability | Source | Decision
---|---|---|---
IT-BASE-001 | State changes and paths | [crates/core/src/action.rs](../../crates/core/src/action.rs) | ALREADY_PRESENT
IT-BASE-002 | Interchangeable parts and equipment choices | [crates/core/src/assembly.rs](../../crates/core/src/assembly.rs) | ALREADY_PRESENT
IT-BASE-003 | Cut beats | [crates/core/src/beat.rs](../../crates/core/src/beat.rs) | ALREADY_PRESENT
IT-BASE-004 | Humanoid v1, canonical poses and clips | [crates/core/src/canonical.rs](../../crates/core/src/canonical.rs) | ALREADY_PRESENT
IT-BASE-005 | Character proportions | [crates/core/src/character.rs](../../crates/core/src/character.rs) | ALREADY_PRESENT
IT-BASE-006 | Diff reconciliation | [crates/core/src/diff.rs](../../crates/core/src/diff.rs) | ALREADY_PRESENT
IT-BASE-007 | Grouped objects | [crates/core/src/group.rs](../../crates/core/src/group.rs) | ALREADY_PRESENT
IT-BASE-008 | Undo and history | [crates/core/src/history.rs](../../crates/core/src/history.rs) | ALREADY_PRESENT
IT-BASE-009 | crates/core/src lib | [crates/core/src/lib.rs](../../crates/core/src/lib.rs) | PRESENT_BUT_DIVERGED
IT-BASE-010 | Lighting | [crates/core/src/lighting.rs](../../crates/core/src/lighting.rs) | ALREADY_PRESENT
IT-BASE-011 | Scene and asset serialization | [crates/core/src/model.rs](../../crates/core/src/model.rs) | PRESENT_BUT_DIVERGED
IT-BASE-012 | Particles | [crates/core/src/particles.rs](../../crates/core/src/particles.rs) | ALREADY_PRESENT
IT-BASE-013 | Resource pressure policy | [crates/core/src/policy.rs](../../crates/core/src/policy.rs) | ALREADY_PRESENT
IT-BASE-014 | Pose and clip reconciliation | [crates/core/src/pose.rs](../../crates/core/src/pose.rs) | PRESENT_BUT_DIVERGED
IT-BASE-015 | Sockets, aim, two-bone IK and contact constraints | [crates/core/src/rig.rs](../../crates/core/src/rig.rs) | ALREADY_PRESENT
IT-BASE-016 | Time and anchor sampling | [crates/core/src/sequence.rs](../../crates/core/src/sequence.rs) | ALREADY_PRESENT
IT-BASE-017 | Operation readiness | [crates/core/src/status.rs](../../crates/core/src/status.rs) | ALREADY_PRESENT
IT-BASE-018 | Model • Capability evidence | [crates/model/src/capabilities.rs](../../crates/model/src/capabilities.rs) | ALREADY_PRESENT
IT-BASE-019 | Model • Expression, blink and viseme vocabulary | [crates/model/src/channels.rs](../../crates/model/src/channels.rs) | ALREADY_PRESENT
IT-BASE-020 | Model • Morph aliases | [crates/model/src/face.rs](../../crates/model/src/face.rs) | ALREADY_PRESENT
IT-BASE-021 | Model • Image metadata | [crates/model/src/image.rs](../../crates/model/src/image.rs) | ALREADY_PRESENT
IT-BASE-022 | Model • glTF inventory | [crates/model/src/inventory.rs](../../crates/model/src/inventory.rs) | ALREADY_PRESENT
IT-BASE-023 | crates/model/src lib | [crates/model/src/lib.rs](../../crates/model/src/lib.rs) | ALREADY_PRESENT
IT-BASE-024 | Model • Expression limits | [crates/model/src/limits.rs](../../crates/model/src/limits.rs) | ALREADY_PRESENT
IT-BASE-025 | Model • Model inspection reports | [crates/model/src/report.rs](../../crates/model/src/report.rs) | ALREADY_PRESENT
IT-BASE-026 | Model • Model catalog | [crates/model/src/shelf.rs](../../crates/model/src/shelf.rs) | ALREADY_PRESENT
IT-BASE-027 | Model • Metadata tags | [crates/model/src/tag.rs](../../crates/model/src/tag.rs) | ALREADY_PRESENT
IT-BASE-028 | Model • URI handling | [crates/model/src/uri.rs](../../crates/model/src/uri.rs) | ALREADY_PRESENT
IT-BASE-029 | Sample cut states and split non-linear moves | [crates/core/examples/evaluate_cuts.rs](../../crates/core/examples/evaluate_cuts.rs) | ALREADY_PRESENT
IT-PALM-001 | Optional rig.palm_depth_m | [crates/model/src/rig.rs](../../crates/model/src/rig.rs) | DIRECT_PORT
IT-ACTING-001 | Eye and head tracking | [crates/core/src/gaze.rs](../../crates/core/src/gaze.rs) | DIRECT_PORT
IT-ACTING-002 | Src • Gesture | [crates/core/src/gesture.rs](../../crates/core/src/gesture.rs) | DIRECT_PORT
IT-ACTING-003 | Adaptive grip and skin contact | [crates/core/src/grasp.rs](../../crates/core/src/grasp.rs) | DIRECT_PORT
IT-ACTING-004 | Grasp • Pose | [crates/core/src/grasp/pose.rs](../../crates/core/src/grasp/pose.rs) | DIRECT_PORT
IT-ACTING-005 | Finger curl and opposition | [crates/core/src/hand.rs](../../crates/core/src/hand.rs) | DIRECT_PORT
IT-ACTING-006 | Palm placement | [crates/core/src/hand.rs](../../crates/core/src/hand.rs) | DIRECT_PORT
IT-ACTING-007 | Wrist rotation | [crates/core/src/hand.rs](../../crates/core/src/hand.rs) | DIRECT_PORT
IT-ACTING-008 | Two-hand carry and handoff | [crates/core/src/hold.rs](../../crates/core/src/hold.rs) | DIRECT_PORT
IT-ACTING-009 | Reach, hold and release windows | [crates/core/src/hold.rs](../../crates/core/src/hold.rs) | DIRECT_PORT
IT-ACTING-010 | Prop collision geometry | [crates/core/src/shape.rs](../../crates/core/src/shape.rs) | DIRECT_PORT
IT-IMPORT-001 | Canonical T-pose controls | [tools/canonicalize/controls.rs](../../tools/canonicalize/controls.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-002 | Skeleton detection and joint aliases | [tools/canonicalize/detect.rs](../../tools/canonicalize/detect.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-003 | Canonicalize • Face | [tools/canonicalize/face.rs](../../tools/canonicalize/face.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-004 | tools/canonicalize main | [tools/canonicalize/main.rs](../../tools/canonicalize/main.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-005 | tools/canonicalize mod | [tools/canonicalize/mod.rs](../../tools/canonicalize/mod.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-006 | Animation retargeting | [tools/canonicalize/motion.rs](../../tools/canonicalize/motion.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-007 | Rest frames and inverse bind matrices | [tools/canonicalize/normalize.rs](../../tools/canonicalize/normalize.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-008 | Skin weights and vertex normalization | [tools/canonicalize/normalize.rs](../../tools/canonicalize/normalize.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-009 | Canonicalize • Rocketbox | [tools/canonicalize/rocketbox.rs](../../tools/canonicalize/rocketbox.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-010 | Canonicalize • Rocketbox Profile | [tools/canonicalize/rocketbox_profile.rs](../../tools/canonicalize/rocketbox_profile.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-011 | GLB and glTF inspection command | [tools/inspect/main.rs](../../tools/inspect/main.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-012 | Model • Array | [tools/model/array.rs](../../tools/model/array.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-013 | Model • Document | [tools/model/document.rs](../../tools/model/document.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-014 | Model • Files | [tools/model/files.rs](../../tools/model/files.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-015 | tools/model lib | [tools/model/lib.rs](../../tools/model/lib.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-016 | Model • Meshopt View | [tools/model/meshopt_view.rs](../../tools/model/meshopt_view.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-017 | Motion contact measurement | [tools/model/motion.rs](../../tools/model/motion.rs) | EXTRACT_AND_ADAPT
IT-IMPORT-018 | Model • Scene | [tools/model/scene.rs](../../tools/model/scene.rs) | EXTRACT_AND_ADAPT
IT-MOTION-001 | Anatomical measurements and family detection | [tools/canonicalize/anatomy.py](../../tools/canonicalize/anatomy.py) | EXTRACT_AND_ADAPT
IT-MOTION-002 | Canonicalize • Import Cmu | [tools/canonicalize/import_cmu.py](../../tools/canonicalize/import_cmu.py) | EXTRACT_AND_ADAPT
IT-MOTION-003 | Canonicalize • Import Rocketbox | [tools/canonicalize/import_rocketbox.py](../../tools/canonicalize/import_rocketbox.py) | EXTRACT_AND_ADAPT
IT-MOTION-004 | Canonicalize • Import Rocketbox Motion | [tools/canonicalize/import_rocketbox_motion.py](../../tools/canonicalize/import_rocketbox_motion.py) | EXTRACT_AND_ADAPT
IT-MOTION-005 | Canonicalize • Retarget To Canonical V1 | [tools/canonicalize/retarget_to_canonical_v1.py](../../tools/canonicalize/retarget_to_canonical_v1.py) | EXTRACT_AND_ADAPT
IT-MOTION-006 | Canonicalize • Rocketbox Profile | [tools/canonicalize/rocketbox_profile.py](../../tools/canonicalize/rocketbox_profile.py) | EXTRACT_AND_ADAPT
IT-MOTION-007 | Canonicalize • Sample Cmu | [tools/canonicalize/sample_cmu.c](../../tools/canonicalize/sample_cmu.c) | EXTRACT_AND_ADAPT
IT-OPTIMIZE-001 | Optimize • Clips | [tools/optimize/clips.rs](../../tools/optimize/clips.rs) | EXTRACT_AND_ADAPT
IT-OPTIMIZE-002 | Optimize • Compare | [tools/optimize/compare.rs](../../tools/optimize/compare.rs) | EXTRACT_AND_ADAPT
IT-OPTIMIZE-003 | Geometry simplification and protected detail | [tools/optimize/geometry.rs](../../tools/optimize/geometry.rs) | EXTRACT_AND_ADAPT
IT-OPTIMIZE-004 | tools/optimize main | [tools/optimize/main.rs](../../tools/optimize/main.rs) | EXTRACT_AND_ADAPT
IT-OPTIMIZE-005 | tools/optimize mod | [tools/optimize/mod.rs](../../tools/optimize/mod.rs) | EXTRACT_AND_ADAPT
IT-OPTIMIZE-006 | Optimize • Rocketbox Pack | [tools/optimize/rocketbox_pack.py](../../tools/optimize/rocketbox_pack.py) | EXTRACT_AND_ADAPT
IT-OPTIMIZE-007 | Texture processing by role | [tools/optimize/textures.rs](../../tools/optimize/textures.rs) | EXTRACT_AND_ADAPT
IT-WEB-001 | Bench • Job | [browser/bench/job.ts](../../browser/bench/job.ts) | EXTRACT_AND_ADAPT
IT-WEB-002 | Bench • Page | [browser/bench/page.ts](../../browser/bench/page.ts) | EXTRACT_AND_ADAPT
IT-WEB-003 | Bench • Run | [browser/bench/run.ts](../../browser/bench/run.ts) | EXTRACT_AND_ADAPT
IT-WEB-004 | Bench • Typescript | [browser/bench/typescript.ts](../../browser/bench/typescript.ts) | EXTRACT_AND_ADAPT
IT-WEB-005 | Bench • Wasm | [browser/bench/wasm.ts](../../browser/bench/wasm.ts) | EXTRACT_AND_ADAPT
IT-WEB-006 | Src • Job | [browser/src/job.ts](../../browser/src/job.ts) | EXTRACT_AND_ADAPT
IT-WEB-007 | browser/src main | [browser/src/main.ts](../../browser/src/main.ts) | EXTRACT_AND_ADAPT
IT-WEB-008 | Src • Preview | [browser/src/preview.ts](../../browser/src/preview.ts) | EXTRACT_AND_ADAPT
IT-WEB-009 | Src • Worker | [browser/src/worker.ts](../../browser/src/worker.ts) | EXTRACT_AND_ADAPT
IT-WEB-010 | Src • Allocator | [browser/wasm/src/allocator.rs](../../browser/wasm/src/allocator.rs) | EXTRACT_AND_ADAPT
IT-WEB-011 | browser/wasm/src lib | [browser/wasm/src/lib.rs](../../browser/wasm/src/lib.rs) | EXTRACT_AND_ADAPT
IT-WEB-012 | Build browser and benchmark entry points | [browser/vite.config.ts](../../browser/vite.config.ts) | EXTRACT_AND_ADAPT
IT-BODIES-001 | Generators • Body Parts | [tools/generators/body_parts.py](../../tools/generators/body_parts.py) | EXTRACT_AND_ADAPT
IT-BODIES-002 | Generators • Face Parts | [tools/generators/face_parts.py](../../tools/generators/face_parts.py) | EXTRACT_AND_ADAPT
IT-BODIES-003 | Body archetypes and morph targets | [tools/generators/gen_canonical_v1.py](../../tools/generators/gen_canonical_v1.py) | EXTRACT_AND_ADAPT
IT-BODIES-004 | Clothing refitting | [tools/generators/gen_canonical_v1.py](../../tools/generators/gen_canonical_v1.py) | EXTRACT_AND_ADAPT
IT-BODIES-005 | Generators • Gen Highpoly V1 | [tools/generators/gen_highpoly_v1.py](../../tools/generators/gen_highpoly_v1.py) | EXTRACT_AND_ADAPT
IT-BODIES-006 | Midground LOD generation | [tools/generators/gen_midground_v1.py](../../tools/generators/gen_midground_v1.py) | EXTRACT_AND_ADAPT
IT-BODIES-007 | Generators • Hair Parts | [tools/generators/hair_parts.py](../../tools/generators/hair_parts.py) | EXTRACT_AND_ADAPT
IT-BODIES-008 | Generators • Props | [tools/generators/props.py](../../tools/generators/props.py) | EXTRACT_AND_ADAPT
IT-ASSEMBLY-001 | Garment compatibility and rebinding | [src/canonical.rs](../../src/canonical.rs) | EXTRACT_AND_ADAPT
IT-ASSEMBLY-002 | Body-region masking | [src/canonical.rs](../../src/canonical.rs) | EXTRACT_AND_ADAPT
IT-ASSEMBLY-003 | Prop socket attachment | [src/canonical.rs](../../src/canonical.rs) | EXTRACT_AND_ADAPT
IT-ASSEMBLY-004 | Body morph weights and proportions | [src/canonical.rs](../../src/canonical.rs) | EXTRACT_AND_ADAPT
IT-ASSEMBLY-005 | Canonical • Diagnostics | [src/canonical/diagnostics.rs](../../src/canonical/diagnostics.rs) | EXTRACT_AND_ADAPT
IT-ASSEMBLY-006 | Model switching and safe disposal of pending attachments | [src/canonical/model.rs](../../src/canonical/model.rs) | EXTRACT_AND_ADAPT
IT-ASSEMBLY-007 | Canonical clip sampling and pose restoration | [src/canonical/playback.rs](../../src/canonical/playback.rs) | EXTRACT_AND_ADAPT
IT-ASSEMBLY-008 | Canonical • Poses | [src/canonical/poses.rs](../../src/canonical/poses.rs) | EXTRACT_AND_ADAPT
IT-ASSEMBLY-009 | Canonical • Presets | [src/canonical/presets.rs](../../src/canonical/presets.rs) | EXTRACT_AND_ADAPT
IT-ASSEMBLY-010 | Src • Humanoid | [src/humanoid.rs](../../src/humanoid.rs) | EXTRACT_AND_ADAPT
IT-ASSEMBLY-011 | Src • Model Report | [src/model_report.rs](../../src/model_report.rs) | EXTRACT_AND_ADAPT
IT-ASSEMBLY-012 | Src • Morph Slots | [src/morph_slots.rs](../../src/morph_slots.rs) | EXTRACT_AND_ADAPT
IT-SCORE-001 | Viseme interpolation and speech timing | [src/performance.rs](../../src/performance.rs) | EXTRACT_AND_ADAPT
IT-SCORE-002 | Performance serialization and playback | [src/performance.rs](../../src/performance.rs) | EXTRACT_AND_ADAPT
IT-SCORE-003 | Expression tracks and facial limits | [src/performance.rs](../../src/performance.rs) | EXTRACT_AND_ADAPT
IT-SCORE-004 | Performance • Channels | [src/performance/channels.rs](../../src/performance/channels.rs) | EXTRACT_AND_ADAPT
IT-SCORE-005 | Actor, camera and prop gaze targets | [src/performance/gaze.rs](../../src/performance/gaze.rs) | EXTRACT_AND_ADAPT
IT-SCORE-006 | Performance • Gestures | [src/performance/gestures.rs](../../src/performance/gestures.rs) | EXTRACT_AND_ADAPT
IT-SCORE-007 | Material slot overrides | [src/performance/material_slots.rs](../../src/performance/material_slots.rs) | EXTRACT_AND_ADAPT
IT-SCORE-008 | Performance • Region | [src/performance/region.rs](../../src/performance/region.rs) | EXTRACT_AND_ADAPT
IT-SCORE-009 | Performance • Reliability | [src/performance/reliability.rs](../../src/performance/reliability.rs) | EXTRACT_AND_ADAPT
IT-SCORE-010 | Performance • Texture Replacement | [src/performance/texture_replacement.rs](../../src/performance/texture_replacement.rs) | EXTRACT_AND_ADAPT
IT-CONTACT-001 | Reach limits, IK and contact constraints | [src/constraints.rs](../../src/constraints.rs) | EXTRACT_AND_ADAPT
IT-CONTACT-002 | Src • Hands | [src/hands.rs](../../src/hands.rs) | EXTRACT_AND_ADAPT
IT-CONTACT-003 | Hands • Grip | [src/hands/grip.rs](../../src/hands/grip.rs) | EXTRACT_AND_ADAPT
IT-CONTACT-004 | Object pickup and release | [src/hands/interact.rs](../../src/hands/interact.rs) | EXTRACT_AND_ADAPT
IT-CONTACT-005 | Hands • Skin | [src/hands/skin.rs](../../src/hands/skin.rs) | EXTRACT_AND_ADAPT
IT-CONTACT-006 | Src • Rig | [src/rig.rs](../../src/rig.rs) | EXTRACT_AND_ADAPT
IT-STAGE-001 | Src • Asset Paths | [src/asset_paths.rs](../../src/asset_paths.rs) | REIMPLEMENT
IT-STAGE-002 | Src • Camera | [src/camera.rs](../../src/camera.rs) | REIMPLEMENT
IT-STAGE-003 | Src • Cast | [src/cast.rs](../../src/cast.rs) | REIMPLEMENT
IT-STAGE-004 | Src • Cuts | [src/cuts.rs](../../src/cuts.rs) | REIMPLEMENT
IT-STAGE-005 | Cuts • Change | [src/cuts/change.rs](../../src/cuts/change.rs) | REIMPLEMENT
IT-STAGE-006 | Cuts • Clips | [src/cuts/clips.rs](../../src/cuts/clips.rs) | REIMPLEMENT
IT-STAGE-007 | Cuts • Compare | [src/cuts/compare.rs](../../src/cuts/compare.rs) | REIMPLEMENT
IT-STAGE-008 | Cuts • Copy | [src/cuts/copy.rs](../../src/cuts/copy.rs) | REIMPLEMENT
IT-STAGE-009 | Cuts • Files | [src/cuts/files.rs](../../src/cuts/files.rs) | REIMPLEMENT
IT-STAGE-010 | Cuts • Labels | [src/cuts/labels.rs](../../src/cuts/labels.rs) | REIMPLEMENT
IT-STAGE-011 | Cuts • Notes | [src/cuts/notes.rs](../../src/cuts/notes.rs) | REIMPLEMENT
IT-STAGE-012 | Cuts • Order | [src/cuts/order.rs](../../src/cuts/order.rs) | REIMPLEMENT
IT-STAGE-013 | OpenTimelineIO interchange | [src/cuts/otio.rs](../../src/cuts/otio.rs) | REIMPLEMENT
IT-STAGE-014 | Cuts • Scenes | [src/cuts/scenes.rs](../../src/cuts/scenes.rs) | REIMPLEMENT
IT-STAGE-015 | Cuts • Sheet | [src/cuts/sheet.rs](../../src/cuts/sheet.rs) | REIMPLEMENT
IT-STAGE-016 | Cuts • Spread | [src/cuts/spread.rs](../../src/cuts/spread.rs) | REIMPLEMENT
IT-STAGE-017 | Cuts • State | [src/cuts/state.rs](../../src/cuts/state.rs) | REIMPLEMENT
IT-STAGE-018 | Cuts • Takes | [src/cuts/takes.rs](../../src/cuts/takes.rs) | REIMPLEMENT
IT-STAGE-019 | Src • Ragatta | [src/ragatta.rs](../../src/ragatta.rs) | REIMPLEMENT
IT-STAGE-020 | Src • Sequence | [src/sequence.rs](../../src/sequence.rs) | REIMPLEMENT
IT-STAGE-021 | Src • Stage | [src/stage.rs](../../src/stage.rs) | REIMPLEMENT
IT-STAGE-022 | Stage • Core Eval | [src/stage/core_eval.rs](../../src/stage/core_eval.rs) | REIMPLEMENT
IT-STAGE-023 | Stage • Preview | [src/stage/preview.rs](../../src/stage/preview.rs) | REIMPLEMENT
IT-STAGE-024 | Stage • Suspend | [src/stage/suspend.rs](../../src/stage/suspend.rs) | REIMPLEMENT
IT-CAPTURE-001 | Rendering and capture readiness | [src/capture.rs](../../src/capture.rs) | REIMPLEMENT
IT-CAPTURE-002 | Capture • Cel | [src/capture/cel.rs](../../src/capture/cel.rs) | REIMPLEMENT
IT-CAPTURE-003 | Capture • Depth Pass | [src/capture/depth_pass.rs](../../src/capture/depth_pass.rs) | REIMPLEMENT
IT-CAPTURE-004 | Capture • Draw Order | [src/capture/draw_order.rs](../../src/capture/draw_order.rs) | REIMPLEMENT
IT-CAPTURE-005 | Overlapped frame export and timeout recovery | [src/capture/export.rs](../../src/capture/export.rs) | REIMPLEMENT
IT-CAPTURE-006 | Capture • Inputs | [src/capture/inputs.rs](../../src/capture/inputs.rs) | REIMPLEMENT
IT-CAPTURE-007 | Capture • Publish | [src/capture/publish.rs](../../src/capture/publish.rs) | REIMPLEMENT
IT-CAPTURE-008 | Capture • Semantic Id Pass | [src/capture/semantic_id_pass.rs](../../src/capture/semantic_id_pass.rs) | REIMPLEMENT
IT-CAPTURE-009 | Src • Detail | [src/detail.rs](../../src/detail.rs) | REIMPLEMENT
IT-CAPTURE-010 | Src • Metrics | [src/metrics.rs](../../src/metrics.rs) | REIMPLEMENT
IT-CAPTURE-011 | Src • Post Process | [src/post_process.rs](../../src/post_process.rs) | REIMPLEMENT
IT-CAPTURE-012 | Shaders • Mannequin Sheen | [src/shaders/mannequin_sheen.wesl](../../src/shaders/mannequin_sheen.wesl) | REIMPLEMENT
IT-CAPTURE-013 | Src • Sheen | [src/sheen.rs](../../src/sheen.rs) | REIMPLEMENT
IT-CAPTURE-014 | Rendering • Encode | [tools/rendering/encode.py](../../tools/rendering/encode.py) | EXTRACT_AND_ADAPT
IT-CAPTURE-015 | Rendering • Mannequin Sheets | [tools/rendering/mannequin_sheets.py](../../tools/rendering/mannequin_sheets.py) | EXTRACT_AND_ADAPT
IT-CAPTURE-016 | Rendering • Render Archetypes Comparison | [tools/rendering/render_archetypes_comparison.py](../../tools/rendering/render_archetypes_comparison.py) | PRESERVE_AS_REFERENCE
IT-CAPTURE-017 | Rendering • Render Canonical Comparison | [tools/rendering/render_canonical_comparison.py](../../tools/rendering/render_canonical_comparison.py) | PRESERVE_AS_REFERENCE
IT-CAPTURE-018 | Rendering • Render Hair Face Lod Comparison | [tools/rendering/render_hair_face_lod_comparison.py](../../tools/rendering/render_hair_face_lod_comparison.py) | PRESERVE_AS_REFERENCE
IT-CAPTURE-019 | Rendering • Render Highpoly Comparison | [tools/rendering/render_highpoly_comparison.py](../../tools/rendering/render_highpoly_comparison.py) | PRESERVE_AS_REFERENCE
IT-CAPTURE-020 | Rendering • Render Highpoly Hands Toggle | [tools/rendering/render_highpoly_hands_toggle.py](../../tools/rendering/render_highpoly_hands_toggle.py) | PRESERVE_AS_REFERENCE
IT-CAPTURE-021 | Rendering • Render Lod Comparison | [tools/rendering/render_lod_comparison.py](../../tools/rendering/render_lod_comparison.py) | PRESERVE_AS_REFERENCE
IT-CAPTURE-022 | Rendering • Render Midground Comparison | [tools/rendering/render_midground_comparison.py](../../tools/rendering/render_midground_comparison.py) | PRESERVE_AS_REFERENCE
IT-CAPTURE-023 | Rendering • Render Postprocess Comparison | [tools/rendering/render_postprocess_comparison.py](../../tools/rendering/render_postprocess_comparison.py) | PRESERVE_AS_REFERENCE
IT-CAPTURE-024 | Rendering • Render Rocketbox | [tools/rendering/render_rocketbox.py](../../tools/rendering/render_rocketbox.py) | PRESERVE_AS_REFERENCE
IT-CAPTURE-025 | Rendering • Render Sheen Comparison | [tools/rendering/render_sheen_comparison.py](../../tools/rendering/render_sheen_comparison.py) | PRESERVE_AS_REFERENCE
IT-CAPTURE-026 | Rendering • Render Suit Comparison | [tools/rendering/render_suit_comparison.py](../../tools/rendering/render_suit_comparison.py) | PRESERVE_AS_REFERENCE
IT-EDITOR-001 | MCP operator registration | [src/lib.rs](../../src/lib.rs) | PRESERVE_AS_REFERENCE
IT-EDITOR-002 | Ui • Acting | [src/ui/acting.rs](../../src/ui/acting.rs) | PRESERVE_AS_REFERENCE
IT-EDITOR-003 | Acting • Actions | [src/ui/acting/actions.rs](../../src/ui/acting/actions.rs) | PRESERVE_AS_REFERENCE
IT-EDITOR-004 | Ui • Compare | [src/ui/compare.rs](../../src/ui/compare.rs) | PRESERVE_AS_REFERENCE
IT-EDITOR-005 | Ui • Cut Selector | [src/ui/cut_selector.rs](../../src/ui/cut_selector.rs) | PRESERVE_AS_REFERENCE
IT-EDITOR-006 | Ui • Frame Scrubber | [src/ui/frame_scrubber.rs](../../src/ui/frame_scrubber.rs) | PRESERVE_AS_REFERENCE
IT-EDITOR-007 | Ui • Kit | [src/ui/kit.rs](../../src/ui/kit.rs) | PRESERVE_AS_REFERENCE
IT-EDITOR-008 | src/ui mod | [src/ui/mod.rs](../../src/ui/mod.rs) | PRESERVE_AS_REFERENCE
IT-EDITOR-009 | Ui • Panel | [src/ui/panel.rs](../../src/ui/panel.rs) | PRESERVE_AS_REFERENCE
IT-EDITOR-010 | Ui • Pose Sliders | [src/ui/pose_sliders.rs](../../src/ui/pose_sliders.rs) | PRESERVE_AS_REFERENCE
IT-EDITOR-011 | Ui • Takes | [src/ui/takes.rs](../../src/ui/takes.rs) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-001 | Experiments • Rocketbox Draws | [tools/experiments/rocketbox_draws.py](../../tools/experiments/rocketbox_draws.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-002 | Experiments • Rocketbox Evidence | [tools/experiments/rocketbox_evidence.py](../../tools/experiments/rocketbox_evidence.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-003 | Experiments • Rocketbox Lab | [tools/experiments/rocketbox_lab.py](../../tools/experiments/rocketbox_lab.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-004 | Experiments • Rocketbox Report | [tools/experiments/rocketbox_report.py](../../tools/experiments/rocketbox_report.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-005 | Experiments • Silent Lab | [tools/experiments/silent_lab.py](../../tools/experiments/silent_lab.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-006 | Tools • Paths | [tools/paths.py](../../tools/paths.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-007 | tools/release main | [tools/release/main.rs](../../tools/release/main.rs) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-008 | Verification • Acting | [tools/verification/acting.py](../../tools/verification/acting.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-009 | Verification • Canonicalize | [tools/verification/canonicalize.rs](../../tools/verification/canonicalize.rs) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-010 | Verification • Compressed | [tools/verification/compressed.rs](../../tools/verification/compressed.rs) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-011 | Verification • Crowd | [tools/verification/crowd.py](../../tools/verification/crowd.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-012 | Verification • Documents | [tools/verification/documents.rs](../../tools/verification/documents.rs) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-013 | Verification • Exports | [tools/verification/exports.rs](../../tools/verification/exports.rs) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-014 | Verification • Faces | [tools/verification/faces.rs](../../tools/verification/faces.rs) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-015 | Verification • Fixtures | [tools/verification/fixtures.rs](../../tools/verification/fixtures.rs) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-016 | Verification • Grip Solver | [tools/verification/grip_solver.py](../../tools/verification/grip_solver.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-017 | Verification • Hand Controls | [tools/verification/hand_controls.py](../../tools/verification/hand_controls.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-018 | Verification • Hands | [tools/verification/hands.py](../../tools/verification/hands.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-019 | Verification • Heads | [tools/verification/heads.py](../../tools/verification/heads.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-020 | Verification • Lifecycle | [tools/verification/lifecycle.py](../../tools/verification/lifecycle.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-021 | Verification • Matrix | [tools/verification/matrix.py](../../tools/verification/matrix.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-022 | Verification • Matrix Scenes | [tools/verification/matrix_scenes.py](../../tools/verification/matrix_scenes.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-023 | Verification • Mcp | [tools/verification/mcp.py](../../tools/verification/mcp.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-024 | Verification • Models | [tools/verification/models.rs](../../tools/verification/models.rs) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-025 | Verification • Motion | [tools/verification/motion.rs](../../tools/verification/motion.rs) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-026 | Verification • Old Scores | [tools/verification/old_scores.py](../../tools/verification/old_scores.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-027 | Verification • Old Scores | [tools/verification/old_scores.rs](../../tools/verification/old_scores.rs) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-028 | Verification • Optimize | [tools/verification/optimize.rs](../../tools/verification/optimize.rs) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-029 | Verification • Palm Grip | [tools/verification/palm_grip.py](../../tools/verification/palm_grip.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-030 | Verification • Rocketbox Verify | [tools/verification/rocketbox_verify.py](../../tools/verification/rocketbox_verify.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-031 | Verification • Session | [tools/verification/session.py](../../tools/verification/session.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-032 | Verification • Silent Verify | [tools/verification/silent_verify.py](../../tools/verification/silent_verify.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-033 | Verification • Support | [tools/verification/support.rs](../../tools/verification/support.rs) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-034 | Verification • Two Hands | [tools/verification/two_hands.py](../../tools/verification/two_hands.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-035 | Verification • Verify Canonical Mcp | [tools/verification/verify_canonical_mcp.py](../../tools/verification/verify_canonical_mcp.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-036 | Verification • Walkthrough | [tools/verification/walkthrough.py](../../tools/verification/walkthrough.py) | PRESERVE_AS_REFERENCE
IT-VERIFICATION-037 | Rendering • Demos | [tools/rendering/demos.py](../../tools/rendering/demos.py) | PRESERVE_AS_REFERENCE
