//! Absolute quaternion + hip-unit canonical pose and clip playback (T-007).
//!
//! Plays `il_teatrino_core::CanonicalPose` and `il_teatrino_core::CanonicalClip`
//! alongside legacy Euler `IlTeatrinoPose` deltas using `il_teatrino_core::RigProfile`
//! (or an identity T-pose profile derived from `CanonicalHumanoidActor.hip_height_m`).
//! Restores original joint transforms before the next animation pass so deltas never compound.

use super::*;
use il_teatrino_core::{CanonicalBone, CanonicalClip, CanonicalPose, RigProfile as CoreRigProfile};
use std::collections::BTreeMap;

/// Full core `RigProfile` cached on an entity when authored or synthesized.
#[derive(Component, Clone, Debug)]
pub struct CanonicalRigProfile(pub CoreRigProfile);

/// Active absolute-quaternion + hip-unit canonical playback state on a character root.
#[derive(Component, Clone, Debug, Default)]
pub struct CanonicalPlayback {
    pub pose: Option<CanonicalPose>,
    pub clip: Option<CanonicalClip>,
    pub time_sec: f32,
    pub hip_height_m: f32,
}

impl CanonicalPlayback {
    /// Sample the active pose (clip takes precedence when present).
    pub fn sample_pose(&self) -> Option<CanonicalPose> {
        if let Some(clip) = &self.clip { Some(clip.sample(self.time_sec)) } else { self.pose.clone() }
    }
}

/// Snapshot of local transform prior to canonical playback application.
#[derive(Component, Copy, Clone, Debug)]
pub struct BeforeCanonicalPlayback(pub Transform);

/// Build an identity T-pose `CoreRigProfile` for `il_teatrino_humanoid_v1` rigs from cached `RigBindings`.
pub fn identity_core_profile(rig: &humanoid::RigBindings, hip_height_m: f32) -> CoreRigProfile {
    let mut bones = BTreeMap::new();
    let mut missing_core_bones = Vec::new();
    for bone in CanonicalBone::CORE_BONES {
        let name = bone.crosswalk_name();
        if rig.bones.contains_key(name) {
            bones.insert(
                bone,
                il_teatrino_core::BoneProfile {
                    node_name: name.to_owned(),
                    node_index: 0,
                    rest_world_rot: [0.0, 0.0, 0.0, 1.0],
                    corrected_rest_frame: [0.0, 0.0, 0.0, 1.0],
                    corrected_parent_frame: [0.0, 0.0, 0.0, 1.0],
                    tpose_correction_world: [0.0, 0.0, 0.0, 1.0],
                    length_m: 1.0,
                    rest_direction_local: bone.canonical_direction().to_array(),
                    terminal_direction_local: None,
                    parent_translation_basis: None,
                },
            );
        } else {
            missing_core_bones.push(bone);
        }
    }
    CoreRigProfile {
        version: 1,
        model_to_canonical_rot: [0.0, 0.0, 0.0, 1.0],
        hip_height_m: if hip_height_m.is_finite() && hip_height_m > 0.0 { hip_height_m } else { 0.92 },
        head_size_m: 0.22,
        sole_offset_l_m: 0.0,
        sole_offset_r_m: 0.0,
        missing_core_bones,
        bones,
    }
}

/// Restore transforms saved by [`apply`] before the next animation pass.
pub fn restore(mut commands: Commands, mut bones: Query<(Entity, &mut Transform, &BeforeCanonicalPlayback)>) {
    for (entity, mut tf, saved) in &mut bones {
        *tf = saved.0;
        commands.entity(entity).remove::<BeforeCanonicalPlayback>();
    }
}

/// Apply absolute canonical quaternion rotations and hip-unit root translation.
#[allow(clippy::type_complexity)]
pub fn apply(
    mut commands: Commands,
    actors: Query<
        (&CanonicalPlayback, &humanoid::RigBindings, Option<&CanonicalHumanoidActor>, Option<&CanonicalRigProfile>, Option<&Shown<IlTeatrinoTrack>>),
        Without<stage::suspend::Suspended>,
    >,
    state: Res<ActiveCutState>,
    mut bones: Query<&mut Transform>,
) {
    for (playback, rig, actor, explicit_profile, track) in &actors {
        if track.is_some_and(|t| Some(t.cut.as_str()) != state.cut_name.as_deref()) {
            continue;
        }
        let Some(pose) = playback.sample_pose() else { continue };
        let hip_h = if playback.hip_height_m > 0.0 { playback.hip_height_m } else { actor.map_or(0.92, |a| a.hip_height_m) };
        let owned_profile;
        let profile = if let Some(p) = explicit_profile {
            &p.0
        } else {
            owned_profile = identity_core_profile(rig, hip_h);
            &owned_profile
        };

        // Apply canonical quaternion rotations via RigProfile.
        for (&bone, &q_arr) in &pose.rotations {
            let Some(bp) = profile.bones.get(&bone) else { continue };
            let Some(&entity) = rig.bones.get(&bp.node_name) else { continue };
            let q_canon = Quat::from_array(q_arr).normalize();
            let Some(q_raw) = profile.to_raw_local_rotation(bone, q_canon) else { continue };
            if let Ok(mut tf) = bones.get_mut(entity) {
                commands.entity(entity).insert(BeforeCanonicalPlayback(*tf));
                tf.rotation = q_raw;
            }
        }

        // Apply hip-unit root translation to pelvis when non-zero.
        if pose.root_translation_hip_units != [0.0; 3]
            && let Some(pelvis_bp) = profile.bones.get(&CanonicalBone::Pelvis)
            && let Some(&pelvis_entity) = rig.bones.get(&pelvis_bp.node_name)
            && let Some(delta_parent) = profile.root_translation_in_parent(pose.root_translation_hip_units)
            && let Ok(mut tf) = bones.get_mut(pelvis_entity)
        {
            commands.entity(pelvis_entity).insert_if_new(BeforeCanonicalPlayback(*tf));
            tf.translation += delta_parent;
        }
    }
}

/// Apply a canonical pose JSON (supports both native `CanonicalPose` and S-013 Euler JSON).
#[operator(
    id = "il_teatrino.canonical.apply_pose_json",
    allows_undo = false,
    label = "Apply Canonical Pose JSON",
    params(entity(String, doc = "Target name. Omit to use selection."), json(String, doc = "JSON document as a string")),
    description = "Apply an absolute-quaternion + hip-unit CanonicalPose JSON or S-013 Euler pose JSON."
)]
#[allow(clippy::type_complexity)]
pub fn apply_pose_json(
    In(params): In<OperatorParameters>,
    mut commands: Commands,
    actors: Query<(Entity, Option<&Name>, Has<Selected>, Option<&CanonicalHumanoidActor>), With<IlTeatrinoPose>>,
    exporting: Option<Res<capture::export::Exporting>>,
) -> OperatorResult {
    // The settings of a cut do not have this pose, so the export would not notice.
    if exporting.is_some_and(|e| e.running()) {
        return cannot(&mut commands, "canonical", capture::export::RUNNING);
    }
    let target = params.as_str("entity");
    let Some((entity, _, _, actor)) = actors.iter().find(|(_, n, sel, _)| target.map_or(*sel, |t| n.is_some_and(|n| n.as_str() == t))) else {
        return cannot(&mut commands, "canonical", NO_ACTOR);
    };
    let Some(raw) = params.as_str("json") else { return cannot(&mut commands, "canonical", "json is missing") };
    let val = match serde_json::from_str::<serde_json::Value>(raw) {
        Ok(val) => val,
        Err(e) => return cannot(&mut commands, "canonical", &format!("json cannot be read: {e}")),
    };
    let pose = if let Ok(p) = serde_json::from_value::<CanonicalPose>(val.clone()) {
        p
    } else if let Ok(p) = CanonicalPose::from_s013_json("inline", "Inline", &val) {
        p
    } else {
        return cannot(&mut commands, "canonical", "json is no canonical pose");
    };
    if let Err(e) = pose.validate() {
        return cannot(&mut commands, "canonical", &format!("the pose is not valid: {e}"));
    }
    let hip_height_m = actor.map_or(0.92, |a| a.hip_height_m);
    commands.entity(entity).insert(CanonicalPlayback { pose: Some(pose), clip: None, time_sec: 0.0, hip_height_m });
    OperatorResult::Finished
}

/// Load a `CanonicalClip` JSON onto a character for absolute-quaternion + hip-unit playback.
#[operator(
    id = "il_teatrino.canonical.play_clip",
    allows_undo = false,
    label = "Play Canonical Clip",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        json(String, doc = "JSON document as a string"),
        time_sec(f64, default = 0.0, doc = "Absolute clip time in seconds")
    ),
    description = "Load and sample a CanonicalClip JSON (shortest-path slerp + hip-unit root translation)."
)]
#[allow(clippy::type_complexity)]
pub fn play_clip(
    In(params): In<OperatorParameters>,
    mut commands: Commands,
    actors: Query<(Entity, Option<&Name>, Has<Selected>, Option<&CanonicalHumanoidActor>), With<IlTeatrinoPose>>,
    exporting: Option<Res<capture::export::Exporting>>,
) -> OperatorResult {
    // The settings of a cut do not have this pose, so the export would not notice.
    if exporting.is_some_and(|e| e.running()) {
        return cannot(&mut commands, "canonical", capture::export::RUNNING);
    }
    let target = params.as_str("entity");
    let Some((entity, _, _, actor)) = actors.iter().find(|(_, n, sel, _)| target.map_or(*sel, |t| n.is_some_and(|n| n.as_str() == t))) else {
        return cannot(&mut commands, "canonical", NO_ACTOR);
    };
    let Some(raw) = params.as_str("json") else { return cannot(&mut commands, "canonical", "json is missing") };
    let clip = match serde_json::from_str::<CanonicalClip>(raw) {
        Ok(clip) => clip,
        Err(e) => return cannot(&mut commands, "canonical", &format!("json is no canonical clip: {e}")),
    };
    if let Err(e) = clip.validate() {
        return cannot(&mut commands, "canonical", &format!("the clip is not valid: {e}"));
    }
    let time_sec = param_f32(&params, "time_sec", 0.0);
    let hip_height_m = actor.map_or(0.92, |a| a.hip_height_m);
    commands.entity(entity).insert(CanonicalPlayback { pose: None, clip: Some(clip), time_sec, hip_height_m });
    OperatorResult::Finished
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_quaternion_and_hip_unit_playback_restores_cleanly() {
        let mut app = App::new();
        app.init_resource::<ActiveCutState>();
        app.add_systems(PostUpdate, restore.before(bevy::app::AnimationSystems));
        app.add_systems(PostUpdate, apply.after(bevy::app::AnimationSystems).before(TransformSystems::Propagate));

        let pelvis = app.world_mut().spawn((Name::new("pelvis"), Transform::from_xyz(0.0, 0.92, 0.0))).id();
        let arm = app.world_mut().spawn((Name::new("upper_arm.L"), Transform::IDENTITY)).id();
        let mut rig = humanoid::RigBindings::default();
        rig.bones.insert("pelvis".into(), pelvis);
        rig.bones.insert("upper_arm.L".into(), arm);

        let q_target = Quat::from_rotation_z(-std::f32::consts::FRAC_PI_2);
        let clip = CanonicalClip {
            id: "reach".into(),
            label: "Reach".into(),
            duration_sec: 1.0,
            sample_times_sec: vec![0.0, 1.0],
            bone_tracks: [(CanonicalBone::LeftUpperArm, vec![Quat::IDENTITY.to_array(), q_target.to_array()])].into(),
            root_translation_hip_units: vec![[0.0, 0.0, 0.0], [0.0, 0.5, 1.0]],
            looping: false,
        };
        let root = app.world_mut().spawn((rig, CanonicalPlayback { pose: None, clip: Some(clip), time_sec: 0.5, hip_height_m: 1.0 })).id();

        app.update();
        let arm_rot = app.world().get::<Transform>(arm).unwrap().rotation;
        let expected_rot = Quat::IDENTITY.slerp(q_target, 0.5);
        assert!(arm_rot.abs_diff_eq(expected_rot, 1e-4));
        let pelvis_pos = app.world().get::<Transform>(pelvis).unwrap().translation;
        assert!((pelvis_pos - Vec3::new(0.0, 0.92 + 0.25, 0.5)).length() < 1e-4);

        // Second frame restores first so root translation never compounds.
        app.update();
        let pelvis_pos2 = app.world().get::<Transform>(pelvis).unwrap().translation;
        assert!((pelvis_pos2 - Vec3::new(0.0, 0.92 + 0.25, 0.5)).length() < 1e-4);

        // Clearing playback restores exact rest transform on next update.
        app.world_mut().entity_mut(root).remove::<CanonicalPlayback>();
        app.update();
        assert!((app.world().get::<Transform>(pelvis).unwrap().translation - Vec3::new(0.0, 0.92, 0.0)).length() < 1e-5);
        assert!(app.world().get::<Transform>(arm).unwrap().rotation.abs_diff_eq(Quat::IDENTITY, 1e-5));
    }

    #[test]
    fn rig_profile_retargeting_conjugates_non_identity_rest_frames() {
        let mut app = App::new();
        app.init_resource::<ActiveCutState>();
        app.add_systems(PostUpdate, apply);

        let rest_r = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
        let bone_entity = app.world_mut().spawn((Name::new("Bone_Arm_L"), Transform::IDENTITY)).id();
        let mut rig = humanoid::RigBindings::default();
        rig.bones.insert("Bone_Arm_L".into(), bone_entity);

        let mut profile = identity_core_profile(&rig, 1.0);
        profile.bones.insert(
            CanonicalBone::LeftUpperArm,
            il_teatrino_core::BoneProfile {
                node_name: "Bone_Arm_L".into(),
                node_index: 0,
                rest_world_rot: rest_r.to_array(),
                corrected_rest_frame: rest_r.to_array(),
                corrected_parent_frame: rest_r.to_array(),
                tpose_correction_world: Quat::IDENTITY.to_array(),
                length_m: 0.3,
                rest_direction_local: [0.0, 1.0, 0.0],
                terminal_direction_local: None,
                parent_translation_basis: None,
            },
        );
        profile.missing_core_bones.retain(|b| *b != CanonicalBone::LeftUpperArm);

        let q_canon = Quat::from_rotation_x(0.4);
        let pose = CanonicalPose {
            id: "test".into(),
            label: "Test".into(),
            rotations: [(CanonicalBone::LeftUpperArm, q_canon.to_array())].into(),
            root_translation_hip_units: [0.0; 3],
        };
        app.world_mut().spawn((
            rig,
            CanonicalRigProfile(profile.clone()),
            CanonicalPlayback { pose: Some(pose), clip: None, time_sec: 0.0, hip_height_m: 1.0 },
        ));
        app.update();

        let expected = profile.to_raw_local_rotation(CanonicalBone::LeftUpperArm, q_canon).unwrap();
        assert!(app.world().get::<Transform>(bone_entity).unwrap().rotation.abs_diff_eq(expected, 1e-5));
    }
}
