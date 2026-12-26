//! Bevy 0.20 camera post-processing presets and live/offscreen application for `il-teatrino`.

use super::*;
use bevy::camera::Hdr;
use bevy::post_process::{
    bloom::Bloom,
    dof::{DepthOfField, DepthOfFieldMode},
    effect_stack::{ChromaticAberration, Vignette},
    motion_blur::MotionBlur,
};

#[derive(Component, Reflect, Clone, Debug, PartialEq)]
#[reflect(Component, Default)]
pub struct IlTeatrinoPostProcess {
    pub enabled: bool,
    pub preset: String,
    pub dof_enabled: bool,
    /// Focal distance in meters (`<= 0.0` auto-focuses on the selected character or cut target).
    pub dof_focal_distance: f32,
    pub dof_aperture_f_stops: f32,
    pub bloom_enabled: bool,
    pub bloom_intensity: f32,
    pub vignette_enabled: bool,
    pub vignette_intensity: f32,
    pub vignette_smoothness: f32,
    pub chromatic_aberration: f32,
    pub motion_blur_shutter: f32,
}

impl Default for IlTeatrinoPostProcess {
    fn default() -> Self {
        Self {
            enabled: false,
            preset: "none".to_string(),
            dof_enabled: false,
            dof_focal_distance: 0.0,
            dof_aperture_f_stops: 2.8,
            bloom_enabled: false,
            bloom_intensity: 0.08,
            vignette_enabled: false,
            vignette_intensity: 0.28,
            vignette_smoothness: 0.6,
            chromatic_aberration: 0.0,
            motion_blur_shutter: 0.0,
        }
    }
}

#[derive(Resource, Default, Clone)]
pub struct ActivePostProcess(pub IlTeatrinoPostProcess);

pub fn post_process_preset(name: &str) -> Option<IlTeatrinoPostProcess> {
    match name {
        "none" | "off" => Some(IlTeatrinoPostProcess::default()),
        "studio_portrait" | "portrait" => Some(IlTeatrinoPostProcess {
            enabled: true,
            preset: "studio_portrait".to_string(),
            dof_enabled: true,
            dof_focal_distance: 0.0,
            dof_aperture_f_stops: 2.8,
            bloom_enabled: true,
            bloom_intensity: 0.08,
            vignette_enabled: true,
            vignette_intensity: 0.28,
            vignette_smoothness: 0.65,
            chromatic_aberration: 0.0,
            motion_blur_shutter: 0.0,
        }),
        "cinematic" => Some(IlTeatrinoPostProcess {
            enabled: true,
            preset: "cinematic".to_string(),
            dof_enabled: true,
            dof_focal_distance: 0.0,
            dof_aperture_f_stops: 1.8,
            bloom_enabled: true,
            bloom_intensity: 0.14,
            vignette_enabled: true,
            vignette_intensity: 0.42,
            vignette_smoothness: 0.55,
            chromatic_aberration: 0.006,
            motion_blur_shutter: 0.0,
        }),
        "action" => Some(IlTeatrinoPostProcess {
            enabled: true,
            preset: "action".to_string(),
            dof_enabled: false,
            dof_focal_distance: 0.0,
            dof_aperture_f_stops: 4.0,
            bloom_enabled: true,
            bloom_intensity: 0.12,
            vignette_enabled: true,
            vignette_intensity: 0.25,
            vignette_smoothness: 0.6,
            chromatic_aberration: 0.010,
            motion_blur_shutter: 0.5,
        }),
        "stylized" => Some(IlTeatrinoPostProcess {
            enabled: true,
            preset: "stylized".to_string(),
            dof_enabled: false,
            dof_focal_distance: 0.0,
            dof_aperture_f_stops: 4.0,
            bloom_enabled: true,
            bloom_intensity: 0.20,
            vignette_enabled: true,
            vignette_intensity: 0.38,
            vignette_smoothness: 0.45,
            chromatic_aberration: 0.012,
            motion_blur_shutter: 0.0,
        }),
        _ => None,
    }
}

pub fn apply_post_to_camera(commands: &mut Commands, cam: Entity, cfg: &IlTeatrinoPostProcess, fallback_focus_dist: f32) {
    let mut ec = commands.entity(cam);
    if !cfg.enabled {
        ec.remove::<(Bloom, DepthOfField, Vignette, ChromaticAberration, MotionBlur)>();
        return;
    }

    if cfg.bloom_enabled && cfg.bloom_intensity > 0.0 {
        let mut bloom = Bloom::NATURAL;
        bloom.intensity = cfg.bloom_intensity;
        ec.insert((Hdr, bloom));
    } else {
        ec.remove::<Bloom>();
    }

    if cfg.dof_enabled {
        let dist = if cfg.dof_focal_distance > 0.05 { cfg.dof_focal_distance } else { fallback_focus_dist.max(0.25) };
        ec.insert(DepthOfField { mode: DepthOfFieldMode::Bokeh, focal_distance: dist, aperture_f_stops: cfg.dof_aperture_f_stops.max(0.5), ..default() });
    } else {
        ec.remove::<DepthOfField>();
    }

    if cfg.vignette_enabled && cfg.vignette_intensity > 0.0 {
        ec.insert(Vignette { intensity: cfg.vignette_intensity.clamp(0.0, 1.0), smoothness: cfg.vignette_smoothness.max(0.05), ..default() });
    } else {
        ec.remove::<Vignette>();
    }

    if cfg.chromatic_aberration > 0.0 {
        ec.insert(ChromaticAberration { intensity: cfg.chromatic_aberration.clamp(0.0, 0.05), ..default() });
    } else {
        ec.remove::<ChromaticAberration>();
    }

    if cfg.motion_blur_shutter > 0.0 {
        ec.insert(MotionBlur { shutter_angle: cfg.motion_blur_shutter.clamp(0.0, 1.0), samples: 2 });
    } else {
        ec.remove::<MotionBlur>();
    }
}

#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub(crate) fn sync_viewport_post_process(
    mut commands: Commands,
    active: Res<ActivePostProcess>,
    cameras: Query<(Entity, &GlobalTransform), (With<Camera3d>, Without<capture::Still>, Without<capture::semantic_id_pass::DataCamera>)>,
    selected: Query<&GlobalTransform, (With<Selected>, With<canonical::CanonicalHumanoidActor>)>,
) {
    if !active.is_changed() {
        return;
    }
    let focus_pos = selected.iter().next().map(|t| t.translation());
    for (cam, cam_tf) in &cameras {
        let fallback_dist = focus_pos.map_or(3.0, |p| cam_tf.translation().distance(p));
        apply_post_to_camera(&mut commands, cam, &active.0, fallback_dist);
    }
}

fn set_preset(world: &mut World, preset: &str) -> OperatorResult {
    let Some(cfg) = post_process_preset(preset) else {
        return refused(world, "post", &format!("there is no preset {preset}. Use none, studio_portrait, cinematic, action or stylized"));
    };
    world.resource_mut::<ActivePostProcess>().0 = cfg;
    OperatorResult::Finished
}

#[operator(
    id = "il_teatrino.post.set_preset",
    allows_undo = false,
    label = "Set Post-Process Preset",
    params(preset(String, default = "none", doc = "Preset name")),
    description = "Set Bevy post-processing preset (none|studio_portrait|cinematic|action|stylized)"
)]
pub fn post_set_preset(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    set_preset(world, params.as_str("preset").unwrap_or("none"))
}

#[operator(
    id = "il_teatrino.post.set_params",
    allows_undo = false,
    label = "Set Post-Process Params",
    params(
        dof_focal_distance(f64, doc = "Focus distance in metres. Zero enables autofocus."),
        dof_aperture(f64, doc = "Aperture in f-stops"),
        bloom(f64, doc = "Bloom intensity"),
        vignette(f64, doc = "Vignette intensity"),
        chromatic_aberration(f64, doc = "Intensity from 0 to 0.05"),
        motion_blur(f64, doc = "Shutter angle from 0 to 1")
    ),
    description = "Tune DepthOfField, Bloom, Vignette, ChromaticAberration, and MotionBlur"
)]
pub fn post_set_params(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let mut cfg = world.resource::<ActivePostProcess>().0.clone();
    cfg.enabled = true;
    cfg.preset = "custom".to_string();
    if let Some(v) = params.as_float("dof_focal_distance") {
        cfg.dof_enabled = true;
        cfg.dof_focal_distance = v as f32;
    }
    if let Some(v) = params.as_float("dof_aperture") {
        cfg.dof_enabled = true;
        cfg.dof_aperture_f_stops = v as f32;
    }
    if let Some(v) = params.as_float("bloom") {
        cfg.bloom_enabled = v > 0.0;
        cfg.bloom_intensity = v as f32;
    }
    if let Some(v) = params.as_float("vignette") {
        cfg.vignette_enabled = v > 0.0;
        cfg.vignette_intensity = v as f32;
    }
    if let Some(v) = params.as_float("chromatic_aberration") {
        cfg.chromatic_aberration = v as f32;
    }
    if let Some(v) = params.as_float("motion_blur") {
        cfg.motion_blur_shutter = v as f32;
    }
    world.resource_mut::<ActivePostProcess>().0 = cfg;
    OperatorResult::Finished
}

#[operator(id = "il_teatrino.post.off", allows_undo = false, label = "Off", params(), description = "Disable post-processing")]
pub fn post_off(In(_): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_preset(w, "none")
}
#[operator(
    id = "il_teatrino.post.portrait",
    allows_undo = false,
    label = "Portrait",
    params(),
    description = "Apply studio portrait post-processing (DoF + subtle Bloom/Vignette)"
)]
pub fn post_portrait(In(_): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_preset(w, "studio_portrait")
}
#[operator(id = "il_teatrino.post.cinematic", allows_undo = false, label = "Cinematic", params(), description = "Apply cinematic post-processing")]
pub fn post_cinematic(In(_): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_preset(w, "cinematic")
}
#[operator(
    id = "il_teatrino.post.action",
    allows_undo = false,
    label = "Action",
    params(),
    description = "Apply action post-processing (MotionBlur + Bloom/CA)"
)]
pub fn post_action(In(_): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_preset(w, "action")
}
#[operator(
    id = "il_teatrino.post.stylized",
    allows_undo = false,
    label = "Stylized",
    params(),
    description = "Apply stylized post-processing (Bloom + Vignette + CA)"
)]
pub fn post_stylized(In(_): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_preset(w, "stylized")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn post_process_presets_resolve() {
        assert!(!post_process_preset("none").unwrap().enabled);
        let p = post_process_preset("studio_portrait").unwrap();
        assert!(p.enabled && p.dof_enabled && p.bloom_enabled && p.vignette_enabled);
        let c = post_process_preset("cinematic").unwrap();
        assert!(c.enabled && c.chromatic_aberration > 0.0);
        let a = post_process_preset("action").unwrap();
        assert!(a.enabled && a.motion_blur_shutter > 0.0);
        let s = post_process_preset("stylized").unwrap();
        assert!(s.enabled && s.bloom_intensity >= 0.20);
        assert!(post_process_preset("unknown").is_none());
    }
}
