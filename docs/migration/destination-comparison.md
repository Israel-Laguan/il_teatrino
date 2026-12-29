# Compare before transferring

[Issue #5](https://github.com/Israel-Laguan/scene-cli/issues/5) records the copy. The table compares Git blobs from commits, excluding worktree edits. Map crates/core to crates/ragatta-core. The 11 unchanged model files and 14 unchanged core files only establish source identity.

* The model crate retains the il_teatrino_model name. The old rig parser accepts unknown fields but drops palm_depth_m. The source adds Option<f32> with serde defaults. Absent depth may serialize as null. Do not confuse the tag RigProfile with the canonical RigProfile in core.
* The destination adds playback.rs, FaceBlend and PoseKey. In model.rs NamedPose adds play_once, speed, start_sec and keys with defaults. pose.rs validates key problems and scene-shared canonical clip references. Preserve these checks, playback re-exports and the renamed ragatta_core crate. Validate consumers constructing struct literals.
* gaze, gesture, grasp (including pose), hand, hold and shape were omitted. Destination studio/rig.rs already handles lookAt and rest gaze. Integrate these paths deliberately. Never replace the destination lib.rs, runtime or workspace dependency declarations wholesale.
* Keep the existing CLI, MCP, renderer, system monitoring and resource policies. Review #3 for pose/clip blending, #4 for standalone face tracks, #7 for imported model resolution and #9 for cubic interpolation. Neither source score layering nor canonical rebaking proves those destination issues solved. #2 concerns the scene format, #8 the fresh library and #12 upstream render fixes.

Path | Historical | Source | Destination | Result
---|---|---|---|---
crates/core/src/action.rs | abc96c704a | abc96c704a | abc96c704a | same
crates/core/src/assembly.rs | 83d1d64a2b | 83d1d64a2b | 83d1d64a2b | same
crates/core/src/beat.rs | cc80db5337 | cc80db5337 | cc80db5337 | same
crates/core/src/canonical.rs | 37936690ba | 37936690ba | 37936690ba | same
crates/core/src/character.rs | dad593824c | dad593824c | dad593824c | same
crates/core/src/diff.rs | b054c95871 | b054c95871 | b054c95871 | same
crates/core/src/gaze.rs | a4210e8d05 | a4210e8d05 | absent | omitted
crates/core/src/gesture.rs | 8da3b755f7 | 8da3b755f7 | absent | omitted
crates/core/src/grasp.rs | b133d1a880 | b133d1a880 | absent | omitted
crates/core/src/grasp/pose.rs | 3554e3ec63 | 3554e3ec63 | absent | omitted
crates/core/src/group.rs | 7577ec1388 | 7577ec1388 | 7577ec1388 | same
crates/core/src/hand.rs | 42535f45f4 | ef2e7f8dbc | absent | omitted
crates/core/src/history.rs | 16f39c4939 | 16f39c4939 | 16f39c4939 | same
crates/core/src/hold.rs | 6bb0a27256 | 6bb0a27256 | absent | omitted
crates/core/src/lib.rs | 6aa4691b30 | 6aa4691b30 | dd20426ab8 | changed
crates/core/src/lighting.rs | 6f2dc7838b | 6f2dc7838b | 6f2dc7838b | same
crates/core/src/model.rs | 4bd14cd1b9 | 4bd14cd1b9 | 07010f753b | changed
crates/core/src/particles.rs | 072556d3c2 | 072556d3c2 | 072556d3c2 | same
crates/core/src/policy.rs | a4960944bc | a4960944bc | a4960944bc | same
crates/core/src/pose.rs | 229cc5c80c | 229cc5c80c | 231713415c | changed
crates/core/src/rig.rs | 04c3de48a8 | 04c3de48a8 | 04c3de48a8 | same
crates/core/src/sequence.rs | 242b5c1913 | 242b5c1913 | 242b5c1913 | same
crates/core/src/shape.rs | 9f7185309d | 9f7185309d | absent | omitted
crates/core/src/status.rs | b386f00a80 | b386f00a80 | b386f00a80 | same
crates/model/src/capabilities.rs | df6592ecbb | df6592ecbb | df6592ecbb | same
crates/model/src/channels.rs | b8583d5768 | b8583d5768 | b8583d5768 | same
crates/model/src/face.rs | 5218738a3c | 5218738a3c | 5218738a3c | same
crates/model/src/image.rs | 24dd3b3f8b | 24dd3b3f8b | 24dd3b3f8b | same
crates/model/src/inventory.rs | 2b0fc41651 | 2b0fc41651 | 2b0fc41651 | same
crates/model/src/lib.rs | 8204b927a7 | 8204b927a7 | 8204b927a7 | same
crates/model/src/limits.rs | 040e8be025 | 040e8be025 | 040e8be025 | same
crates/model/src/report.rs | 580720b113 | 580720b113 | 580720b113 | same
crates/model/src/rig.rs | ae2397f350 | 2a308b9dd6 | ae2397f350 | changed
crates/model/src/shelf.rs | 8f8c5bc77e | 8f8c5bc77e | 8f8c5bc77e | same
crates/model/src/tag.rs | 14d7507461 | 14d7507461 | 14d7507461 | same
crates/model/src/uri.rs | 4a443b906d | 4a443b906d | 4a443b906d | same

The evaluate_cuts example changes only the import from il_teatrino_core to ragatta_core. It samples start, quarter, midpoint, three-quarter and end. Keep that example for checking segment splits. The source-only preservation example added in Phase 1 replayed successfully after the same crate rename. Its JSON output exactly matched the patched destination.

The destination retains model-side viseme recognition but does not contain a viseme match in its runtime source at the pinned commit. Check NamedPose::keyed_face and keyed_joints for overlapping channel and timing behavior. A textual match alone cannot establish playback support.

## Palm depth through the pipeline

The historical model reader and the pinned destination lack this field. Source commit 2a45a8e changed both crates/model/src/rig.rs and crates/core/src/hand.rs. The high-poly generator writes a positive depth in metres under rig when it has a palm sample. The model reader deserializes that nested object via RigProfile::from_tag. src/canonical/model.rs defaults the profile if parsing fails. The hand setup in src/hands.rs passes the optional value to HandProfile::with_palm. The similarly named canonical pose profile does not carry the measurement.

The [palm patch](patches/palm.patch) verifies both directions of serde conversion. An empty rig must parse, serialize its missing depth as an explicit JSON null, then parse again as None. A supplied 0.036 m must survive both conversions. Use Value::get to distinguish a missing key from null. The [acting patch](patches/acting.patch) carries the separate solver regression a_model_can_say_how_deep_its_palm_is for fallback, invalid values and measured hands. The destination still needs [runtime contact integration](issues/contact.md). Neither patch alone establishes a working grip.
