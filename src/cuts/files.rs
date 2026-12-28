//! Photos and exports that nothing uses any more: list them, move them to a trash folder, and empty that.
//!
//! Undo does not reach the disk. So nothing happens without a list and its code, and in doubt a file counts as used. Only the
//! folders of the open scene are looked at: a scene in another tab can have takes that no file names yet.
use super::*;
use capture::export::PARTIAL;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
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
    files: Vec<File>,
    why: String,
}
/// The folders of the open scene.
struct Place {
    project: PathBuf,
    /// The name that the folders of the scene have.
    scene: String,
    /// The file of the scene, without links in its path.
    file: PathBuf,
}
impl Place {
    fn of(world: &World) -> Result<Self, String> {
        const SAVE: &str = "save the scene first, because photos and exports are in folders with its name";
        let scene = world.get_resource::<jackdaw_extension::document::SceneFilePath>().and_then(|s| s.path.clone()).ok_or(SAVE)?;
        let folder = capture::project_folder(&scene, "photos").ok_or(SAVE)?;
        let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or(SAVE)?;
        let project = folder.parent().and_then(Path::parent).ok_or(SAVE)?;
        let project = fs::canonicalize(project).map_err(|e| format!("{} cannot be read: {e}", project.display()))?;
        // A scene that is gone from the disk has its takes only here.
        let file = fs::canonicalize(&scene).unwrap_or_else(|_| PathBuf::from(&scene));
        Ok(Self { project, scene: name, file })
    }
    fn folder(&self, kind: &str) -> PathBuf {
        self.project.join(kind).join(&self.scene)
    }
    /// Whether another scene has the same folders. On some systems, big and small letters are the same.
    fn is_shared_with(&self, scene: &Path) -> bool {
        let small = |p: &Path| p.to_string_lossy().to_lowercase();
        let other = capture::project_folder(&scene.to_string_lossy(), "photos").filter(|f| {
            let whole = f.parent().and_then(Path::parent).and_then(|p| fs::canonicalize(p).ok());
            whole.is_some_and(|p| small(&p.join("photos").join(name(f))) == small(&self.folder("photos")))
        });
        other.is_some() && fs::canonicalize(scene).map_or(true, |file| file != self.file)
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
pub(super) fn name(path: &Path) -> String {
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

/// All files of the project with one of these endings, and what could not be looked at. `skip` leaves out a folder.
pub(super) fn walk(project: &Path, ends: &[&str], skip: impl Fn(&Path) -> bool) -> (Vec<PathBuf>, Vec<(PathBuf, std::io::Error)>) {
    let (mut files, mut problems, mut open, mut seen) = (vec![], vec![], vec![project.to_owned()], BTreeSet::new());
    while let Some(folder) = open.pop() {
        // Links count here, because a scene can be in a linked folder. Each folder is read once, so links in a circle end.
        match fs::canonicalize(&folder) {
            Ok(real) if !seen.insert(real.clone()) => continue,
            Ok(_) => {}
            Err(e) => {
                problems.push((folder, e));
                continue;
            }
        }
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(e) => {
                problems.push((folder, e));
                continue;
            }
        };
        for entry in entries {
            let path = match entry {
                Ok(entry) => entry.path(),
                Err(e) => {
                    problems.push((folder.clone(), e));
                    continue;
                }
            };
            match fs::metadata(&path) {
                Ok(about) if about.is_dir() => {
                    if (folder != project || ![".git", "target", "node_modules"].contains(&name(&path).as_str())) && !skip(&path) {
                        open.push(path);
                    }
                }
                Ok(_) => {
                    if path.extension().is_some_and(|e| ends.iter().any(|end| e.eq_ignore_ascii_case(end))) {
                        files.push(path);
                    }
                }
                // Gone since the folder was read.
                Err(_) if fs::symlink_metadata(&path).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) => {}
                // A link that leads nowhere now can be a folder with scenes on another drive, whatever its name is.
                Err(e) => problems.push((path, e)),
            }
        }
    }
    files.sort();
    (files, problems)
}
/// The text of all scenes and timelines of the project. A photo or an export that one of them names is used.
struct Mentions(Vec<Vec<u8>>);
impl Mentions {
    fn read(place: &Place) -> Result<Self, String> {
        let bad = |path: &Path, e: &dyn std::fmt::Display| format!("{} cannot be read, so nothing can be called unused: {e}", path.display());
        let (files, problems) = walk(&place.project, &["bsn", "otio"], |_| false);
        if let Some((path, e)) = problems.first() {
            return Err(bad(path, e));
        }
        let mut texts = vec![];
        for path in files {
            if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("bsn")) && place.is_shared_with(&path) {
                return Err(format!(
                    "{} has the same folders for photos and exports as this scene, because its name is the same. So nothing can be called unused. Rename one of the two files",
                    path.display()
                ));
            }
            let text = fs::read(&path).map_err(|e| bad(&path, &e))?;
            let plain = [spelled_out(&text), Some(text)].into_iter().flatten().flat_map(|t| [without_percent(&t), Some(t)]);
            for text in plain.flatten() {
                // On macOS and Windows, large and small letters are the same file.
                texts.push(String::from_utf8_lossy(&text).to_lowercase().into_bytes());
                texts.push(text);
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
        let small = name.to_lowercase();
        within(name.as_bytes()) || within(small.as_bytes())
    }
}

/// The text with bytes in place of their numbers, as links write them: `%C3%A9`. Any sign can be written like that. None if it has no such numbers.
fn without_percent(text: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text;
    while let Some((&first, after)) = rest.split_first() {
        let number = after.get(..2).filter(|n| first == b'%' && n.iter().all(u8::is_ascii_hexdigit)).and_then(|n| std::str::from_utf8(n).ok());
        let byte = number.and_then(|n| u8::from_str_radix(n, 16).ok());
        out.push(byte.unwrap_or(first));
        rest = if byte.is_some() { &after[2..] } else { after };
    }
    (out.len() < text.len()).then_some(out)
}
/// The text with signs in place of their numbers, as Rust and JSON write them: `\u{e9}` and `\u00e9`. None if it has no such numbers.
fn spelled_out(text: &[u8]) -> Option<Vec<u8>> {
    let mut rest = std::str::from_utf8(text).ok().filter(|t| t.contains("\\u"))?;
    let four = |t: &str| t.get(..4).filter(|n| n.bytes().all(|b| b.is_ascii_hexdigit())).and_then(|n| u32::from_str_radix(n, 16).ok());
    // The sign after a `\u`, and how long its number is.
    let sign = |t: &str| -> Option<(char, usize)> {
        if let Some(inside) = t.strip_prefix('{') {
            let (number, _) = inside.split_once('}')?;
            return Some((char::from_u32(u32::from_str_radix(number, 16).ok()?)?, number.len() + 2));
        }
        let first = four(t)?;
        if !(0xd800..0xdc00).contains(&first) {
            return Some((char::from_u32(first)?, 4));
        }
        // JSON has two numbers for some signs. In a text inside a text, there are more strokes between them.
        let more = t[4..].trim_start_matches('\\');
        let second = four(more.strip_prefix('u')?).filter(|n| (0xdc00..0xe000).contains(n))?;
        Some((char::from_u32(0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00))?, t.len() - more.len() + 5))
    };
    let mut out = String::with_capacity(rest.len());
    while let Some(at) = rest.find("\\u") {
        let after = &rest[at + 2..];
        match sign(after) {
            Some((sign, long)) => {
                out += rest[..at].trim_end_matches('\\');
                out.push(sign);
                rest = &after[long..];
            }
            None => {
                out += &rest[..at + 2];
                rest = after;
            }
        }
    }
    out += rest;
    Some(out.into_bytes())
}
/// Whether this is a record of a photo as it was written. Its id is the checksum of everything else in it.
fn untouched(record: &Path) -> bool {
    let Ok(text) = fs::read_to_string(record) else { return false };
    let id = serde_json::from_str::<Value>(&text).ok().and_then(|s| s["sample_id"].as_str().map(str::to_owned)).unwrap_or_default();
    let field = format!("\"sample_id\":\"{id}\"");
    let rest = [format!(",{field}"), format!("{field},")].iter().find(|f| text.contains(f.as_str())).map(|f| text.replacen(f.as_str(), "", 1));
    rest.is_some_and(|rest| blake3::hash(rest.as_bytes()).to_hex().as_str() == id)
}
/// Whether these are all frames of a folder, and each is the one that was written.
fn same_frames(folder: &Path, files: &[File], frames: &Value) -> bool {
    let frames = frames.as_array().map(Vec::as_slice).unwrap_or_default();
    let same = |f: &Value| f["file"].as_str().and_then(|n| fs::read(folder.join(n)).ok()).is_some_and(|b| f["sha256"] == capture::export::sha256(&b).as_str());
    // Each name once: one that is listed twice would hide another that is not in the list.
    let there: BTreeSet<_> = files.iter().map(|f| name(&f.0)).filter(|n| n.ends_with(".png")).collect();
    let listed: BTreeSet<_> = frames.iter().filter_map(|f| f["file"].as_str().map(str::to_owned)).collect();
    there == listed && listed.len() == frames.len() && frames.iter().all(same)
}

/// The photos that no take names, with their images and records.
fn photos(place: &Place, taken: &BTreeSet<String>, mentions: &Mentions) -> Result<Vec<Thing>, String> {
    let all = inside(&place.project, &place.folder("photos"))?;
    let names: BTreeSet<String> = all.iter().map(|p| name(p)).collect();
    let mut out = vec![];
    for record in all.iter().filter(|p| name(p).ends_with(".png.sample.json")) {
        let photo = PathBuf::from(record.to_string_lossy().trim_end_matches(".sample.json"));
        let title = name(&photo);
        // One that is just being written has a journal beside it.
        if taken.contains(&title.to_lowercase()) || mentions.has(&title) || names.contains(&format!("{title}.publish.json")) {
            continue;
        }
        let Some(sample) = json_file(record).filter(ours).filter(|_| untouched(record)) else { continue };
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
/// Folders of exports that stopped, and those that a newer one replaces. `prints` are those of the cuts and their takes as they are now.
fn exports(place: &Place, prints: &BTreeSet<String>, mentions: &Mentions) -> Result<Vec<Thing>, String> {
    let mut out = vec![];
    let mut whole: Vec<(Thing, Value, SystemTime)> = vec![];
    for folder in inside(&place.project, &place.folder("exports"))? {
        if !fs::symlink_metadata(&folder).is_ok_and(|a| a.is_dir()) {
            continue;
        }
        let parts = inside(&place.project, &folder)?;
        let files: Vec<_> = parts.iter().filter(|p| frame_file(&name(p))).filter_map(|p| about(p)).collect();
        // The record is written last. So a frame with a later date was edited, and other files are of someone else.
        let written = |record: &str| {
            let when = files.iter().find(|f| name(&f.0) == record)?.2?;
            (files.len() == parts.len() && files.iter().all(|f| f.2.is_some_and(|t| t <= when))).then_some(when)
        };
        let thing = |why: &str| Thing { path: folder.clone(), parts: vec![folder.clone()], files: files.clone(), why: why.into() };
        let title = name(&folder);
        if title.ends_with(PARTIAL) {
            // Without this record, the editor ended, or another one is still writing. Nobody can tell which.
            let stopped = json_file(&folder.join("stopped.json")).filter(|s| ours(s) && s["state"] == "stopped" && s["reason"].is_string());
            if written("stopped.json").is_some() && !mentions.has(&title) && stopped.is_some_and(|s| same_frames(&folder, &files, &s["written"])) {
                out.push(thing("an export that was stopped"));
            }
            continue;
        }
        let Some(sequence) = json_file(&folder.join("sequence.json")).filter(ours) else { continue };
        let frames = sequence["frames"].as_array().cloned().unwrap_or_default();
        let there = |f: &Value| files.iter().any(|(p, bytes, _)| Some(name(p).as_str()) == f["file"].as_str() && Some(*bytes) == f["bytes"].as_u64());
        if let Some(when) = written("sequence.json").filter(|_| !frames.is_empty() && frames.iter().all(there)) {
            whole.push((thing(""), sequence, when));
        }
    }
    // A smaller one or another part of the cut replaces nothing.
    let kind = |s: &Value| [if s["node"].is_null() { &s["cut"] } else { &s["node"] }, &s["from"], &s["to"], &s["width"], &s["height"]].map(Value::clone);
    let shows = |s: &Value| [&s["settings"], &s["models"], &s["assets"]].map(Value::clone);
    for (thing, sequence, written) in &whole {
        // One that shows a cut or a take as it is now is still good, unless the newer one shows the same.
        let print = sequence["settings"].as_str();
        let good = print.is_none_or(|p| prints.contains(p) || mentions.has(p));
        let newer = whole.iter().filter(|o| kind(&o.1) == kind(sequence) && o.2 > *written && (!good || shows(&o.1) == shows(sequence)));
        let Some((newer, record, _)) = newer.max_by_key(|o| o.2).filter(|_| !mentions.has(&name(&thing.path))) else { continue };
        // Reading all frames takes long, so only those of these two.
        if same_frames(&thing.path, &thing.files, &sequence["frames"]) && same_frames(&newer.path, &newer.files, &record["frames"]) {
            out.push(Thing { why: format!("{} is a newer export of the same frames", name(&newer.path)), ..thing.clone() });
        }
    }
    Ok(out)
}
/// The names of all photos in the takes of the open scene, and the prints of these takes.
fn takes_now(world: &mut World) -> Result<[BTreeSet<String>; 2], String> {
    let (mut taken, mut prints) = (BTreeSet::new(), BTreeSet::new());
    for takes in world.query::<&Takes>().iter(world) {
        // A take that cannot be read could have any photo.
        for text in takes.takes.values() {
            let take: Value = serde_json::from_str(text).map_err(|e| format!("a take is damaged, so nothing can be called unused: {e}"))?;
            let paths = take["photos"].as_array().into_iter().flatten().filter_map(|p| p["path"].as_str());
            taken.extend(paths.map(|p| p.rsplit(['/', '\\']).next().unwrap_or(p).to_lowercase()));
            prints.extend(take["print"].as_str().map(str::to_owned));
        }
    }
    Ok([taken, prints])
}
/// Everything of the open scene that nothing uses.
fn unused(world: &mut World, place: &Place) -> Result<Vec<Thing>, String> {
    if world.get_resource::<capture::export::Exporting>().is_some_and(capture::export::Exporting::running) {
        return Err(capture::export::RUNNING.into());
    }
    if world.query::<&capture::Still>().iter(world).next().is_some() {
        return Err("a photo is being taken. Wait for it first".into());
    }
    let mentions = Mentions::read(place)?;
    let [taken, mut prints] = takes_now(world)?;
    for (cut, _) in order::all(world) {
        prints.extend(takes::freeze(world, cut).and_then(|f| f["print"].as_str().map(str::to_owned)));
    }
    let mut all = photos(place, &taken, &mentions)?;
    all.extend(exports(place, &prints, &mentions)?);
    Ok(all)
}
type File = (PathBuf, u64, Option<SystemTime>);
/// Every file in the trash of the project. Links count as files, and are never followed.
fn all_trash(project: &Path) -> Result<Vec<File>, String> {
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
/// What can be deleted, and what is used again: undo can bring back a take, and a scene can be put back.
fn trash(world: &mut World, place: &Place) -> Result<[Vec<File>; 2], String> {
    let (mentions, [taken, _]) = (Mentions::read(place)?, takes_now(world)?);
    let used = |file: &File| {
        let way = file.0.strip_prefix(&place.project).unwrap_or(&file.0);
        // The kind and the trash itself are no names of something in it.
        way.components().skip(2).map(|c| c.as_os_str().to_string_lossy().into_owned()).any(|part| {
            let ends = [".sample.json", ".depth.png", ".semantic.png", ".cel.png"];
            // The image of depth of a photo, or a photo with such a name.
            let titles = ends.iter().filter_map(|e| part.strip_suffix(e)).chain([part.as_str()]);
            titles.into_iter().any(|title| {
                // The folder of the scene has a name that every scene has in it.
                let counts = if way.starts_with("photos") { title.ends_with(".png") } else { way.parent().is_some_and(|p| name(p) == title) };
                counts && (taken.contains(&title.to_lowercase()) || mentions.has(title))
            })
        })
    };
    let (used, free) = all_trash(&place.project)?.into_iter().partition(used);
    Ok([free, used])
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
pub fn list_trash(world: &mut World) -> Result<List, String> {
    let place = Place::of(world)?;
    let [all, used] = trash(world, &place)?;
    let rows: Vec<_> = all.iter().map(|f| json!({"path": f.0, "bytes": f.1})).collect();
    let code = code(&all);
    let confirm = (!all.is_empty()).then_some(&code);
    let used: Vec<_> = used.iter().map(|f| &f.0).collect();
    let report = json!({"trash": rows, "used_again": used, "bytes": all.iter().map(|f| f.1).sum::<u64>(), "done": false, "confirm": confirm});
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
fn delete(project: &Path, files: &[File]) -> Result<(), String> {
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
    description = "Delete what is in photos/.trash and exports/.trash of the project for good. What a take or a file uses again stays. Refused if anything changed since the list."
)]
pub fn files_empty_trash(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let act = |world: &mut World| -> Result<Value, String> {
        let confirm = params.as_str("confirm").ok_or("confirm is missing. files.list with trash gives the code")?;
        let place = Place::of(world)?;
        let [files, _] = trash(world, &place)?;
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

    use std::time::Duration;
    const DAY: u64 = 86400;
    struct Project {
        world: World,
        dir: PathBuf,
        cut: Entity,
    }
    /// The record of the frame that all exports here have.
    fn frame() -> Value {
        json!({"file": "0000.png", "bytes": 1, "sha256": capture::export::sha256(b"x")})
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
            let mut sample = json!({"extension": "il-teatrino 1.0.0", "cut": name, "png": hash("picture"), "depth": hash("depth"), "t": 0.1});
            sample["sample_id"] = json!(blake3::hash(sample.to_string().as_bytes()).to_hex().to_string());
            self.write(&format!("photos/two/{name}"), "picture");
            self.write(&format!("photos/two/{name}.depth.png"), "depth");
            self.write(&format!("photos/two/{name}.sample.json"), &sample.to_string());
        }
        fn stopped(&self, name: &str, change: impl FnOnce(&mut Value)) {
            let mut all = json!({"extension": "il-teatrino 1.0.0", "state": "stopped", "reason": "it was stopped", "written": [frame()]});
            change(&mut all);
            self.write(&format!("exports/two/{name}/0000.png"), "x");
            self.write(&format!("exports/two/{name}/stopped.json"), &all.to_string());
        }
        fn export(&self, name: &str, day: u64, change: impl FnOnce(&mut Value)) {
            let mut all = json!({"extension": "il-teatrino 1.0.0", "node": "1", "cut": "a", "from": 0, "to": 0, "width": 9, "height": 9, "settings": "print-old", "frames": [frame()]});
            change(&mut all);
            for (file, text) in [("0000.png", "x"), ("sequence.json", &all.to_string())] {
                Self::date(&self.write(&format!("exports/two/{name}/{file}"), text), SystemTime::UNIX_EPOCH + Duration::from_secs(day * DAY));
            }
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
        ["taken.png", "saved.png", "other.png", "free.png", "edited.png", "record.png", "foreign.png", "busy.png", "odd name.png"]
            .iter()
            .for_each(|n| p.photo(n));
        assert_eq!(p.unused().unwrap().len(), 8);
        // In the open scene, in its file, and in another scene.
        p.take("taken.png");
        p.write("assets/scenes/two.bsn", r#"takes: "{\"photos\":[{\"path\":\"/x/photos/two/saved.png\"}]}""#);
        p.write("assets/scenes/deep/third.BSN", "photos/two/other.png");
        // Not as it was written, not written by us, and just being written.
        p.write("photos/two/edited.png", "another picture");
        let record = p.dir.join("photos/two/record.png.sample.json");
        fs::write(&record, fs::read_to_string(&record).unwrap().replace("0.1", "0.2")).unwrap();
        p.write("photos/two/foreign.png.sample.json", r#"{"png": {}}"#);
        p.write("photos/two/busy.png.publish.json", "{}");
        p.write("photos/two/a-takes-1-2-1.png", "a comparison");
        assert_eq!(p.unused().unwrap(), ["free.png: no take has this photo"]);
        // The same names with other large and small letters.
        ["Large.png", "Écran.png", "Plain.png"].iter().for_each(|n| p.photo(n));
        assert_eq!(p.unused().unwrap().len(), 4);
        p.take("large.PNG");
        p.write("assets/scenes/deep/third.BSN", "photos/two/other.png photos/two/taken.png photos/two/%C3%A9cran.PNG photos/two/plain.png");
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
            // Through the link, it would have the same folders.
            fs::remove_file(away.dir.join("assets/scenes/two.bsn")).unwrap();
            std::os::unix::fs::symlink(away.dir.join("assets"), p.dir.join("assets/shared")).unwrap();
            std::os::unix::fs::symlink(&p.dir, p.dir.join("assets/circle")).unwrap();
            assert!(p.unused().unwrap().is_empty());
            ["assets/shared", "assets/circle"].iter().for_each(|l| fs::remove_file(p.dir.join(l)).unwrap());
        }
        #[cfg(unix)]
        {
            // A folder with scenes on a drive that is not there now.
            for name in ["assets/drive", "assets/drive.v2"] {
                let link = p.dir.join(name);
                std::os::unix::fs::symlink("/nowhere/at/all", &link).unwrap();
                assert!(p.unused().unwrap_err().contains("cannot be read, so nothing"));
                fs::remove_file(link).unwrap();
            }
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
        assert!(all_trash(&place.project).unwrap_err().contains("is a link or a file"));
        assert_eq!((away.files().len(), p.dir.join("photos/two/free.png").is_file()), (4, true));
        fs::remove_file(p.dir.join("photos/.trash")).unwrap();
        // A link in the trash goes, and not what it leads to.
        fs::create_dir(p.dir.join("photos/.trash")).unwrap();
        symlink(&away.dir, p.dir.join("photos/.trash/link")).unwrap();
        delete(&place.project, &all_trash(&place.project).unwrap()).unwrap();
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
        // Stopped, stopped and edited since, interrupted, and of someone else.
        p.stopped("a-4.partial", |_| {});
        p.stopped("a-5.partial", |_| {});
        p.write("exports/two/a-5.partial/0000.png", "y");
        p.stopped("a-7.partial", |s| _ = s.as_object_mut().unwrap().remove("extension"));
        p.stopped("a-8.partial", |s| s["written"] = json!([]));
        p.write("exports/two/a-6.partial/0000.png", "x");
        p.stopped("a-9.partial", |s| s["state"] = json!("complete"));
        p.stopped("twice.partial", |s| s["written"] = json!([frame(), frame()]));
        p.write("exports/two/twice.partial/0001.png", "not in the list");
        p.stopped("twice.partial", |s| s["written"] = json!([frame(), frame()]));
        assert_eq!(p.unused().unwrap(), ["a-4.partial: an export that was stopped".to_owned(), newer("a-2")]);
        // A frame that was edited, with the same length and an old date.
        let dir = p.dir.clone();
        let edit = |folder: &str, text: &str| {
            let path = dir.join(format!("exports/two/{folder}/0000.png"));
            fs::write(&path, text).unwrap();
            Project::date(&path, SystemTime::UNIX_EPOCH);
        };
        edit("a-2", "y");
        assert_eq!(p.unused().unwrap().len(), 1);
        // If the newest one is damaged, it replaces nothing.
        edit("a-2", "x");
        assert_eq!(p.unused().unwrap().len(), 2);
        edit("a-3", "y");
        assert_eq!(p.unused().unwrap().len(), 1);
    }

    #[test]
    fn an_export_that_shows_a_cut_or_take_as_it_is_now_is_kept() {
        let mut p = Project::new("good");
        let print = takes::freeze(&mut p.world, p.cut).unwrap()["print"].clone();
        p.export("now-1", 1, |s| s["settings"] = print.clone());
        p.export("now-2", 2, |s| s["settings"] = print.clone());
        p.export("now-3", 3, |s| (s["settings"], s["models"]) = (print.clone(), json!({"7": ["other.glb", 0]})));
        p.export("take", 4, |s| s["settings"] = json!("print-take"));
        p.export("kept", 5, |s| s["settings"] = json!("print-saved"));
        p.export("old", 6, |_| {});
        p.export("last", 7, |s| s["settings"] = json!("print-last"));
        let take = Takes { takes: [("1".to_owned(), r#"{"print": "print-take", "photos": []}"#.to_owned())].into(), ..default() };
        p.world.entity_mut(p.cut).insert(take);
        p.write("assets/scenes/two.bsn", r#"{\"print\":\"print-saved\"}"#);
        // The first one is only replaced by the second, which shows the same.
        assert_eq!(p.unused().unwrap(), ["now-1: now-2 is a newer export of the same frames", "old: last is a newer export of the same frames"]);
    }

    #[test]
    fn scenes_with_the_same_folders_have_no_unused_files() {
        let mut p = Project::new("shared");
        p.photo("free.png");
        // Copies outside of the assets have other folders.
        p.write("backup/two.bsn", "x");
        p.write("assets/scenes/two-b.bsn", "x");
        assert_eq!(p.unused().unwrap().len(), 1);
        let other = p.write("assets/deep/Two.bsn", "x");
        let why = p.unused().unwrap_err();
        assert!(why.contains("Two.bsn has the same folders"), "{why}");
        fs::remove_file(other).unwrap();
        // This name only skips a folder of the project itself.
        p.write("target/lost.bsn", "free.png");
        assert_eq!(p.unused().unwrap().len(), 1);
        p.write("assets/target/found.bsn", "free.png");
        assert!(p.unused().unwrap().is_empty());
    }

    #[test]
    fn names_with_numbers_for_signs_are_found() {
        let text = |t: &str| spelled_out(t.as_bytes()).map(|t| String::from_utf8(t).unwrap());
        assert_eq!(text("plain é"), None);
        assert_eq!(text(r"caf\u00e9-1 \\ud83d\ude00 \u12 \ud83d."), Some("café-1 😀 \\u12 \\ud83d.".into()));
        assert_eq!(text(r"a\u{e34}b\\u{e9}.png \u{zz}"), Some("a\u{e34}bé.png \\u{zz}".into()));
    }

    #[test]
    fn what_is_used_again_stays_in_the_trash() {
        let mut p = Project::new("again");
        ["back.png", "gone.png", "0000.png"].iter().for_each(|n| p.photo(n));
        p.export("a-1", 1, |_| {});
        p.export("a-2", 2, |_| {});
        p.export("a-3", 3, |_| {});
        assert_eq!(p.clean().len(), 5);
        assert_eq!(list_trash(&mut p.world).unwrap().report["trash"].as_array().unwrap().len(), 13);
        // A photo can have the name of a frame.
        p.take("0000.png");
        assert_eq!(list_trash(&mut p.world).unwrap().report["used_again"].as_array().unwrap().len(), 3);
        // Or of the image of depth of another photo.
        p.photo("odd.png.depth.png");
        assert_eq!(p.clean().len(), 1);
        p.take("odd.png.depth.png");
        let place = Place::of(&p.world).unwrap();
        let odd = trash(&mut p.world, &place).unwrap().map(|files| files.iter().filter(|f| name(&f.0).starts_with("odd")).count());
        assert_eq!(odd, [0, 3]);
        p.take("back.png");
        let odd: Vec<_> = all_trash(&p.dir).unwrap().into_iter().filter(|f| name(&f.0).starts_with("odd")).collect();
        delete(&p.dir, &odd).unwrap();
        // Undo brings back a take, and a timeline is put back.
        p.take("back.png");
        p.write("film.otio", "exports/two/%61%2d1/");
        let place = Place::of(&p.world).unwrap();
        let [free, used] = trash(&mut p.world, &place).unwrap();
        let names = |files: &[File]| files.iter().map(|f| f.0.strip_prefix(&p.dir).unwrap().to_string_lossy().replace("/.trash/two/", " ")).collect::<Vec<_>>();
        assert_eq!(
            names(&used),
            ["exports a-1/0000.png", "exports a-1/sequence.json", "photos back.png", "photos back.png.depth.png", "photos back.png.sample.json"]
        );
        assert_eq!(
            names(&free),
            [
                "exports a-2/0000.png",
                "exports a-2/sequence.json",
                "photos 0000.png",
                "photos 0000.png.depth.png",
                "photos 0000.png.sample.json",
                "photos gone.png",
                "photos gone.png.depth.png",
                "photos gone.png.sample.json"
            ]
        );
        delete(&p.dir, &free).unwrap();
        assert_eq!(all_trash(&p.dir).unwrap().len(), 5);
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
        let files = all_trash(&p.dir).unwrap();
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
        let names = || {
            let trashed = capture::trashed_names(&folder).unwrap();
            (1..6).filter(|i| trashed.has(&format!("A-{i}.png"))).collect::<Vec<_>>()
        };
        assert_eq!(names(), Vec::<u32>::new());
        for path in ["two/a-1.png", "12/two/a-2.png", "other/two/a-3.png", "three/a-4.png", "12/three/a-5.png"] {
            p.write(&format!("photos/.trash/{path}"), "x");
        }
        assert_eq!(names(), [1, 2]);
        #[cfg(unix)]
        {
            // What is behind a link is not in the trash.
            std::os::unix::fs::symlink(p.dir.join("photos/.trash/other"), p.dir.join("photos/.trash/13")).unwrap();
            assert_eq!(names(), [1, 2]);
            // A folder that cannot be read could have any name. A name that is too long is refused by the system for everyone.
            let long = p.dir.join("photos").join("n".repeat(300));
            assert!(capture::trashed_names(&long).err().unwrap().contains("the trash cannot be read"));
        }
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
        assert!(list_trash(&mut p.world).unwrap().report["confirm"].is_null());
    }
}
