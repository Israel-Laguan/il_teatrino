//! Fixed-aspect offscreen PBR still, independent of dock geometry and viewport helpers.
//!
//! Readiness is strictly observable (no fixed tick waits): capture proceeds only when
//! - all cut actors, LOD tiers, performance scores, and pending assets are ready,
//! - the renderer has reported zero waiting pipelines after at least one real render tick,
//! - the rendered epoch matches or exceeds the requested sample epoch, and
//! - asynchronous dependency-complete asset digests have finished.
//!
//! Each PNG and its `<out>.sample.json` sidecar are bound to one immutable sample
//! (`sample_id` = BLAKE3 over the canonical payload + PNG bytes) and published atomically.

mod cel;
pub mod depth_pass;
pub mod semantic_id_pass;
use super::*;
use bevy::{
    camera::{RenderTarget, visibility::RenderLayers},
    render::{
        render_resource::TextureFormat,
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
    tasks::IoTaskPool,
};
use semantic_id_pass::AuxiliaryPasses;
use std::collections::BTreeMap;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
};

/// Shared synchronization state between main world and `RenderApp`.
#[derive(Resource, Clone)]
pub struct PipelineStatus {
    waiting_pipelines: Arc<AtomicU32>,
    reported: Arc<AtomicBool>,
    submitted_epoch: Arc<AtomicU64>,
    rendered_epoch: Arc<AtomicU64>,
}

impl Default for PipelineStatus {
    fn default() -> Self {
        // A renderer must explicitly report its pipeline state before capture can proceed.
        Self {
            waiting_pipelines: Arc::new(AtomicU32::new(1)),
            reported: Arc::new(AtomicBool::new(false)),
            submitted_epoch: Arc::new(AtomicU64::new(0)),
            rendered_epoch: Arc::new(AtomicU64::new(0)),
        }
    }
}

impl PipelineStatus {
    pub fn record_report(&self, waiting: u32, epoch: u64) {
        self.waiting_pipelines.store(waiting, Ordering::Relaxed);
        self.rendered_epoch.fetch_max(epoch, Ordering::Release);
        self.reported.store(true, Ordering::Release);
    }

    pub fn submit_epoch(&self, epoch: u64) {
        self.submitted_epoch.fetch_max(epoch, Ordering::Release);
    }

    pub fn submitted_epoch(&self) -> u64 {
        self.submitted_epoch.load(Ordering::Acquire)
    }

    pub fn rendered_epoch(&self) -> u64 {
        self.rendered_epoch.load(Ordering::Acquire)
    }

    pub fn has_report(&self) -> bool {
        self.reported.load(Ordering::Acquire)
    }

    pub fn waiting_count(&self) -> u32 {
        self.waiting_pipelines.load(Ordering::Relaxed)
    }

    #[allow(dead_code)]
    pub fn is_ready_for(&self, required_epoch: u64) -> bool {
        self.has_report() && self.waiting_count() == 0 && self.rendered_epoch() >= required_epoch
    }
}

/// Observable capture readiness snapshot exposed via [`readiness_op`] and diagnostics.
#[derive(Resource, Default, Clone, Debug, serde::Serialize)]
pub struct CaptureReadiness {
    pub pending: bool,
    pub cut: Option<String>,
    pub t: f32,
    pub actors_ready: bool,
    pub assets_ready: bool,
    pub digests_ready: bool,
    pub digests_complete: bool,
    pub pipeline_reported: bool,
    pub waiting_pipelines: u32,
    pub required_epoch: u64,
    pub rendered_epoch: u64,
    pub missing_assets: Vec<String>,
    pub blockers: Vec<String>,
}

#[derive(Resource, Default)]
struct ExtractedEpoch(u64);

pub fn install(app: &mut App) {
    use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems, render_resource::PipelineCache};
    semantic_id_pass::install(app);
    let status = PipelineStatus::default();
    app.insert_resource(status.clone());
    app.init_resource::<CaptureReadiness>();
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render
            .insert_resource(status)
            .init_resource::<ExtractedEpoch>()
            .add_systems(ExtractSchedule, |mut commands: Commands, status: Extract<Res<PipelineStatus>>| {
                commands.insert_resource(ExtractedEpoch(status.submitted_epoch()));
            })
            .add_systems(
                Render,
                (|cache: Res<PipelineCache>, status: Res<PipelineStatus>, epoch: Res<ExtractedEpoch>| {
                    let waiting = cache.waiting_pipelines().count() as u32;
                    status.record_report(waiting, epoch.0);
                })
                .in_set(RenderSystems::Cleanup),
            );
    }
}

#[derive(Clone, Debug, serde::Serialize)]
struct AssetDigest {
    role: String,
    blake3: Option<String>,
    bytes: Option<usize>,
    missing: bool,
}

#[derive(Clone, Debug)]
struct DigestResult {
    assets: BTreeMap<String, AssetDigest>,
    missing: Vec<String>,
    complete: bool,
}

#[derive(Clone)]
struct PendingDigest {
    key: Vec<(String, String)>,
    slot: Arc<Mutex<Option<DigestResult>>>,
}

#[derive(Component)]
pub struct Still {
    pub height: u32,
    pub path: String,
    pub dispatched: bool,
    pub since: std::time::Instant,
    pub cut: String,
    pub sample: f32,
    pub required_epoch: u64,
    pub target: Handle<Image>,
    /// Renderer settings fixed when the request was accepted.
    pub settings: serde_json::Value,
    digest_job: Option<PendingDigest>,
}

impl Still {
    pub fn new(cut: String, sample: f32, required_epoch: u64, height: u32, path: String, settings: serde_json::Value) -> Self {
        Self {
            height,
            path,
            dispatched: false,
            since: std::time::Instant::now(),
            cut,
            sample,
            required_epoch,
            target: Handle::default(),
            settings,
            digest_job: None,
        }
    }
}

/// Collect glTF JSON chunk (from `.glb` binary container or raw `.gltf` text).
fn gltf_json_chunk(path: &str, bytes: &[u8]) -> Option<serde_json::Value> {
    if path.to_ascii_lowercase().ends_with(".glb") && bytes.len() >= 20 && &bytes[0..4] == b"glTF" {
        let len = u32::from_le_bytes(bytes[12..16].try_into().ok()?) as usize;
        let kind = &bytes[16..20];
        if kind != b"JSON" || bytes.len() < 20 + len {
            return None;
        }
        return serde_json::from_slice(&bytes[20..20 + len]).ok();
    }
    if path.to_ascii_lowercase().ends_with(".gltf") {
        return serde_json::from_slice(bytes).ok();
    }
    None
}

/// Extract external relative URIs referenced by a glTF document's buffers and images.
fn gltf_external_dependencies(asset_path: &str, bytes: &[u8]) -> Vec<(String, &'static str)> {
    let Some(doc) = gltf_json_chunk(asset_path, bytes) else { return Vec::new() };
    let clean = asset_path.split('#').next().unwrap_or(asset_path);
    let base_dir = asset_paths::directory(clean);
    let mut deps = Vec::new();
    for (section, role) in [("buffers", "gltf_buffer"), ("images", "gltf_image")] {
        let Some(items) = doc.get(section).and_then(|v| v.as_array()) else { continue };
        for item in items {
            let Some(uri) = item.get("uri").and_then(|v| v.as_str()) else { continue };
            if uri.starts_with("data:") || uri.contains("://") {
                continue;
            }
            let joined = normalize_relative(&format!("{base_dir}{uri}"));
            deps.push((joined, role));
        }
    }
    deps
}

fn normalize_relative(path: &str) -> String {
    let mut parts = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

async fn read_source_bytes(server_source: &bevy::asset::io::AssetSource, rel: &std::path::Path) -> Option<Vec<u8>> {
    let mut reader = server_source.reader().read(rel).await.ok()?;
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).await.ok()?;
    Some(bytes)
}

#[cfg(test)]
fn asset_digest(server: &AssetServer, path: &str) -> Option<String> {
    let clean = path.split('#').next().unwrap_or(path);
    let parsed = bevy::asset::AssetPath::try_parse(clean).ok()?;
    let source = server.get_source(parsed.source()).ok()?;
    bevy::tasks::block_on(async {
        let bytes = read_source_bytes(source, parsed.path()).await?;
        Some(blake3::hash(&bytes).to_hex().to_string())
    })
}

fn spawn_digest_job(server: Option<&AssetServer>, roots: Vec<(String, String)>) -> PendingDigest {
    let slot = Arc::new(Mutex::new(None));
    let key = roots.clone();
    if roots.is_empty() {
        *slot.lock().unwrap() = Some(DigestResult { assets: BTreeMap::new(), missing: Vec::new(), complete: true });
        return PendingDigest { key, slot };
    }
    let Some(server) = server else {
        let mut assets = BTreeMap::new();
        let mut missing = Vec::new();
        for (path, role) in &roots {
            assets.insert(path.clone(), AssetDigest { role: role.clone(), blake3: None, bytes: None, missing: true });
            missing.push(path.clone());
        }
        *slot.lock().unwrap() = Some(DigestResult { assets, missing, complete: false });
        return PendingDigest { key, slot };
    };

    let server = server.clone();
    let out_slot = slot.clone();
    let task = IoTaskPool::get().spawn(async move {
        let mut assets = BTreeMap::new();
        let mut missing = Vec::new();
        let mut queue: std::collections::VecDeque<(String, String)> = roots.into_iter().collect();
        let mut visited = std::collections::HashSet::new();
        while let Some((raw_path, role)) = queue.pop_front() {
            let clean = raw_path.split('#').next().unwrap_or(&raw_path).to_owned();
            if clean.is_empty() || !visited.insert(clean.clone()) {
                continue;
            }
            let bytes = match bevy::asset::AssetPath::try_parse(&clean).ok().and_then(|p| server.get_source(p.source()).ok().map(|s| (p, s))) {
                Some((parsed, source)) => read_source_bytes(source, parsed.path()).await,
                None => None,
            };
            match bytes {
                Some(data) => {
                    if matches!(role.as_str(), "gltf" | "garment" | "prop" | "clip") {
                        for (dep, dep_role) in gltf_external_dependencies(&clean, &data) {
                            if !visited.contains(&dep) {
                                queue.push_back((dep, dep_role.to_owned()));
                            }
                        }
                    }
                    assets.insert(clean, AssetDigest { role, blake3: Some(blake3::hash(&data).to_hex().to_string()), bytes: Some(data.len()), missing: false });
                }
                None => {
                    missing.push(clean.clone());
                    assets.insert(clean, AssetDigest { role, blake3: None, bytes: None, missing: true });
                }
            }
        }
        let complete = missing.is_empty();
        *out_slot.lock().unwrap() = Some(DigestResult { assets, missing, complete });
    });
    task.detach();
    PendingDigest { key, slot }
}

#[operator(
    id = "il_teatrino.cut.capture",
    label = "Capture Active Cut",
    writes_disk,
    params(
        path(String, doc = "Output PNG path"),
        width(i64, default = 960, doc = "Pixels, 1 to 4096"),
        height(i64, default = 402, doc = "Pixels, 1 to 4096"),
        cel(bool, default = false, doc = "Also write depth, semantic ID and CelOutline PNGs")
    ),
    description = "Capture the active cut offscreen at width x height to path (PNG)"
)]
#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
pub fn capture(
    In(params): In<OperatorParameters>,
    mut commands: Commands,
    state: Res<ActiveCutState>,
    cuts: Query<(&IlTeatrinoCut, Option<&camera::IlTeatrinoLens>)>,
    named: Query<(&Name, &GlobalTransform)>,
    post: Res<post_process::ActivePostProcess>,
    mut images: ResMut<Assets<Image>>,
    mut preview: ResMut<stage::preview::PreviewLayer>,
    pending: Query<&Still>,
    layers: Query<&bevy::camera::visibility::RenderLayers>,
    pipelines: Res<PipelineStatus>,
) -> OperatorResult {
    let Some((cut, lens)) = cuts.iter().find(|(c, _)| Some(c.name.as_str()) == state.cut_name.as_deref()) else {
        return OperatorResult::Cancelled;
    };
    let Some(path) = params.as_str("path") else { return OperatorResult::Cancelled };
    let w = params.as_int("width").unwrap_or(960);
    let h = params.as_int("height").unwrap_or(402);
    if !pending.is_empty() || !(1..=4096).contains(&w) || !(1..=4096).contains(&h) || !path.ends_with(".png") {
        return OperatorResult::Cancelled;
    }
    let cel = param_bool(&params, "cel", false);
    if let Err(err) = check_output_ownership(path, cel) {
        error!("Cannot capture {path}: {err}");
        return OperatorResult::Cancelled;
    }
    let target = images.add(Image::new_target_texture(w as u32, h as u32, TextureFormat::Rgba8UnormSrgb, None));
    let follow_pos = resolve_follow_pos(lens, &named);
    let cam_sample = camera::sample_cut_camera(cut, lens, state.t, follow_pos);
    let required_epoch = preview.bump_epoch();
    pipelines.submit_epoch(required_epoch);
    let projection = Projection::Perspective(PerspectiveProjection { fov: cam_sample.fov_deg.to_radians(), near: 0.05, far: 500., ..default() });
    let cam = commands
        .spawn((
            jackdaw_extension::EditorEntity,
            Camera3d::default(),
            Camera { order: -5, clear_color: ClearColorConfig::Custom(Color::srgb(0.62, 0.68, 0.74)), ..default() },
            RenderTarget::from(target.clone()),
            Msaa::Off,
            AmbientLight { brightness: 400., ..default() },
            projection.clone(),
            cam_sample.to_transform(),
            Still {
                height: h as u32,
                path: path.into(),
                dispatched: false,
                since: std::time::Instant::now(),
                cut: cut.name.clone(),
                sample: state.t,
                required_epoch,
                target,
                settings: json!({
                    "width": w,
                    "height": h,
                    "format": "Rgba8UnormSrgb",
                    "msaa": "off",
                    "ambient": 400.,
                    "clear": [0.62, 0.68, 0.74],
                    "near": 0.05,
                    "far": 500.,
                    "eye": cam_sample.eye.to_array(),
                    "target": cam_sample.target.to_array(),
                    "fov_degrees": cam_sample.fov_deg,
                    "roll_degrees": cam_sample.roll_deg,
                    "focal_length_mm": cam_sample.focal_length_mm,
                    "sensor_height_mm": cam_sample.sensor_height_mm,
                    "post_process": format!("{:?}", post.0),
                }),
                digest_job: None,
            },
        ))
        .id();
    if cel {
        semantic_id_pass::spawn(&mut commands, cam, &mut images, UVec2::new(w as u32, h as u32), projection, &layers);
    }
    post_process::apply_post_to_camera(&mut commands, cam, &post.0, cam_sample.eye.distance(cam_sample.target));
    OperatorResult::Finished
}

#[operator(
    id = "il_teatrino.cut.readiness",
    label = "Capture Readiness",
    params(),
    description = "Report observable asset, digest, and GPU pipeline readiness status."
)]
pub fn readiness(In(_): In<OperatorParameters>, readiness: Res<CaptureReadiness>) -> OperatorResult {
    let summary = serde_json::to_string(&*readiness).unwrap_or_default();
    info!("il-teatrino readiness: {summary}");
    OperatorResult::Finished
}

/// Update runs before preview writes and visibility propagation. Resolve the
/// requested cut directly instead of reading last frame's InheritedVisibility.
#[derive(bevy::ecs::system::SystemParam)]
pub struct CaptureScope<'w, 's> {
    parents: Query<'w, 's, &'static ChildOf>,
    visibility: Query<'w, 's, (Option<&'static Visibility>, Option<&'static stage::preview::PreviewPose>, Option<&'static IlTeatrinoTrack>)>,
    layers: Query<'w, 's, &'static RenderLayers>,
    garments: Query<'w, 's, Entity, With<canonical::PendingGarmentRebind>>,
}

impl CaptureScope<'_, '_> {
    fn includes(&self, entity: Entity, cut: &str) -> bool {
        if self.layers.get(entity).is_ok_and(|layers| !layers.intersects(&RenderLayers::default())) {
            return false;
        }
        let mut inherited = true;
        for node in std::iter::once(entity).chain(self.parents.iter_ancestors(entity)) {
            let Ok((authored, pose, track)) = self.visibility.get(node) else { continue };
            if track.is_some_and(|t| t.cut != cut) {
                return false;
            }
            if inherited {
                match pose.filter(|p| p.cut == cut).and_then(|p| p.visible).or(authored.copied()) {
                    Some(Visibility::Hidden) => return false,
                    Some(Visibility::Visible) => inherited = false,
                    _ => {}
                }
            }
        }
        true
    }

    fn waiting_for_garments(&self, cut: &str) -> bool {
        self.garments.iter().any(|root| self.includes(root, cut))
    }
}

#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub fn readback(
    mut commands: Commands,
    mut cameras: Query<(Entity, &mut Still, Option<&AuxiliaryPasses>)>,
    scope: CaptureScope,
    slots: Query<(Entity, &material_slots::AppliedSlot)>,
    state: Res<ActiveCutState>,
    pipelines: Res<PipelineStatus>,
    mut readiness_out: ResMut<CaptureReadiness>,
    server: Option<Res<AssetServer>>,
    sources: Query<(Entity, &jackdaw_extension::scene::GltfSource)>,
    garments: Query<(Entity, &canonical::GarmentSlotRoot)>,
    props: Query<(Entity, &canonical::PropSocketRoot)>,
    pending_clips: Query<&IlTeatrinoTrack, With<stage::PendingClip>>,
    resolved_actors: Query<(&IlTeatrinoTrack, &humanoid::IlTeatrinoCharacter, &humanoid::RigBindings, Option<&RigProfile>, Option<&detail::Detail>)>,
    actors: Query<(
        &IlTeatrinoTrack,
        Option<&BoundTrack>,
        Option<&humanoid::IlTeatrinoCharacter>,
        Option<&detail::Detail>,
        Option<&performance::Score>,
        Option<&constraints::ConstraintDiagnostics>,
        Option<&canonical::diagnostics::FkDiagnostics>,
    )>,
) {
    if cameras.is_empty() {
        *readiness_out = CaptureReadiness {
            pending: false,
            cut: state.cut_name.clone(),
            t: state.t,
            pipeline_reported: pipelines.has_report(),
            waiting_pipelines: pipelines.waiting_count(),
            rendered_epoch: pipelines.rendered_epoch(),
            ..default()
        };
        return;
    }

    for (e, mut still, passes) in &mut cameras {
        if state.cut_name.as_ref() != Some(&still.cut) || state.t != still.sample || still.since.elapsed().as_secs() > 30 {
            let reason = if state.cut_name.as_ref() != Some(&still.cut) || state.t != still.sample { "sample changed" } else { "readiness timeout" };
            error!("Capture cancelled after {reason}: {}", still.path);
            commands.entity(e).despawn();
            continue;
        }
        // Keep the pending camera until the screenshot callback completes.
        if still.dispatched {
            continue;
        }

        let mut blockers = Vec::new();
        let actors_ready = actors.iter().filter(|(t, ..)| t.cut == still.cut).all(|(_, b, c, d, score, _, _)| {
            b.is_some()
                && (c.is_none_or(|c| c.avatar.is_empty()) || d.is_some_and(|d| d.ready))
                && (c.is_none_or(|c| c.performance.is_empty()) || score.is_some())
        });
        if !actors_ready {
            blockers.push("actors_not_ready".to_owned());
        }
        // AppliedSlot includes the effective wardrobe texture after override resolution.
        let textures = slots.iter().filter(|(e, _)| scope.includes(*e, &still.cut)).filter_map(|(_, s)| s.texture.as_ref());
        let assets_ready = textures.clone().all(|h| server.as_ref().is_some_and(|s| s.is_loaded_with_dependencies(h.id())))
            && !scope.waiting_for_garments(&still.cut)
            && !pending_clips.iter().any(|track| track.cut == still.cut);
        if !assets_ready {
            blockers.push("assets_loading".to_owned());
        }

        // Gather all asset paths participating in the frame (glTF sources, garments, props, bound clips).
        let mut asset_refs: Vec<(String, String)> = Vec::new();
        for path in textures.filter_map(Handle::path) {
            asset_refs.push((path.to_string(), "texture".to_owned()));
        }
        for (_, g) in sources.iter().filter(|(e, _)| scope.includes(*e, &still.cut)) {
            asset_refs.push((g.path.clone(), "gltf".to_owned()));
        }
        for (_, g) in garments.iter().filter(|(e, _)| scope.includes(*e, &still.cut)) {
            asset_refs.push((g.path.clone(), "garment".to_owned()));
        }
        for (_, p) in props.iter().filter(|(e, _)| scope.includes(*e, &still.cut)) {
            asset_refs.push((p.path.clone(), "prop".to_owned()));
        }
        for (t, b, ..) in &actors {
            if t.cut == still.cut
                && let Some(b) = b
                && !b.clip.is_empty()
            {
                asset_refs.push((b.clip.clone(), "clip".to_owned()));
            }
        }
        for (track, character, rig, profile, detail) in &resolved_actors {
            if track.cut != still.cut {
                continue;
            }
            let profile = RigProfile::or_empty(profile);
            for clip in [&character.previous, &character.layer] {
                if !clip.is_empty() {
                    asset_refs.push((character.path(&rig.asset_dir, profile, clip), "clip".to_owned()));
                }
            }
            if !character.avatar.is_empty()
                && let Some(detail) = detail
                && !detail.current.is_empty()
            {
                let (geometry, materials) = asset_paths::tier_paths(&rig.asset_dir, &character.avatar, &detail.current);
                asset_refs.push((geometry, "gltf".to_owned()));
                asset_refs.push((materials, "gltf".to_owned()));
            }
        }
        asset_refs.sort();
        asset_refs.dedup();

        // Start or refresh async digest computation without blocking the main thread.
        if still.digest_job.as_ref().is_none_or(|job| job.key != asset_refs) {
            still.digest_job = Some(spawn_digest_job(server.as_deref(), asset_refs));
        }
        let digest_result = still.digest_job.as_ref().and_then(|job| job.slot.lock().unwrap().clone());
        let digests_ready = digest_result.is_some();
        if !digests_ready {
            blockers.push("digests_pending".to_owned());
        }

        let pipeline_reported = pipelines.has_report();
        let waiting_pipelines = pipelines.waiting_count();
        let rendered_epoch = pipelines.rendered_epoch();
        if !pipeline_reported {
            blockers.push("awaiting_pipeline_report".to_owned());
        }
        if waiting_pipelines > 0 {
            blockers.push(format!("waiting_pipelines:{waiting_pipelines}"));
        }
        if rendered_epoch < still.required_epoch {
            blockers.push(format!("awaiting_epoch:{}<{}", rendered_epoch, still.required_epoch));
        }

        let missing_assets = digest_result.as_ref().map(|d| d.missing.clone()).unwrap_or_default();
        let digests_complete = digest_result.as_ref().is_some_and(|d| d.complete);
        *readiness_out = CaptureReadiness {
            pending: true,
            cut: Some(still.cut.clone()),
            t: still.sample,
            actors_ready,
            assets_ready,
            digests_ready,
            digests_complete,
            pipeline_reported,
            waiting_pipelines,
            required_epoch: still.required_epoch,
            rendered_epoch,
            missing_assets,
            blockers: blockers.clone(),
        };

        if !blockers.is_empty() {
            continue;
        }

        still.dispatched = true;
        let out = still.path.clone();
        let levels: Vec<_> = actors
            .iter()
            .filter(|(t, ..)| t.cut == still.cut)
            .filter_map(|(_, b, c, d, _, _, _)| {
                let d = d?;
                Some(json!({"avatar": c?.avatar, "level": d.current, "pixels": d.pixels, "seconds": b?.seconds}))
            })
            .collect();
        let constraint_report: Vec<_> = actors
            .iter()
            .filter(|(t, ..)| t.cut == still.cut)
            .filter_map(|(_, _, _, _, _, diag, _)| {
                diag.map(|d| {
                    json!({
                        "socket_gaps_m": d.socket_gaps_m,
                        "contact_residuals": d.contact_residuals,
                        "look_at_error_deg": d.look_at_error_deg,
                        "aim_at_error_deg": d.aim_at_error_deg,
                        "cycle_error": d.cycle_error,
                    })
                })
            })
            .collect();
        let fk_report: Vec<_> = actors
            .iter()
            .filter(|(t, ..)| t.cut == still.cut)
            .filter_map(|(_, _, _, _, _, _, fk)| {
                fk.map(|f| {
                    json!({
                        "mapped_core": f.mapped_core,
                        "total_core": f.total_core,
                        "passed": f.passed,
                        "max_error_deg": f.max_error_deg,
                        "unmapped_pose_joints": f.unmapped_pose_joints,
                    })
                })
            })
            .collect();
        let digest = digest_result.unwrap();
        let sample = json!({
            "extension": concat!("il-teatrino ", env!("CARGO_PKG_VERSION")),
            "cut": still.cut,
            "t": still.sample,
            "sample_epoch": still.required_epoch,
            "levels": levels,
            "constraints": constraint_report,
            "fk": fk_report,
            "renderer": still.settings,
            "assets": digest.assets,
            "digest_status": if digest.complete { "complete" } else { "incomplete" },
            "missing_assets": digest.missing,
        });
        let required_epoch = still.required_epoch;
        let mut targets = vec![still.target.clone()];
        if let Some(passes) = passes {
            targets.extend(passes.targets.clone());
        }
        // GPU callbacks may arrive in any order. Keep each batch scoped to this request.
        let batch = Arc::new(Mutex::new(vec![None; targets.len()]));
        for (index, target) in targets.into_iter().enumerate() {
            let (batch, out, sample) = (batch.clone(), out.clone(), sample.clone());
            commands.spawn(Screenshot::image(target)).observe(
                move |event: On<ScreenshotCaptured>, mut commands: Commands, pending: Query<&Still>, state: Res<ActiveCutState>| {
                    let Ok(still) = pending.get(e) else { return };
                    if state.cut_name.as_ref() != Some(&still.cut)
                        || state.t != still.sample
                        || still.required_epoch != required_epoch
                        || still.since.elapsed().as_secs() > 30
                    {
                        error!("Capture cancelled after sample change or readiness timeout: {out}");
                        commands.entity(e).try_despawn();
                        return;
                    }
                    let Ok(image) = event.image.clone().try_into_dynamic() else {
                        error!("Unsupported capture format");
                        commands.entity(e).try_despawn();
                        return;
                    };
                    let mut batch = batch.lock().unwrap();
                    batch[index] = Some(image);
                    if batch.iter().any(Option::is_none) {
                        return;
                    }
                    commands.entity(e).try_despawn();
                    let images = batch.iter_mut().filter_map(Option::take).collect();
                    if let Err(err) = publish(&out, sample.clone(), images) {
                        error!("Cannot publish {out}: {err}");
                    }
                },
            );
        }
    }
}

/// An auxiliary PNG can also be a standalone capture name. Check both directions
/// before queuing a request and again before replacing any published files.
fn check_output_ownership(out: &str, cel: bool) -> std::io::Result<()> {
    use std::{
        fs,
        io::{Error, ErrorKind},
        path::Path,
    };
    for (suffix, key) in [(".depth.png", "depth"), (".semantic.png", "semantic_id"), (".cel.png", "cel")] {
        if cel && Path::new(&format!("{out}{suffix}.sample.json")).try_exists()? {
            return Err(Error::new(ErrorKind::AlreadyExists, format!("{out}{suffix} has its own capture record")));
        }
        if let Some(parent) = out.strip_suffix(suffix).filter(|name| name.ends_with(".png")) {
            let record = format!("{parent}.sample.json");
            match fs::read(&record) {
                Ok(bytes) => {
                    let sample: serde_json::Value = serde_json::from_slice(&bytes)?;
                    if sample.get(key).is_some() {
                        return Err(Error::new(ErrorKind::AlreadyExists, format!("{out} belongs to {record}")));
                    }
                }
                Err(err) if err.kind() == ErrorKind::NotFound => {}
                Err(err) => return Err(err),
            }
        }
    }
    Ok(())
}

/// Stage the full batch before replacing any output. Publish the manifest last.
fn publish(out: &str, mut sample: serde_json::Value, images: Vec<image::DynamicImage>) -> std::io::Result<()> {
    use image::DynamicImage;
    use std::{
        fs,
        io::{Error, Write},
        path::Path,
    };
    let mut inputs = images.into_iter();
    let rgb = inputs.next().unwrap().into_rgb8();
    let mut outputs = vec![("png", out.to_owned(), DynamicImage::ImageRgb8(rgb))];
    if let (Some(depth), Some(ids)) = (inputs.next(), inputs.next()) {
        let depth = depth_pass::quantize(depth.as_rgba32f().ok_or_else(|| Error::other("expected float depth"))?);
        let ids = ids.into_rgb8();
        let pbr = outputs[0].2.as_rgb8().unwrap();
        let cel = cel::compose(pbr, &depth, &ids)?;
        outputs.extend([
            ("depth", format!("{out}.depth.png"), DynamicImage::ImageLuma16(depth)),
            ("semantic_id", format!("{out}.semantic.png"), DynamicImage::ImageRgb8(ids)),
            ("cel", format!("{out}.cel.png"), DynamicImage::ImageRgb8(cel)),
        ]);
    }
    let pid = std::process::id();
    let mut files = Vec::new();
    let result = (|| {
        let mut stage = |path: String, bytes: &[u8]| -> std::io::Result<()> {
            let part = format!("{path}.{pid}.partial");
            let backup = format!("{path}.{pid}.backup");
            let existed = Path::new(&path).exists();
            files.push((path.clone(), part.clone(), backup.clone(), existed));
            let mut file = fs::File::create(part)?;
            file.write_all(bytes)?;
            file.sync_all()?;
            if existed {
                fs::copy(path, backup)?;
            }
            Ok(())
        };
        for (name, path, image) in outputs {
            let mut bytes = std::io::Cursor::new(Vec::new());
            image.write_to(&mut bytes, image::ImageFormat::Png).map_err(Error::other)?;
            let png = bytes.into_inner();
            sample[name] = json!({"blake3": blake3::hash(&png).to_hex().to_string(), "bytes": png.len(), "width": image.width(), "height": image.height()});
            stage(path, &png)?;
        }
        sample["sample_id"] = json!(blake3::hash(sample.to_string().as_bytes()).to_hex().to_string());
        stage(format!("{out}.sample.json"), sample.to_string().as_bytes())?;
        check_output_ownership(out, sample.get("cel").is_some())?;
        for (index, (path, part, ..)) in files.iter().enumerate() {
            if let Err(err) = fs::rename(part, path) {
                for (old, _, backup, existed) in &files[..index] {
                    if *existed {
                        let _ = fs::rename(backup, old);
                    } else {
                        let _ = fs::remove_file(old);
                    }
                }
                return Err(err);
            }
        }
        Ok(())
    })();
    for (_, part, backup, _) in files {
        let _ = fs::remove_file(part);
        let _ = fs::remove_file(backup);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_participating_meshes_wait_for_and_digest_slot_textures() {
        use bevy::gltf::GltfMaterialName;
        let mut app = App::new();
        app.add_plugins((bevy::app::TaskPoolPlugin::default(), AssetPlugin::default(), ImagePlugin::default()))
            .init_asset::<StandardMaterial>()
            .init_resource::<stage::core_eval::CoreFrameState>()
            .insert_resource(ActiveCutState { cut_name: Some("shot".into()), t: 0. })
            .init_resource::<PipelineStatus>()
            .init_resource::<CaptureReadiness>()
            .add_systems(Update, (material_slots::apply, readback).chain());
        let world = app.world_mut();
        let camera = world.spawn(Still::new("shot".into(), 0., 1, 1, "unused.png".into(), json!({}))).id();
        let material = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let root = world
            .spawn((
                IlTeatrinoTrack { cut: "other".into(), ..default() },
                material_slots::MaterialSlots { slots: BTreeMap::from([("paint".into(), "missing.png".into())]), ..default() },
            ))
            .id();
        let mesh = world.spawn((ChildOf(root), Mesh3d::default(), MeshMaterial3d(material), GltfMaterialName("paint".into()))).id();
        let check = |app: &mut App, visible: bool| {
            app.update();
            let world = app.world();
            assert!(world.get::<material_slots::AppliedSlot>(mesh).unwrap().texture.is_some());
            assert_eq!(world.resource::<CaptureReadiness>().assets_ready, !visible);
            let paths = &world.get::<Still>(camera).unwrap().digest_job.as_ref().unwrap().key;
            assert_eq!(paths.contains(&("missing.png".to_owned(), "texture".to_owned())), visible);
        };
        check(&mut app, false);
        app.world_mut().entity_mut(root).remove::<IlTeatrinoTrack>().insert(Visibility::Hidden);
        check(&mut app, false);
        app.world_mut().entity_mut(root).insert(Visibility::Inherited);
        app.world_mut().entity_mut(mesh).insert(RenderLayers::layer(2));
        check(&mut app, false);
        app.world_mut().entity_mut(mesh).remove::<RenderLayers>();
        check(&mut app, true);
    }

    #[test]
    fn independent_captures_cannot_replace_each_others_images() {
        use image::DynamicImage;
        use std::fs;
        let dir = std::env::temp_dir().join(format!("teatrino-ownership-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let out = dir.join("shot.png").to_string_lossy().into_owned();
        let still = || vec![DynamicImage::new_rgb8(1, 1)];
        let batch = || vec![DynamicImage::new_rgb8(2, 1), DynamicImage::new_rgba32f(2, 1), DynamicImage::new_rgb8(2, 1)];
        for suffix in [".depth.png", ".semantic.png", ".cel.png"] {
            let aux = format!("{out}{suffix}");
            publish(&aux, json!({}), still()).unwrap();
            let bytes = fs::read(&aux).unwrap();
            assert_eq!(publish(&out, json!({}), batch()).unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
            assert_eq!(fs::read(&aux).unwrap(), bytes);
            assert!(!std::path::Path::new(&out).exists());
            fs::remove_file(&aux).unwrap();
            fs::remove_file(format!("{aux}.sample.json")).unwrap();
        }
        publish(&out, json!({}), batch()).unwrap();
        publish(&out, json!({}), batch()).unwrap();
        for suffix in [".depth.png", ".semantic.png", ".cel.png"] {
            let aux = format!("{out}{suffix}");
            let bytes = fs::read(&aux).unwrap();
            assert_eq!(publish(&aux, json!({}), still()).unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
            assert_eq!(fs::read(&aux).unwrap(), bytes);
            fs::remove_file(aux).unwrap();
        }
        fs::remove_file(format!("{out}.sample.json")).unwrap();
        fs::remove_file(out).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn digest_reads_from_configured_asset_source_and_external_gltf_deps() {
        let mut app = App::new();
        app.add_plugins((
            bevy::app::TaskPoolPlugin::default(),
            bevy::asset::AssetPlugin { file_path: env!("CARGO_MANIFEST_DIR").into(), watch_for_changes_override: Some(false), ..default() },
        ));
        let server = app.world().resource::<AssetServer>();
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml")).unwrap();
        assert_eq!(asset_digest(server, "Cargo.toml").as_deref(), Some(blake3::hash(&bytes).to_hex().as_str()));
        assert!(asset_digest(server, "missing-file").is_none());

        let gltf = br#"{"asset":{"version":"2.0"},"buffers":[{"uri":"mesh.bin"}],"images":[{"uri":"tex/albedo.png"},{"uri":"data:image/png;base64,AAAA"}]}"#;
        let deps = gltf_external_dependencies("chars/hero.gltf", gltf);
        assert_eq!(deps, vec![("chars/mesh.bin".into(), "gltf_buffer"), ("chars/tex/albedo.png".into(), "gltf_image")]);
    }

    #[test]
    fn capture_waits_for_observable_pipeline_report_and_epoch() {
        let mut app = App::new();
        app.add_plugins(bevy::app::TaskPoolPlugin::default());
        app.insert_resource(ActiveCutState { cut_name: Some("cut".into()), t: 0.5 });
        app.init_resource::<PipelineStatus>();
        app.init_resource::<CaptureReadiness>();
        app.add_systems(Update, readback);
        let camera = app
            .world_mut()
            .spawn(Still {
                height: 1,
                path: "unused.png".into(),
                dispatched: false,
                since: std::time::Instant::now(),
                cut: "cut".into(),
                sample: 0.5,
                required_epoch: 3,
                target: Handle::default(),
                settings: json!({}),
                digest_job: None,
            })
            .id();
        app.update();
        assert!(!app.world().get::<Still>(camera).unwrap().dispatched);
        assert!(!app.world().resource::<CaptureReadiness>().pipeline_reported);
        assert_eq!(app.world_mut().query_filtered::<Entity, With<Screenshot>>().iter(app.world()).count(), 0);

        // Even with 0 waiting pipelines, capture waits until the required epoch has rendered.
        app.world().resource::<PipelineStatus>().record_report(0, 2);
        app.update();
        assert!(!app.world().get::<Still>(camera).unwrap().dispatched);
        assert!(app.world().resource::<CaptureReadiness>().blockers.iter().any(|b| b.starts_with("awaiting_epoch")));

        // Once the required epoch renders, capture dispatches immediately with zero fixed waits.
        app.world().resource::<PipelineStatus>().record_report(0, 3);
        app.update();
        assert!(app.world().get::<Still>(camera).unwrap().dispatched);
        assert_eq!(app.world_mut().query_filtered::<Entity, With<Screenshot>>().iter(app.world()).count(), 1);
    }

    #[test]
    fn pending_readback_is_retained_and_cancelled_when_sample_changes() {
        let mut app = App::new();
        app.add_plugins(bevy::app::TaskPoolPlugin::default());
        app.insert_resource(ActiveCutState { cut_name: Some("cut".into()), t: 0.5 });
        app.init_resource::<PipelineStatus>();
        app.init_resource::<CaptureReadiness>();
        app.add_systems(Update, readback);
        let camera = app
            .world_mut()
            .spawn(Still {
                height: 100,
                path: "unused.png".into(),
                dispatched: true,
                since: std::time::Instant::now(),
                cut: "cut".into(),
                sample: 0.5,
                required_epoch: 1,
                target: Handle::default(),
                settings: json!({}),
                digest_job: None,
            })
            .id();
        app.update();
        assert!(app.world().get::<Still>(camera).is_some());
        app.world_mut().resource_mut::<ActiveCutState>().t = 0.75;
        app.update();
        assert!(app.world().get_entity(camera).is_err());
    }

    #[test]
    fn screenshot_callback_publishes_atomic_png_and_sample_id_or_cancels() {
        use bevy::{
            asset::RenderAssetUsages,
            render::render_resource::{Extent3d, TextureDimension},
        };

        for changed in [false, true] {
            let mut app = App::new();
            app.add_plugins(bevy::app::TaskPoolPlugin::default());
            app.insert_resource(ActiveCutState { cut_name: Some("cut".into()), t: 0.5 });
            let status = PipelineStatus::default();
            status.record_report(0, 1);
            app.insert_resource(status);
            app.init_resource::<CaptureReadiness>();
            app.add_systems(Update, readback);
            let path = std::env::temp_dir().join(format!("il-teatrino-capture-{}-{changed}.png", std::process::id()));
            let record = path.with_extension("png.sample.json");
            let _ = std::fs::remove_file(&path);
            let _ = std::fs::remove_file(&record);
            let camera = app
                .world_mut()
                .spawn(Still {
                    height: 1,
                    path: path.to_string_lossy().into_owned(),
                    dispatched: false,
                    since: std::time::Instant::now(),
                    cut: "cut".into(),
                    sample: 0.5,
                    required_epoch: 1,
                    target: Handle::default(),
                    settings: json!({}),
                    digest_job: None,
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
            assert_eq!(record.exists(), !changed);
            if !changed {
                let record_json: serde_json::Value = serde_json::from_slice(&std::fs::read(&record).unwrap()).unwrap();
                assert_eq!(record_json["png"]["blake3"], blake3::hash(&std::fs::read(&path).unwrap()).to_hex().to_string());
                assert!(record_json["sample_id"].as_str().is_some_and(|s| s.len() == 64));
                assert_eq!(record_json["cut"], "cut");
                assert_eq!(record_json["digest_status"], "complete");
                assert!(record_json["renderer"].is_object() && record_json["assets"].is_object());
                std::fs::remove_file(&path).unwrap();
                std::fs::remove_file(&record).unwrap();
            }
        }
    }
}
