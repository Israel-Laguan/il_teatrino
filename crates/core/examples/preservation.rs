//! Print small, asset-free observations of the original solvers.
use glam::{Quat, Vec3};
use il_teatrino_core::{BoneProfile, CanonicalBone, CanonicalClip, RigProfile};
use il_teatrino_core::{Gesture, HandProfile, Hold, gaze, solve_two_bone_ik};
use serde_json::json;
fn main() {
    let h = Hold { hand: 0, start: 10., end: 20., approach: 5., release: 5., strength: 1. };
    let lifts = [0., 7.5, 10., 15., 20., 22.5, 30.].map(|f| json!({"frame":f,"lift":h.lift(f),"reach":h.phase(f).reach}));
    let palms = [None, Some(0.036), Some(0.2)].map(|d| json!({"depth_m":d,"palm_m":HandProfile::measure(false,[None;5]).with_palm(d).palm.to_array()}));
    let (a, b, c, d) = solve_two_bone_ik(Vec3::ZERO, Vec3::X, Vec3::X * 2., Vec3::Y * 4., Vec3::Z);
    let bones = CanonicalBone::CORE_BONES.map(|bone| (bone.crosswalk_name(), bone.vrm_name()));
    let bone = CanonicalBone::CORE_BONES[0];
    let identity = Quat::IDENTITY.to_array();
    let clip = CanonicalClip {
        id: "turn".into(),
        label: String::new(),
        duration_sec: 1.,
        sample_times_sec: vec![0., 1.],
        bone_tracks: [(bone, vec![identity, Quat::from_rotation_y(1.).to_array()])].into(),
        root_translation_hip_units: vec![[0.; 3], [1., 0., 0.]],
        looping: false,
    };
    clip.validate().unwrap();
    let pose = clip.sample(0.5);
    let binding = BoneProfile {
        node_name: "root".into(),
        node_index: 0,
        rest_world_rot: identity,
        corrected_rest_frame: Quat::from_rotation_x(0.2).to_array(),
        corrected_parent_frame: identity,
        tpose_correction_world: identity,
        length_m: 0.3,
        rest_direction_local: [0., 1., 0.],
        terminal_direction_local: None,
        parent_translation_basis: None,
    };
    let rig = RigProfile {
        version: 1,
        model_to_canonical_rot: identity,
        hip_height_m: 1.,
        head_size_m: 0.2,
        sole_offset_l_m: 0.,
        sole_offset_r_m: 0.,
        missing_core_bones: CanonicalBone::CORE_BONES[1..].to_vec(),
        bones: [(bone, binding)].into(),
    };
    let raw = rig.to_raw_local_rotation(bone, Quat::from_array(pose.rotations[&bone])).unwrap();
    let cases = json!({
        "source":"crates/core/src/{canonical,hand,gesture,gaze,hold,rig}.rs",
        "command":"cargo run --locked -q -p core --example preservation",
        "absolute_tolerance":0.00001,
        "units":"metres, frames, gaze radians (+Z forward), quaternion xyzw, gesture bends in native channel order",
        "right_hand_without_digits":palms,"left_hold_10_to_20_ramps_5_strength_1":lifts,
        "canonical":{"mapping":bones,"clip":clip,"partial_rig":rig,"sample_sec":0.5,"pose":pose,"raw_xyzw":raw.to_array()},
        "point":Gesture::Point.bends(),"fist":Gesture::Fist.bends(),
        "gaze_direction_1_1_1":gaze::angles(Vec3::ONE).to_array(),
        "ik_chain_origin_x_2x_target_4y_pole_z":[a.to_array(),b.to_array(),c,d]});
    println!("{}", serde_json::to_string_pretty(&cases).unwrap());
}
