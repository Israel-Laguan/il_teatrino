//! Fixed-aspect offscreen PBR still, independent of dock geometry and viewport helpers.
use super::*;
use bevy::{
    camera::RenderTarget,
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
};

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
#[derive(Resource, Clone, Default)]
pub struct PipelineStatus(Arc<AtomicBool>);
pub fn install(app: &mut App) {
    use bevy::render::{Render, RenderApp, RenderSystems, render_resource::PipelineCache};
    let status = PipelineStatus::default();
    app.insert_resource(status.clone());
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(status).add_systems(
            Render,
            (|cache: Res<PipelineCache>, status: Res<PipelineStatus>| {
                status.0.store(cache.waiting_pipelines().next().is_some(), Ordering::Relaxed);
            })
            .in_set(RenderSystems::Cleanup),
        );
    }
}

#[derive(Component)]
pub struct Still {
    pub height: u32,
    path: String,
    stable: u8,
    since: std::time::Instant,
    cut: String,
    sample: f32,
    target: Handle<Image>,
}

#[operator(id = "il_teatrino.cut.capture", label = "Capture Active Cut", description = "Capture the active cut offscreen at width x height to path (PNG)")]
pub fn capture(
    In(params): In<OperatorParameters>,
    mut commands: Commands,
    state: Res<ActiveCutState>,
    cuts: Query<&IlTeatrinoCut>,
    post: Res<post_process::ActivePostProcess>,
    mut images: ResMut<Assets<Image>>,
    pending: Query<&Still>,
) -> OperatorResult {
    let Some(cut) = cuts.iter().find(|c| Some(c.name.as_str()) == state.cut_name.as_deref()) else { return OperatorResult::Cancelled };
    let Some(path) = params.as_str("path") else { return OperatorResult::Cancelled };
    let w = params.as_int("width").unwrap_or(960);
    let h = params.as_int("height").unwrap_or(402);
    if !pending.is_empty() || !(1..=4096).contains(&w) || !(1..=4096).contains(&h) || !path.ends_with(".png") {
        return OperatorResult::Cancelled;
    }
    let target = images.add(Image::new_target_texture(w as u32, h as u32, TextureFormat::Rgba8UnormSrgb, None));
    let (eye, look, fov) = cut.sample(state.t);
    let cam = commands
        .spawn((
            jackdaw_extension::EditorEntity,
            Camera3d::default(),
            Camera { order: -5, clear_color: ClearColorConfig::Custom(Color::srgb(0.62, 0.68, 0.74)), ..default() },
            RenderTarget::from(target.clone()),
            Msaa::Off,
            AmbientLight { brightness: 400., ..default() },
            Projection::Perspective(PerspectiveProjection { fov: fov.to_radians(), near: 0.05, far: 500., ..default() }),
            Transform::from_translation(eye).looking_at(look, Vec3::Y),
            Still { height: h as u32, path: path.into(), stable: 0, since: std::time::Instant::now(), cut: cut.name.clone(), sample: state.t, target },
        ))
        .id();
    post_process::apply_post_to_camera(&mut commands, cam, &post.0, eye.distance(look));
    OperatorResult::Finished
}

#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub fn readback(
    mut commands: Commands,
    mut cameras: Query<(Entity, &mut Still)>,
    state: Res<ActiveCutState>,
    pipelines: Res<PipelineStatus>,
    actors: Query<(&IlTeatrinoTrack, Option<&BoundTrack>, Option<&humanoid::IlTeatrinoCharacter>, Option<&detail::Detail>, Option<&performance::Score>)>,
) {
    for (e, mut still) in &mut cameras {
        if still.stable == u8::MAX {
            commands.entity(e).despawn();
            continue;
        }
        if state.cut_name.as_ref() != Some(&still.cut) || state.t != still.sample || still.since.elapsed().as_secs() > 30 {
            error!("Capture cancelled after sample change or readiness timeout: {}", still.path);
            commands.entity(e).despawn();
            continue;
        }
        let ready = actors.iter().filter(|(t, ..)| t.cut == still.cut).all(|(_, b, c, d, score)| {
            b.is_some()
                && (c.is_none_or(|c| c.avatar.is_empty()) || d.is_some_and(|d| d.ready))
                && (c.is_none_or(|c| c.performance.is_empty()) || score.is_some())
        });
        if !ready || pipelines.0.load(Ordering::Relaxed) {
            still.stable = 0;
            continue;
        }
        // Allow extraction and render preparation after bindings have settled.
        still.stable += 1;
        if still.stable < 4 {
            continue;
        }
        still.stable = u8::MAX;
        let out = still.path.clone();
        let levels: Vec<_> = actors
            .iter()
            .filter(|(t, ..)| t.cut == still.cut)
            .filter_map(|(_, b, c, d, _)| {
                let d = d?;
                Some(json!({"avatar":c?.avatar,"level":d.current,"pixels":d.pixels,"seconds":b?.seconds}))
            })
            .collect();
        let sample = json!({"cut":still.cut,"t":still.sample,"levels":levels});
        commands.spawn(Screenshot::image(still.target.clone())).observe(move |event: On<ScreenshotCaptured>| {
            let part = format!("{out}.partial.png");
            let Ok(image) = event.image.clone().try_into_dynamic() else {
                error!("Unsupported capture format");
                return;
            };
            if image.to_rgb8().save(&part).is_err()
                || (!levels.is_empty() && std::fs::write(format!("{out}.sample.json"), sample.to_string()).is_err())
                || std::fs::rename(&part, &out).is_err()
            {
                error!("Cannot publish {out}");
            }
        });
    }
}
