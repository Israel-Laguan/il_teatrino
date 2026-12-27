//! Photos and exports that nothing uses any more: list them, move them to a trash folder, and empty that.
//!
//! Undo does not reach the disk. So nothing happens without a list and its code, and in doubt a file counts as used. Only the
//! folders of the open scene are looked at: a scene in another tab can have takes that no file names yet.
use super::*;
use capture::export::PARTIAL;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use takes::Takes;

pub const TRASH: &str = ".trash";
const KINDS: [&str; 2] = ["photos", "exports"];

/// A file or a folder, with everything that belongs to it.
#[derive(Clone, PartialEq, Debug)]
struct Thing {
    /// The photo or the folder of the export.
    path: PathBuf,
    /// What moves: the images and the record of a photo, or the one folder.
    parts: Vec<PathBuf>,
    /// Every file in it, with its length and date.
    files: Vec<(PathBuf, u64, Option<SystemTime>)>,
    why: String,
}
/// The folders of the open scene.
struct Place {
    project: PathBuf,
    /// The name that the folders of the scene have.
    scene: String,
}
impl Place {
    fn of(world: &World) -> Result<Self, String> {
        const SAVE: &str = "save the scene first, because photos and exports are in folders with its name";
        let scene = world.get_resource::<jackdaw_extension::document::SceneFilePath>().and_then(|s| s.path.clone()).ok_or(SAVE)?;
        let folder = capture::project_folder(&scene, "photos").ok_or(SAVE)?;
        let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or(SAVE)?;
        let project = folder.parent().and_then(Path::parent).ok_or(SAVE)?;
        let project = fs::canonicalize(project).map_err(|e| format!("{} cannot be read: {e}", project.display()))?;
        Ok(Self { project, scene: name })
    }
    fn folder(&self, kind: &str) -> PathBuf {
        self.project.join(kind).join(&self.scene)
    }
}
/// What is in a folder. A link in the way there leads somewhere else, so that is refused. None if there is no such folder.
fn inside(project: &Path, folder: &Path) -> Result<Vec<PathBuf>, String> {
    let ways: Vec<_> = folder.ancestors().take_while(|a| *a != project).collect();
    for way in ways.into_iter().rev() {
        match fs::symlink_metadata(way) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(format!("{} cannot be read: {e}", way.display())),
            Ok(about) if !about.is_dir() => return Err(format!("{} is a link or a file, and not a folder of the project", way.display())),
            Ok(_) => {}
        }
    }
    let read = || -> std::io::Result<Vec<PathBuf>> { fs::read_dir(folder)?.map(|f| Ok(f?.path())).collect() };
    let mut all = read().map_err(|e| format!("{} cannot be read: {e}", folder.display()))?;
    all.sort();
    Ok(all)
}
fn name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}
fn json_file(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}
fn about(path: &Path) -> Option<(PathBuf, u64, Option<SystemTime>)> {
    let about = fs::symlink_metadata(path).ok()?;
    about.is_file().then(|| (path.to_owned(), about.len(), about.modified().ok()))
}
fn ours(record: &Value) -> bool {
    record["extension"].as_str().is_some_and(|e| e.starts_with("il-teatrino "))
}

/// The text of all scenes and timelines of the project. A photo or an export that one of them names is used.
struct Mentions(Vec<Vec<u8>>);
impl Mentions {
    fn read(project: &Path) -> Result<Self, String> {
        let (mut texts, mut open, mut seen) = (vec![], vec![project.to_owned()], BTreeSet::new());
        while let Some(folder) = open.pop() {
            // Links count here, because a scene can be in a linked folder. Each folder is read once, so links in a circle end.
            let bad = |e: std::io::Error| format!("{} cannot be read, so nothing can be called unused: {e}", folder.display());
            if !seen.insert(fs::canonicalize(&folder).map_err(bad)?) {
                continue;
            }
            for entry in fs::read_dir(&folder).map_err(bad)? {
                let path = entry.map_err(bad)?.path();
                let end = path.extension().map(|e| e.to_string_lossy().to_lowercase());
                let text = matches!(end.as_deref(), Some("bsn" | "otio"));
                match fs::metadata(&path) {
                    Ok(about) if about.is_dir() => {
                        if ![".git", "target", "node_modules"].contains(&name(&path).as_str()) {
                            open.push(path);
                        }
                    }
                    _ if !text => {}
                    Ok(_) => texts.push(fs::read(&path).map_err(|e| format!("{} cannot be read, so nothing can be called unused: {e}", path.display()))?),
                    Err(e) => return Err(format!("{} cannot be read, so nothing can be called unused: {e}", path.display())),
                }
            }
        }
        Ok(Self(texts))
    }
    /// Whether one has this name of a file or folder in it. A longer name with it inside counts too.
    fn has(&self, name: &str) -> bool {
        // Other signs can be written in another way in these files.
        let plain = |c: char| c.is_alphanumeric() || "-_.".contains(c);
        if name.is_empty() || !name.chars().all(plain) {
            return true;
        }
        let within = |name: &[u8]| self.0.iter().any(|text| text.windows(name.len()).any(|w| w == name));
        within(name.as_bytes()) || within(otio::escape(name).as_bytes())
    }
}

/// The photos that no take names, with their images and records.
fn photos(place: &Place, taken: &BTreeSet<String>, mentions: &Mentions) -> Result<Vec<Thing>, String> {
    let all = inside(&place.project, &place.folder("photos"))?;
    let mut out = vec![];
    for record in all.iter().filter(|p| name(p).ends_with(".png.sample.json")) {
        let photo = PathBuf::from(record.to_string_lossy().trim_end_matches(".sample.json"));
        let title = name(&photo);
        // One that is just being written has a journal beside it.
        if taken.contains(&title) || mentions.has(&title) || all.iter().any(|p| name(p) == format!("{title}.publish.json")) {
            continue;
        }
        let Some(sample) = json_file(record).filter(ours) else { continue };
        let mut parts = vec![];
        let ends = [("png", ""), ("depth", ".depth.png"), ("semantic_id", ".semantic.png"), ("cel", ".cel.png")];
        // Each image has to be the one that was written.
        let whole = ends.iter().filter(|(key, _)| sample[*key].is_object()).all(|(key, end)| {
            let path = PathBuf::from(format!("{}{end}", photo.display()));
            let same = about(&path).is_some() && fs::read(&path).is_ok_and(|b| sample[*key]["blake3"] == blake3::hash(&b).to_hex().as_str());
            parts.push(path);
            same
        });
        parts.push(record.clone());
        let files: Vec<_> = parts.iter().filter_map(|p| about(p)).collect();
        if !whole || !sample["png"].is_object() || files.len() != parts.len() {
            continue;
        }
        let why = if sample["preview"] == true { "a preview, which is in no take" } else { "no take has this photo" };
        out.push(Thing { path: photo, parts, files, why: why.into() });
    }
    Ok(out)
}
/// Whether an export wrote this file.
fn frame_file(name: &str) -> bool {
    ["sequence.json", "stopped.json"].contains(&name) || name.strip_suffix(".png").is_some_and(|n| n.len() >= 4 && n.bytes().all(|b| b.is_ascii_digit()))
}
/// Folders of exports that stopped, and those that a newer one replaces.
fn exports(place: &Place, mentions: &Mentions, now: SystemTime) -> Result<Vec<Thing>, String> {
    let mut out = vec![];
    let mut whole: Vec<(Thing, Value, SystemTime)> = vec![];
    for folder in inside(&place.project, &place.folder("exports"))? {
        if !fs::symlink_metadata(&folder).is_ok_and(|a| a.is_dir()) {
            continue;
        }
        let parts = inside(&place.project, &folder)?;
        let files: Vec<_> = parts.iter().filter(|p| frame_file(&name(p))).filter_map(|p| about(p)).collect();
        // Something else in it is of someone else.
        if files.len() != parts.len() {
            continue;
        }
        let newest = files.iter().filter_map(|f| f.2).max().or_else(|| fs::metadata(&folder).ok()?.modified().ok());
        let thing = |why: &str| Thing { path: folder.clone(), parts: vec![folder.clone()], files: files.clone(), why: why.into() };
        let title = name(&folder);
        if title.ends_with(PARTIAL) {
            // After a crash the reason is missing. But then another editor could still be writing it.
            let old = newest.is_some_and(|t| now.duration_since(t).is_ok_and(|age| age > Duration::from_secs(3600)));
            let stopped = parts.iter().any(|p| name(p) == "stopped.json");
            if (stopped || old) && !mentions.has(&title) {
                out.push(thing(if stopped { "an export that was stopped" } else { "an export that was interrupted" }));
            }
            continue;
        }
        let Some(sequence) = json_file(&folder.join("sequence.json")).filter(ours) else { continue };
        let frames = sequence["frames"].as_array().cloned().unwrap_or_default();
        let there = |f: &Value| files.iter().any(|(p, bytes, _)| Some(name(p).as_str()) == f["file"].as_str() && Some(*bytes) == f["bytes"].as_u64());
        if frames.is_empty() || !frames.iter().all(there) {
            continue;
        }
        let Some(written) = files.iter().find(|f| name(&f.0) == "sequence.json").and_then(|f| f.2) else { continue };
        whole.push((thing(""), sequence, written));
    }
    // A smaller one or another part of the cut replaces nothing.
    let kind = |s: &Value| json!([if s["node"].is_null() { &s["cut"] } else { &s["node"] }, s["from"], s["to"], s["width"], s["height"]]).to_string();
    for (thing, sequence, written) in &whole {
        let newer = whole.iter().filter(|o| kind(&o.1) == kind(sequence) && o.2 > *written).max_by_key(|o| o.2);
        if let Some((newer, ..)) = newer.filter(|_| !mentions.has(&name(&thing.path))) {
            out.push(Thing { why: format!("{} is a newer export of the same frames", name(&newer.path)), ..thing.clone() });
        }
    }
    Ok(out)
}
/// Everything of the open scene that nothing uses.
fn unused(world: &mut World, place: &Place) -> Result<Vec<Thing>, String> {
    if world.get_resource::<capture::export::Exporting>().is_some_and(capture::export::Exporting::running) {
        return Err(capture::export::RUNNING.into());
    }
    if world.query::<&capture::Still>().iter(world).next().is_some() {
        return Err("a photo is being taken. Wait for it first".into());
    }
    let mentions = Mentions::read(&place.project)?;
    let mut taken = BTreeSet::new();
    for takes in world.query::<&Takes>().iter(world) {
        // A take that cannot be read could have any photo.
        for text in takes.takes.values() {
            let take: Value = serde_json::from_str(text).map_err(|e| format!("a take is damaged, so nothing can be called unused: {e}"))?;
            let paths = take["photos"].as_array().into_iter().flatten().filter_map(|p| p["path"].as_str());
            taken.extend(paths.map(|p| p.rsplit(['/', '\\']).next().unwrap_or(p).to_owned()));
        }
    }
    let mut all = photos(place, &taken, &mentions)?;
    all.extend(exports(place, &mentions, SystemTime::now())?);
    Ok(all)
}
/// Every file in the trash of the project. Links count as files, and are never followed.
fn trash(project: &Path) -> Result<Vec<(PathBuf, u64, Option<SystemTime>)>, String> {
    let mut out = vec![];
    for kind in KINDS {
        let mut open = vec![project.join(kind).join(TRASH)];
        while let Some(folder) = open.pop() {
            for path in inside(project, &folder)? {
                let about = fs::symlink_metadata(&path).map_err(|e| format!("{} cannot be read: {e}", path.display()))?;
                if about.is_dir() { open.push(path) } else { out.push((path, about.len(), about.modified().ok())) }
            }
        }
    }
    out.sort();
    Ok(out)
}
fn code(of: &impl std::fmt::Debug) -> String {
    state::short(&format!("{of:?}"))
}

/// What the window and MCP get.
pub struct List {
    pub report: Value,
    pub code: String,
}
fn listed(place: &Place, things: &[Thing]) -> List {
    let bytes = |t: &Thing| t.files.iter().map(|f| f.1).sum::<u64>();
    let rows: Vec<_> = things.iter().map(|t| json!({"path": t.path, "why": t.why, "files": t.files.len(), "bytes": bytes(t)})).collect();
    let code = code(&things);
    let confirm = (!things.is_empty()).then_some(&code);
    let folders = KINDS.map(|k| place.folder(k));
    let report = json!({"unused": rows, "bytes": things.iter().map(bytes).sum::<u64>(), "looked_in": folders, "done": false, "confirm": confirm});
    List { report, code }
}
pub fn list(world: &mut World) -> Result<List, String> {
    let place = Place::of(world)?;
    Ok(listed(&place, &unused(world, &place)?))
}
pub fn list_trash(world: &World) -> Result<List, String> {
    let place = Place::of(world)?;
    let all = trash(&place.project)?;
    let rows: Vec<_> = all.iter().map(|f| json!({"path": f.0, "bytes": f.1})).collect();
    let code = code(&all);
    let confirm = (!all.is_empty()).then_some(&code);
    let report = json!({"trash": rows, "bytes": all.iter().map(|f| f.1).sum::<u64>(), "done": false, "confirm": confirm});
    Ok(List { report, code })
}

/// Move everything, each thing whole or not at all. The trash has the same folders, and another number if a name is there already.
fn throw_away(place: &Place, things: &[Thing]) -> Result<Vec<PathBuf>, String> {
    let kind = |t: &Thing| if t.path.starts_with(place.folder("photos")) { "photos" } else { "exports" };
    let there = |p: &Path| fs::symlink_metadata(p).is_ok();
    let mut moved = vec![];
    for thing in things {
        let root = place.project.join(kind(thing)).join(TRASH);
        let folders = (1..10_000).map(|n| if n == 1 { root.join(&place.scene) } else { root.join(n.to_string()).join(&place.scene) });
        let free = |folder: &PathBuf| !thing.parts.iter().any(|p| there(&folder.join(name(p))));
        let folder = folders.into_iter().find(free).ok_or("the trash has no free name left")?;
        let step = || -> Result<(), String> {
            // A trash that is a link would take the files somewhere else.
            inside(&place.project, &folder)?;
            fs::create_dir_all(&folder).map_err(|e| format!("{} cannot be made: {e}", folder.display()))?;
            for (i, part) in thing.parts.iter().enumerate() {
                if let Err(e) = fs::rename(part, folder.join(name(part))) {
                    let back = thing.parts[..i].iter().all(|p| fs::rename(folder.join(name(p)), p).is_ok());
                    let rest = if back { "It is where it was" } else { "A part of it is in the trash" };
                    return Err(format!("{} cannot be moved: {e}. {rest}", part.display()));
                }
            }
            Ok(())
        };
        step().map_err(|e| format!("{e}. {} of {} are in the trash", moved.len(), things.len()))?;
        moved.push(folder.join(name(&thing.path)));
    }
    Ok(moved)
}
/// Delete these files, and the folders of the trash that are empty then.
fn delete(project: &Path, files: &[(PathBuf, u64, Option<SystemTime>)]) -> Result<(), String> {
    for (done, (path, ..)) in files.iter().enumerate() {
        fs::remove_file(path).map_err(|e| format!("{} cannot be deleted: {e}. {done} of {} files are deleted", path.display(), files.len()))?;
    }
    for kind in KINDS {
        let root = project.join(kind).join(TRASH);
        let mut folders: BTreeSet<&Path> = files.iter().flat_map(|f| f.0.ancestors()).filter(|p| p.starts_with(&root)).collect();
        // The deepest ones first. One with something new in it stays.
        while let Some(folder) = folders.pop_last() {
            _ = fs::remove_dir(folder);
        }
    }
    Ok(())
}
const OLD: &str = "something changed since the list, or the code is for another one. Make the list again, and use its new code";

#[operator(
    id = "il_teatrino.files.list",
    allows_undo = false,
    label = "List unused files",
    params(trash(bool, default = false, doc = "List what is in the trash of the project instead")),
    description = "List photos that no take has, exports that stopped, and exports that a newer one replaces, in the folders of the open scene. Gives a code for files.clean, or with trash for files.empty_trash. Changes nothing."
)]
pub fn files_list(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    match if params.as_bool("trash").unwrap_or(false) { list_trash(world) } else { list(world) } {
        Ok(list) => {
            jackdaw_extension::op::report_to_caller(world, list.report.to_string());
            OperatorResult::Finished
        }
        Err(reason) => refused(world, "files", &reason),
    }
}
#[operator(
    id = "il_teatrino.files.clean",
    allows_undo = false,
    label = "Move unused files to the trash",
    writes_disk,
    params(confirm(String, doc = "The code from files.list")),
    description = "Move the files of files.list to photos/.trash and exports/.trash in the project. Nothing is deleted, but undo does not bring them back. Refused if anything changed since the list."
)]
pub fn files_clean(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let act = |world: &mut World| -> Result<Value, String> {
        let confirm = params.as_str("confirm").ok_or("confirm is missing. files.list gives the code")?;
        let place = Place::of(world)?;
        let things = unused(world, &place)?;
        let list = listed(&place, &things);
        if things.is_empty() || confirm != list.code {
            return Err(OLD.into());
        }
        let moved = throw_away(&place, &things)?;
        Ok(json!({"moved": moved, "bytes": list.report["bytes"], "done": true}))
    };
    match act(world) {
        Ok(report) => {
            jackdaw_extension::op::report_to_caller(world, report.to_string());
            OperatorResult::Finished
        }
        Err(reason) => refused(world, "files", &reason),
    }
}
#[operator(
    id = "il_teatrino.files.empty_trash",
    allows_undo = false,
    label = "Empty trash",
    writes_disk,
    params(confirm(String, doc = "The code from files.list with trash")),
    description = "Delete everything in photos/.trash and exports/.trash of the project for good. Refused if anything changed since the list."
)]
pub fn files_empty_trash(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let act = |world: &mut World| -> Result<Value, String> {
        let confirm = params.as_str("confirm").ok_or("confirm is missing. files.list with trash gives the code")?;
        let place = Place::of(world)?;
        let files = trash(&place.project)?;
        if files.is_empty() || confirm != code(&files) {
            return Err(OLD.into());
        }
        delete(&place.project, &files)?;
        Ok(json!({"deleted": files.len(), "bytes": files.iter().map(|f| f.1).sum::<u64>(), "done": true}))
    };
    match act(world) {
        Ok(report) => {
            jackdaw_extension::op::report_to_caller(world, report.to_string());
            OperatorResult::Finished
        }
        Err(reason) => refused(world, "files", &reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: u64 = 86400;
    struct Project {
        world: World,
        dir: PathBuf,
        cut: Entity,
    }
    impl Project {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("il-teatrino-files-{name}-{}", std::process::id()));
            _ = fs::remove_dir_all(&dir);
            for folder in ["assets/scenes", "photos/two", "exports/two"] {
                fs::create_dir_all(dir.join(folder)).unwrap();
            }
            let dir = fs::canonicalize(dir).unwrap();
            let scene = dir.join("assets/scenes/two.bsn");
            fs::write(&scene, "nothing").unwrap();
            let mut world = World::new();
            world.insert_resource(jackdaw_extension::document::SceneFilePath { path: Some(scene.to_string_lossy().into_owned()), ..default() });
            let cut = world.spawn((SceneNodeId(1), IlTeatrinoCut { name: "a".into(), ..default() })).id();
            Self { world, dir, cut }
        }
        fn write(&self, path: &str, text: &str) -> PathBuf {
            let path = self.dir.join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, text).unwrap();
            path
        }
        fn photo(&self, name: &str) {
            let hash = |text: &str| json!({"blake3": blake3::hash(text.as_bytes()).to_hex().to_string()});
            let sample = json!({"extension": "il-teatrino 1.0.0", "sample_id": name, "png": hash("picture"), "depth": hash("depth")});
            self.write(&format!("photos/two/{name}"), "picture");
            self.write(&format!("photos/two/{name}.depth.png"), "depth");
            self.write(&format!("photos/two/{name}.sample.json"), &sample.to_string());
        }
        fn export(&self, name: &str, day: u64, change: impl FnOnce(&mut Value)) {
            let mut all = json!({"extension": "il-teatrino 1.0.0", "node": "1", "cut": "a", "from": 0, "to": 0, "width": 9, "height": 9, "frames": [{"file": "0000.png", "bytes": 1}]});
            change(&mut all);
            self.write(&format!("exports/two/{name}/0000.png"), "x");
            let list = self.write(&format!("exports/two/{name}/sequence.json"), &all.to_string());
            Self::date(&list, SystemTime::UNIX_EPOCH + Duration::from_secs(day * DAY));
        }
        fn date(path: &Path, when: SystemTime) {
            fs::File::options().write(true).open(path).unwrap().set_modified(when).unwrap();
        }
        fn take(&mut self, photo: &str) {
            let take = json!({"photos": [{"path": format!("/elsewhere/photos/two/{photo}")}]}).to_string();
            self.world.entity_mut(self.cut).insert(Takes { takes: [("1".to_owned(), take)].into(), ..default() });
        }
        fn unused(&mut self) -> Result<Vec<String>, String> {
            let place = Place::of(&self.world)?;
            Ok(unused(&mut self.world, &place)?.iter().map(|t| format!("{}: {}", name(&t.path), t.why)).collect())
        }
        /// Every file, by its path in the project.
        fn files(&self) -> Vec<String> {
            let (mut out, mut open) = (vec![], vec![self.dir.clone()]);
            while let Some(folder) = open.pop() {
                for path in fs::read_dir(folder).unwrap().map(|f| f.unwrap().path()) {
                    if fs::symlink_metadata(&path).unwrap().is_dir() {
                        open.push(path);
                    } else {
                        out.push(path.strip_prefix(&self.dir).unwrap().to_string_lossy().replace('\\', "/"));
                    }
                }
            }
            out.sort();
            out
        }
        fn clean(&mut self) -> Vec<PathBuf> {
            let place = Place::of(&self.world).unwrap();
            let things = unused(&mut self.world, &place).unwrap();
            throw_away(&place, &things).unwrap()
        }
    }
    impl Drop for Project {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn only_photos_that_nothing_names_are_unused() {
        let mut p = Project::new("photos");
        ["taken.png", "saved.png", "other.png", "free.png", "edited.png", "foreign.png", "busy.png", "odd name.png"].iter().for_each(|n| p.photo(n));
        assert_eq!(p.unused().unwrap().len(), 7);
        // In the open scene, in its file, and in another scene.
        p.take("taken.png");
        p.write("assets/scenes/two.bsn", r#"takes: "{\"photos\":[{\"path\":\"/x/photos/two/saved.png\"}]}""#);
        p.write("assets/scenes/deep/third.BSN", "photos/two/other.png");
        // Not as it was written, not written by us, and just being written.
        p.write("photos/two/edited.png", "another picture");
        p.write("photos/two/foreign.png.sample.json", r#"{"png": {}}"#);
        p.write("photos/two/busy.png.publish.json", "{}");
        p.write("photos/two/a-takes-1-2-1.png", "a comparison");
        assert_eq!(p.unused().unwrap(), ["free.png: no take has this photo"]);
        // A photo of another scene is not looked at.
        p.write("photos/three/x.png", "x");
        assert_eq!(p.unused().unwrap().len(), 1);
    }

    #[test]
    fn in_doubt_nothing_is_unused() {
        let mut p = Project::new("doubt");
        p.photo("free.png");
        p.take("x.png");
        assert_eq!(p.unused().unwrap().len(), 1);
        let damaged = Takes { takes: [("1".to_owned(), "{".to_owned())].into(), ..default() };
        p.world.entity_mut(p.cut).insert(damaged);
        assert!(p.unused().unwrap_err().contains("a take is damaged"));
        p.take("x.png");
        #[cfg(unix)]
        {
            // A scene whose link leads nowhere cannot be read.
            let link = p.dir.join("assets/scenes/lost.bsn");
            std::os::unix::fs::symlink("/nowhere/at/all.bsn", &link).unwrap();
            let why = p.unused().unwrap_err();
            assert!(why.contains("lost.bsn cannot be read, so nothing can be called unused"), "{why}");
            fs::remove_file(link).unwrap();
            // Scenes in a linked folder count, and a circle of links ends.
            let away = Project::new("away");
            away.write("assets/scenes/far.bsn", "free.png");
            std::os::unix::fs::symlink(away.dir.join("assets"), p.dir.join("assets/shared")).unwrap();
            std::os::unix::fs::symlink(&p.dir, p.dir.join("assets/circle")).unwrap();
            assert!(p.unused().unwrap().is_empty());
        }
        p.world.insert_resource(jackdaw_extension::document::SceneFilePath::default());
        assert!(p.unused().unwrap_err().contains("save the scene first"));
    }

    #[cfg(unix)]
    #[test]
    fn links_are_never_followed() {
        use std::os::unix::fs::symlink;
        let away = Project::new("link-target");
        away.photo("free.png");
        let mut p = Project::new("link");
        // A photo that is a link, and an export with a link in it.
        p.photo("mine.png");
        fs::remove_file(p.dir.join("photos/two/mine.png")).unwrap();
        symlink(away.dir.join("photos/two/free.png"), p.dir.join("photos/two/mine.png")).unwrap();
        p.export("a-1", 1, |_| {});
        p.export("a-2", 2, |_| {});
        fs::remove_file(p.dir.join("exports/two/a-1/0000.png")).unwrap();
        symlink(away.dir.join("photos/two/free.png"), p.dir.join("exports/two/a-1/0000.png")).unwrap();
        assert!(p.unused().unwrap().is_empty());
        // The folder itself.
        fs::remove_dir_all(p.dir.join("photos/two")).unwrap();
        symlink(away.dir.join("photos/two"), p.dir.join("photos/two")).unwrap();
        assert!(p.unused().unwrap_err().contains("is a link or a file"));
        fs::remove_file(p.dir.join("photos/two")).unwrap();
        // The trash.
        p.photo("free.png");
        symlink(&away.dir, p.dir.join("photos/.trash")).unwrap();
        let place = Place::of(&p.world).unwrap();
        let things = unused(&mut p.world, &place).unwrap();
        assert!(throw_away(&place, &things).unwrap_err().contains("is a link or a file"));
        assert!(trash(&place.project).unwrap_err().contains("is a link or a file"));
        assert_eq!((away.files().len(), p.dir.join("photos/two/free.png").is_file()), (4, true));
        fs::remove_file(p.dir.join("photos/.trash")).unwrap();
        // A link in the trash goes, and not what it leads to.
        fs::create_dir(p.dir.join("photos/.trash")).unwrap();
        symlink(&away.dir, p.dir.join("photos/.trash/link")).unwrap();
        delete(&place.project, &trash(&place.project).unwrap()).unwrap();
        assert_eq!((away.files().len(), p.dir.join("photos/.trash").exists()), (4, false));
    }

    #[test]
    fn a_newer_export_replaces_only_the_same_frames() {
        let mut p = Project::new("exports");
        p.export("a-1", 1, |_| {});
        p.export("a-2", 2, |_| {});
        p.export("a-3", 3, |_| {});
        // Larger, another part, another cut, and not all of its frames.
        p.export("large", 1, |s| s["width"] = json!(99));
        p.export("part", 1, |s| s["to"] = json!(5));
        p.export("b-1", 1, |s| s["node"] = json!("2"));
        p.export("broken", 1, |s| s["frames"][0]["bytes"] = json!(7));
        p.export("foreign", 1, |s| s["extension"] = json!("other"));
        p.export("full", 1, |_| {});
        p.write("exports/two/full/my notes.txt", "x");
        let newer = |n: &str| format!("{n}: a-3 is a newer export of the same frames");
        assert_eq!(p.unused().unwrap(), [newer("a-1"), newer("a-2")]);
        // A timeline points to one.
        p.write("films/film.otio", r#"{"target_url_base": "../exports/two/a-1/"}"#);
        assert_eq!(p.unused().unwrap(), [newer("a-2")]);
        // Stopped, interrupted long ago, and maybe still running in another editor.
        p.write("exports/two/a-4.partial/0000.png", "x");
        p.write("exports/two/a-4.partial/stopped.json", "{}");
        let old = p.write("exports/two/a-5.partial/0000.png", "x");
        Project::date(&old, SystemTime::now() - Duration::from_secs(2 * DAY));
        p.write("exports/two/a-6.partial/0000.png", "x");
        assert_eq!(p.unused().unwrap()[..2], ["a-4.partial: an export that was stopped".to_owned(), "a-5.partial: an export that was interrupted".to_owned()]);
        assert_eq!(p.unused().unwrap().len(), 3);
    }

    #[test]
    fn the_trash_has_the_same_files_and_replaces_none() {
        let mut p = Project::new("trash");
        p.photo("free.png");
        p.photo("taken.png");
        p.take("taken.png");
        p.export("a-1", 1, |_| {});
        p.export("a-2", 2, |_| {});
        let before = p.files();
        assert_eq!(p.clean().len(), 2);
        let moved = |f: &String| f.contains("two/free.png") || f.contains("two/a-1/");
        let there = |f: &String| if moved(f) { f.replacen("/two/", "/.trash/two/", 1) } else { f.clone() };
        let mut wanted: Vec<_> = before.iter().map(there).collect();
        wanted.sort();
        assert_eq!(p.files(), wanted);
        assert!(p.unused().unwrap().is_empty());
        // The same names again go beside the first ones.
        p.photo("free.png");
        assert_eq!(p.clean(), [p.dir.join("photos/.trash/2/two/free.png")]);
        assert_eq!(p.files().len(), before.len() + 3);
        // Only what was listed is deleted.
        let files = trash(&p.dir).unwrap();
        assert_eq!(files.len(), 8);
        let new = p.write("photos/.trash/two/new.png", "x");
        delete(&p.dir, &files).unwrap();
        assert!(new.is_file() && !p.dir.join("exports/.trash").exists());
        assert_eq!(
            p.files().iter().filter(|f| !f.contains(".trash")).cloned().collect::<Vec<_>>(),
            before.into_iter().filter(|f| !moved(f)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn names_in_the_trash_are_not_given_out_again() {
        let p = Project::new("names");
        let folder = p.dir.join("photos/two");
        assert!(!capture::in_trash(&folder, "a-f000-1.png"));
        p.write("photos/.trash/two/a-f000-1.png", "x");
        assert!(capture::in_trash(&folder, "a-f000-1.png") && !capture::in_trash(&folder, "a-f000-2.png"));
    }

    #[test]
    fn a_code_is_for_one_list_and_a_move_is_whole_or_not_at_all() {
        let mut p = Project::new("code");
        p.photo("free.png");
        let first = list(&mut p.world).unwrap();
        assert_eq!((first.report["unused"].as_array().map(Vec::len), first.report["confirm"].as_str()), (Some(1), Some(first.code.as_str())));
        assert_eq!(list(&mut p.world).unwrap().code, first.code);
        // Written again with the same content.
        Project::date(&p.dir.join("photos/two/free.png"), SystemTime::UNIX_EPOCH);
        let second = list(&mut p.world).unwrap();
        assert_ne!(second.code, first.code);
        p.photo("more.png");
        assert_ne!(list(&mut p.world).unwrap().code, second.code);
        let place = Place::of(&p.world).unwrap();
        let mut things = unused(&mut p.world, &place).unwrap();
        let before = p.files();
        things[0].parts.push(p.dir.join("photos/two/not there"));
        let why = throw_away(&place, &things).unwrap_err();
        assert!(why.contains("It is where it was. 0 of 2 are in the trash"), "{why}");
        assert_eq!(p.files(), before);
        assert!(list_trash(&p.world).unwrap().report["confirm"].is_null());
    }
}
