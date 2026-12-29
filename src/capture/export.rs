//! A cut as numbered pictures. Each frame is a photo without a take, and goes through the same checks.
//!
//! A picture takes a few updates of the editor to come back from the renderer. Nothing can change it on its way, so the next frame is
//! set up meanwhile. The files are read again for each frame, and once more at the end.
//!
//! The frames are written to `NAME.partial`. `sequence.json` and the final name come last, so a folder without `.partial` is complete.
//! An export that stops keeps its folder, with the reason in `stopped.json`.
use super::*;
use jackdaw_extension::scene::{GltfSource, SceneNodeId};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};

/// The end of the name of a folder that is not complete.
pub const PARTIAL: &str = ".partial";
pub const RUNNING: &str = "frames are being exported. Wait for them, or stop them with cut.export_stop";

/// The export that runs, and what became of the last one.
#[derive(Resource, Default)]
pub struct Exporting {
    job: Option<Job>,
    last: Option<serde_json::Value>,
    /// What the panel says instead, until the next export.
    said: Option<String>,
}
struct Job {
    cut: String,
    node: Option<String>,
    entity: Entity,
    take: Option<u32>,
    /// Everything that the cut showed at the start. Every frame has to show the same.
    frozen: serde_json::Value,
    /// The same for the models of the scene.
    models: serde_json::Value,
    duration: u32,
    /// The first frame and the last.
    range: [u32; 2],
    size: UVec2,
    folder: PathBuf,
    partial: PathBuf,
    /// The cut and the playhead before.
    before: (Option<String>, f32),
    camera: Option<Entity>,
    /// Whether the picture of this camera is right, once that is known.
    confirmed: Option<Result<(), String>>,
    /// Pictures on their way back, in the order of the frames.
    drawn: VecDeque<Drawn>,
    /// The files after the last frame.
    recheck: Option<PendingDigest>,
    frames: Vec<serde_json::Value>,
    assets: serde_json::Map<String, serde_json::Value>,
    bytes: u64,
    started: std::time::Instant,
}
/// A picture whose inputs did not change until it was drawn.
struct Drawn {
    request: Dispatched,
    /// When its frame was first set up.
    since: std::time::Instant,
}
/// So many pictures can be on their way at once. More would only need memory.
const AHEAD: usize = 3;
const LATE: &str = "a picture did not come back from the renderer";
impl Job {
    /// The next frame to set up.
    fn next(&self) -> u32 {
        self.range[0] + (self.frames.len() + self.drawn.len()) as u32
    }
    fn count(&self) -> u32 {
        self.range[1] - self.range[0] + 1
    }
}
impl Exporting {
    pub fn say(&mut self, words: String) {
        self.said = Some(words);
    }
    pub fn running(&self) -> bool {
        self.job.is_some()
    }
    /// For `cut.readiness`: how far it is, or how the last one ended.
    pub fn report(&self) -> Option<serde_json::Value> {
        let Some(job) = &self.job else { return self.last.clone() };
        let done = job.frames.len() as u32;
        let guess = (done > 0).then(|| job.bytes / u64::from(done) * u64::from(job.count()));
        Some(json!({"state": "running", "cut": job.cut, "folder": job.partial, "done": done, "frames": job.count(),
            "seconds": job.started.elapsed().as_secs(), "bytes": job.bytes, "bytes_expected": guess}))
    }
    /// For the panel.
    pub fn line(&self) -> String {
        if let (None, Some(said)) = (&self.job, &self.said) {
            return said.clone();
        }
        let Some(now) = self.report() else { return String::new() };
        let s = if now["done"] == 1 { "" } else { "s" };
        let words = |key: &str| now[key].as_str().unwrap_or_default();
        let mib = |key: &str| now[key].as_u64().map_or("?".into(), |b| format!("{:.1}", b as f64 / 1_048_576.));
        match words("state") {
            "running" => {
                format!("Exporting {}: {} of {} frames, {} of about {} MiB", words("cut"), now["done"], now["frames"], mib("bytes"), mib("bytes_expected"))
            }
            "complete" => format!("Exported {} frame{s} of {} to {}", now["done"], words("cut"), words("folder")),
            _ => format!(
                "The export of {} stopped after {} of {} frames: {}. They are in {}",
                words("cut"),
                now["done"],
                now["frames"],
                words("reason"),
                words("folder")
            ),
        }
    }
}

/// The playhead of a frame. A cut of one frame is shown at its end, as Play leaves it.
pub fn playhead(frame: f32, duration: u32) -> f32 {
    if duration < 2 { 1. } else { sequence::at_frame(frame, duration) }
}
fn partial(folder: &Path) -> PathBuf {
    let mut name = folder.as_os_str().to_owned();
    name.push(PARTIAL);
    name.into()
}
/// Links count too, also those that lead nowhere.
fn taken(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}
/// Make the folder for the frames: the one that is wanted, or a new one in the project of the scene. Nothing is replaced.
fn open_folder(wanted: Option<&str>, scene: Option<&str>, cut: &str) -> Result<(PathBuf, PathBuf), String> {
    let make = |folder: PathBuf| {
        let part = partial(&folder);
        fs::create_dir(&part).map_err(|e| format!("{} cannot be made: {e}", part.display()))?;
        Ok((folder, part))
    };
    if let Some(path) = wanted {
        let path = path.trim_end_matches(['/', '\\']);
        let folder = PathBuf::from(path);
        if folder.file_name().is_none() || path.ends_with(PARTIAL) {
            return Err(format!("{path:?} is no name for a new folder"));
        }
        for old in [&folder, &partial(&folder)] {
            if taken(old) {
                return Err(format!("{} exists, and an export never replaces files", old.display()));
            }
        }
        if let Some(parent) = folder.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{} cannot be made: {e}", parent.display()))?;
        }
        return make(folder);
    }
    let parent = scene.and_then(|s| publish::project_folder(s, "exports")).ok_or("save the scene first, or give a path")?;
    fs::create_dir_all(&parent).map_err(|e| format!("{} cannot be made: {e}", parent.display()))?;
    let name = publish::clean(cut);
    let names = publish::trashed_names(&parent)?;
    let trashed = |f: &Path| [f, &partial(f)].iter().any(|f| f.file_name().is_some_and(|n| names.has(&n.to_string_lossy())));
    let free = (1..10_000).map(|i| parent.join(format!("{name}-{i}"))).find(|f| !taken(f) && !taken(&partial(f)) && !trashed(f));
    make(free.ok_or("there is no free name left")?)
}

#[operator(
    id = "il_teatrino.cut.export",
    allows_undo = false,
    label = "Export frames",
    writes_disk,
    params(
        cut(String, doc = "Name or id of the cut. The active one if omitted"),
        path(String, doc = "A new folder for the frames. Omit it for a new name in the exports folder of the project"),
        from(i64, doc = "First frame, from 0. The first of the cut if omitted"),
        to(i64, doc = "Last frame. The last of the cut if omitted"),
        width(i64, default = 960, doc = "Pixels, 1 to 4096"),
        height(i64, default = 402, doc = "Pixels, 1 to 4096")
    ),
    description = "Write a cut as numbered PNG frames for a video, without takes. Returns at once. cut.readiness reports the progress."
)]
pub fn export(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    match begin(world, &params) {
        Ok(report) => {
            jackdaw_extension::op::report_to_caller(world, report.to_string());
            OperatorResult::Finished
        }
        Err(reason) => refused(world, "export", &reason),
    }
}
fn begin(world: &mut World, params: &OperatorParameters) -> Result<serde_json::Value, String> {
    if world.resource::<Exporting>().running() {
        return Err(RUNNING.into());
    }
    if world.query::<&Still>().iter(world).next().is_some() {
        return Err("a photo is still waiting. Try again when it is there".into());
    }
    let cut = cuts::change::named(world, params)?;
    let own = world.get::<IlTeatrinoCut>(cut).cloned().ok_or("the cut is gone")?;
    if world.query::<&IlTeatrinoCut>().iter(world).filter(|c| c.name == own.name).count() > 1 {
        return Err("another cut has the same name inside. Give one of them another name".into());
    }
    let last = own.duration_frames.saturating_sub(1);
    let at = |key: &str, other: u32| match params.as_int(key) {
        None => Ok(other),
        Some(n) => u32::try_from(n).ok().filter(|n| *n <= last).ok_or(format!("{key} must be a frame of the cut, from 0 to {last}")),
    };
    let range = [at("from", 0)?, at("to", last)?];
    if range[0] > range[1] {
        return Err("from must not be after to".into());
    }
    let size = [params.as_int("width").unwrap_or(960), params.as_int("height").unwrap_or(402)];
    if size.iter().any(|v| !(1..=4096).contains(v)) {
        return Err("width and height must be from 1 to 4096".into());
    }
    let frozen = cuts::takes::freeze(world, cut).ok_or("the cut is gone")?;
    let take = world.get::<cuts::takes::Takes>(cut).and_then(|t| t.with(&frozen["print"]));
    let node = world.get::<jackdaw_extension::scene::SceneNodeId>(cut).map(cuts::key);
    let scene = world.get_resource::<jackdaw_extension::document::SceneFilePath>().and_then(|s| s.path.clone());
    let (folder, partial) = open_folder(params.as_str("path"), scene.as_deref(), &own.name)?;
    if let Some(mut transport) = world.get_resource_mut::<humanoid::Transport>() {
        transport.0 = false;
    }
    let state = world.resource::<ActiveCutState>();
    let before = (state.cut_name.clone(), state.t);
    let job = Job {
        cut: own.name.clone(),
        node,
        entity: cut,
        take,
        frozen,
        models: models(world),
        duration: own.duration_frames,
        range,
        size: UVec2::new(size[0] as u32, size[1] as u32),
        folder: folder.clone(),
        partial,
        before,
        camera: None,
        confirmed: None,
        drawn: default(),
        recheck: None,
        frames: vec![],
        assets: default(),
        bytes: 0,
        started: std::time::Instant::now(),
    };
    let report = json!({"cut": job.cut, "folder": folder, "frames": job.count(), "from": range[0], "to": range[1], "fps": sequence::FPS, "take": take});
    warn_poses(world, &job.frozen);
    *world.resource_mut::<Exporting>() = Exporting { job: Some(job), ..default() };
    Ok(report)
}

#[operator(
    id = "il_teatrino.cut.export_stop",
    allows_undo = false,
    label = "Stop export",
    params(),
    description = "Stop the export of frames. The frames so far stay in a folder whose name ends in .partial."
)]
pub fn export_stop(_: In<OperatorParameters>, world: &mut World) -> OperatorResult {
    if !world.resource::<Exporting>().running() {
        return refused(world, "export", "no export is running");
    }
    finish(world, Err("it was stopped".into()));
    let report = world.resource::<Exporting>().report().unwrap_or_default();
    jackdaw_extension::op::report_to_caller(world, report.to_string());
    OperatorResult::Finished
}

/// The model file of each node in the document. A cut cannot change it, and the print of the settings does not have it.
pub fn models(world: &mut World) -> serde_json::Value {
    model_map(world.query::<(&SceneNodeId, &GltfSource)>().iter(world))
}
pub(super) fn model_map<'a>(nodes: impl Iterator<Item = (&'a SceneNodeId, &'a GltfSource)>) -> serde_json::Value {
    json!(nodes.map(|(id, g)| (cuts::key(id), json!([g.path, g.scene_index]))).collect::<std::collections::BTreeMap<_, _>>())
}

/// Bring the export further. Runs before the cut is resolved, so a new frame is drawn in the same update.
pub fn step(world: &mut World) {
    if !world.resource::<Exporting>().running() {
        return;
    }
    match advance(world) {
        Ok(false) => {}
        Ok(true) => finish(world, Ok(())),
        Err(reason) => finish(world, Err(reason)),
    }
}
/// True once every frame is written and no file has changed.
fn advance(world: &mut World) -> Result<bool, String> {
    let camera = world.resource::<Exporting>().job.as_ref().and_then(|j| j.camera);
    let waiting = match camera.map(|camera| world.get::<Still>(camera)) {
        None => false,
        Some(Some(still)) if still.dispatched => {
            // The scene has to stay as it is until the first picture is back.
            let missing = |r: &Dispatched| r.batch.lock().unwrap()[0].is_none();
            let right = world.resource::<Exporting>().job.as_ref().is_some_and(|j| !matches!(j.confirmed, Some(Err(_))));
            if right && still.first && still.request.as_ref().is_some_and(missing) {
                return if still.since.elapsed() > TIMEOUT { Err(LATE.into()) } else { Ok(false) };
            }
            drawn(world, camera.unwrap())?;
            false
        }
        Some(Some(_)) => true,
        // Whoever took the request away has said why. A scene that is replaced takes it away without a word.
        Some(None) => {
            let why = world.resource_mut::<CaptureReadiness>().last_error.take();
            return Err(why.unwrap_or_else(|| "the scene was replaced".into()));
        }
    };
    let mut exporting = world.resource_mut::<Exporting>();
    let Some(job) = &mut exporting.job else { return Ok(false) };
    receive(job)?;
    let (next, last, waits, first) = (job.next(), job.range[1], job.drawn.len(), job.next() == job.range[0]);
    if waiting {
        follow(world, camera.unwrap());
    } else if next <= last {
        if waits < AHEAD {
            show(world, next, first)?;
        }
    } else if waits == 0 {
        return unchanged(world);
    }
    Ok(false)
}
/// Set the playhead to a frame, and set up its camera.
fn show(world: &mut World, frame: u32, first: bool) -> Result<(), String> {
    let old = world.resource::<Exporting>().job.as_ref().map(|j| j.models.clone());
    if !first && old.is_some_and(|old| old != models(world)) {
        return Err("a node got another model during the export".into());
    }
    let Some(job) = &world.resource::<Exporting>().job else { return Ok(()) };
    let (cut, entity, t) = (job.cut.clone(), job.entity, playhead(frame as f32, job.duration));
    // Someone else can have moved the playhead between two frames. The first frame may go anywhere.
    if !first && world.resource::<ActiveCutState>().cut_name.as_ref() != Some(&cut) {
        return Err("another cut was shown, or this one got another name".into());
    }
    // Not by its name, which can be the id of another cut.
    if world.get::<IlTeatrinoCut>(entity).is_none() {
        return Err("the cut is gone".into());
    }
    *world.resource_mut::<ActiveCutState>() = ActiveCutState { cut_name: Some(cut), t };
    ask(world, std::time::Instant::now());
    Ok(())
}
/// The view of the editor, switched off by an export for this update.
#[derive(Component)]
pub struct Resting;
/// Drawing the scene for the view too takes as long as for the picture. So the view shows each frame of an export once, in the update
/// that is about to take its picture, and rests while the frame is set up.
pub fn rest_view(
    mut commands: Commands,
    exporting: Res<Exporting>,
    stills: Query<&Still>,
    mut views: Query<(Entity, &mut Camera, Has<Resting>), With<jackdaw_extension::viewport::MainViewportCamera>>,
) {
    let rest = exporting.running() && stills.iter().any(|s| !s.steady);
    for (e, mut camera, resting) in &mut views {
        if rest && camera.is_active {
            camera.is_active = false;
            commands.entity(e).insert(Resting);
        } else if !rest && resting {
            camera.is_active = true;
            commands.entity(e).remove::<Resting>();
        }
    }
}
/// Look at what the renderer takes, at the end of every update. Once two updates are alike, [`readback`] asks for the picture, and it
/// is right if the update that draws it is like them too, whatever happens later. During an update this cannot be seen, because
/// Jackdaw has the actors where the document has them for a while.
///
/// Within a cut, everything follows from the playhead at once. After a jump from another cut, an actor can keep its old pose for two
/// updates. So the first frame is compared only once nothing else is pending, and until its picture is back.
pub fn watch(world: &mut World) {
    let Some(camera) = world.resource::<Exporting>().job.as_ref().filter(|j| !matches!(j.confirmed, Some(Err(_)))).and_then(|j| j.camera) else { return };
    let look = |In(camera): In<Entity>, stills: Query<&Still>, inputs: inputs::SceneInputs, scope: CaptureScope| {
        stills.get(camera).ok().map(|still| inputs.fingerprint(&still.cut, &scope))
    };
    let Some(drawn) = world.run_system_cached_with(look, camera).ok().flatten() else { return };
    let Some(mut still) = world.get_mut::<Still>(camera) else { return };
    if !still.dispatched {
        let drawn = (!still.first || !still.blocked).then_some(drawn);
        still.steady = drawn.is_some() && still.seen == drawn;
        still.seen = drawn;
        return;
    }
    compare(world);
    let changed = |In(camera): In<Entity>, stills: Query<&Still>, state: Res<ActiveCutState>, inputs: inputs::SceneInputs| {
        let still = stills.get(camera).ok()?;
        if still.edited { Some("the cut was edited during the export") } else { inputs.changed(still, &state) }
    };
    let changed = world.run_system_cached_with(changed, camera).unwrap_or(Some("the picture could not be checked"));
    let Some(still) = world.get::<Still>(camera) else { return };
    let same = still.request.as_ref().is_some_and(|r| r.fingerprint == drawn);
    let why = changed.or((!same).then_some("scene or material inputs changed"));
    let result = why.map_or(Ok(()), |why| Err(format!("{}: {why}", still.path)));
    if let Some(job) = &mut world.resource_mut::<Exporting>().job {
        job.confirmed = Some(result);
    }
}
/// The picture was drawn, so its camera is not needed any more.
fn drawn(world: &mut World, camera: Entity) -> Result<(), String> {
    let still = world.get_mut::<Still>(camera);
    let (request, since) = still.and_then(|mut s| Some((s.request.take()?, s.since))).ok_or("the request is gone")?;
    world.despawn(camera);
    let Some(job) = &mut world.resource_mut::<Exporting>().job else { return Ok(()) };
    job.camera = None;
    job.drawn.push_back(Drawn { request, since });
    job.confirmed.take().unwrap_or_else(|| Err("a picture was not checked".into()))
}
/// Write the pictures that are back. One that is late holds up those after it.
fn receive(job: &mut Job) -> Result<(), String> {
    while let Some(drawn) = job.drawn.front() {
        let Some(image) = drawn.request.batch.lock().unwrap()[0].take() else {
            let late = drawn.since.elapsed() > TIMEOUT;
            return if late { Err(LATE.into()) } else { Ok(()) };
        };
        let frame = job.range[0] + job.frames.len() as u32;
        let sample = job.drawn.pop_front().map(|d| d.request.sample).unwrap_or_default();
        image.and_then(|image| keep(job, frame, &sample, image)).map_err(|reason| format!("frame {frame}: {reason}"))?;
    }
    Ok(())
}
/// Read all files that the frames used once more. False while that takes.
fn unchanged(world: &mut World) -> Result<bool, String> {
    let server = world.get_resource::<AssetServer>().cloned();
    let Some(job) = &mut world.resource_mut::<Exporting>().job else { return Ok(false) };
    let used = || job.assets.iter().map(|(path, a)| (path.clone(), a["role"].as_str().unwrap_or_default().to_owned())).collect();
    let recheck = job.recheck.get_or_insert_with(|| spawn_digest_job(server.as_ref(), used()));
    let Some(now) = recheck.slot.lock().unwrap().clone() else {
        let late = recheck.started.elapsed() > TIMEOUT;
        return if late { Err("the files could not be read again at the end".into()) } else { Ok(false) };
    };
    for (path, old) in &job.assets {
        if now.assets.get(path).and_then(|a| a.blake3.as_deref()) != old["blake3"].as_str() {
            return Err(format!("the file {path} changed during the export"));
        }
    }
    Ok(true)
}
/// Set up the camera for the frame at the playhead. `since` is when this frame was first asked for.
fn ask(world: &mut World, since: std::time::Instant) {
    let t = world.resource::<ActiveCutState>().t;
    let Some(job) = &world.resource::<Exporting>().job else { return };
    let path = job.partial.join(format!("{:04}.png", job.next())).to_string_lossy().into_owned();
    let first = job.next() == job.range[0];
    let (request, frozen) = (Request { cut: job.entity, t, size: job.size, cel: false, path }, job.frozen.clone());
    let camera = world.run_system_cached_with(set_up, request).ok().flatten();
    let Some(camera) = camera else { return finish(world, Err("the camera cannot be set up".into())) };
    if let Some(mut still) = world.get_mut::<Still>(camera) {
        still.frozen = Some(frozen);
        still.exported = true;
        still.first = first;
        still.since = since;
    }
    if let Some(job) = &mut world.resource_mut::<Exporting>().job {
        job.camera = Some(camera);
    }
}
/// A camera that follows an actor needs its place in this frame, which is only known once the frame was drawn. Until the picture is
/// asked for, the camera is set up again whenever it has moved. An edit is still found, because the settings are compared.
fn follow(world: &mut World, camera: Entity) {
    let moved = |In(camera): In<Entity>, stills: Query<&Still>, inputs: inputs::SceneInputs| {
        stills.get(camera).is_ok_and(|still| !still.dispatched && inputs.camera_changed(still) == Some(true))
    };
    if !world.run_system_cached_with(moved, camera).unwrap_or(false) {
        return;
    }
    let since = world.get::<Still>(camera).map_or_else(std::time::Instant::now, |s| s.since);
    world.despawn(camera);
    ask(world, since);
}

fn keep(job: &mut Job, frame: u32, sample: &serde_json::Value, image: image::DynamicImage) -> Result<(), String> {
    for (path, asset) in sample["assets"].as_object().into_iter().flatten() {
        // Each frame checks its own files. This compares them over all frames.
        if job.assets.get(path).is_some_and(|old| old["blake3"] != asset["blake3"]) {
            return Err(format!("the file {path} changed during the export"));
        }
        job.assets.insert(path.clone(), asset.clone());
    }
    let mut png = std::io::Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(image.into_rgb8()).write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    let png = png.into_inner();
    let name = format!("{frame:04}.png");
    write_new(&job.partial.join(&name), &png).map_err(|e| format!("it cannot be written: {e}"))?;
    job.bytes += png.len() as u64;
    let renderer = &sample["renderer"];
    let camera: serde_json::Map<_, _> = ["eye", "target", "fov_degrees", "roll_degrees"].map(|k| (k.to_owned(), renderer[k].clone())).into_iter().collect();
    job.frames.push(json!({"file": name, "frame": frame, "t": sample["t"], "sha256": sha256(&png), "bytes": png.len(),
        "camera": camera, "levels": sample["levels"]}));
    Ok(())
}
/// Tools can check this one without installing anything.
pub fn sha256(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}
/// Never in place of another file. One that cannot be written whole is removed again.
pub fn write_new(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = fs::File::create_new(path)?;
    file.write_all(bytes).and_then(|()| file.sync_all()).inspect_err(|_| _ = fs::remove_file(path))
}

/// Give the folder its name, or say in it why it is not complete. The playhead goes back.
fn finish(world: &mut World, end: Result<(), String>) {
    let Some(job) = world.resource_mut::<Exporting>().job.take() else { return };
    if let Some(camera) = job.camera {
        _ = world.try_despawn(camera);
    }
    let end = end.and_then(|()| complete(&job).map_err(|e| format!("the folder cannot be finished: {e}")));
    let mut last = json!({"state": "complete", "cut": job.cut, "folder": job.folder, "done": job.frames.len(), "frames": job.count(),
        "seconds": job.started.elapsed().as_secs(), "bytes": job.bytes});
    if let Err(reason) = end {
        warn!("The export of {} stopped: {reason}", job.cut);
        last["state"] = json!("stopped");
        last["folder"] = json!(job.partial);
        last["reason"] = json!(reason);
        // The clean-up of files needs to know that these frames are ours, and still the same.
        let mut record = last.clone();
        record["extension"] = json!(concat!("il-teatrino ", env!("CARGO_PKG_VERSION")));
        record["written"] = json!(job.frames);
        // On a full disk, this fails too. The name of the folder says enough.
        _ = write_new(&job.partial.join("stopped.json"), record.to_string().as_bytes());
    }
    *world.resource_mut::<Exporting>() = Exporting { last: Some(last), ..default() };
    // Only if the export still has the playhead.
    let gone = job.before.0.as_ref().is_some_and(|name| cuts::find(world, name).is_err());
    let mut state = world.resource_mut::<ActiveCutState>();
    if state.cut_name.as_ref() == Some(&job.cut) && !gone {
        *state = ActiveCutState { cut_name: job.before.0, t: job.before.1 };
        if let Some(mut preview) = world.get_resource_mut::<stage::preview::PreviewLayer>() {
            preview.bump_epoch();
        }
    }
}
fn complete(job: &Job) -> std::io::Result<()> {
    if taken(&job.folder) {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("{} exists by now", job.folder.display())));
    }
    let list = job.partial.join("sequence.json");
    let all = json!({
        "extension": concat!("il-teatrino ", env!("CARGO_PKG_VERSION")), "cut": job.cut, "node": job.node, "take": job.take, "settings": job.frozen["print"],
        "fps": sequence::FPS, "width": job.size.x, "height": job.size.y, "from": job.range[0], "to": job.range[1], "duration_frames": job.duration,
        "post_process": job.frozen["post"], "assets": job.assets, "models": job.models, "frames": job.frames,
    });
    write_new(&list, all.to_string().as_bytes())?;
    fs::rename(&job.partial, &job.folder).inspect_err(|_| _ = fs::remove_file(&list))?;
    publish::sync_directory(&job.folder.to_string_lossy());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::render::view::screenshot::Screenshot;
    use cuts::takes::Takes;
    use jackdaw_extension::scene::PropertyValue;

    struct Stage {
        app: App,
        dir: PathBuf,
        cut: Entity,
        /// Playheads that were photographed.
        seen: Vec<f32>,
    }
    fn stage(name: &str, duration_frames: u32) -> Stage {
        let dir = std::env::temp_dir().join(format!("il-teatrino-export-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("prop.bin"), "one").unwrap();
        let mut app = App::new();
        app.add_plugins((bevy::app::TaskPoolPlugin::default(), AssetPlugin { file_path: dir.to_string_lossy().into_owned(), ..default() }))
            .init_asset::<Image>()
            .insert_resource(ActiveCutState { cut_name: Some("other".into()), t: 0.25 })
            .init_resource::<post_process::ActivePostProcess>()
            .init_resource::<stage::preview::PreviewLayer>()
            .init_resource::<CaptureReadiness>()
            .init_resource::<Exporting>()
            .add_systems(PreUpdate, step)
            .add_systems(Last, watch)
            .add_systems(Update, (compare, readback).chain());
        let status = PipelineStatus::default();
        status.record_report(0, u64::MAX);
        app.insert_resource(status);
        let world = app.world_mut();
        world.spawn((SceneNodeId(1), IlTeatrinoCut { name: "other".into(), duration_frames: 9, ..default() }));
        let cut = world.spawn((SceneNodeId(2), IlTeatrinoCut { name: "shot".into(), duration_frames, end_eye: Vec3::X, ..default() })).id();
        world.spawn(jackdaw_extension::scene::GltfSource { path: "prop.bin".into(), scene_index: 0 });
        Stage { app, dir, cut, seen: vec![] }
    }
    impl Stage {
        fn begin(&mut self, more: &[(&str, PropertyValue)]) -> Result<serde_json::Value, String> {
            let path = self.dir.join("out").to_string_lossy().into_owned();
            let mut params = OperatorParameters::default();
            for (key, value) in [("cut", PropertyValue::String("shot".into())), ("path", PropertyValue::String(path.into()))].iter().chain(more) {
                params.insert((*key).to_owned(), value.clone());
            }
            begin(self.app.world_mut(), &params)
        }
        /// Answer the next request for a picture. False once the export has ended.
        fn picture(&mut self, value: u8) -> bool {
            let start = std::time::Instant::now();
            loop {
                assert!(start.elapsed().as_secs() < 20, "{:?}", self.app.world().resource::<CaptureReadiness>());
                if !self.app.world().resource::<Exporting>().running() {
                    return false;
                }
                let world = self.app.world_mut();
                if let Some(shot) = world.query_filtered::<Entity, With<Screenshot>>().iter(world).next() {
                    self.seen.push(world.resource::<ActiveCutState>().t);
                    let before = world.resource::<Exporting>().job.as_ref().map(|j| j.frames.len());
                    self.answer(shot, value, TextureFormat::Rgba8UnormSrgb);
                    while self.app.world().resource::<Exporting>().job.as_ref().is_some_and(|j| Some(j.frames.len()) == before) {
                        assert!(start.elapsed().as_secs() < 20);
                        self.app.update();
                        std::thread::yield_now();
                    }
                    return true;
                }
                self.app.update();
                std::thread::yield_now();
            }
        }
        /// Update until so many pictures wait for their answer.
        fn shots(&mut self, count: usize) -> Vec<Entity> {
            for _ in 0..5000 {
                let world = self.app.world_mut();
                let shots: Vec<_> = world.query_filtered::<Entity, With<Screenshot>>().iter(world).collect();
                if shots.len() >= count || !world.resource::<Exporting>().running() {
                    return shots;
                }
                self.app.update();
                std::thread::yield_now();
            }
            panic!("{:?}", self.app.world().resource::<CaptureReadiness>());
        }
        fn answer(&mut self, shot: Entity, value: u8, format: TextureFormat) {
            let size = bevy::render::render_resource::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 };
            let kind = bevy::render::render_resource::TextureDimension::D2;
            let image = Image::new_fill(size, kind, &[value, 0, 0, 255], format, bevy::asset::RenderAssetUsages::default());
            self.app.world_mut().trigger(ScreenshotCaptured { entity: shot, image });
            self.app.world_mut().despawn(shot);
        }
        fn last(&self) -> serde_json::Value {
            self.app.world().resource::<Exporting>().report().unwrap()
        }
        fn files(&self, folder: &str) -> Vec<String> {
            let mut all: Vec<_> = fs::read_dir(self.dir.join(folder)).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
            all.sort();
            all
        }
        fn json(&self, file: &str) -> serde_json::Value {
            serde_json::from_slice(&fs::read(self.dir.join(file)).unwrap()).unwrap()
        }
        fn playhead(&self) -> (Option<String>, f32) {
            let state = self.app.world().resource::<ActiveCutState>();
            (state.cut_name.clone(), state.t)
        }
    }

    #[test]
    fn a_folder_gets_its_name_once_every_frame_is_there() {
        let mut stage = stage("whole", 3);
        stage.begin(&[]).unwrap();
        assert!(stage.picture(10));
        assert_eq!((stage.files("out.partial"), stage.dir.join("out").exists()), (vec!["0000.png".to_owned()], false));
        assert_eq!((stage.last()["done"].as_u64(), stage.last()["frames"].as_u64()), (Some(1), Some(3)));
        stage.app.world_mut().resource_mut::<Exporting>().say("The timeline is there".into());
        assert!(stage.picture(20) && stage.picture(30));
        assert!(!stage.picture(40));
        assert_eq!(stage.files("out"), ["0000.png", "0001.png", "0002.png", "sequence.json"]);
        assert!(!stage.dir.join("out.partial").exists());
        assert_eq!(stage.seen, [0., 0.5, 1.]);
        let all = stage.json("out/sequence.json");
        assert_eq!((all["node"].as_str(), all["fps"].as_f64(), all["from"].as_u64(), all["to"].as_u64()), (Some("2"), Some(30.), Some(0), Some(2)));
        for (i, frame) in all["frames"].as_array().unwrap().iter().enumerate() {
            let png = fs::read(stage.dir.join("out").join(frame["file"].as_str().unwrap())).unwrap();
            assert_eq!(frame["sha256"], sha256(&png));
            assert_eq!(image::load_from_memory(&png).unwrap().into_rgb8().get_pixel(0, 0).0[0] as usize, (i + 1) * 10);
        }
        assert_eq!(all["frames"][1]["camera"]["eye"], json!([0.5, 0., 0.]));
        assert_eq!(all["assets"]["prop.bin"]["blake3"], blake3::hash(b"one").to_hex().as_str());
        // What the panel said meanwhile does not hide how it ended.
        assert!(stage.app.world().resource::<Exporting>().line().starts_with("Exported 3 frames"));
        // It makes no take, and the playhead is where it was.
        assert!(stage.app.world().get::<Takes>(stage.cut).is_none());
        assert_eq!((stage.playhead(), stage.last()["state"].as_str()), ((Some("other".into()), 0.25), Some("complete")));
        fs::remove_dir_all(stage.dir).unwrap();
    }

    #[test]
    fn a_part_of_a_cut_and_a_cut_of_one_frame() {
        let mut stage = stage("part", 5);
        let int = PropertyValue::Int;
        assert!(stage.begin(&[("from", int(3)), ("to", int(2))]).unwrap_err().contains("from must not be after"));
        assert!(stage.begin(&[("to", int(5))]).unwrap_err().contains("from 0 to 4"));
        assert!(stage.begin(&[("width", int(0))]).unwrap_err().contains("from 1 to 4096"));
        // What is refused makes no folder.
        assert_eq!(stage.files(""), ["prop.bin"]);
        stage.begin(&[("from", int(2)), ("to", int(3))]).unwrap();
        while stage.picture(1) {}
        assert_eq!((stage.files("out"), &stage.seen[..]), (vec!["0002.png".into(), "0003.png".into(), "sequence.json".into()], &[0.5, 0.75][..]));
        fs::remove_dir_all(&stage.dir).unwrap();
        // The maintainer decided that such a cut shows its end, as after Play.
        let mut one = self::stage("one", 1);
        one.begin(&[]).unwrap();
        while one.picture(1) {}
        assert_eq!((one.files("out"), &one.seen[..]), (vec!["0000.png".into(), "sequence.json".into()], &[1.][..]));
        fs::remove_dir_all(one.dir).unwrap();
    }

    #[test]
    fn an_edit_between_two_frames_stops_it_and_a_note_does_not() {
        let mut stage = stage("edit", 4);
        stage.begin(&[]).unwrap();
        assert!(stage.picture(1));
        stage.app.world_mut().get_mut::<IlTeatrinoCut>(stage.cut).unwrap().notes = "x".into();
        assert!(stage.picture(2));
        assert_eq!(stage.last()["done"], 2);
        stage.app.world_mut().get_mut::<IlTeatrinoCut>(stage.cut).unwrap().end_target = Vec3::Y;
        while stage.picture(3) {}
        assert_eq!(stage.files("out.partial"), ["0000.png", "0001.png", "stopped.json"]);
        let why = stage.json("out.partial/stopped.json");
        assert!(why["reason"].as_str().unwrap().contains("edited during the export"), "{why}");
        assert_eq!((why["done"].as_u64(), stage.dir.join("out").exists()), (Some(2), false));
        assert_eq!(stage.playhead(), (Some("other".into()), 0.25));
        fs::remove_dir_all(stage.dir).unwrap();
    }

    #[test]
    fn another_model_stops_it_and_a_finished_export_knows_its_models() {
        let mut stage = stage("models", 3);
        let source = |path: &str| jackdaw_extension::scene::GltfSource { path: path.into(), scene_index: 0 };
        let chair = stage.app.world_mut().spawn((SceneNodeId(7), source("prop.bin"))).id();
        stage.begin(&[]).unwrap();
        while stage.picture(1) {}
        assert_eq!(stage.json("out/sequence.json")["models"], json!({"7": ["prop.bin", 0]}));
        fs::rename(stage.dir.join("out"), stage.dir.join("first")).unwrap();
        fs::write(stage.dir.join("other.bin"), "two").unwrap();
        stage.begin(&[]).unwrap();
        assert!(stage.picture(1));
        stage.app.world_mut().entity_mut(chair).insert(source("other.bin"));
        while stage.picture(2) {}
        assert!(stage.last()["reason"].as_str().is_some_and(|r| r.contains("another model")), "{}", stage.last());
        fs::remove_dir_all(stage.dir).unwrap();
    }

    #[test]
    fn a_camera_that_follows_a_moving_actor_is_there_in_every_frame() {
        let mut stage = stage("follow", 4);
        let world = stage.app.world_mut();
        world.spawn((Name::new("Walker"), GlobalTransform::IDENTITY));
        let lens = camera::IlTeatrinoLens { follow_entity: "Walker".into(), ..default() };
        world.entity_mut(stage.cut).insert(lens);
        // As the editor does it: the place of an actor follows the playhead at the end of an update.
        stage.app.add_systems(
            PostUpdate,
            (|state: Res<ActiveCutState>, mut all: Query<&mut GlobalTransform, With<Name>>| {
                all.iter_mut().for_each(|mut t| *t = GlobalTransform::from_xyz(state.t * 3., 0., 0.));
            })
            .before(TransformSystems::Propagate),
        );
        stage.app.init_resource::<inputs::Followed>().add_systems(PostUpdate, inputs::follow.after(TransformSystems::Propagate));
        // Between two frames, Jackdaw has the actor where the document has it.
        stage.app.add_systems(First, |mut all: Query<&mut GlobalTransform, With<Name>>| {
            all.iter_mut().for_each(|mut t| *t = GlobalTransform::from_xyz(-7., 0., 0.));
        });
        stage.begin(&[]).unwrap();
        while stage.picture(1) {}
        assert_eq!(stage.last()["state"], "complete", "{}", stage.last());
        let all = stage.json("out/sequence.json");
        let eyes: Vec<_> = all["frames"].as_array().unwrap().iter().map(|f| f["camera"]["eye"][0].as_f64().unwrap().round()).collect();
        assert_eq!(eyes, [0., 1., 2., 3.]);
        fs::remove_dir_all(stage.dir).unwrap();
    }

    #[test]
    fn a_cut_whose_name_is_the_id_of_another_one_can_be_exported() {
        let mut stage = stage("id", 2);
        // The other cut has the id 1.
        stage.app.world_mut().get_mut::<IlTeatrinoCut>(stage.cut).unwrap().name = "1".into();
        stage.begin(&[("cut", PropertyValue::String("2".into()))]).unwrap();
        while stage.picture(1) {}
        assert_eq!(stage.last()["state"], "complete", "{}", stage.last());
        fs::remove_dir_all(stage.dir).unwrap();
    }

    #[test]
    fn new_post_processing_stops_it_before_the_picture_is_asked_for() {
        let mut stage = stage("post", 3);
        stage.begin(&[]).unwrap();
        // The first camera is set up, and its picture not asked for. It is set up again, and the settings are still those of the start.
        stage.app.update();
        assert_eq!(stage.app.world_mut().query::<&Still>().iter(stage.app.world()).map(|s| s.dispatched).collect::<Vec<_>>(), [false]);
        stage.app.world_mut().resource_mut::<post_process::ActivePostProcess>().0.enabled = true;
        while stage.picture(2) {}
        assert_eq!((stage.last()["done"].as_u64(), stage.files("out.partial")), (Some(0), vec!["stopped.json".into()]));
        assert!(stage.last()["reason"].as_str().unwrap().contains("edited during the export"), "{}", stage.last());
        fs::remove_dir_all(stage.dir).unwrap();
    }

    #[test]
    fn a_file_that_changes_between_two_frames_stops_it() {
        let mut stage = stage("file", 3);
        stage.begin(&[]).unwrap();
        assert!(stage.picture(1));
        fs::write(stage.dir.join("prop.bin"), "two").unwrap();
        while stage.picture(2) {}
        assert!(stage.last()["reason"].as_str().unwrap().contains("prop.bin changed"), "{}", stage.last());
        fs::remove_dir_all(stage.dir).unwrap();
    }

    #[test]
    fn the_next_frames_are_set_up_while_pictures_come_back_in_any_order() {
        let mut stage = stage("ahead", 6);
        stage.begin(&[]).unwrap();
        assert!(stage.picture(1));
        let mut shots = stage.shots(1);
        for count in 2..=AHEAD {
            let new = stage.shots(count).into_iter().find(|shot| !shots.contains(shot)).unwrap();
            shots.push(new);
        }
        for _ in 0..20 {
            stage.app.update();
        }
        assert_eq!(stage.shots(AHEAD).len(), AHEAD, "no more than that wait at once");
        assert_eq!(stage.playhead().1, 0.6);
        stage.answer(shots[1], 3, TextureFormat::Rgba8UnormSrgb);
        stage.app.update();
        assert_eq!(stage.last()["done"], 1, "the picture before is still missing");
        stage.answer(shots[0], 2, TextureFormat::Rgba8UnormSrgb);
        stage.answer(shots[2], 4, TextureFormat::Rgba8UnormSrgb);
        stage.app.update();
        assert_eq!(stage.last()["done"], 4);
        for value in 5..7 {
            assert!(stage.picture(value));
        }
        while stage.picture(9) {}
        assert_eq!(stage.last()["state"], "complete", "{}", stage.last());
        let all = stage.json("out/sequence.json");
        for (i, frame) in all["frames"].as_array().unwrap().iter().enumerate() {
            let image = image::open(stage.dir.join("out").join(frame["file"].as_str().unwrap())).unwrap().into_rgb8();
            assert_eq!((image.get_pixel(0, 0).0[0] as usize, frame["frame"].as_u64()), (i + 1, Some(i as u64)));
            assert!((frame["camera"]["eye"][0].as_f64().unwrap() - i as f64 / 5.).abs() < 1e-6);
        }
        fs::remove_dir_all(stage.dir).unwrap();
    }

    /// Something that a system changes once, in the update that draws the first picture.
    #[derive(Resource, Clone, Copy, PartialEq)]
    enum Late {
        Nothing,
        Cut,
        Light,
        Playhead,
    }

    #[test]
    fn what_changes_in_the_update_that_draws_the_picture_stops_it() {
        let late = |late: Res<Late>,
                    mut done: Local<bool>,
                    shots: Query<(), With<Screenshot>>,
                    mut cuts: Query<&mut IlTeatrinoCut>,
                    mut lights: Query<&mut DirectionalLight>,
                    mut state: ResMut<ActiveCutState>| {
            if shots.is_empty() || std::mem::replace(&mut *done, true) {
                return;
            }
            match *late {
                Late::Nothing => {}
                Late::Cut => cuts.iter_mut().for_each(|mut c| c.start_fov += 5.),
                Late::Light => lights.iter_mut().for_each(|mut l| l.illuminance = 1.),
                Late::Playhead => state.t = 0.3,
            }
        };
        for (what, why) in [(Late::Nothing, ""), (Late::Cut, "edited during the export"), (Late::Light, "inputs changed"), (Late::Playhead, "sample changed")] {
            let mut stage = stage(&format!("late-{}", what as u8), 3);
            stage.app.insert_resource(what).add_systems(PostUpdate, late);
            stage.app.world_mut().spawn(DirectionalLight::default());
            stage.begin(&[]).unwrap();
            while stage.picture(1) {}
            if why.is_empty() {
                assert_eq!(stage.last()["state"], "complete", "{}", stage.last());
            } else {
                assert!(stage.last()["reason"].as_str().unwrap().contains(why), "{}", stage.last());
                assert_eq!(stage.files("out.partial"), ["stopped.json"]);
            }
            fs::remove_dir_all(stage.dir).unwrap();
        }
    }

    #[test]
    fn a_file_that_changes_after_the_last_frame_stops_it() {
        let mut stage = stage("late-file", 2);
        stage.begin(&[]).unwrap();
        assert!(stage.picture(1));
        let shot = stage.shots(1)[0];
        fs::write(stage.dir.join("prop.bin"), "two").unwrap();
        stage.answer(shot, 2, TextureFormat::Rgba8UnormSrgb);
        while stage.picture(3) {}
        assert!(stage.last()["reason"].as_str().is_some_and(|r| r.contains("prop.bin changed")), "{}", stage.last());
        assert_eq!((stage.files("out.partial").len(), stage.dir.join("out").exists()), (3, false));
        fs::remove_dir_all(stage.dir).unwrap();
    }

    #[test]
    fn a_frame_takes_three_updates_and_the_view_shows_it_once() {
        use jackdaw_extension::viewport::MainViewportCamera;
        let mut stage = stage("three", 6);
        let world = stage.app.world_mut();
        // Reading files takes its own time.
        let files: Vec<_> = world.query_filtered::<Entity, With<GltfSource>>().iter(world).collect();
        files.into_iter().for_each(|e| _ = world.despawn(e));
        let view = world.spawn((MainViewportCamera, Camera::default())).id();
        // Somebody else switched this one off, so it stays off.
        let off = world.spawn((MainViewportCamera, Camera { is_active: false, ..default() })).id();
        stage.app.add_systems(PreUpdate, rest_view.after(step));
        stage.begin(&[]).unwrap();
        let mut updates = vec![];
        while stage.app.world().resource::<Exporting>().running() {
            stage.app.update();
            let world = stage.app.world_mut();
            let on = |e: Entity| world.get::<Camera>(e).unwrap().is_active;
            assert!(!on(off));
            updates.push((world.resource::<ActiveCutState>().t, on(view)));
            let shots: Vec<_> = world.query_filtered::<Entity, With<Screenshot>>().iter(world).collect();
            shots.into_iter().for_each(|shot| stage.answer(shot, 1, TextureFormat::Rgba8UnormSrgb));
            assert!(updates.len() < 100);
        }
        // The first frame can come after another cut, and takes longer.
        let frame = |i: usize| [false, false, true].map(|on| (i as f32 / 5., on));
        let others: Vec<_> = updates.iter().copied().skip_while(|u| u.0 == 0.).take(15).collect();
        assert_eq!(others, (1..6).flat_map(frame).collect::<Vec<_>>());
        assert!(stage.app.world().get::<Camera>(view).unwrap().is_active);
        fs::remove_dir_all(&stage.dir).unwrap();
        // It is on again after an export that was stopped too.
        stage.begin(&[]).unwrap();
        stage.app.update();
        assert!(!stage.app.world().get::<Camera>(view).unwrap().is_active);
        finish(stage.app.world_mut(), Err("it was stopped".into()));
        stage.app.update();
        assert!(stage.app.world().get::<Camera>(view).unwrap().is_active);
        fs::remove_dir_all(stage.dir).unwrap();
    }

    #[test]
    fn an_actor_that_gets_its_pose_late_after_a_jump_is_waited_for() {
        #[derive(Resource)]
        struct Late(u32);
        for late in [2, 3] {
            let mut stage = stage(&format!("jump-{late}"), 3);
            let status = PipelineStatus::default();
            stage.app.insert_resource(status).init_asset::<StandardMaterial>().insert_resource(Late(late));
            stage.app.world_mut().spawn((Mesh3d::default(), GlobalTransform::IDENTITY));
            // The renderer reports each update two updates later.
            let render = |status: Res<PipelineStatus>, mut last: Local<[u64; 2]>| {
                status.record_report(0, last[0]);
                *last = [last[1], status.submitted_epoch()];
            };
            // The pose of the new cut comes some updates after the jump, and then follows the playhead.
            let pose = |state: Res<ActiveCutState>, late: Res<Late>, mut since: Local<u32>, mut meshes: Query<&mut GlobalTransform, With<Mesh3d>>| {
                *since = if state.cut_name.as_deref() == Some("shot") { *since + 1 } else { 0 };
                if *since > late.0 {
                    meshes.iter_mut().for_each(|mut t| *t = GlobalTransform::from_xyz(1. + state.t, 0., 0.));
                }
            };
            stage.app.add_systems(First, render).add_systems(PostUpdate, pose);
            stage.begin(&[]).unwrap();
            let shot = stage.shots(1)[0];
            let world = stage.app.world_mut();
            assert_eq!(world.query_filtered::<&GlobalTransform, With<Mesh3d>>().single(world).unwrap().translation().x, 1., "{late}");
            stage.answer(shot, 1, TextureFormat::Rgba8UnormSrgb);
            while stage.picture(1) {}
            assert_eq!(stage.last()["state"], "complete", "{}", stage.last());
            fs::remove_dir_all(stage.dir).unwrap();
        }
    }

    #[test]
    fn the_scene_stays_as_it_is_until_the_first_picture_is_back() {
        let mut stage = stage("back", 3);
        let light = stage.app.world_mut().spawn(DirectionalLight::default()).id();
        stage.begin(&[]).unwrap();
        stage.shots(1);
        for _ in 0..3 {
            stage.app.update();
        }
        assert_eq!((stage.playhead().1, stage.app.world().resource::<Exporting>().running()), (0., true));
        stage.app.world_mut().get_mut::<DirectionalLight>(light).unwrap().illuminance = 1.;
        stage.app.update();
        while stage.picture(1) {}
        assert!(stage.last()["reason"].as_str().unwrap().contains("inputs changed"), "{}", stage.last());
        assert_eq!(stage.files("out.partial"), ["stopped.json"]);
        fs::remove_dir_all(stage.dir).unwrap();
    }

    #[test]
    fn what_never_comes_back_stops_it() {
        // The first picture, a later one, and the files at the end.
        for what in ["first", "later", "files"] {
            let mut stage = stage(&format!("never-{what}"), 2);
            stage.begin(&[]).unwrap();
            if what != "first" {
                assert!(stage.picture(1));
            }
            let shot = stage.shots(1)[0];
            if what == "files" {
                let pending = PendingDigest { key: vec![], slot: default(), started: std::time::Instant::now() };
                stage.app.world_mut().resource_mut::<Exporting>().job.as_mut().unwrap().recheck = Some(pending);
                stage.answer(shot, 2, TextureFormat::Rgba8UnormSrgb);
            }
            for _ in 0..5 {
                stage.app.update();
            }
            assert!(stage.app.world().resource::<Exporting>().running(), "{what}");
            let world = stage.app.world_mut();
            world.query::<&mut Still>().iter_mut(world).for_each(|mut s| s.since -= TIMEOUT);
            let mut exporting = world.resource_mut::<Exporting>();
            let job = exporting.job.as_mut().unwrap();
            job.drawn.iter_mut().for_each(|d| d.since -= TIMEOUT);
            job.recheck.iter_mut().for_each(|r| r.started -= TIMEOUT);
            stage.app.update();
            let (why, left) = match what {
                "first" => (LATE, 1),
                "later" => (LATE, 2),
                _ => ("could not be read again", 3),
            };
            assert!(stage.last()["reason"].as_str().is_some_and(|r| r.contains(why)), "{what}: {}", stage.last());
            assert_eq!((stage.files("out.partial").len(), stage.playhead()), (left, (Some("other".into()), 0.25)));
            fs::remove_dir_all(stage.dir).unwrap();
        }
    }

    #[test]
    fn a_picture_that_cannot_be_read_stops_it() {
        let mut stage = stage("format", 2);
        stage.begin(&[]).unwrap();
        let shot = stage.shots(1)[0];
        stage.answer(shot, 1, TextureFormat::Rgba8Snorm);
        while stage.picture(1) {}
        assert!(stage.last()["reason"].as_str().is_some_and(|r| r.contains("unsupported capture format")), "{}", stage.last());
        fs::remove_dir_all(stage.dir).unwrap();
    }

    #[test]
    fn nothing_is_replaced_and_what_was_stopped_stays() {
        let mut stage = stage("stop", 3);
        stage.begin(&[]).unwrap();
        assert!(stage.begin(&[]).unwrap_err().contains("being exported"));
        assert!(stage.picture(1));
        assert!(!show_cut(stage.app.world_mut(), Some("other"), |_| 0.).is_finished());
        finish(stage.app.world_mut(), Err("it was stopped".into()));
        assert_eq!(stage.files("out.partial"), ["0000.png", "stopped.json"]);
        stage.app.update();
        let world = stage.app.world_mut();
        assert_eq!(world.query::<&Still>().iter(world).count(), 0);
        assert!(stage.begin(&[]).unwrap_err().contains("out.partial exists"));
        fs::rename(stage.dir.join("out.partial"), stage.dir.join("kept")).unwrap();
        fs::create_dir(stage.dir.join("out")).unwrap();
        assert!(stage.begin(&[]).unwrap_err().contains("never replaces"));
        fs::remove_dir(stage.dir.join("out")).unwrap();
        // Someone makes the folder while the frames are drawn.
        stage.begin(&[]).unwrap();
        assert!(stage.picture(1));
        fs::create_dir(stage.dir.join("out")).unwrap();
        while stage.picture(2) {}
        assert!(stage.last()["reason"].as_str().unwrap().contains("exists by now"));
        assert_eq!(stage.files("out.partial"), ["0000.png", "0001.png", "0002.png", "stopped.json"]);
        assert!(stage.files("out").is_empty());
        fs::remove_dir_all(stage.dir).unwrap();
    }

    #[test]
    fn folders_get_new_names_in_the_project() {
        let dir = std::env::temp_dir().join(format!("il-teatrino-export-names-{}", std::process::id()));
        _ = fs::remove_dir_all(&dir);
        let scene = dir.join("assets/my scene.bsn").to_string_lossy().into_owned();
        let name = |f: Result<(PathBuf, PathBuf), String>| f.unwrap().0.strip_prefix(&dir).unwrap().to_string_lossy().replace('\\', "/");
        assert_eq!(name(open_folder(None, Some(&scene), "a/b")), "exports/my_scene/a_b-1");
        fs::create_dir(dir.join("exports/my_scene/a_b-2")).unwrap();
        // The first one only has its partial folder, and the second only its final one.
        assert_eq!(name(open_folder(None, Some(&scene), "a/b")), "exports/my_scene/a_b-3");
        assert!(open_folder(None, None, "a").unwrap_err().contains("save the scene"));
        assert!(open_folder(Some("x.partial"), None, "a").is_err() && open_folder(Some(""), None, "a").is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
