# Il Teatrino 0.7.0 — Hands, prop contact and silent acting

**Deferred for the new repository.** The paths below describe the original workspace. After migration, use the il-teatrino repository root and locate the corresponding demo project, evidence and isolated Jackdaw environment. Preserve the 0.6.0 grip videos for comparison.

## Follow-up prompt

We are continuing development of il_teatrino, our Jackdaw/Bevy cinematic character extension.

## Scope

FOCUS EXCLUSIVELY ON IL_TEATRINO.

Working directory:
input/jackdaw-explore/il-teatrino/

Demo project:
input/jackdaw-explore/demo-project/

Ragatta is a reference implementation. Do not modify its source code.

Preserve concurrent work, existing functionality, converted assets and previous visual evidence.

## Current baseline

We have implemented, built, signed and installed il_teatrino 0.6.0.

The facial animation results look promising. However, the two-handed gripping demonstration is visually incorrect and requires substantial improvement.

Read first:

- README.md
- docs/SILENT_ACTING.md
- docs/ROCKETBOX.md
- docs/ROCKETBOX_PIPELINE.md
- docs/CANONICAL_SKELETON_V1.md
- tracker/BOARD.md
- tracker/FEATURES.md
- tracker/TASKS.md
- ../matrix-lab/README.md

Inspect the current implementation, especially:

- src/performance.rs
- src/hands.rs
- src/constraints.rs
- src/humanoid.rs
- src/canonical.rs
- src/rig.rs
- tools/canonicalize/rocketbox_profile.py
- src/stage.rs
- src/detail.rs
- src/lib.rs
- tools/experiments/silent_lab.py
- tools/verification/silent_verify.py

Review the existing rendered evidence under:

../demo-project/renders/rocketbox/silent/

Pay particular attention to:

- hold_baton.mp4
- hold_phone.mp4
- acting_wave.mp4
- acting_walk.mp4
- acting_cmu.mp4

Extract and visually inspect representative frames before making changes.

## Existing capabilities

The two Rocketbox Adult 01 characters already support:

- 52 ARKit facial channels.
- 15 Oculus visemes.
- 20 emotional expression presets.
- Extended 175-shape facial rigs.
- Independent eye articulation.
- Procedural blinking and gaze.
- Silent mouth animation.
- Thirty independently weighted finger joints.
- Wrist controls and gesture tracks.
- Preliminary two-handed gripping.
- Serializable performance timelines.
- MCP operators.
- Rocketbox and CMU body animation.
- Live Jackdaw capture.

The previous release passed 15 Rust tests and five Python tests.

Preserve these capabilities and improve their quality.

## Objective

Make il_teatrino capable of directing believable digital actors with anatomically convincing hands, reliable physical interaction, expressive facial animation and accessible cinematic authoring controls.

Prioritize visible animation quality, anatomical correctness, deterministic behavior and artistic control.

## Milestone 1 — Diagnose the existing gripping implementation

The current two-handed baton grip is unacceptable visually.

Inspect the actual character geometry, skeleton, bind poses, skin weights and rendered frames.

Determine why the hands appear incorrectly positioned or rotated.

Investigate:

- Wrist orientation.
- Forearm twisting.
- Elbow positioning.
- Shoulder alignment.
- Palm orientation.
- Thumb opposition.
- Finger curling direction.
- Finger-to-prop penetration.
- Floating fingers.
- Incorrect grip spacing.
- Coordinate system conversions.
- Left/right mirroring.
- Imported animation conflicts.
- Incorrect assumptions about joint axes.
- Differences between character proportions.

Inspect both the female and male adult rigs.

The current implementation uses approximate palm offsets and finger curling derived from handle dimensions. Replace inaccurate assumptions with measured anatomical information.

Generate diagnostic renders showing joint positions, local axes, grip anchors and contact surfaces.

Preserve before-and-after comparisons.

## Milestone 2 — Anatomically aware hand rig

Develop a reusable hand rig profile.

Discover and measure:

- Wrist position.
- Palm center.
- Palm normal.
- Palm width and length.
- Knuckle positions.
- Individual finger lengths.
- Fingertip positions.
- Thumb base orientation.
- Joint-local flexion axes.
- Abduction and adduction axes.
- Anatomically plausible joint limits.

Use actual weighted mesh geometry where appropriate.

Support independent left and right hands.

Account for each character's proportions.

Avoid assuming identical Euler rotation axes across all joints.

Implement:

- Individual MCP, PIP and DIP finger articulation.
- Thumb opposition, flexion and abduction.
- Finger spreading.
- Natural finger resting curvature.
- Coordinated finger curling.
- Wrist flexion and extension.
- Radial and ulnar deviation.
- Forearm pronation and supination where supported.

Keep anatomical hand controls independent of Rocketbox-specific bone naming.

Preserve low-level manual bone overrides.

## Milestone 3 — Improve arm and wrist inverse kinematics

Replace or improve the current approximate arm solving where necessary.

Support:

- Anatomically plausible elbow bend planes.
- Configurable elbow pole targets.
- Shoulder-aware reaching.
- Wrist orientation constraints.
- Smooth distribution of forearm twist.
- Reachability limits.
- Stable behavior near singularities.
- Partial IK influence.
- Smooth blending with imported animations.
- Manual artistic corrections.

Prevent:

- Broken-looking wrists.
- Inverted elbows.
- Excessive arm twisting.
- Unnatural shoulder movement.
- Sudden joint flipping.
- Limb stretching.
- Accumulated deformation.

Preserve deterministic evaluation during forward playback, reverse scrubbing and random frame seeking.

## Milestone 4 — Physical gripping and contact solving

Build a contact-aware grasping system.

Support authored grip points and geometric contact proxies:

- Boxes.
- Cylinders.
- Capsules.
- Spheres.
- Compound shapes where useful.

Use measured palm and finger anatomy.

Implement a grasping sequence:

1. Approach the object.
2. Orient the palm.
3. Position the wrist.
4. Prepare the fingers.
5. Establish thumb opposition.
6. Close individual fingers toward contact.
7. Stabilize the grasp.
8. Maintain contact during motion.
9. Open the fingers.
10. Release and retract.

Finger articulation must respond to the actual object dimensions.

Implement collision-aware finger closing using contact proxies or measured surface distances.

Avoid simply applying a predetermined fist pose.

Measure:

- Fingertip contact distances.
- Finger segment penetration.
- Palm-to-object distance.
- Wrist orientation error.
- Grip anchor residuals.
- Contact stability over time.
- Unreachable target residuals.

Expose these measurements through diagnostic operators and reports.

Use meaningful tolerances based on the actual model scale and geometry. Document any remaining errors.

## Milestone 5 — One-handed and two-handed interaction

Implement reliable support for:

- Left-handed grips.
- Right-handed grips.
- Two-handed grips.
- Primary and secondary hand assignment.
- Independent grip strength.
- Different grip points on the same object.
- Hand-driven props.
- World-driven props.
- Picking up objects.
- Holding objects.
- Repositioning objects.
- Releasing objects.
- Passing an object between hands.

Prevent circular dependencies between hand IK and prop transforms.

Maintain stable object orientation when both hands are engaged.

Handle differences in arm reach and grip spacing naturally.

Support deterministic attachment and release events during timeline seeking.

Use the existing baton and phone, and create simple original test props where useful:

- Drinking cup.
- Bottle.
- Pen or pencil.
- Rectangular book.
- Cylindrical handle.

At minimum demonstrate:

- Holding a baton with both hands.
- Holding a baton with one hand.
- Holding a phone naturally.
- Looking at a phone while holding it.
- Holding a cup.
- Holding a pen using precision grip.
- Picking up and releasing an object.

Use both adult characters.

General-purpose rigid-body simulation and arbitrary mesh grasp inference are outside the current scope.

## Milestone 6 — Natural hand gestures

Improve the existing gesture library.

Include:

- Relaxed hand.
- Open palm.
- Fist.
- Pointing.
- Pinching.
- Thumbs up.
- Victory sign.
- Conversational emphasis.
- Presenting an object.
- Cylindrical grip.
- Precision grip.
- Phone grip.
- Writing grip.

Calibrate every gesture visually on both hands and both actors.

Support:

- Continuous intensity.
- Gesture blending.
- Individual finger corrections.
- Mirroring.
- Smooth transitions.
- Keyframed gesture timing.
- Natural variation.
- Explicit procedural disable controls.

Verify that body animation and finger animation work simultaneously.

## Milestone 7 — Facial performance refinement

Preserve the current facial system and improve the remaining unfinished areas.

Complete:

- Reusable facial rig profile discovery.
- Shared immutable mappings.
- Detailed capability inspection.
- Missing-channel diagnostics.
- Named regional facial resets.
- Expression blending and manual correction separation.
- Comprehensive alias handling across ARKit, FACS, SRanipal and Headbox.
- Prevention of duplicate activation across equivalent channels.
- Calibration of extended facial shape intensities.
- Jaw and tongue conflict resolution.
- Natural lip closure.
- Improved mouth transitions.
- Expression-aware viseme mixing.

Inspect existing visual results for:

- Floating teeth.
- Lip penetration.
- Excessive jaw opening.
- Incorrect tongue positioning.
- Mouth asymmetry.
- Eyelid clipping.
- Detached eyelashes.
- Unwanted hair deformation.

Keep the existing silent viseme timeline ready for future audio processing.

Do not implement audio recognition or playback yet.

## Milestone 8 — Eye and head coordination

Complete natural gaze behavior.

Support:

- Independent left and right eyes.
- Looking at another actor's eyes.
- Looking at a held object.
- Looking toward a world-space target.
- Camera-directed gaze.
- Configurable eye rotation limits.
- Eye convergence.
- Coordinated neck and head movement.
- Eye movement preceding head movement.
- Natural attention shifts.
- Seeded saccades.
- Asymmetric blinking.
- Winking.
- Manual overrides.

Prevent excessive convergence and unnatural eye rotation.

Avoid double application of eye bones and eye-look morph targets.

Ensure gaze remains stable when the actor or target moves.

Demonstrate an actor picking up a phone, looking at it, reacting emotionally and looking back at another actor.

## Milestone 9 — Complete editor integration

The current editor exposes only a limited set of performance buttons.

Build a proper cinematic authoring interface inside the existing Jackdaw extension.

Organize it into collapsible sections:

### Face

- Expression presets.
- Expression intensity.
- Eyebrows.
- Eyes.
- Cheeks.
- Nose.
- Jaw.
- Mouth.
- Tongue.
- Extended facial channels.
- Reset controls.

### Eyes and gaze

- Gaze target picker.
- Individual eye controls.
- Head influence.
- Eye limits.
- Blink controls.
- Procedural behavior settings.

### Hands

- Left/right selection.
- Gesture presets.
- Wrist rotation.
- Individual finger sliders.
- Thumb opposition.
- Finger spread.
- Gesture intensity.
- Reset controls.

### Grips

- Prop selection.
- Grip point selection.
- Primary and secondary hands.
- Grip type.
- Grip strength.
- Contact offsets.
- IK influence.
- Elbow targets.
- Contact diagnostics.
- Attach and release controls.

### Performance timeline

- Current frame.
- Keyframe creation.
- Keyframe deletion.
- Keyframe modification.
- Interpolation controls.
- Performance copying.
- Viseme sequence editing.
- Playback and scrubbing.
- Reset operations.

Provide real sliders, numeric controls, dropdowns and selection widgets where supported by the installed Jackdaw SDK.

Avoid requiring users to manually edit complex JSON for routine operations.

Inspect the actual SDK and existing editor widgets before deciding how to implement each control.

Provide close-up previews for faces and hands where practical.

## Milestone 10 — MCP, serialization and reliability

Expose equivalent MCP operations for all important authoring functionality.

Follow the existing il_teatrino operator conventions.

Complete:

- Facial inspection.
- Hand inspection.
- Grip profile inspection.
- Contact diagnostics.
- Regional resets.
- Expression blending.
- Gesture selection.
- Individual finger articulation.
- Grip assignment.
- Grip release.
- Gaze target assignment.
- Timeline editing.
- Performance import/export and copying.

Ensure all authored edits are:

- Undoable.
- Redoable.
- Serializable.
- Compatible with existing scenes.
- Independent between actors.
- Stable after asset reload.
- Stable across LOD changes.
- Deterministic during rendering.

Verify actual save, close, reopen and replay behavior.

The previous release checked saved BSN text but did not establish complete cold-reopen parity. Complete that verification.

## Milestone 11 — Integrated cinematic demonstrations

Create example scenes that combine body language, facial acting, eye contact, hand gestures and physical interaction.

Include at least:

1. Actor looking at another actor, smiling and waving.
2. Actor walking while performing a conversational hand gesture.
3. Actor picking up a phone and reading it.
4. Actor reacting emotionally while holding a phone.
5. Actor holding a baton correctly with both hands.
6. Actor holding a cup and bringing it toward the mouth.
7. Actor sitting and holding a pen.
8. Two actors interacting through eye contact and gestures.
9. Silent speaking animation with emotional expressions and independent gaze.
10. Actor releasing an object and returning to a relaxed pose.

Use existing Rocketbox and CMU animation clips where appropriate.

Maintain natural transitions and avoid poses that only look correct from one camera angle.

## Validation and visual evidence

Generate actual rendered evidence using the isolated Jackdaw/Bevy environment.

Required evidence:

- Before-and-after gripping comparisons.
- Left and right hand anatomy sheets.
- Individual finger articulation sheets.
- Gesture comparison sheets.
- Thumb opposition demonstrations.
- One-handed and two-handed gripping.
- Palm-side, back-side and lateral hand close-ups.
- Contact diagnostics.
- Wrist and elbow behavior.
- Facial expression refinements.
- Extended facial controls.
- Eye and head coordination.
- Integrated cinematic demonstrations.
- Deterministic timeline replay.
- Editor controls and MCP verification.

Produce PNG comparison sheets and silent MP4 demonstrations.

Use adequate camera framing so hands, fingers and props are fully visible.

Inspect renders at full resolution.

Do not consider a grip successful simply because the wrist reaches the target. The palm, thumb, fingers, wrist, elbow and prop must form a visually believable interaction.

Clearly distinguish:

- Standalone geometry tests.
- Mathematical IK verification.
- Offline previews.
- Actual Jackdaw editor captures.
- Visually inspected results.

Do not fabricate verification or measurement claims.

## Explicitly deferred work

Do not spend time on:

- Crowd optimization.
- Crowd benchmarks.
- Background-character evaluation frequency.
- Large-population memory optimization.
- Audio playback.
- Audio analysis.
- Speech recognition.
- Forced alignment.
- Text-to-speech.
- Cloud services.
- New character acquisition.
- Unrelated rendering changes.
- Ragatta modifications.

Maintain reasonable implementation efficiency and existing LOD compatibility without expanding into a performance optimization project.

## Engineering requirements

- Follow the existing Rust, Bevy and Jackdaw architecture.
- Inspect the installed SDK before implementation.
- Keep generic rig logic separate from Rocketbox mappings.
- Reuse existing pose, constraint, socket, timeline and operator infrastructure.
- Preserve mannequin and custom character functionality.
- Preserve existing scene compatibility.
- Avoid unrelated rewrites.
- Preserve concurrent work.
- Preserve licenses and attribution.
- Add meaningful automated tests.
- Document limitations honestly.
- Update il_teatrino's own tracker.
- Build, sign, verify and install the updated extension.

Target version 0.7.0, subject to concurrent development.

## Execution order

1. Audit the current implementation and visual evidence.
2. Diagnose the existing two-handed grip failure.
3. Update the milestone tracker.
4. Implement anatomically correct hand controls.
5. Improve arm IK and physical contact.
6. Validate gripping through actual rendered close-ups.
7. Complete the remaining facial and gaze functionality.
8. Complete editor and MCP integration.
9. Verify serialization, undo, redo and deterministic replay.
10. Produce integrated cinematic demonstrations.
11. Build, sign, install and verify the extension.
12. Document results and remaining limitations.

Do not stop after producing an analysis or implementation plan.

Proceed incrementally through implementation, builds, testing, rendering, visual inspection and corrections.

If a rendered result is visibly incorrect, investigate and iterate before marking its milestone complete.

Our goal is believable digital acting with precise artistic control. The most important acceptance criterion for this release is the quality of the actual rendered interaction between characters, their hands and the objects they manipulate.
