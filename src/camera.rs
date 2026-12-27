//! Optical camera lens, roll, follow, and deterministic shake evaluation.
//!
//! Computes vertical FOV from `focal_length_mm` and `sensor_height_mm` using
//! `il_teatrino_core::CameraDef::vertical_fov_rad()` and delegates follow/shake
//! timing to `il_teatrino_core::state_at` so editor preview matches core output.

use super::*;
use il_teatrino_core::beat::{CutBeat, KnownBeat};
use il_teatrino_core::{AppState, CameraDef, CutAnchor, CutDef, Placement, SceneDoc, Transform3D};
use std::collections::BTreeMap;

/// Optional optical lens & camera motion settings attached to an [`IlTeatrinoCut`] entity.
#[derive(Component, Reflect, Clone, Debug, PartialEq)]
#[reflect(Component, Default)]
pub struct IlTeatrinoLens {
    /// Focal length in millimetres at the start anchor (`<= 0` falls back to `IlTeatrinoCut::start_fov`).
    pub start_focal_length_mm: f32,
    pub end_focal_length_mm: f32,
    /// Sensor height in millimetres (full-frame default: 24.0 mm).
    pub start_sensor_height_mm: f32,
    pub end_sensor_height_mm: f32,
    /// Camera roll in degrees around the viewing axis.
    pub start_roll_deg: f32,
    pub end_roll_deg: f32,
    /// Optional entity name to follow in world space.
    pub follow_entity: String,
    pub follow_offset: Vec3,
    pub follow_look_offset: Vec3,
    /// Optional separate entity name to look at while following.
    pub follow_look_entity: String,
    /// Deterministic handheld shake parameters (seed comes from `seed`).
    pub shake_amplitude_m: f32,
    pub shake_roll_deg: f32,
    pub shake_frequency_hz: f32,
    pub seed: u64,
}

impl Default for IlTeatrinoLens {
    fn default() -> Self {
        Self {
            start_focal_length_mm: 50.0,
            end_focal_length_mm: 50.0,
            start_sensor_height_mm: 24.0,
            end_sensor_height_mm: 24.0,
            start_roll_deg: 0.0,
            end_roll_deg: 0.0,
            follow_entity: String::new(),
            follow_offset: Vec3::new(0.0, 1.6, 4.0),
            follow_look_offset: Vec3::new(0.0, 1.2, 0.0),
            follow_look_entity: String::new(),
            shake_amplitude_m: 0.0,
            shake_roll_deg: 0.0,
            shake_frequency_hz: 2.0,
            seed: 0,
        }
    }
}

impl IlTeatrinoLens {
    /// The lens that shows the start and the end of a cut as it is without one. A new lens has 50 mm, whatever the cut shows.
    pub fn of_cut(cut: &IlTeatrinoCut) -> Self {
        let new = Self::default();
        // The angles that are drawn. The other conversion stops at 175 degrees, and a cut does not.
        let focal = |angle: f32, height: f32| height / (2. * (angle.min(179.9).to_radians() * 0.5).tan());
        Self {
            start_focal_length_mm: focal(cut.sample(0.).2, new.start_sensor_height_mm),
            end_focal_length_mm: focal(cut.sample(1.).2, new.end_sensor_height_mm),
            ..new
        }
    }
}

/// Result of evaluating a cut camera at a normalized time `t` or zero-based frame.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraSample {
    pub eye: Vec3,
    pub target: Vec3,
    pub fov_deg: f32,
    pub roll_deg: f32,
    pub focal_length_mm: Option<f32>,
    pub sensor_height_mm: Option<f32>,
}

impl CameraSample {
    pub fn to_transform(&self) -> Transform {
        let base = Transform::from_translation(self.eye).looking_at(self.target, Vec3::Y);
        if self.roll_deg.abs() > 1e-5 {
            let forward = (self.target - self.eye).try_normalize().unwrap_or(Vec3::NEG_Z);
            Transform::from_translation(self.eye).with_rotation(Quat::from_axis_angle(forward, self.roll_deg.to_radians()) * base.rotation)
        } else {
            base
        }
    }
}

/// Convert vertical FOV in degrees to an equivalent focal length (mm) for a given sensor height (mm).
pub fn focal_from_fov_deg(fov_deg: f32, sensor_height_mm: f32) -> f32 {
    let half = fov_deg.clamp(1.0, 175.0).to_radians() * 0.5;
    sensor_height_mm / (2.0 * half.tan())
}

/// Sample an [`IlTeatrinoCut`] with optional [`IlTeatrinoLens`] through `il_teatrino_core::state_at`.
pub fn sample_cut_camera(cut: &IlTeatrinoCut, lens: Option<&IlTeatrinoLens>, t: f32, follow_pos: Option<(Vec3, Option<Vec3>)>) -> CameraSample {
    let t = t.clamp(0.0, 1.0);
    let Some(lens) = lens else {
        let (eye, target, fov_deg) = cut.sample(t);
        return CameraSample { eye, target, fov_deg, roll_deg: 0.0, focal_length_mm: None, sensor_height_mm: None };
    };
    let frames = cut.duration_frames.max(2);
    let frame = (t * (frames - 1) as f32).round() as u32;
    let start_sh = if lens.start_sensor_height_mm > 0.0 { lens.start_sensor_height_mm } else { 24.0 };
    let end_sh = if lens.end_sensor_height_mm > 0.0 { lens.end_sensor_height_mm } else { start_sh };
    let start_fl = if lens.start_focal_length_mm > 0.0 {
        lens.start_focal_length_mm
    } else {
        focal_from_fov_deg(if cut.start_fov > 1.0 { cut.start_fov } else { 45.0 }, start_sh)
    };
    let end_fl = if lens.end_focal_length_mm > 0.0 { lens.end_focal_length_mm } else { start_fl };
    let start_cam = CameraDef {
        id: "start".into(),
        name: cut.name.clone(),
        pos: cut.start_eye.to_array(),
        target: cut.start_target.to_array(),
        roll_deg: lens.start_roll_deg,
        focal_length_mm: start_fl,
        sensor_height_mm: start_sh,
    };
    let end_cam = CameraDef {
        id: "end".into(),
        name: cut.name.clone(),
        pos: cut.end_eye.to_array(),
        target: cut.end_target.to_array(),
        roll_deg: lens.end_roll_deg,
        focal_length_mm: end_fl,
        sensor_height_mm: end_sh,
    };

    let mut placements = BTreeMap::new();
    let mut beats = Vec::new();
    if !lens.follow_entity.is_empty()
        && let Some((pos, look_pos)) = follow_pos
    {
        placements.insert(
            "follow_target".into(),
            Placement {
                id: "follow_target".into(),
                asset_id: "builtin:box".into(),
                character_id: None,
                name: lens.follow_entity.clone(),
                transform: Transform3D { pos: pos.to_array(), rot: [0.0; 3], scale: [1.0; 3] },
                pose_or_anim: None,
                anim_time_sec: None,
                visible: true,
                material_overrides: BTreeMap::new(),
                assembly_choices: BTreeMap::new(),
                morph_weights: BTreeMap::new(),
                active_tags: vec![],
                group: None,
                pose_variation: None,
                sockets: vec![],
                look_at: None,
                aim_at: None,
                contacts: vec![],
            },
        );
        let look_id = look_pos.map(|lp| {
            placements.insert(
                "follow_look".into(),
                Placement {
                    id: "follow_look".into(),
                    asset_id: "builtin:box".into(),
                    character_id: None,
                    name: lens.follow_look_entity.clone(),
                    transform: Transform3D { pos: lp.to_array(), rot: [0.0; 3], scale: [1.0; 3] },
                    pose_or_anim: None,
                    anim_time_sec: None,
                    visible: true,
                    material_overrides: BTreeMap::new(),
                    assembly_choices: BTreeMap::new(),
                    morph_weights: BTreeMap::new(),
                    active_tags: vec![],
                    group: None,
                    pose_variation: None,
                    sockets: vec![],
                    look_at: None,
                    aim_at: None,
                    contacts: vec![],
                },
            );
            "follow_look".to_string()
        });
        beats.push(CutBeat::Known(KnownBeat::CameraFollow {
            id: "lens_follow".into(),
            start_frame: 0,
            end_frame: frames - 1,
            placement_id: "follow_target".into(),
            offset_m: lens.follow_offset.to_array(),
            look_offset_m: lens.follow_look_offset.to_array(),
            look_at_placement_id: look_id,
            extra: Default::default(),
        }));
    }
    if (lens.shake_amplitude_m > 0.0 || lens.shake_roll_deg > 0.0) && lens.shake_frequency_hz > 0.0 {
        beats.push(CutBeat::Known(KnownBeat::CameraShake {
            id: "lens_shake".into(),
            start_frame: 0,
            end_frame: frames - 1,
            amplitude_m: lens.shake_amplitude_m.max(0.0),
            amplitude_roll_deg: lens.shake_roll_deg.max(0.0),
            frequency_hz: lens.shake_frequency_hz,
            extra: Default::default(),
        }));
    }

    let scene = SceneDoc {
        comment: None,
        schema_version: il_teatrino_core::SCHEMA_VERSION,
        character_overrides: BTreeMap::new(),
        id: "active".into(),
        name: "active".into(),
        fps: 24,
        render_width: 960,
        render_height: 402,
        render_pass: Default::default(),
        placements,
        groups: BTreeMap::new(),
        lights: BTreeMap::new(),
        cuts: vec![CutDef {
            id: cut.name.clone(),
            order: 0,
            name: cut.name.clone(),
            duration_frames: frames,
            deterministic_seed: lens.seed,
            start: CutAnchor { camera: start_cam, placements: BTreeMap::new(), lights: BTreeMap::new() },
            end: CutAnchor { camera: end_cam, placements: BTreeMap::new(), lights: BTreeMap::new() },
            beats,
        }],
        actions: BTreeMap::new(),
        pose_overrides: BTreeMap::new(),
        assembly_overrides: BTreeMap::new(),
        canonical_poses: BTreeMap::new(),
        canonical_clips: BTreeMap::new(),
        license_allowlist: None,
        selected_cut_id: Some(cut.name.clone()),
    };
    let mut state = AppState { active_scene_id: Some("active".into()), ..Default::default() };
    state.scenes.insert("active".into(), scene);
    // Use exact `t` when no shake/follow frame discretization is required so arbitrary t matches linearly.
    let cam = if beats_active_or_exact(lens, frames, t) {
        il_teatrino_core::state_at(&state, &cut.name, frame).map(|s| s.active_camera).unwrap_or_else(|_| lerp_camera(&state, &cut.name, t))
    } else {
        lerp_camera(&state, &cut.name, t)
    };
    CameraSample {
        eye: Vec3::from_array(cam.pos),
        target: Vec3::from_array(cam.target),
        fov_deg: cam.vertical_fov_rad().to_degrees(),
        roll_deg: cam.roll_deg,
        focal_length_mm: Some(cam.focal_length_mm),
        sensor_height_mm: Some(cam.sensor_height_mm),
    }
}

fn beats_active_or_exact(lens: &IlTeatrinoLens, frames: u32, t: f32) -> bool {
    let has_beat = !lens.follow_entity.is_empty() || lens.shake_amplitude_m > 0.0 || lens.shake_roll_deg > 0.0;
    let exact_frame = ((t * (frames - 1) as f32).round() / (frames - 1) as f32 - t).abs() < 1e-5;
    has_beat || exact_frame
}

fn lerp_camera(state: &AppState, cut_name: &str, t: f32) -> CameraDef {
    let cut = &state.scenes["active"].cuts.iter().find(|c| c.id == cut_name).unwrap();
    let (a, b) = (&cut.start.camera, &cut.end.camera);
    let lerp = |x: f32, y: f32| x + (y - x) * t;
    let lerp3 = |x: [f32; 3], y: [f32; 3]| std::array::from_fn(|i| lerp(x[i], y[i]));
    CameraDef {
        id: a.id.clone(),
        name: a.name.clone(),
        pos: lerp3(a.pos, b.pos),
        target: lerp3(a.target, b.target),
        roll_deg: lerp(a.roll_deg, b.roll_deg),
        focal_length_mm: lerp(a.focal_length_mm, b.focal_length_mm),
        sensor_height_mm: lerp(a.sensor_height_mm, b.sensor_height_mm),
    }
}

/// Apply optical lens, roll, follow, and shake parameters to a cut entity.
#[operator(
    id = "il_teatrino.cut.set_lens",
    allows_undo = false,
    label = "Set Cut Lens",
    params(
        name(String, doc = "Cut name"),
        start_focal_mm(f64, doc = "Starting focal length in millimetres"),
        end_focal_mm(f64, doc = "Ending focal length in millimetres"),
        sensor_height_mm(f64, doc = "Sensor height in millimetres"),
        start_roll_deg(f64, doc = "Starting roll in degrees"),
        end_roll_deg(f64, doc = "Ending roll in degrees"),
        follow_entity(String, doc = "Name of the camera follow target"),
        shake_amplitude_m(f64, doc = "Shake amplitude in metres"),
        shake_roll_deg(f64, doc = "Shake roll in degrees"),
        shake_frequency_hz(f64, doc = "Shake frequency in Hz"),
        seed(i64, doc = "Deterministic seed")
    ),
    description = "Configure optical focal length, sensor height, roll, follow target, and deterministic shake on a cut."
)]
pub fn set_lens(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let entity = match wanted_cut(world, params.as_str("name")) {
        Ok(entity) => entity,
        Err(reason) => return refused(world, "lens", &reason),
    };
    let mut lens = world.get::<IlTeatrinoLens>(entity).cloned().unwrap_or_default();
    if let Some(v) = params.as_float("start_focal_mm") {
        lens.start_focal_length_mm = v as f32;
    }
    if let Some(v) = params.as_float("end_focal_mm") {
        lens.end_focal_length_mm = v as f32;
    }
    if let Some(v) = params.as_float("sensor_height_mm") {
        lens.start_sensor_height_mm = v as f32;
        lens.end_sensor_height_mm = v as f32;
    }
    if let Some(v) = params.as_float("start_roll_deg") {
        lens.start_roll_deg = v as f32;
    }
    if let Some(v) = params.as_float("end_roll_deg") {
        lens.end_roll_deg = v as f32;
    }
    if let Some(v) = params.as_str("follow_entity") {
        lens.follow_entity = v.to_owned();
    }
    if let Some(v) = params.as_float("shake_amplitude_m") {
        lens.shake_amplitude_m = v as f32;
    }
    if let Some(v) = params.as_float("shake_roll_deg") {
        lens.shake_roll_deg = v as f32;
    }
    if let Some(v) = params.as_float("shake_frequency_hz") {
        lens.shake_frequency_hz = v as f32;
    }
    if let Some(v) = params.as_int("seed") {
        lens.seed = v as u64;
    }
    if let Err(reason) = check_lens(&lens) {
        return refused(world, "lens", &reason);
    }
    set_component(world, entity, &lens)
}
pub fn check_lens(lens: &IlTeatrinoLens) -> Result<(), String> {
    let sizes = [lens.start_focal_length_mm, lens.end_focal_length_mm, lens.start_sensor_height_mm, lens.end_sensor_height_mm];
    sizes.iter().all(|v| *v > 0.).then_some(()).ok_or_else(|| "focal length and sensor height must be above 0".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optical_fov_matches_core_camera_def() {
        let cut = IlTeatrinoCut {
            name: "SHOT".into(),
            duration_frames: 25,
            start_eye: Vec3::new(0.0, 1.5, 5.0),
            start_target: Vec3::new(0.0, 1.0, 0.0),
            end_eye: Vec3::new(0.0, 1.5, 3.0),
            end_target: Vec3::new(0.0, 1.0, 0.0),
            ..default()
        };
        let lens = IlTeatrinoLens {
            start_focal_length_mm: 35.0,
            end_focal_length_mm: 85.0,
            start_sensor_height_mm: 24.0,
            end_sensor_height_mm: 24.0,
            start_roll_deg: -5.0,
            end_roll_deg: 10.0,
            ..default()
        };
        let mid = sample_cut_camera(&cut, Some(&lens), 0.5, None);
        let expected_cam = CameraDef { focal_length_mm: 60.0, sensor_height_mm: 24.0, ..default() };
        assert!((mid.fov_deg - expected_cam.vertical_fov_rad().to_degrees()).abs() < 1e-4);
        assert!((mid.roll_deg - 2.5).abs() < 1e-4);
        assert!((mid.eye - Vec3::new(0.0, 1.5, 4.0)).length() < 1e-5);
    }

    #[test]
    fn camera_follow_and_seeded_shake_are_deterministic() {
        let cut = IlTeatrinoCut {
            name: "ACT".into(),
            duration_frames: 30,
            start_eye: Vec3::ZERO,
            start_target: Vec3::NEG_Z,
            end_eye: Vec3::ZERO,
            end_target: Vec3::NEG_Z,
            ..default()
        };
        let lens = IlTeatrinoLens {
            follow_entity: "Hero".into(),
            follow_offset: Vec3::new(2.0, 1.5, 4.0),
            follow_look_offset: Vec3::new(0.0, 1.2, 0.0),
            shake_amplitude_m: 0.2,
            shake_roll_deg: 3.0,
            shake_frequency_hz: 4.0,
            seed: 42,
            ..default()
        };
        let a = sample_cut_camera(&cut, Some(&lens), 0.5, Some((Vec3::new(10.0, 0.0, -3.0), None)));
        let b = sample_cut_camera(&cut, Some(&lens), 0.5, Some((Vec3::new(10.0, 0.0, -3.0), None)));
        assert_eq!(a, b);
        assert!(a.eye.distance(Vec3::new(12.0, 1.5, 1.0)) <= 0.4);
        assert!(a.target.distance(Vec3::new(10.0, 1.2, -3.0)) <= 0.4);

        let mut different_seed = lens.clone();
        different_seed.seed = 43;
        let c = sample_cut_camera(&cut, Some(&different_seed), 0.5, Some((Vec3::new(10.0, 0.0, -3.0), None)));
        assert_ne!(a.eye, c.eye);
    }
}
