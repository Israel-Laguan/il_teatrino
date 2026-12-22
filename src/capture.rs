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
#[derive(Resource, Clone)]
pub struct PipelineStatus(Arc<AtomicBool>);
impl Default for PipelineStatus {
    fn default() -> Self {
        // A renderer must report its pipeline state before capture can proceed.
        Self(Arc::new(AtomicBool::new(true)))
    }
}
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
        if state.cut_name.as_ref() != Some(&still.cut) || state.t != still.sample || still.since.elapsed().as_secs() > 30 {
            error!("Capture cancelled after sample change or readiness timeout: {}", still.path);
            commands.entity(e).despawn();
            continue;
        }
        // Keep the pending camera until the screenshot callback finishes. This
        // prevents another request from overwriting the same output mid-readback.
        if still.stable == u8::MAX {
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
        commands.spawn(Screenshot::image(still.target.clone())).observe(
            move |event: On<ScreenshotCaptured>, mut commands: Commands, pending: Query<&Still>, state: Res<ActiveCutState>| {
                let Ok(still) = pending.get(e) else { return };
                if state.cut_name.as_ref() != Some(&still.cut) || state.t != still.sample || still.since.elapsed().as_secs() > 30 {
                    error!("Capture cancelled after sample change or readiness timeout: {out}");
                    commands.entity(e).try_despawn();
                    return;
                }
                commands.entity(e).try_despawn();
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
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capture_waits_for_first_pipeline_report() {
        let mut app = App::new();
        app.insert_resource(ActiveCutState { cut_name: Some("cut".into()), t: 0.5 });
        app.init_resource::<PipelineStatus>();
        app.add_systems(Update, readback);
        let camera = app
            .world_mut()
            .spawn(Still {
                height: 1,
                path: "unused.png".into(),
                stable: 3,
                since: std::time::Instant::now(),
                cut: "cut".into(),
                sample: 0.5,
                target: Handle::default(),
            })
            .id();
        app.update();
        assert_eq!(app.world().get::<Still>(camera).unwrap().stable, 0);
        assert_eq!(app.world_mut().query_filtered::<Entity, With<Screenshot>>().iter(app.world()).count(), 0);
    }

    #[test]
    fn pending_readback_is_retained_and_cancelled_when_sample_changes() {
        let mut app = App::new();
        app.insert_resource(ActiveCutState { cut_name: Some("cut".into()), t: 0.5 });
        app.init_resource::<PipelineStatus>();
        app.add_systems(Update, readback);
        let camera = app
            .world_mut()
            .spawn(Still {
                height: 100,
                path: "unused.png".into(),
                stable: u8::MAX,
                since: std::time::Instant::now(),
                cut: "cut".into(),
                sample: 0.5,
                target: Handle::default(),
            })
            .id();
        app.update();
        assert!(app.world().get::<Still>(camera).is_some());
        app.world_mut().resource_mut::<ActiveCutState>().t = 0.75;
        app.update();
        assert!(app.world().get_entity(camera).is_err());
    }

    #[test]
    fn screenshot_callback_does_not_publish_after_sample_changes() {
        use bevy::{
            asset::RenderAssetUsages,
            render::render_resource::{Extent3d, TextureDimension},
        };

        for changed in [false, true] {
            let mut app = App::new();
            app.insert_resource(ActiveCutState { cut_name: Some("cut".into()), t: 0.5 });
            app.init_resource::<PipelineStatus>();
            app.world().resource::<PipelineStatus>().0.store(false, Ordering::Relaxed);
            app.add_systems(Update, readback);
            let path = std::env::temp_dir().join(format!("il-teatrino-capture-{}-{changed}.png", std::process::id()));
            let _ = std::fs::remove_file(&path);
            let camera = app
                .world_mut()
                .spawn(Still {
                    height: 1,
                    path: path.to_string_lossy().into_owned(),
                    stable: 3,
                    since: std::time::Instant::now(),
                    cut: "cut".into(),
                    sample: 0.5,
                    target: Handle::default(),
                })
                .id();
            app.update();
            let screenshot = app.world_mut().query_filtered::<Entity, With<Screenshot>>().single(app.world()).unwrap();
            if changed {
                app.world_mut().resource_mut::<ActiveCutState>().t = 0.75;
            }
            let image = Image::new_fill(
                Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                TextureDimension::D2,
                &[255, 0, 0, 255],
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::default(),
            );
            app.world_mut().trigger(ScreenshotCaptured { entity: screenshot, image });
            app.world_mut().flush();
            assert!(app.world().get_entity(camera).is_err());
            assert_eq!(path.exists(), !changed);
            if !changed {
                std::fs::remove_file(&path).unwrap();
            }
        }
    }
}
