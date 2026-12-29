# Existing behavior and transfer boundaries

The model crate reads metadata. The scene core holds pure state. Offline tools transform files. The extension resolves actors and evaluates cuts, motion, performance and constraints before capture. The browser uses its own worker and WASM build.

## Audit shared scene and model contracts

The destination carries the v1 skeleton, scene diff, resource policy, undo and rig contracts. It adds pose key validation and clip playback. Keep those extensions when importing actors.

## Read optional palm depth from model tags

RigProfile::from_tag deserializes rig.palm_depth_m as optional metres. The generator measures the underside of the hand. HandProfile::with_palm only adjusts an unmeasured hand at 0.002 through 0.1 m inclusive. Keep the 0.043 m fallback and prefer measured fingers. This patch adds storage and a tag test. Wire the consumer during contact integration.

## Restore gaze, gesture and contact solvers

Gaze uses head-local +Z and radians. Gesture::bends supplies digit targets. Shape expresses prop solids in metres. Grasp samples skin to find contact within 0.0003 m. Hold phases and Carry ownership are frame functions. Import all six together because the hand, shape and gesture tests share types. Bind them to actors separately.

## Extract model I/O and canonical conversion

The loader reads GLB buffers and external resources. Detection handles VRM, Biped and Mixamo aliases. Bake scale, rest frames and inverse binds in metres. Retain native joints under 17 T-pose controls and resample source animation. Start with synthetic tests for unclear rigs and cubic keys between equal endpoints. Coordinate with #9 before changing the scene importer.

## Preserve Rocketbox and CMU adapters

The offline pipeline measures hip and leg dimensions and fits shared motion to supported Rocketbox families. Keep the profile JSON with its adapters. Preserve CMU provenance and the sampler build instructions in docs/CMU.md. Separate downloaded input from generated clips.

## Port mesh and texture optimization

Geometry, animation and texture transforms share model_tools. Compare the original with the decoded output before publishing a tier. Keep meshoptimizer and KTX processing outside the scene runtime. The Rocketbox pack needs an external decoder and toktx.

## Expose portable model tools to browsers

The worker runs the Rust model tools through wasm-bindgen. The preview uses Three.js. Preserve the worker boundary and byte ownership. Carry the tools lockfile and browser package lock from the pinned source. Use wasm-bindgen 0.2.131 and a compiler with a wasm32 backend for meshopt.

## Preserve archetype, garment and prop generation

The high and midground generators build body regions, shape variants, face parts and hair. Preserve matching positions, weights and morph deltas across cut seams. Generate the garment against its specific archetype. The face regression checks guard against swapped head dimensions and floating features.

## Bind bodies, garments and sockets at runtime

Slots advertised by metadata are claims. Validate the actual joint names and inverse binds before rebinding. Transfer drop_parts_of_old_bodies before adopting async model swaps. Preserve base transforms between clip samples and check the hand visibility switch with and without fingers.

## Compile silent acting scores and facial cues

check_score parses versions 1 through 3. Preserve original score data while binding. Sample tracks by frame and speech by seconds at 30 fps. Use the maximum per viseme and normalize the total above one. Fade out over 45 ms. Compare the v1 happy track at frame 15 and PP at frame 6 with legacy_grip_binds_without_losing_expression_or_speech.

## Integrate grip, pickup and constraint evaluation

Grip parsing builds prop shapes, hand targets and hold windows. Resolve moving props at pickup and preserve the meeting pose as ownership changes. Keep the destination lookAt and IK code. Separate the source skin sampler from the runtime query layer and compare limits with tools/verification/two_hands.py.

## Translate staged cuts and camera sequences

The editor stores per-cut settings, takes and clip tracks and can export OTIO. Translate names to stable scene IDs, keep camera and actor time offsets and preserve sequence ordering. Test cuts against imported assets before changing lookup. Editor reflection cannot be copied into portable state.

## Preserve capture order and diagnostic passes

The extension gates capture on loading garments and models, sorts draws and overlaps preparing frames with receiving images. Preserve the 30 second timeout and failure cleanup. Test missing images, out-of-order completion and a cold renderer. Compare pass semantics before transferring shader code.

## Map Jackdaw operators and editing workflows

Jackdaw panels and acting actions expose the same edits through editor operators. Use docs/MCP_TOOLS.md for names and src/lib.rs for registration. Map actions to destination transactions and history. Leave widgets and editor ABI details in the legacy repository.

## Reproduce scenes and verification procedures

The source compares 121 frames of acting plus a second cut and uses assets resolved by tools/paths.py. Preserve the score corpus, frame checks and scene manifests. Run portable checks separately from live MCP sessions and use fresh profiles for the latter. Experimental scripts are evidence only.
