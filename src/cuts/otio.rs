//! The order of the cuts for a video editor, as OpenTimelineIO.
//!
//! Each cut is a clip. It points to the newest complete export that shows the cut as it is now, by a path relative to the file.
use super::*;
use std::collections::HashMap;
use std::fs;
use std::path::{Component as Part, Path, PathBuf};

/// A complete export of a whole cut.
struct Media {
    folder: PathBuf,
    written: std::time::SystemTime,
    sequence: Value,
}
/// The exports in a folder. Those of parts of a cut, and those with frames missing, are left out.
fn exports(parent: &Path) -> Vec<Media> {
    let folders = fs::read_dir(parent).into_iter().flatten().flatten().map(|f| f.path());
    let read = |folder: PathBuf| {
        // Its name says that it is not complete, whatever is in it.
        if folder.to_string_lossy().ends_with(capture::export::PARTIAL) {
            return None;
        }
        let list = folder.join("sequence.json");
        let sequence: Value = serde_json::from_slice(&fs::read(&list).ok()?).ok()?;
        let frames = sequence["frames"].as_array()?;
        let whole = sequence["from"] == 0 && sequence["to"].as_u64()? + 1 == sequence["duration_frames"].as_u64()?.max(1);
        // Checksums of all frames would take long. The tool that makes the video compares them.
        let there =
            |f: &Value| fs::metadata(folder.join(f["file"].as_str().unwrap_or_default())).is_ok_and(|m| m.is_file() && Some(m.len()) == f["bytes"].as_u64());
        let written = fs::metadata(&list).and_then(|m| m.modified()).ok()?;
        (whole && frames.len() as u64 == sequence["to"].as_u64()? + 1 && frames.iter().all(there)).then_some(Media { folder, written, sequence })
    };
    folders.filter_map(read).collect()
}
/// What the project has now.
struct Now {
    server: Option<AssetServer>,
    /// The model of each node.
    models: Value,
    /// The length and checksum of the files that were read, so that each is read once for all cuts.
    known: HashMap<String, Option<(usize, String)>>,
}
impl Now {
    fn new(world: &mut World) -> Self {
        Self { server: world.get_resource().cloned(), models: capture::export::models(world), known: default() }
    }
    /// Whether the models, pictures and clips of an export are still the same. Dates do not tell, because a file that was put back can have an old one.
    fn same_files(&mut self, media: &Media) -> bool {
        media.sequence["assets"].as_object().into_iter().flatten().all(|(path, old)| {
            let read = |path: &String| {
                let bytes = bevy::tasks::block_on(capture::read_asset(self.server.as_ref()?, path))?;
                Some((bytes.len(), blake3::hash(&bytes).to_hex().to_string()))
            };
            match self.known.entry(path.clone()).or_insert_with_key(read) {
                Some((bytes, hash)) => old["bytes"] == *bytes && old["blake3"] == *hash,
                None => old["missing"] == true,
            }
        })
    }
}
/// The newest export of a cut that shows what it shows now, or why there is none.
fn media<'a>(all: &'a [Media], id: Option<&str>, name: &str, print: &Value, now: &mut Now) -> Result<&'a Media, &'static str> {
    let of_cut = |m: &&Media| m.sequence["node"].as_str().map_or(m.sequence["cut"] == name, |node| Some(node) == id);
    let mut mine: Vec<_> = all.iter().filter(of_cut).collect();
    if mine.is_empty() {
        return Err("it has no complete export");
    }
    mine.retain(|m| m.sequence["settings"] == *print);
    if mine.is_empty() {
        return Err("it was changed since its last export");
    }
    // The first version did not write them.
    mine.retain(|m| m.sequence["models"].is_null() || m.sequence["models"] == now.models);
    if mine.is_empty() {
        return Err("a node got another model since its last export");
    }
    mine.sort_by(|a, b| (b.written, &b.folder).cmp(&(a.written, &a.folder)));
    mine.into_iter().find(|m| now.same_files(m)).ok_or("a file of its models was changed since its last export")
}

/// Everything but the characters that a path in a URL can have.
pub(super) fn escape(path: &str) -> String {
    let plain = |b: &u8| b.is_ascii_alphanumeric() || b"-_.~/".contains(b);
    path.bytes().map(|b| if plain(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
/// The folder as seen from another one. On another drive there is no such way, so it is the whole path.
fn relative(from: &Path, to: &Path) -> String {
    let (a, b): (Vec<_>, Vec<_>) = (from.components().collect(), to.components().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let words = |parts: &[Part]| parts.iter().map(|p| escape(&p.as_os_str().to_string_lossy())).collect::<Vec<_>>();
    if same == 0 || matches!((a.first(), b.first()), (Some(Part::Prefix(x)), Some(Part::Prefix(y))) if x != y) {
        return format!("file:///{}/", escape(&to.to_string_lossy().replace('\\', "/")).trim_start_matches('/').replace("%3A", ":"));
    }
    let mut way = vec!["..".to_owned(); a.len() - same];
    way.extend(words(&b[same..]));
    format!("{}/", if way.is_empty() { ".".into() } else { way.join("/") })
}

fn time(frames: u32) -> Value {
    json!({"OTIO_SCHEMA": "RationalTime.1", "rate": f64::from(sequence::FPS), "value": f64::from(frames)})
}
fn range(frames: u32) -> Value {
    json!({"OTIO_SCHEMA": "TimeRange.1", "start_time": time(0), "duration": time(frames)})
}
/// The lines of a note that are about a frame. A cut can be shorter by now, and then there is no such frame.
fn markers(notes: &str, frames: u32) -> Vec<Value> {
    let one = |t: notes::Tick| {
        let place = json!({"OTIO_SCHEMA": "TimeRange.1", "start_time": time(t.frame.filter(|f| *f < frames)?), "duration": time(1)});
        let color = if t.done { "GREEN" } else { "RED" };
        Some(
            json!({"OTIO_SCHEMA": "Marker.2", "name": t.text, "color": color, "marked_range": place, "comment": "", "metadata": {"il_teatrino": {"done": t.done}}}),
        )
    };
    notes::ticks(notes).into_iter().filter_map(one).collect()
}
/// One cut as a clip. `at` is the folder of the file.
fn clip(name: &str, frames: u32, about: &Value, media: Option<&Media>, at: &Path) -> Value {
    let reference = match media {
        Some(media) => json!({
            "OTIO_SCHEMA": "ImageSequenceReference.1", "name": media.folder.file_name().map(|n| n.to_string_lossy()), "available_range": range(frames),
            "available_image_bounds": null, "target_url_base": relative(at, &media.folder), "name_prefix": "", "name_suffix": ".png", "start_frame": 0,
            "frame_step": 1, "rate": f64::from(sequence::FPS), "frame_zero_padding": 4, "missing_frame_policy": "error",
            "metadata": {"il_teatrino": {"width": media.sequence["width"], "height": media.sequence["height"], "take": media.sequence["take"], "settings": media.sequence["settings"]}},
        }),
        None => json!({"OTIO_SCHEMA": "MissingReference.1", "name": "", "available_range": null, "available_image_bounds": null, "metadata": {}}),
    };
    json!({
        "OTIO_SCHEMA": "Clip.2", "name": name, "source_range": range(frames), "effects": [], "markers": markers(about["notes"].as_str().unwrap_or_default(), frames), "enabled": true, "metadata": {"il_teatrino": about},
        "media_references": {"DEFAULT_MEDIA": reference}, "active_media_reference_key": "DEFAULT_MEDIA",
    })
}
fn timeline(name: &str, clips: Vec<Value>) -> Value {
    let track = json!({"OTIO_SCHEMA": "Track.1", "name": "Cuts", "kind": "Video", "source_range": null, "effects": [], "markers": [], "enabled": true, "metadata": {}, "children": clips});
    let stack = json!({"OTIO_SCHEMA": "Stack.1", "name": "tracks", "source_range": null, "effects": [], "markers": [], "enabled": true, "metadata": {}, "children": [track]});
    let about = json!({"il_teatrino": {"extension": concat!("il-teatrino ", env!("CARGO_PKG_VERSION"))}});
    json!({"OTIO_SCHEMA": "Timeline.1", "name": name, "global_start_time": null, "metadata": about, "tracks": stack})
}

#[operator(
    id = "il_teatrino.cut.export_otio",
    allows_undo = false,
    label = "Export timeline",
    writes_disk,
    params(path(String, doc = "A new file, ending in .otio. Omit it for a new name in the exports folder of the project")),
    description = "Write all cuts in their order as OpenTimelineIO, with the newest complete export of each. The report names cuts without one."
)]
pub fn export_otio(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    match write(world, params.as_str("path")) {
        Ok(report) => {
            jackdaw_extension::op::report_to_caller(world, report.to_string());
            OperatorResult::Finished
        }
        Err(reason) => refused(world, "timeline", &reason),
    }
}
fn write(world: &mut World, wanted: Option<&str>) -> Result<Value, String> {
    let scene = world.get_resource::<jackdaw_extension::document::SceneFilePath>().and_then(|s| s.path.clone());
    let folder = scene.as_deref().and_then(|s| capture::project_folder(s, "exports"));
    let title = scene.as_deref().and_then(|s| Path::new(s).file_stem()).map_or("scene".into(), |s| s.to_string_lossy().into_owned());
    let path = match wanted {
        Some(path) if path.ends_with(".otio") => PathBuf::from(path),
        Some(_) => return Err("path must end in .otio".into()),
        None => {
            let folder = folder.clone().ok_or("save the scene first, or give a path")?;
            let free = (1..10_000).map(|i| folder.join(format!("{}-{i}.otio", capture::clean(&title)))).find(|p| fs::symlink_metadata(p).is_err());
            free.ok_or("there is no free name left")?
        }
    };
    let cuts = order::all(world);
    if cuts.is_empty() {
        return Err("the scene has no cuts".into());
    }
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("{} cannot be made: {e}", parent.display()))?;
    // Links and .. would count as steps of the way.
    let whole = |p: &Path| fs::canonicalize(p).map_err(|e| format!("{} cannot be read: {e}", p.display()));
    let at = whole(parent)?;
    let all = folder.filter(|f| f.is_dir()).map(|f| whole(&f)).transpose()?.map(|f| exports(&f)).unwrap_or_default();
    let mut now = Now::new(world);
    let (mut clips, mut missing, mut frames) = (vec![], vec![], 0);
    for (e, name) in &cuts {
        let Some(own) = world.get::<IlTeatrinoCut>(*e).cloned() else { continue };
        let id = world.get::<SceneNodeId>(*e).map(key);
        let print = takes::freeze(world, *e).map(|f| f["print"].clone()).unwrap_or_default();
        let found = media(&all, id.as_deref(), name, &print, &mut now);
        if let Err(reason) = found {
            missing.push(json!({"cut": name, "reason": reason}));
        }
        let length = own.duration_frames.max(1);
        let about = json!({"id": id, "beat": own.beat, "notes": own.notes, "settings": print});
        clips.push(clip(name, length, &about, found.ok(), &at));
        frames += length;
    }
    let text = serde_json::to_string_pretty(&timeline(&title, clips)).map_err(|e| e.to_string())?;
    capture::export::write_new(&path, text.as_bytes()).map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => format!("{} exists, and a timeline never replaces a file", path.display()),
        _ => format!("{} cannot be written: {e}", path.display()),
    })?;
    let without: Vec<_> = missing.iter().map(|m| format!("{}: {}", m["cut"].as_str().unwrap_or_default(), m["reason"].as_str().unwrap_or_default())).collect();
    let without = if without.is_empty() { String::new() } else { format!(". Without frames: {}", without.join("; ")) };
    world.get_resource_or_init::<capture::export::Exporting>().say(format!("The timeline is in {}{without}", path.display()));
    Ok(json!({"path": path, "cuts": cuts.len(), "frames": frames, "without_frames": missing}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ways_lead_from_the_file_to_the_frames() {
        let way = |a: &str, b: &str| relative(Path::new(a), Path::new(b));
        assert_eq!(way("/p/exports/s", "/p/exports/s/a-1"), "a-1/");
        assert_eq!(way("/p/films", "/p/exports/my s/a#1%"), "../exports/my%20s/a%231%25/");
        assert_eq!(way("/p", "/p"), "./");
        assert_eq!(escape("é"), "%C3%A9");
    }

    #[test]
    fn notes_about_a_frame_become_markers() {
        let all = markers("plain @3\n[ ] fix the hand @3\n[x] no frame\n[x] done @0\n[ ] too late @9", 9);
        let short: Vec<_> = all
            .iter()
            .map(|m| (m["name"].as_str().unwrap(), m["color"].as_str().unwrap(), m["marked_range"]["start_time"]["value"].as_f64().unwrap()))
            .collect();
        assert_eq!(short, [("fix the hand", "RED", 3.), ("done", "GREEN", 0.)]);
    }

    fn sequence(dir: &Path, name: &str, change: impl FnOnce(&mut Value)) {
        let folder = dir.join(name);
        fs::create_dir_all(&folder).unwrap();
        let mut all = json!({"node": "2", "cut": "shot", "settings": "now", "from": 0, "to": 1, "duration_frames": 2, "frames": [{"file": "0000.png", "bytes": 1}, {"file": "0001.png", "bytes": 1}]});
        change(&mut all);
        ["0000.png", "0001.png"].iter().for_each(|f| fs::write(folder.join(f), "x").unwrap());
        fs::write(folder.join("sequence.json"), all.to_string()).unwrap();
    }

    #[test]
    fn only_a_whole_export_of_the_cut_as_it_is_now_counts() {
        let dir = std::env::temp_dir().join(format!("il-teatrino-otio-{}", std::process::id()));
        _ = fs::remove_dir_all(&dir);
        // The project says where its files are, whatever the folder is called.
        let assets = dir.join("files");
        fs::create_dir_all(&assets).unwrap();
        fs::write(assets.join("skin.png"), "one").unwrap();
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin { file_path: assets.to_string_lossy().into_owned(), ..default() }));
        let chair = app.world_mut().spawn((SceneNodeId(7), jackdaw_extension::scene::GltfSource { path: "chair.glb".into(), scene_index: 0 })).id();
        let mut find = |print: &str| {
            media(&exports(&dir), Some("2"), "shot", &json!(print), &mut Now::new(app.world_mut()))
                .map(|m| m.folder.file_name().unwrap().to_string_lossy().into_owned())
        };
        assert_eq!(find("now"), Err("it has no complete export"));
        sequence(&dir, "shot-1.partial", |_| {});
        sequence(&dir, "part", |s| s["duration_frames"] = json!(3));
        sequence(&dir, "other", |s| s["node"] = json!("3"));
        sequence(&dir, "gone", |_| {});
        fs::remove_file(dir.join("gone/0001.png")).unwrap();
        sequence(&dir, "cut-short", |s| s["frames"][1]["bytes"] = json!(2));
        assert_eq!(find("now"), Err("it has no complete export"));
        sequence(&dir, "old", |s| s["settings"] = json!("before"));
        assert_eq!(find("now"), Err("it was changed since its last export"));
        sequence(&dir, "shot-2", |_| {});
        std::thread::sleep(std::time::Duration::from_millis(20));
        // The name inside the cut can change, but not its id.
        sequence(&dir, "shot-1", |s| s["cut"] = json!("renamed"));
        assert_eq!(find("now"), Ok("shot-1".into()));
        assert_eq!(find("before"), Ok("old".into()));
        // A model or picture that was replaced since, with the same length.
        let skin = |hash: &str| json!({"skin.png": {"blake3": hash, "bytes": 3}});
        let one = blake3::hash(b"one").to_hex().to_string();
        std::thread::sleep(std::time::Duration::from_millis(20));
        sequence(&dir, "shot-3", |s| s["assets"] = skin(&one));
        assert_eq!(find("now"), Ok("shot-3".into()));
        std::thread::sleep(std::time::Duration::from_millis(20));
        // Only written again.
        fs::write(assets.join("skin.png"), "one").unwrap();
        assert_eq!(find("now"), Ok("shot-3".into()));
        fs::write(assets.join("skin.png"), "two").unwrap();
        // The date says nothing. A file that was put back can have an old one.
        fs::File::options().write(true).open(assets.join("skin.png")).unwrap().set_modified(std::time::UNIX_EPOCH).unwrap();
        ["shot-1", "shot-2"].iter().for_each(|f| fs::remove_dir_all(dir.join(f)).unwrap());
        assert_eq!(find("now"), Err("a file of its models was changed since its last export"));
        fs::remove_file(assets.join("skin.png")).unwrap();
        assert!(find("now").is_err());
        // One that was not there for the export either.
        sequence(&dir, "shot-3", |s| s["assets"] = json!({"skin.png": {"missing": true}}));
        assert_eq!(find("now"), Ok("shot-3".into()));
        // The node points to another file, and the old one is still there.
        sequence(&dir, "shot-3", |s| s["models"] = json!({"7": ["chair.glb", 0]}));
        assert_eq!(find("now"), Ok("shot-3".into()));
        app.world_mut().get_mut::<jackdaw_extension::scene::GltfSource>(chair).unwrap().path = "table.glb".into();
        let found = media(&exports(&dir), Some("2"), "shot", &json!("now"), &mut Now::new(app.world_mut())).err();
        assert_eq!(found, Some("a node got another model since its last export"));
        fs::remove_dir_all(dir).unwrap();
    }
}
