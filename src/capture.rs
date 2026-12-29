//! Fixed-aspect offscreen PBR still, independent of dock geometry and viewport helpers.
//!
//! Readiness is strictly observable (no fixed tick waits): capture proceeds only when
//! - all cut actors, LOD tiers, performance scores, and pending assets are ready,
//! - the renderer has reported zero waiting pipelines after at least one real render tick,
//! - the rendered epoch matches or exceeds the requested sample epoch,
//! - two consecutive frames drew identical scene inputs, and
//! - every participating asset, including external glTF dependencies, has a digest.
//!
//! The readback is discarded if the camera, frame, scene, materials, renderer settings or asset
//! bytes change before publication. Each PNG and its `<out>.sample.json` sidecar are bound to one
//! immutable sample (`sample_id` = BLAKE3 over the canonical payload + PNG hashes).

mod cel;
pub mod depth_pass;
mod draw_order;
pub mod export;
mod inputs;
mod publish;
pub use inputs::Followed;
#[cfg(test)]
pub(crate) use publish::trashed_names;
pub use publish::{clean, project_folder};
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
    /// The last picture that was published: its path, and the cut and take it belongs to. A preview has no take.
    pub last_photo: Option<serde_json::Value>,
    /// Why the last request was cancelled or could not be published. Kept until the next request.
    pub last_error: Option<String>,
}

#[derive(Resource, Default)]
struct ExtractedEpoch(u64);

pub fn install(app: &mut App) {
    use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderSystems, render_resource::PipelineCache};
    semantic_id_pass::install(app);
    draw_order::install(app);
    let status = PipelineStatus::default();
    app.insert_resource(status.clone());
    app.init_resource::<CaptureReadiness>()
        .init_resource::<export::Exporting>()
        .init_resource::<inputs::Followed>()
        .add_systems(PreUpdate, (export::step, (hide_gizmos, export::rest_view)).chain())
        .add_systems(Last, (watch, export::watch))
        .add_systems(PostUpdate, inputs::follow.after(TransformSystems::Propagate));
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

/// A photo and its take are of the same moment. Runs before [`readback`]. The cut is compared once the picture is rendered and until
/// it is published. That also finds edits from before, and a large cut costs no time while assets load.
pub fn compare(world: &mut World) {
    let waiting: Vec<_> = world
        .query::<(Entity, &Still)>()
        .iter(world)
        .filter(|(_, s)| s.dispatched)
        .filter_map(|(e, s)| Some((e, s.cut.clone(), s.frozen.as_ref()?["print"].clone())))
        .collect();
    for (e, cut, print) in waiting {
        // The name inside the cut, as everywhere in a request. It can be the id of another one.
        let cut = world.query::<(Entity, &IlTeatrinoCut)>().iter(world).find(|(_, c)| c.name == cut).map(|(e, _)| e);
        let now = cut.and_then(|cut| cuts::takes::freeze(world, cut));
        if now.is_none_or(|now| now["print"] != print)
            && let Some(mut still) = world.get_mut::<Still>(e)
        {
            still.edited = true;
        }
    }
}

/// Selection boxes and other editor lines share the layer of the scene, so a still would show them.
fn hide_gizmos(store: Option<ResMut<GizmoConfigStore>>, stills: Query<(), With<Still>>, mut hidden: Local<Vec<std::any::TypeId>>) {
    let Some(mut store) = store else { return };
    if stills.is_empty() == hidden.is_empty() {
        return;
    }
    if stills.is_empty() {
        for (_, config, _) in store.iter_mut().filter(|(id, ..)| hidden.contains(id)) {
            config.enabled = true;
        }
        hidden.clear();
    } else {
        for (id, config, _) in store.iter_mut().filter(|(_, config, _)| config.enabled) {
            config.enabled = false;
            hidden.push(*id);
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
struct AssetDigest {
    role: String,
    blake3: Option<String>,
    bytes: Option<usize>,
    missing: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct DigestResult {
    assets: BTreeMap<String, AssetDigest>,
    missing: Vec<String>,
    complete: bool,
}

#[derive(Clone)]
struct PendingDigest {
    key: Vec<(String, String)>,
    slot: Arc<Mutex<Option<DigestResult>>>,
    started: std::time::Instant,
}

type Batch = Arc<Mutex<Vec<Option<Result<image::DynamicImage, String>>>>>;

/// Everything fixed when the screenshots were requested.
struct Dispatched {
    fingerprint: String,
    sample: serde_json::Value,
    digest: DigestResult,
    batch: Batch,
    /// Second digest, taken after the last image arrived.
    recheck: Option<PendingDigest>,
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
    /// Everything that the cut shows, for its take. None for a preview.
    frozen: Option<serde_json::Value>,
    /// The cut has changed since, so the picture would not be that of the take.
    edited: bool,
    preview: bool,
    /// A frame of an export. It makes no take, and the export writes it.
    exported: bool,
    digest_job: Option<PendingDigest>,
    /// Scene inputs drawn by the previous frame.
    seen: Option<String>,
    /// The last two frames had the same inputs.
    steady: bool,
    /// For an export: the first frame, which can come after another cut.
    first: bool,
    /// More than the comparison of frames is pending.
    blocked: bool,
    /// For a photo: a frame since the request had other inputs.
    moved: bool,
    request: Option<Dispatched>,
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
            frozen: None,
            edited: false,
            preview: false,
            exported: false,
            digest_job: None,
            seen: None,
            steady: false,
            first: false,
            blocked: true,
            moved: false,
            request: None,
        }
    }
}

impl Still {
    fn with_target(mut self, target: Handle<Image>) -> Self {
        self.target = target;
        self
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
            let joined = normalize_relative(&format!("{base_dir}{}", percent_decode(uri)));
            deps.push((joined, role));
        }
    }
    deps
}

/// glTF URIs are percent-encoded, file names on disk are not.
fn percent_decode(uri: &str) -> String {
    let bytes = uri.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%').then(|| bytes.get(i + 1..i + 3)).flatten().and_then(|h| std::str::from_utf8(h).ok());
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(byte) => {
                out.push(byte);
                i += 3;
            }
            None => {
                out.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| uri.to_owned())
}

/// Resolve `.` and `..` while keeping an asset source prefix such as `embedded://`.
pub(crate) fn normalize_relative(path: &str) -> String {
    if let Some((source, rest)) = path.split_once("://") {
        return format!("{source}://{}", normalize_relative(rest));
    }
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

pub(crate) async fn read_source_bytes(server_source: &bevy::asset::io::AssetSource, rel: &std::path::Path) -> Option<Vec<u8>> {
    let mut reader = server_source.reader().read(rel).await.ok()?;
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).await.ok()?;
    Some(bytes)
}

/// A file as the project has it, by the path that a digest was made for.
pub async fn read_asset(server: &AssetServer, path: &str) -> Option<Vec<u8>> {
    let path = bevy::asset::AssetPath::try_parse(path).ok()?;
    let source = server.get_source(path.source()).ok()?;
    read_source_bytes(source, path.path()).await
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
        return PendingDigest { key, slot, started: std::time::Instant::now() };
    }
    let Some(server) = server else {
        let mut assets = BTreeMap::new();
        let mut missing = Vec::new();
        for (path, role) in &roots {
            assets.insert(path.clone(), AssetDigest { role: role.clone(), blake3: None, bytes: None, missing: true });
            missing.push(path.clone());
        }
        *slot.lock().unwrap() = Some(DigestResult { assets, missing, complete: false });
        return PendingDigest { key, slot, started: std::time::Instant::now() };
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
    PendingDigest { key, slot, started: std::time::Instant::now() }
}

#[operator(
    id = "il_teatrino.cut.capture",
    allows_undo = false,
    label = "Capture Active Cut",
    writes_disk,
    params(
        path(String, doc = "Output PNG path. A photo never replaces a file. Omit it for a new name in the photos folder of the project"),
        width(i64, default = 960, doc = "Pixels, 1 to 4096"),
        height(i64, default = 402, doc = "Pixels, 1 to 4096"),
        cel(bool, default = false, doc = "Also write depth, semantic ID and CelOutline PNGs"),
        preview(bool, default = false, doc = "Only a trial: it makes no take, and may replace another preview")
    ),
    description = "Photograph the active cut offscreen at width x height to path (PNG). Its settings are kept as a take of the cut."
)]
pub fn capture(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let request = match request(world, &params) {
        Ok(request) => request,
        Err(reason) => return refused(world, "capture", &reason),
    };
    let (cut, path) = (request.cut, request.path.clone());
    let preview = param_bool(&params, "preview", false);
    let Some(own) = world.get::<IlTeatrinoCut>(cut) else { return refused(world, "capture", "the cut is gone") };
    let (name, frame) = (own.name.clone(), (request.t.clamp(0., 1.) * own.duration_frames.saturating_sub(1) as f32).round() as u32);
    let frozen = if preview { None } else { cuts::takes::freeze(world, cut) };
    if !preview && frozen.is_none() {
        return refused(world, "capture", &format!("the settings of {name} cannot be kept, so there is no photo"));
    }
    let Some(camera) = world.run_system_cached_with(set_up, request).ok().flatten() else {
        return refused(world, "capture", "the camera cannot be set up");
    };
    if let Some(frozen) = &frozen {
        warn_poses(world, frozen);
    }
    if let Some(mut still) = world.get_mut::<Still>(camera) {
        still.preview = preview;
        still.frozen = frozen;
    }
    jackdaw_extension::op::report_to_caller(world, json!({"path": path, "cut": name, "frame": frame, "preview": preview}).to_string());
    OperatorResult::Finished
}
/// What to photograph, or why not.
fn request(world: &mut World, params: &OperatorParameters) -> Result<Request, String> {
    let state = world.resource::<ActiveCutState>();
    let (active, t) = (state.cut_name.clone(), state.t);
    let mut all = world.query::<(Entity, &IlTeatrinoCut)>();
    let (cut, own) = all.iter(world).find(|(_, c)| Some(&c.name) == active.as_ref()).map(|(e, c)| (e, c.clone())).ok_or(NO_CUT)?;
    let preview = param_bool(params, "preview", false);
    if !preview && all.iter(world).filter(|(_, c)| c.name == own.name).count() > 1 {
        return Err("another cut has the same name inside, so the take has no clear place. Give one of them another name".into());
    }
    let frame = (t.clamp(0., 1.) * own.duration_frames.saturating_sub(1) as f32).round() as u32;
    let path = match params.as_str("path") {
        Some(path) if path.ends_with(".png") => path.to_owned(),
        Some(_) => return Err("path must end in .png".into()),
        None if preview => return Err("a preview needs a path".into()),
        None => {
            let scene = world.get_resource::<jackdaw_extension::document::SceneFilePath>().and_then(|s| s.path.clone());
            publish::free_path(&scene.ok_or("save the scene first, or give a path")?, &own.name, frame)?
        }
    };
    if world.get_resource::<export::Exporting>().is_some_and(export::Exporting::running) {
        return Err(export::RUNNING.into());
    }
    if world.query::<&Still>().iter(world).next().is_some() {
        return Err("another capture is still running".into());
    }
    let size = [params.as_int("width").unwrap_or(960), params.as_int("height").unwrap_or(402)];
    if size.iter().any(|v| !(1..=4096).contains(v)) {
        return Err("width and height must be from 1 to 4096".into());
    }
    let cel = param_bool(params, "cel", false);
    publish::recover(&path)
        .and_then(|()| publish::check_output_ownership(&path, cel))
        .and_then(|()| publish::check_free(&path, cel, preview))
        .map_err(|err| format!("{path} cannot be used: {err}"))?;
    Ok(Request { cut, t, size: UVec2::new(size[0] as u32, size[1] as u32), cel, path })
}
/// Poses from these commands are not saved anywhere, so a take could not bring them back. Who is not in shot has no pose in the picture.
fn warn_poses(world: &mut World, frozen: &serde_json::Value) {
    let mut all = world.query::<(&Name, Option<&jackdaw_extension::scene::SceneNodeId>, &canonical::playback::CanonicalPlayback)>();
    let posed = all.iter(world).filter(|(.., p)| p.pose.is_some() || p.clip.is_some());
    let shown = posed.filter(|(_, id, _)| !id.is_some_and(|id| frozen["nodes"][cuts::key(id)]["values"]["shown"] == false));
    let mut who: Vec<_> = shown.map(|(name, ..)| name.to_string()).collect();
    who.sort();
    if !who.is_empty() {
        let who = who.join(", ");
        jackdaw_extension::op::warn_caller(
            world,
            format!("the pose of {who} comes from canonical.apply_pose_json or canonical.play_clip, which is not part of a take"),
        );
    }
}

/// One picture of a cut at a playhead that is already set.
struct Request {
    cut: Entity,
    t: f32,
    size: UVec2,
    cel: bool,
    path: String,
}
/// Make the camera for a picture. [`readback`] does the rest, once everything is ready.
#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
fn set_up(
    In(Request { cut, t, size, cel, path }): In<Request>,
    mut commands: Commands,
    cuts: Query<(&IlTeatrinoCut, Option<&camera::IlTeatrinoLens>)>,
    named: Query<(&Name, &GlobalTransform)>,
    post: Res<post_process::ActivePostProcess>,
    mut images: ResMut<Assets<Image>>,
    mut preview: ResMut<stage::preview::PreviewLayer>,
    layers: Query<&bevy::camera::visibility::RenderLayers>,
    pipelines: Res<PipelineStatus>,
    followed: Option<Res<inputs::Followed>>,
) -> Option<Entity> {
    let (cut, lens) = cuts.get(cut).ok()?;
    let (w, h) = (size.x, size.y);
    let target = images.add(Image::new_target_texture(w, h, TextureFormat::Rgba8UnormSrgb, None));
    let follow_pos = followed.and_then(|f| f.of(&cut.name)).or_else(|| resolve_follow_pos(lens, &named));
    let cam_sample = camera::sample_cut_camera(cut, lens, t, follow_pos);
    let required_epoch = preview.bump_epoch();
    pipelines.submit_epoch(required_epoch);
    let projection = Projection::Perspective(PerspectiveProjection { fov: cam_sample.fov_deg.to_radians(), near: 0.05, far: 500., ..default() });
    let mut settings = inputs::camera_settings(&cam_sample, &post.0);
    settings.as_object_mut().unwrap().extend(
        [
            ("width", json!(w)),
            ("height", json!(h)),
            ("format", json!("Rgba8UnormSrgb")),
            ("msaa", json!("off")),
            ("ambient", json!(400.)),
            ("clear", json!([0.62, 0.68, 0.74])),
            ("near", json!(0.05)),
            ("far", json!(500.)),
        ]
        .map(|(key, value)| (key.to_owned(), value)),
    );
    let cam = commands
        .spawn((
            jackdaw_extension::EditorEntity,
            Camera3d::default(),
            Camera { order: -5, clear_color: ClearColorConfig::Custom(Color::srgb(0.62, 0.68, 0.74)), ..default() },
            RenderTarget::from(target.clone()),
            Msaa::Off,
            bevy::render::view::NoIndirectDrawing,
            AmbientLight { brightness: 400., ..default() },
            projection.clone(),
            cam_sample.to_transform(),
            Still::new(cut.name.clone(), t, required_epoch, h, path, settings).with_target(target),
        ))
        .id();
    if cel {
        semantic_id_pass::spawn(&mut commands, cam, &mut images, size, projection, &layers);
    }
    post_process::apply_post_to_camera(&mut commands, cam, &post.0, cam_sample.eye.distance(cam_sample.target));
    Some(cam)
}

#[operator(
    id = "il_teatrino.cut.readiness",
    allows_undo = false,
    label = "Capture Readiness",
    params(),
    description = "Report observable asset, digest, and GPU pipeline readiness status, and the progress of an export."
)]
pub fn readiness(In(_): In<OperatorParameters>, readiness: Res<CaptureReadiness>, exporting: Res<export::Exporting>, mut commands: Commands) -> OperatorResult {
    let mut summary = json!(&*readiness);
    summary["export"] = json!(exporting.report());
    let summary = summary.to_string();
    commands.queue(move |world: &mut World| jackdaw_extension::op::report_to_caller(world, summary));
    OperatorResult::Finished
}

/// Update runs before preview writes and visibility propagation. Resolve the
/// requested cut directly instead of reading last frame's InheritedVisibility.
#[derive(bevy::ecs::system::SystemParam)]
pub struct CaptureScope<'w, 's> {
    parents: Query<'w, 's, &'static ChildOf>,
    #[expect(clippy::type_complexity, reason = "Bevy query")]
    visibility: Query<'w, 's, (Option<&'static Visibility>, Option<&'static stage::preview::PreviewPose>, Option<&'static Shown<IlTeatrinoTrack>>)>,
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

/// Whether an actor has everything that its cut shows.
fn actor_ready(
    bound: Option<&BoundTrack>,
    character: Option<&Shown<humanoid::IlTeatrinoCharacter>>,
    detail: Option<&detail::Detail>,
    score: Option<&performance::Score>,
) -> bool {
    bound.is_some()
        && (character.is_none_or(|c| c.avatar.is_empty()) || detail.is_some_and(|d| d.ready))
        && (character.is_none_or(|c| c.performance.is_empty()) || score.is_some())
}
/// Actors by their permanent id. The engine keeps them in an order that can change from one start to the next.
fn by_id<'a, T>(all: impl Iterator<Item = T>, id: impl Fn(&T) -> Option<&'a jackdaw_extension::scene::SceneNodeId>) -> Vec<T> {
    let mut all: Vec<_> = all.collect();
    all.sort_by_key(|a| id(a).map_or(u64::MAX, |id| id.0));
    all
}
/// Whether the actors of a cut that is on screen are loaded.
#[expect(clippy::type_complexity, reason = "Bevy query")]
pub fn cast_ready(
    In(cut): In<String>,
    actors: Query<(
        &Shown<IlTeatrinoTrack>,
        Option<&BoundTrack>,
        Option<&Shown<humanoid::IlTeatrinoCharacter>>,
        Option<&detail::Detail>,
        Option<&performance::Score>,
        Has<stage::PendingClip>,
    )>,
    standing: Query<(&Shown<humanoid::IlTeatrinoCharacter>, Option<&detail::Detail>, Option<&InheritedVisibility>), Without<Shown<IlTeatrinoTrack>>>,
) -> bool {
    // An actor that this cut does not move has no track, but its model can still load. It gets its detail level after that.
    let there = |d: &detail::Detail| d.ready || !d.error.is_empty();
    let mut standing = standing.iter().filter(|(c, _, seen)| !c.avatar.is_empty() && seen.is_none_or(|v| v.get()));
    standing.all(|(_, d, _)| d.is_some_and(there))
        && actors.iter().filter(|(t, ..)| t.cut == cut).all(|(_, b, c, d, score, pending)| !pending && actor_ready(b, c, d, score))
}

const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

fn timeout_reason(readiness: &CaptureReadiness) -> String {
    let mut reason = format!("readiness timeout, waiting for {}", readiness.blockers.join(", "));
    if !readiness.missing_assets.is_empty() {
        reason += &format!(". Missing assets: {}", readiness.missing_assets.join(", "));
    }
    reason
}

/// Look at what the renderer takes for a photo, at the end of every update. During an update this cannot be seen, because Jackdaw has
/// the actors where the document has them for a while. Frames are compared only once nothing else is pending. [`export::watch`] does
/// this for an export.
pub fn watch(mut stills: Query<&mut Still>, inputs: inputs::SceneInputs, scope: CaptureScope) {
    for mut still in stills.iter_mut().filter(|s| !s.exported) {
        if !still.dispatched && still.blocked {
            (still.seen, still.steady) = (None, false);
            continue;
        }
        let drawn = inputs.fingerprint(&still.cut, &scope);
        if still.dispatched {
            still.moved |= still.request.as_ref().is_some_and(|r| r.fingerprint != drawn);
        } else {
            still.steady = still.seen.as_ref() == Some(&drawn);
            still.seen = Some(drawn);
        }
    }
}

#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub fn readback(
    mut commands: Commands,
    mut cameras: Query<(Entity, &mut Still, Option<&AuxiliaryPasses>)>,
    scope: CaptureScope,
    inputs: inputs::SceneInputs,
    slots: Query<(Entity, &material_slots::AppliedSlot)>,
    state: Res<ActiveCutState>,
    pipelines: Res<PipelineStatus>,
    mut readiness_out: ResMut<CaptureReadiness>,
    server: Option<Res<AssetServer>>,
    sources: Query<(Entity, &jackdaw_extension::scene::GltfSource, Option<&jackdaw_extension::scene::SceneNodeId>)>,
    garments: Query<(Entity, &canonical::GarmentSlotRoot)>,
    props: Query<(Entity, &canonical::PropSocketRoot)>,
    pending_clips: Query<&Shown<IlTeatrinoTrack>, With<stage::PendingClip>>,
    resolved_actors: Query<(
        &Shown<IlTeatrinoTrack>,
        &Shown<humanoid::IlTeatrinoCharacter>,
        &humanoid::RigBindings,
        Option<&RigProfile>,
        Option<&detail::Detail>,
    )>,
    actors: Query<(
        &Shown<IlTeatrinoTrack>,
        Option<&BoundTrack>,
        Option<&Shown<humanoid::IlTeatrinoCharacter>>,
        Option<&detail::Detail>,
        Option<&performance::Score>,
        Option<&constraints::ConstraintDiagnostics>,
        Option<&canonical::diagnostics::FkDiagnostics>,
        Option<&jackdaw_extension::scene::SceneNodeId>,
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
            last_error: readiness_out.last_error.take(),
            last_photo: readiness_out.last_photo.take(),
            ..default()
        };
        return;
    }

    for (e, mut still, passes) in &mut cameras {
        let edited = still.edited.then(|| format!("the cut was edited {}", if still.exported { "during the export" } else { "while the photo was waiting" }));
        let failure =
            inputs.changed(&still, &state).map(str::to_owned).or(edited).or_else(|| (still.since.elapsed() > TIMEOUT).then(|| timeout_reason(&readiness_out)));
        let mut fail = |commands: &mut Commands, path: &str, reason: String| {
            error!("Capture cancelled: {reason}: {path}");
            readiness_out.last_error = Some(format!("{path}: {reason}"));
            commands.entity(e).try_despawn();
        };
        if let Some(reason) = failure {
            fail(&mut commands, &still.path, reason);
            continue;
        }
        // Keep the pending camera until every image has arrived and its inputs are confirmed. An export does that itself.
        if still.dispatched && still.exported {
            continue;
        }
        if still.dispatched {
            let still = &mut *still;
            let Some(request) = still.request.as_mut() else { continue };
            if still.moved {
                fail(&mut commands, &still.path, "scene or material inputs changed".into());
                continue;
            }
            if request.batch.lock().unwrap().iter().any(Option::is_none) {
                continue;
            }
            let key = still.digest_job.as_ref().map(|job| job.key.clone()).unwrap_or_default();
            // Reading the files takes at least until the next update, so [`watch`] has seen the scene once more by then.
            let Some(job) = &request.recheck else {
                request.recheck = Some(spawn_digest_job(server.as_deref(), key));
                continue;
            };
            let Some(digest) = job.slot.lock().unwrap().clone() else { continue };
            if digest != request.digest {
                fail(&mut commands, &still.path, "asset files changed".into());
                continue;
            }
            let images: Result<Vec<_>, _> = request.batch.lock().unwrap().iter_mut().filter_map(Option::take).collect();
            let images = match images {
                Ok(images) => images,
                Err(err) => {
                    fail(&mut commands, &still.path, err);
                    continue;
                }
            };
            let sample_id = match publish::check_free(&still.path, passes.is_some(), still.preview)
                .and_then(|()| publish::publish(&still.path, request.sample.take(), images))
            {
                Ok(id) => id,
                Err(err) => {
                    fail(&mut commands, &still.path, format!("cannot publish: {err}"));
                    continue;
                }
            };
            commands.entity(e).try_despawn();
            let (path, cut, t) = (still.path.clone(), still.cut.clone(), still.sample);
            let frozen = still.frozen.take();
            commands.queue(move |world: &mut World| {
                let take = frozen.map(|frozen| cuts::takes::photographed(world, &cut, &frozen, json!({"path": path, "t": t, "sample_id": sample_id})));
                let mut readiness = world.resource_mut::<CaptureReadiness>();
                if let Some(Err(reason)) = &take {
                    error!("{path} was published without a take: {reason}");
                    readiness.last_error = Some(format!("{path} has no take: {reason}"));
                }
                readiness.last_photo = Some(json!({"path": path, "cut": cut, "t": t, "take": take.and_then(Result::ok)}));
            });
            continue;
        }

        let mut blockers = Vec::new();
        let actors_ready = actors.iter().filter(|(t, ..)| t.cut == still.cut).all(|(_, b, c, d, score, ..)| actor_ready(b, c, d, score));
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
        for (_, g, _) in sources.iter().filter(|(e, ..)| scope.includes(*e, &still.cut)) {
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
        // Retry an incomplete result, since a missing file can still be exported or restored.
        let stale = |job: &PendingDigest| {
            job.key != asset_refs || (job.started.elapsed().as_secs() >= 1 && job.slot.lock().unwrap().as_ref().is_some_and(|d| !d.complete))
        };
        if still.digest_job.as_ref().is_none_or(stale) {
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
        if digests_ready && !digests_complete {
            blockers.push(format!("missing_assets:{}", missing_assets.len()));
        }
        // Whole frames are compared at the end of each update, by [`watch`] or [`export::watch`].
        still.blocked = !blockers.is_empty();
        if blockers.is_empty() && !still.steady {
            blockers.push("scene_settling".to_owned());
        }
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
            last_error: None,
            last_photo: readiness_out.last_photo.take(),
        };

        if !blockers.is_empty() {
            continue;
        }

        still.dispatched = true;
        let actors = by_id(actors.iter().filter(|(t, ..)| t.cut == still.cut), |a| a.7);
        let levels: Vec<_> = actors
            .iter()
            .filter_map(|(_, b, c, d, ..)| {
                let (b, c, d) = ((*b)?, (*c)?, (*d)?);
                Some(json!({"avatar": c.avatar, "level": d.current, "pixels": d.pixels, "seconds": b.seconds}))
            })
            .collect();
        let constraint_report: Vec<_> = actors
            .iter()
            .filter_map(|(_, _, _, _, _, diag, ..)| {
                diag.map(|d| {
                    json!({
                        "socket_gaps_m": d.socket_gaps_m,
                        "contact_residuals": d.contact_residuals,
                        "contact_problems": d.contact_problems,
                        "look_at_error_deg": d.look_at_error_deg,
                        "aim_at_error_deg": d.aim_at_error_deg,
                        "cycle_error": d.cycle_error,
                    })
                })
            })
            .collect();
        let fk_report: Vec<_> = actors
            .iter()
            .filter_map(|(_, _, _, _, _, _, fk, _)| {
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
            "materials": inputs.bindings(&still.cut, &scope),
            "assets": digest.assets.clone(),
            "models": export::model_map(sources.iter().filter_map(|(_, g, id)| Some((id?, g)))),
            "digest_status": "complete",
            // The print of a take is that of its settings.
            "settings": still.frozen.as_ref().map(|f| f["print"].clone()),
            "preview": still.preview,
        });
        let mut targets = vec![still.target.clone()];
        if let Some(passes) = passes {
            targets.extend(passes.targets.clone());
        }
        // GPU callbacks may arrive in any order. Keep each batch scoped to this request.
        let batch: Batch = Arc::new(Mutex::new(vec![None; targets.len()]));
        let fingerprint = still.seen.clone().unwrap_or_default();
        still.request = Some(Dispatched { fingerprint, sample, digest, batch: batch.clone(), recheck: None });
        for (index, target) in targets.into_iter().enumerate() {
            let batch = batch.clone();
            commands.spawn(Screenshot::image(target)).observe(move |event: On<ScreenshotCaptured>| {
                let image = event.image.clone().try_into_dynamic().map_err(|err| format!("unsupported capture format: {err}"));
                batch.lock().unwrap()[index] = Some(image);
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_has_its_actors_in_the_same_order_in_every_session() {
        let [a, b] = [3, 8].map(jackdaw_extension::scene::SceneNodeId);
        for all in [[Some(&a), None, Some(&b)], [None, Some(&b), Some(&a)]] {
            assert_eq!(by_id(all.into_iter(), |id| *id).iter().map(|id| id.map(|id| id.0)).collect::<Vec<_>>(), [Some(3), Some(8), None]);
        }
    }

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
        app.add_systems(Update, readback).add_systems(Last, watch);
        let camera = app.world_mut().spawn(Still::new("cut".into(), 0.5, 3, 1, "unused.png".into(), json!({}))).id();
        app.update();
        assert!(!app.world().get::<Still>(camera).unwrap().dispatched);
        assert!(!app.world().resource::<CaptureReadiness>().pipeline_reported);
        assert_eq!(app.world_mut().query_filtered::<Entity, With<Screenshot>>().iter(app.world()).count(), 0);

        // Even with 0 waiting pipelines, capture waits until the required epoch has rendered.
        app.world().resource::<PipelineStatus>().record_report(0, 2);
        app.update();
        assert!(!app.world().get::<Still>(camera).unwrap().dispatched);
        assert!(app.world().resource::<CaptureReadiness>().blockers.iter().any(|b| b.starts_with("awaiting_epoch")));

        // The epoch has rendered. Two frames show that the scene draws the same inputs twice, and the next one asks for the picture.
        app.world().resource::<PipelineStatus>().record_report(0, 3);
        for _ in 0..2 {
            app.update();
            assert_eq!(app.world().resource::<CaptureReadiness>().blockers, ["scene_settling"]);
        }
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
        let camera = app.world_mut().spawn(Still { dispatched: true, ..Still::new("cut".into(), 0.5, 1, 100, "unused.png".into(), json!({})) }).id();
        app.update();
        assert!(app.world().get::<Still>(camera).is_some());
        app.world_mut().resource_mut::<ActiveCutState>().t = 0.75;
        app.update();
        assert!(app.world().get_entity(camera).is_err());
    }

    #[test]
    fn an_edit_cancels_a_photo_that_waits() {
        let mut app = App::new();
        app.add_plugins(bevy::app::TaskPoolPlugin::default());
        app.insert_resource(ActiveCutState { cut_name: Some("cut".into()), t: 0.5 }).init_resource::<PipelineStatus>().init_resource::<CaptureReadiness>();
        app.add_systems(Update, (compare, readback).chain());
        let cut = app.world_mut().spawn(IlTeatrinoCut { name: "cut".into(), ..default() }).id();
        let frozen = cuts::takes::freeze(app.world_mut(), cut);
        let still = Still { dispatched: true, frozen, ..Still::new("cut".into(), 0.5, 1, 100, "unused.png".into(), json!({})) };
        let camera = app.world_mut().spawn(still).id();
        // A note is not in the picture.
        app.world_mut().get_mut::<IlTeatrinoCut>(cut).unwrap().notes = "x".into();
        app.update();
        assert!(app.world().get::<Still>(camera).is_some());
        app.world_mut().get_mut::<IlTeatrinoCut>(cut).unwrap().start_eye = Vec3::ONE;
        app.update();
        assert!(app.world().get_entity(camera).is_err());
        assert!(app.world().resource::<CaptureReadiness>().last_error.as_ref().unwrap().contains("edited"));
    }

    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Change {
        None,
        Sample,
        Camera,
        Post,
        Transform,
        Material,
        Light,
        Revision,
        File,
    }

    fn pixel(value: u8) -> Image {
        Image::new_fill(
            bevy::render::render_resource::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            bevy::render::render_resource::TextureDimension::D2,
            &[value, 0, 0, 255],
            TextureFormat::Rgba8UnormSrgb,
            bevy::asset::RenderAssetUsages::default(),
        )
    }

    /// Update until the pending camera is dispatched or gone.
    fn settle(app: &mut App, camera: Entity, done: impl Fn(&World) -> bool) {
        let start = std::time::Instant::now();
        while !done(app.world()) {
            app.update();
            assert!(start.elapsed().as_secs() < 20, "{:?} {:?}", app.world().get_entity(camera).is_ok(), app.world().resource::<CaptureReadiness>());
            std::thread::yield_now();
        }
    }

    #[test]
    fn readback_publishes_matching_hashes_or_cancels_when_any_input_changes() {
        use Change::*;
        for change in [None, Sample, Camera, Post, Transform, Material, Light, Revision, File] {
            let dir = std::env::temp_dir().join(format!("il-teatrino-inputs-{}-{change:?}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("prop.bin"), "one").unwrap();
            let mut app = App::new();
            app.add_plugins((bevy::app::TaskPoolPlugin::default(), AssetPlugin { file_path: dir.to_string_lossy().into_owned(), ..default() }))
                .init_asset::<StandardMaterial>()
                .insert_resource(ActiveCutState { cut_name: Some("cut".into()), t: 0.5 })
                .init_resource::<post_process::ActivePostProcess>()
                .init_resource::<stage::preview::PreviewLayer>()
                .init_resource::<CaptureReadiness>()
                .add_systems(Update, readback)
                .add_systems(Last, watch);
            let status = PipelineStatus::default();
            status.record_report(0, 0);
            app.insert_resource(status);
            let world = app.world_mut();
            let cut = world.spawn(IlTeatrinoCut { name: "cut".into(), ..default() }).id();
            let material = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
            let mesh = world.spawn((Mesh3d::default(), MeshMaterial3d(material.clone()), GlobalTransform::IDENTITY)).id();
            let light = world.spawn(DirectionalLight::default()).id();
            world.spawn(jackdaw_extension::scene::GltfSource { path: "prop.bin".into(), scene_index: 0 });
            let sample = camera::sample_cut_camera(world.get::<IlTeatrinoCut>(cut).unwrap(), Option::None, 0.5, Option::None);
            let settings = inputs::camera_settings(&sample, &default());
            let path = dir.join("shot.png");
            let record = dir.join("shot.png.sample.json");
            let camera = world.spawn(Still::new("cut".into(), 0.5, 0, 1, path.to_string_lossy().into_owned(), settings)).id();
            settle(&mut app, camera, |w| w.get::<Still>(camera).unwrap().dispatched);
            let world = app.world_mut();
            let screenshot = world.query_filtered::<Entity, With<Screenshot>>().single(world).unwrap();
            match change {
                None => {}
                Sample => world.resource_mut::<ActiveCutState>().t = 0.75,
                Camera => world.get_mut::<IlTeatrinoCut>(cut).unwrap().start_fov += 5.,
                Post => world.resource_mut::<post_process::ActivePostProcess>().0.enabled = true,
                Transform => *world.get_mut::<GlobalTransform>(mesh).unwrap() = GlobalTransform::from_xyz(1., 0., 0.),
                Material => world.resource_mut::<Assets<StandardMaterial>>().get_mut(&material).unwrap().perceptual_roughness = 0.1,
                Light => world.get_mut::<DirectionalLight>(light).unwrap().illuminance = 1.,
                Revision => {
                    world.resource_mut::<stage::preview::PreviewLayer>().bump_epoch();
                }
                File => std::fs::write(dir.join("prop.bin"), "two").unwrap(),
            }
            world.trigger(ScreenshotCaptured { entity: screenshot, image: pixel(255) });
            settle(&mut app, camera, |w| w.get_entity(camera).is_err());
            assert_eq!((path.exists(), record.exists()), (change == None, change == None), "{change:?}");
            assert_eq!(app.world().resource::<CaptureReadiness>().last_error.is_none(), change == None);
            if change == None {
                let sample: serde_json::Value = serde_json::from_slice(&std::fs::read(&record).unwrap()).unwrap();
                assert_eq!(sample["png"]["blake3"], blake3::hash(&std::fs::read(&path).unwrap()).to_hex().as_str());
                assert_eq!(sample["assets"]["prop.bin"]["blake3"], blake3::hash(b"one").to_hex().as_str());
                assert_eq!(sample["sample_id"].as_str().unwrap().len(), 64);
                assert_eq!(sample["digest_status"], "complete");
            }
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    /// During an update, Jackdaw has the actors where the document has them for a while. Only the end of the update is drawn.
    #[test]
    fn a_photo_is_compared_as_it_is_drawn_and_not_during_an_update() {
        #[derive(Resource)]
        struct Places([f32; 2]);
        // Whether the mesh is elsewhere in every second update: only during it, or only at its end.
        for (during, end) in [(true, false), (false, true)] {
            let dir = std::env::temp_dir().join(format!("il-teatrino-during-{}-{during}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            let mut app = App::new();
            app.add_plugins((bevy::app::TaskPoolPlugin::default(), AssetPlugin::default()))
                .insert_resource(ActiveCutState { cut_name: Some("cut".into()), t: 0. })
                .insert_resource(Places([0.; 2]))
                .init_resource::<CaptureReadiness>();
            let status = PipelineStatus::default();
            status.record_report(0, 0);
            app.insert_resource(status);
            let put = |at: usize| {
                move |places: Res<Places>, mut meshes: Query<&mut GlobalTransform, With<Mesh3d>>| {
                    meshes.iter_mut().for_each(|mut t| *t = GlobalTransform::from_xyz(places.0[at], 0., 0.));
                }
            };
            app.add_systems(Update, (put(0), readback).chain()).add_systems(PostUpdate, put(1));
            app.add_systems(Last, watch);
            app.world_mut().spawn((Mesh3d::default(), GlobalTransform::IDENTITY));
            let path = dir.join("shot.png");
            let camera = app.world_mut().spawn(Still::new("cut".into(), 0., 0, 1, path.to_string_lossy().into_owned(), json!({}))).id();
            let mut updates = 0.;
            let mut update = |app: &mut App, end: bool| {
                updates += 1.;
                app.insert_resource(Places([if during { updates } else { 0. }, if end { updates } else { 0. }]));
                app.update();
            };
            for _ in 0..2000 {
                update(&mut app, false);
                if app.world().get::<Still>(camera).is_none_or(|s| s.dispatched) {
                    break;
                }
                std::thread::yield_now();
            }
            let world = app.world_mut();
            let screenshot = world.query_filtered::<Entity, With<Screenshot>>().single(world).expect("the photo was never asked for");
            update(&mut app, end);
            app.world_mut().trigger(ScreenshotCaptured { entity: screenshot, image: pixel(255) });
            let start = std::time::Instant::now();
            while app.world().get_entity(camera).is_ok() {
                update(&mut app, false);
                assert!(start.elapsed().as_secs() < 20);
                std::thread::yield_now();
            }
            assert_eq!(path.exists(), !end, "{:?}", app.world().resource::<CaptureReadiness>().last_error);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn missing_assets_block_publication_until_restored() {
        let dir = std::env::temp_dir().join(format!("il-teatrino-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("hero.gltf"), r#"{"buffers":[{"uri":"hero%20mesh.bin"}]}"#).unwrap();
        let mut app = App::new();
        app.add_plugins((bevy::app::TaskPoolPlugin::default(), AssetPlugin { file_path: dir.to_string_lossy().into_owned(), ..default() }))
            .insert_resource(ActiveCutState { cut_name: Some("cut".into()), t: 0. })
            .init_resource::<CaptureReadiness>()
            .add_systems(Update, readback)
            .add_systems(Last, watch);
        let status = PipelineStatus::default();
        status.record_report(0, 0);
        app.insert_resource(status);
        app.world_mut().spawn(jackdaw_extension::scene::GltfSource { path: "hero.gltf".into(), scene_index: 0 });
        let camera = app.world_mut().spawn(Still::new("cut".into(), 0., 0, 1, "unused.png".into(), json!({}))).id();
        settle(&mut app, camera, |w| w.resource::<CaptureReadiness>().digests_ready);
        let readiness = app.world().resource::<CaptureReadiness>();
        assert_eq!(readiness.missing_assets, ["hero mesh.bin"]);
        assert_eq!(readiness.blockers, ["missing_assets:1"]);
        assert!(!readiness.digests_complete);
        let mut timed_out = app.world_mut().entity_mut(camera).take::<Still>().unwrap();
        timed_out.since -= TIMEOUT;
        app.world_mut().entity_mut(camera).insert(timed_out);
        app.update();
        app.update();
        assert!(app.world().get_entity(camera).is_err());
        assert!(app.world().resource::<CaptureReadiness>().last_error.as_ref().unwrap().contains("hero mesh.bin"));

        // A dependency restored while the request waits is picked up by the retry.
        let camera = app.world_mut().spawn(Still::new("cut".into(), 0., 0, 1, "unused.png".into(), json!({}))).id();
        settle(&mut app, camera, |w| w.resource::<CaptureReadiness>().digests_ready);
        std::fs::write(dir.join("hero mesh.bin"), "mesh").unwrap();
        settle(&mut app, camera, |w| w.get::<Still>(camera).unwrap().dispatched);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_batch_publishes_once_when_callbacks_arrive_out_of_order() {
        let dir = std::env::temp_dir().join(format!("il-teatrino-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut app = App::new();
        app.add_plugins((bevy::app::TaskPoolPlugin::default(), AssetPlugin::default()))
            .init_asset::<Image>()
            .insert_resource(ActiveCutState { cut_name: Some("cut".into()), t: 0. })
            .init_resource::<CaptureReadiness>()
            .add_systems(Update, readback)
            .add_systems(Last, watch);
        let status = PipelineStatus::default();
        status.record_report(0, 0);
        app.insert_resource(status);
        let world = app.world_mut();
        let targets = [0, 1, 2].map(|_| world.resource_mut::<Assets<Image>>().add(pixel(0)));
        let path = dir.join("shot.png");
        let still = Still::new("cut".into(), 0., 0, 1, path.to_string_lossy().into_owned(), json!({})).with_target(targets[0].clone());
        let camera = world.spawn((still, AuxiliaryPasses::for_targets([targets[1].clone(), targets[2].clone()]))).id();
        settle(&mut app, camera, |w| w.get::<Still>(camera).unwrap().dispatched);
        let world = app.world_mut();
        let shots: Vec<_> = world.query::<(Entity, &Screenshot)>().iter(world).map(|(e, s)| (e, s.0.clone())).collect();
        let find = |i: usize| shots.iter().find(|(_, t)| matches!(t, RenderTarget::Image(image) if image.handle == targets[i])).unwrap().0;
        let depth = Image::new_fill(
            bevy::render::render_resource::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            bevy::render::render_resource::TextureDimension::D2,
            &[0; 16],
            TextureFormat::Rgba32Float,
            bevy::asset::RenderAssetUsages::default(),
        );
        for (index, image) in [(2, pixel(64)), (1, depth), (0, pixel(200))] {
            app.update();
            assert!(!path.exists());
            app.world_mut().trigger(ScreenshotCaptured { entity: find(index), image });
        }
        settle(&mut app, camera, |w| w.get_entity(camera).is_err());
        assert_eq!(image::open(&path).unwrap().into_rgb8().get_pixel(0, 0).0, [200, 0, 0]);
        assert_eq!(image::open(dir.join("shot.png.semantic.png")).unwrap().into_rgb8().get_pixel(0, 0).0, [64, 0, 0]);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 5);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
