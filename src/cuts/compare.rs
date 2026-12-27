//! Two takes side by side, and what has changed in the scene and its files since a take.
use super::*;
use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};
use takes::Takes;

/// The photo of a take that is compared, and where in the cut it was made, in frames.
type Photo = (String, f64);
/// The length can have changed since, so this counts with that of the take. In a cut of one frame, start and end are two places.
fn place(take: &Value, t: f64) -> f64 {
    t.clamp(0., 1.) * take["cut"]["duration_frames"].as_f64().map_or(1., |f| (f - 1.).max(1.))
}
/// The photos whose files are there, the newest last.
fn photos(take: &Value) -> Vec<Photo> {
    let all = take["photos"].as_array().into_iter().flatten().filter_map(|p| Some((p["path"].as_str()?.to_owned(), place(take, p["t"].as_f64()?))));
    all.filter(|(path, _)| Path::new(path).is_file()).collect()
}
/// The newest two photos of the same frame, or else the newest of each.
fn pair(a: Vec<Photo>, b: Vec<Photo>) -> ([Option<Photo>; 2], bool) {
    for right in b.iter().rev() {
        if let Some(left) = a.iter().rev().find(|left| (left.1 - right.1).abs() < 1e-3) {
            return ([Some(left.clone()), Some(right.clone())], true);
        }
    }
    ([a.last().cloned(), b.last().cloned()], false)
}
/// Every setting that differs in the picture. What a take does not have is null.
fn differences(a: &Value, b: &Value) -> Vec<Value> {
    fn compare(out: &mut Vec<Value>, node: Option<&str>, group: &str, a: &Value, b: &Value) {
        let keys: BTreeSet<_> = [a, b].into_iter().filter_map(Value::as_object).flat_map(|o| o.keys()).collect();
        for key in keys.into_iter().filter(|k| a[k.as_str()] != b[k.as_str()]) {
            let setting = if group.is_empty() { key.clone() } else { format!("{group}.{key}") };
            out.push(json!({"node": node, "setting": setting, "a": a[key], "b": b[key]}));
        }
    }
    let mut out = vec![];
    compare(&mut out, None, "cut", &a["cut"], &b["cut"]);
    if a["lens"].is_object() || b["lens"].is_object() {
        // Without a lens, the angles of the cut count.
        let lens = |take: &Value, other: &Value| {
            if take["lens"].is_object() {
                return take["lens"].clone();
            }
            let angle = |key: &str| take["cut"][key].as_f64().unwrap_or_default() as f32;
            let cut = IlTeatrinoCut { start_fov: angle("start_fov"), end_fov: angle("end_fov"), ..default() };
            let mut lens = object(&camera::IlTeatrinoLens::of_cut(&cut), &[]);
            for key in ["start_focal_length_mm", "end_focal_length_mm"] {
                // The way from one to the other rounds.
                if lens[key].as_f64().zip(other["lens"][key].as_f64()).is_some_and(|(x, y)| (x - y).abs() < 0.01) {
                    lens[key] = other["lens"][key].clone();
                }
            }
            lens
        };
        compare(&mut out, None, "lens", &lens(a, b), &lens(b, a));
    }
    compare(&mut out, None, "post", &a["post"], &b["post"]);
    let ids: BTreeSet<_> = [a, b].into_iter().filter_map(|t| t["nodes"].as_object()).flat_map(|o| o.keys()).collect();
    for id in ids {
        let (a, b) = (&a["nodes"][id], &b["nodes"][id]);
        let name = a["name"].as_str().or(b["name"].as_str()).unwrap_or(id);
        let shown = |node: &Value| node.is_object() && node["values"][SHOWN] != false;
        if a.is_object() != b.is_object() {
            // A take has every actor and light, but an object only if the cut sets something on it.
            let (node, first) = if a.is_object() { (a, true) } else { (b, false) };
            let sides = |v: Value, other: Value| if first { (v, other) } else { (other, v) };
            let mut row = |setting: &str, (a, b): (Value, Value)| out.push(json!({"node": name, "setting": setting, "a": a, "b": b}));
            let always = node["fixed"].as_object().is_some_and(|f| f.keys().any(|k| k != "clip.content"))
                || node["values"].as_object().is_some_and(|v| v.keys().any(|k| k.starts_with("light.")));
            if always {
                if shown(node) {
                    row("in the scene", sides(json!(true), json!(false)));
                }
            } else {
                let set = node["set"].as_array().into_iter().flatten().filter_map(Value::as_str);
                set.for_each(|k| row(k, sides(node["values"][k].clone(), Value::Null)));
            }
            continue;
        }
        match (shown(a), shown(b)) {
            (false, false) => {}
            (true, true) => {
                compare(&mut out, Some(name), "", &a["values"], &b["values"]);
                compare(&mut out, Some(name), "", &a["fixed"], &b["fixed"]);
                if a["place"] != b["place"] {
                    out.push(json!({"node": name, "setting": "place in the scene", "a": a["place"], "b": b["place"]}));
                }
            }
            (left, right) => out.push(json!({"node": name, "setting": SHOWN, "a": left, "b": right})),
        }
    }
    out
}
/// Both takes, the photos that belong together, and every setting that differs.
pub fn report(world: &World, cut: Entity, numbers: [u32; 2]) -> Result<Value, String> {
    if numbers[0] == numbers[1] {
        return Err("name two different takes".into());
    }
    let [a, b] = numbers.map(|n| takes::wanted(world, cut, Some(n.into())).map(|t| t.1));
    let (a, b) = (a?, b?);
    let (chosen, same_frame) = pair(photos(&a), photos(&b));
    let mut notes = vec![];
    for (take, (number, photo)) in [&a, &b].into_iter().zip(numbers.iter().zip(&chosen)) {
        if photo.is_none() {
            let any = take["photos"].as_array().is_some_and(|p| !p.is_empty());
            notes.push(format!("take {number} has no photo{}", if any { " any more, because its files are gone" } else { "" }));
        }
    }
    if !same_frame && chosen.iter().all(Option::is_some) {
        notes.push("the takes have no photo of the same frame, so these show different ones".into());
    }
    let all = differences(&a, &b);
    if a["rest"] != b["rest"] {
        let objects = |take: &Value| take["nodes"].as_object().into_iter().flatten().map(|n| n.0.clone()).collect::<BTreeSet<_>>();
        let words = if objects(&a) == objects(&b) {
            "other objects of the scene were added, removed or moved between the takes"
        } else {
            // The object that only one take has is in here for the other one.
            "the takes do not say whether other objects of the scene changed too"
        };
        notes.push(words.into());
    }
    if a["manifest"] != b["manifest"] {
        notes.push("the manifest of the core scene changed between the takes".into());
    }
    if a["print"] == b["print"] {
        notes.push("both takes show the same. Only nodes that are not in shot differ".into());
    }
    let side = |i: usize, take: &Value| {
        let last = (take["cut"]["duration_frames"].as_f64().unwrap_or(1.) - 1.).max(0.);
        json!({"take": numbers[i], "photo": chosen[i].as_ref().map(|p| &p.0), "frame": chosen[i].as_ref().map(|p| p.1.min(last).round() as u32)})
    };
    Ok(
        json!({"cut": world.get::<IlTeatrinoCut>(cut).map(|c| &c.name), "a": side(0, &a), "b": side(1, &b), "same_frame": same_frame, "differences": all, "notes": notes}),
    )
}
/// Both pictures in one, at the size that they have.
fn join(a: &image::RgbImage, b: &image::RgbImage) -> image::RgbImage {
    const GAP: u32 = 8;
    let mut out = image::RgbImage::from_pixel(a.width() + GAP + b.width(), a.height().max(b.height()), image::Rgb([24, 24, 27]));
    image::imageops::replace(&mut out, a, 0, 0);
    image::imageops::replace(&mut out, b, i64::from(a.width() + GAP), 0);
    out
}
/// Write the photos of a report side by side to a new file.
fn picture(report: &Value, path: &Path) -> Result<(), String> {
    let open = |side: &str| -> Result<image::RgbImage, String> {
        let photo = report[side]["photo"].as_str().ok_or_else(|| format!("take {} has no photo", report[side]["take"]))?;
        Ok(image::open(photo).map_err(|e| format!("{photo} cannot be read: {e}"))?.into_rgb8())
    };
    let mut png = std::io::Cursor::new(vec![]);
    join(&open("a")?, &open("b")?).write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|e| format!("{} cannot be made: {e}", parent.display()))?;
    }
    capture::export::write_new(path, png.get_ref()).map_err(|e| match e.kind() {
        std::io::ErrorKind::AlreadyExists => format!("{} exists, and a picture never replaces a file", path.display()),
        _ => format!("{} cannot be written: {e}", path.display()),
    })
}

#[operator(
    id = "il_teatrino.take.compare",
    allows_undo = false,
    label = "Compare takes",
    writes_disk,
    params(
        cut(String, doc = "Name or id of the cut. The active one if omitted"),
        a(i64, doc = "Number of the first take. The chosen one if omitted"),
        b(i64, doc = "Number of the second take. The current one if omitted"),
        path(String, doc = "Also write both photos side by side to this new file, ending in .png"),
        save(bool, default = false, doc = "The same, with a new name in the photos folder of the project")
    ),
    description = "Report every setting that differs between two takes, and their photos of the same frame if there are any."
)]
pub fn take_compare(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let read = |world: &mut World| -> Result<Value, String> {
        let cut = change::named(world, &params)?;
        let takes = world.get::<Takes>(cut).cloned().unwrap_or_default();
        let number = |key: &str, other: u32, what: &str| match params.as_int(key) {
            Some(n) => u32::try_from(n).map_err(|_| format!("there is no take {n}")),
            None if other == 0 => Err(format!("name take {key}, because {what}")),
            None => Ok(other),
        };
        let numbers = [number("a", takes.chosen, "no take is chosen")?, number("b", takes.current, "the settings of the cut are in no take")?];
        let mut report = report(world, cut, numbers)?;
        let path = match params.as_str("path") {
            Some(path) if path.ends_with(".png") => Some(path.into()),
            Some(_) => return Err("path must end in .png".into()),
            None if params.as_bool("save").unwrap_or(false) => {
                let scene = world.get_resource::<jackdaw_extension::document::SceneFilePath>().and_then(|s| s.path.clone());
                let folder = scene.and_then(|s| capture::project_folder(&s, "photos")).ok_or("save the scene first, or give a path")?;
                let name = format!("{}-takes-{}-{}", capture::clean(report["cut"].as_str().unwrap_or_default()), numbers[0], numbers[1]);
                let mut free = (1..10_000).map(|i| folder.join(format!("{name}-{i}.png")));
                Some(free.find(|p| fs::symlink_metadata(p).is_err()).ok_or("there is no free name left")?)
            }
            None => None,
        };
        if let Some(path) = path {
            picture(&report, &path)?;
            report["path"] = json!(path);
            world.get_resource_or_init::<Files>().said = format!("Both photos are in {}", path.display());
        }
        Ok(report)
    };
    match read(world) {
        Ok(report) => {
            jackdaw_extension::op::report_to_caller(world, report.to_string());
            OperatorResult::Finished
        }
        Err(reason) => refused(world, "take", &reason),
    }
}

/// What has changed in the scene since a take. Loading the take reports the same.
pub fn since(world: &mut World, cut: Entity, take: &Value) -> Vec<String> {
    takes::thaw(world, cut, take).map_or_else(|reason| vec![reason], |loaded| loaded.notes)
}
/// The scene changes for the takes of the active cut, for the panel. It fills them in step by step.
#[derive(Resource, Default)]
pub struct Marks {
    pub cut: Option<Entity>,
    pub all: BTreeMap<u32, Vec<String>>,
    pub(crate) next: u32,
}
impl Marks {
    /// Look at the next take, and at more of them for as long as this, so that a cut with many takes keeps the frame rate.
    pub fn look(world: &mut World, cut: Entity, time: std::time::Duration) {
        let start = std::time::Instant::now();
        let mut marks = std::mem::take(world.get_resource_or_init::<Self>().bypass_change_detection());
        let mut new = false;
        if marks.cut != Some(cut) {
            marks = Self { cut: Some(cut), ..default() };
            new = true;
        }
        let numbers: BTreeSet<u32> = world.get::<Takes>(cut).into_iter().flat_map(|t| t.takes.keys()).filter_map(|k| k.parse().ok()).collect();
        let before = marks.all.len();
        marks.all.retain(|n, _| numbers.contains(n));
        new |= marks.all.len() != before;
        // After the last one, it goes on with the first.
        let order = numbers.range(marks.next..).chain(numbers.range(..marks.next)).copied().collect::<Vec<_>>();
        for (i, number) in order.into_iter().enumerate() {
            if i > 0 && start.elapsed() >= time {
                break;
            }
            marks.next = number + 1;
            let Some(take) = world.get::<Takes>(cut).and_then(|t| t.get(number)) else { continue };
            let found = since(world, cut, &take);
            new |= marks.all.get(&number) != Some(&found);
            marks.all.insert(number, found);
        }
        // Only something new wakes the panel.
        let mut own = world.resource_mut::<Self>();
        *own.bypass_change_detection() = marks;
        if new {
            own.set_changed();
        }
    }
}

/// The check of the files that runs, and what the last one found.
#[derive(Resource, Default)]
pub struct Files {
    running: Option<(String, Slot)>,
    last: Option<(String, Value)>,
    /// What was written last.
    pub said: String,
}
type Slot = Arc<Mutex<Option<Value>>>;
impl Files {
    fn collect(&mut self) {
        let Some((cut, slot)) = &self.running else { return };
        let Some(found) = slot.lock().unwrap().take() else { return };
        self.last = Some((cut.clone(), found));
        self.running = None;
    }
    /// For a cut, by its id. Null if its files were not checked.
    fn report(&mut self, cut: &str) -> Value {
        self.collect();
        match (&self.running, &self.last) {
            (Some((of, _)), _) if of == cut => json!({"state": "running"}),
            (_, Some((of, found))) if of == cut => json!({"state": "done", "takes": found}),
            _ => Value::Null,
        }
    }
    /// What the panel says about them.
    pub fn line(&mut self, cut: Option<&str>) -> String {
        let report = cut.map_or(Value::Null, |cut| self.report(cut));
        if report["state"] == "running" {
            return "Reading the files of the photos".into();
        }
        let Some(takes) = report["takes"].as_array() else { return String::new() };
        let words = |key: &str, more: &str| {
            let one = |t: &Value| {
                let all: Vec<_> = t[key].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
                (!all.is_empty()).then(|| format!("Take {}: {more}{}", t["take"], all.join(". ")))
            };
            takes.iter().filter_map(one).collect::<Vec<_>>()
        };
        let (mut changed, unknown) = (words("changed", ""), words("unknown", "not known: "));
        if changed.is_empty() {
            changed.push(if unknown.is_empty() { "The files of all photos are as they were".into() } else { "No changed file was found".into() });
        }
        [changed, unknown].concat().join("\n")
    }
}
/// What a check needs from the scene.
struct Scene {
    server: Option<AssetServer>,
    /// The model of each node, by its id.
    models: Value,
    names: BTreeMap<String, String>,
}
/// Compare what the photos of the takes were made from with the files as they are now.
async fn look(scene: Scene, takes: Vec<(u32, Value)>) -> Value {
    // Each file is read once, whatever number of photos it is in.
    let mut known: BTreeMap<String, Option<String>> = default();
    let mut out = vec![];
    for (number, take) in takes {
        let (mut changed, mut unknown) = (BTreeSet::new(), BTreeSet::new());
        for photo in take["photos"].as_array().into_iter().flatten() {
            let path = photo["path"].as_str().unwrap_or_default();
            let name = Path::new(path).file_name().map_or(path.into(), |n| n.to_string_lossy());
            let Ok(png) = fs::read(path) else {
                changed.insert(format!("the photo {name} is gone"));
                continue;
            };
            let Some(sample) = fs::read(format!("{path}.sample.json")).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else {
                unknown.insert(format!("{name} has no .sample.json beside it"));
                continue;
            };
            let same = sample["sample_id"] == photo["sample_id"] && sample["png"]["blake3"] == blake3::hash(&png).to_hex().as_str();
            if !same {
                changed.insert(format!("the photo {name} is another picture now"));
                continue;
            }
            for (file, old) in sample["assets"].as_object().into_iter().flatten() {
                if !known.contains_key(file) {
                    let bytes = match &scene.server {
                        Some(server) => capture::read_asset(server, file).await,
                        None => None,
                    };
                    known.insert(file.clone(), bytes.map(|b| blake3::hash(&b).to_hex().to_string()));
                }
                match &known[file] {
                    Some(now) if old["blake3"] == *now => {}
                    Some(_) => _ = changed.insert(format!("{file} was changed")),
                    None => _ = changed.insert(format!("{file} is gone")),
                }
            }
            let Some(models) = sample["models"].as_object() else {
                unknown.insert(format!("whether a node got another model since {name}, which is from an older version"));
                continue;
            };
            for (id, old) in models.iter().filter(|(id, _)| take["nodes"][id.as_str()]["values"][SHOWN] != false) {
                let now = &scene.models[id.as_str()];
                // The scene check names nodes that are gone.
                if !now.is_null() && now != old {
                    let node = scene.names.get(id).unwrap_or(id);
                    changed.insert(format!("{node} has the model {} and had {}", now[0].as_str().unwrap_or_default(), old[0].as_str().unwrap_or_default()));
                }
            }
        }
        out.push(json!({"take": number, "changed": changed, "unknown": unknown}));
    }
    json!(out)
}

#[operator(
    id = "il_teatrino.take.check",
    allows_undo = false,
    label = "Check takes",
    params(
        cut(String, doc = "Name or id of the cut. The active one if omitted"),
        files(
            bool,
            default = false,
            doc = "Also start to compare the models, pictures and clips of the photos with the files now. That runs on, so call this again without it for the result"
        )
    ),
    description = "Report for every take of a cut what has changed in the scene since, and what the last check of its files found. Changes nothing."
)]
pub fn take_check(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let cut = match change::named(world, &params) {
        Ok(cut) => cut,
        Err(reason) => return refused(world, "take", &reason),
    };
    let takes = world.get::<Takes>(cut).map(Takes::all).unwrap_or_default();
    if takes.is_empty() {
        return refused(world, "take", "the cut has no takes yet. A photo makes the first");
    }
    let id = cut_id(world, cut);
    let scene: Vec<_> = takes.iter().map(|(n, take)| json!({"take": n, "changed": since(world, cut, take)})).collect();
    if params.as_bool("files").unwrap_or(false) {
        let mut files = world.get_resource_or_init::<Files>();
        files.collect();
        if files.running.is_some() {
            return refused(world, "take", "files are being read already. Call take.check again without files");
        }
        let slot = Slot::default();
        files.running = Some((id.clone(), slot.clone()));
        let names = world.query::<(&SceneNodeId, &Name)>().iter(world).map(|(id, n)| (key(id), n.to_string())).collect();
        let scene = Scene { server: world.get_resource().cloned(), models: capture::export::models(world), names };
        let work = async move {
            let found = look(scene, takes).await;
            *slot.lock().unwrap() = Some(found);
        };
        bevy::tasks::IoTaskPool::get().spawn(work).detach();
    }
    let files = world.get_resource_or_init::<Files>().report(&id);
    let name = world.get::<IlTeatrinoCut>(cut).map(|c| c.name.clone());
    jackdaw_extension::op::report_to_caller(world, json!({"cut": name, "scene": scene, "files": files}).to_string());
    OperatorResult::Finished
}
/// The id of a cut, or its name if it has none in the document.
pub fn cut_id(world: &World, cut: Entity) -> String {
    world.get::<SceneNodeId>(cut).map(key).or_else(|| world.get::<IlTeatrinoCut>(cut).map(|c| c.name.clone())).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("il-teatrino-compare-{name}-{}", std::process::id()));
        _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn photos_of_the_same_frame_belong_together() {
        let photos = |all: &[(&str, f64)]| all.iter().map(|(p, t)| ((*p).to_owned(), *t)).collect::<Vec<_>>();
        let names = |(two, same): ([Option<Photo>; 2], bool)| (two.map(|p| p.map(|p| p.0).unwrap_or_default()).join(" "), same);
        let a = photos(&[("a0", 0.), ("a5", 0.5), ("a5-new", 0.5), ("a9", 0.9)]);
        assert_eq!(names(pair(a.clone(), photos(&[("b0", 0.), ("b5", 0.500_000_1), ("b1", 1.)]))), ("a5-new b5".into(), true));
        assert_eq!(names(pair(a.clone(), photos(&[("b2", 0.2), ("b3", 0.3)]))), ("a9 b3".into(), false));
        assert_eq!(names(pair(a, vec![])), ("a9 ".into(), false));
        // Half of a long cut is another frame than half of a short one.
        let at = |frames: u32, t: f64| place(&json!({"cut": {"duration_frames": frames}}), t);
        assert_eq!((at(121, 0.5), at(61, 0.5), at(61, 1.)), (60., 30., 60.));
        // One frame has a start and an end.
        assert_ne!(at(1, 0.), at(1, 1.));
    }

    #[test]
    fn only_what_is_in_the_picture_differs() {
        let node = |shown: bool, clip: &str, seed: u32| json!({"name": "Neo", "values": {"shown": shown, "character.clip": clip}, "fixed": {"character.seed": seed}, "place": [1]});
        let take = |fov: f32, node: Value| json!({"cut": {"end_fov": fov}, "lens": null, "post": {"grain": 0}, "nodes": {"7": node}});
        let rows = |a: &Value, b: &Value| {
            differences(a, b).iter().map(|d| format!("{} {} {} {}", d["node"], d["setting"].as_str().unwrap(), d["a"], d["b"])).collect::<Vec<_>>()
        };
        let a = take(40., node(true, "idle", 1));
        assert!(rows(&a, &a).is_empty());
        let b = take(30., node(true, "walk", 2));
        assert_eq!(rows(&a, &b), ["null cut.end_fov 40.0 30.0", r#""Neo" character.clip "idle" "walk""#, r#""Neo" character.seed 1 2"#]);
        assert_eq!(rows(&a, &take(40., node(false, "walk", 1))), [r#""Neo" shown true false"#]);
        assert!(rows(&take(40., node(false, "idle", 1)), &take(40., node(false, "walk", 2))).is_empty());
        // A chair is only in a take if the cut sets something on it. Without that, it still can be in the picture.
        let nothing = json!({"cut": {"end_fov": 40.}, "post": {"grain": 0}, "nodes": {}});
        let chair = |values: Value, set: Value| take(40., json!({"name": "Chair", "values": values, "set": set, "fixed": {}}));
        assert_eq!(rows(&nothing, &chair(json!({"shown": false}), json!(["shown"]))), [r#""Chair" shown null false"#]);
        let red = chair(json!({"shown": true, "material.seat": "#ff0000", "track.via_t": 0}), json!(["material.seat"]));
        assert_eq!(rows(&red, &nothing), [r##""Chair" material.seat "#ff0000" null"##]);
        // A clip brings its keys along, which no cut can change.
        let mut moving = chair(json!({"shown": true, "clip.name": "Slide"}), json!(["clip.name"]));
        moving["nodes"]["7"]["fixed"] = json!({"clip.content": "print"});
        assert_eq!(rows(&nothing, &moving), [r#""Chair" clip.name null "Slide""#]);
        // An actor or a light is always in a take, so this one was not there.
        assert_eq!(rows(&nothing, &a), [r#""Neo" in the scene false true"#]);
        // A new lens has 50 mm, and without one the angles of the cut count.
        let with = |lens: camera::IlTeatrinoLens| {
            let mut take = a.clone();
            take["cut"]["start_fov"] = json!(40.);
            take["lens"] = object(&lens, &[]);
            take
        };
        let mut plain = with(default());
        plain["lens"] = Value::Null;
        let own = camera::IlTeatrinoLens::of_cut(&IlTeatrinoCut { start_fov: 40., end_fov: 40., ..default() });
        assert!(rows(&plain, &with(own.clone())).is_empty());
        assert_eq!(rows(&plain, &with(camera::IlTeatrinoLens { seed: 4, ..own })), ["null lens.seed 0 4"]);
        let zoomed = rows(&plain, &with(default()));
        assert!(zoomed.len() == 2 && zoomed[0].contains("lens.end_focal_length_mm 32.9") && zoomed[0].ends_with(" 50.0"), "{zoomed:?}");
        let mut moved = a.clone();
        moved["nodes"]["7"]["place"] = json!([2]);
        assert_eq!(rows(&a, &moved), [r#""Neo" place in the scene [1] [2]"#]);
    }

    #[test]
    fn two_pictures_become_one_new_file() {
        let dir = folder("join");
        let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
        image::RgbImage::from_pixel(6, 4, image::Rgb([200, 0, 0])).save(path("a.png")).unwrap();
        image::RgbImage::from_pixel(3, 9, image::Rgb([0, 200, 0])).save(path("b.png")).unwrap();
        let mut report = json!({"a": {"take": 1, "photo": path("a.png")}, "b": {"take": 2, "photo": path("b.png")}});
        let out = dir.join("new/both.png");
        picture(&report, &out).unwrap();
        let both = image::open(&out).unwrap().into_rgb8();
        assert_eq!(
            (both.dimensions(), both[(5, 3)].0, both[(14, 8)].0, both[(5, 8)].0, both[(10, 0)].0),
            ((17, 9), [200, 0, 0], [0, 200, 0], [24, 24, 27], [24, 24, 27])
        );
        assert!(picture(&report, &out).unwrap_err().contains("never replaces"));
        report["b"]["photo"] = Value::Null;
        assert_eq!(picture(&report, &dir.join("other.png")).unwrap_err(), "take 2 has no photo");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_check_names_every_file_that_is_another_one() {
        let dir = folder("files");
        let mut app = App::new();
        app.add_plugins((TaskPoolPlugin::default(), AssetPlugin { file_path: dir.to_string_lossy().into_owned(), ..default() }));
        fs::write(dir.join("chair.glb"), "one").unwrap();
        let hash = |b: &[u8]| blake3::hash(b).to_hex().to_string();
        let photo = dir.join("shot.png");
        fs::write(&photo, "picture").unwrap();
        let sample = |change: &dyn Fn(&mut Value)| {
            let mut all = json!({"sample_id": "s", "png": {"blake3": hash(b"picture")}, "assets": {"chair.glb": {"blake3": hash(b"one"), "bytes": 3}},
                "models": {"7": ["chair.glb", 0], "8": ["lamp.glb", 0], "9": ["gone.glb", 0]}});
            change(&mut all);
            fs::write(dir.join("shot.png.sample.json"), all.to_string()).unwrap();
        };
        let take =
            json!({"photos": [{"path": photo, "t": 0., "sample_id": "s"}], "nodes": {"7": {"values": {"shown": true}}, "8": {"values": {"shown": false}}}});
        let check = |chair: &str| {
            let names = [("7".into(), "Chair".into())].into();
            let scene = Scene { server: app.world().get_resource().cloned(), models: json!({"7": [chair, 0], "8": ["other.glb", 0]}), names };
            let found = bevy::tasks::block_on(look(scene, vec![(3, take.clone())]));
            assert_eq!(found[0]["take"], 3);
            (found[0]["changed"].to_string(), found[0]["unknown"].to_string())
        };
        let nothing = || ("[]".to_owned(), "[]".to_owned());
        sample(&|_| {});
        // The lamp is not in shot, and the last node is gone.
        assert_eq!(check("chair.glb"), nothing());
        assert_eq!(check("table.glb").0, r#"["Chair has the model table.glb and had chair.glb"]"#);
        sample(&|s| s["models"] = Value::Null);
        let old = check("table.glb");
        assert!(old.0 == "[]" && old.1.contains("another model since shot.png"), "{old:?}");
        sample(&|_| {});
        fs::write(dir.join("chair.glb"), "two").unwrap();
        assert_eq!(check("chair.glb").0, r#"["chair.glb was changed"]"#);
        fs::remove_file(dir.join("chair.glb")).unwrap();
        assert_eq!(check("chair.glb").0, r#"["chair.glb is gone"]"#);
        sample(&|s| s["sample_id"] = json!("other"));
        assert_eq!(check("chair.glb").0, r#"["the photo shot.png is another picture now"]"#);
        fs::remove_file(dir.join("shot.png.sample.json")).unwrap();
        assert_eq!(check("chair.glb"), ("[]".into(), r#"["shot.png has no .sample.json beside it"]"#.into()));
        fs::remove_file(&photo).unwrap();
        assert_eq!(check("chair.glb").0, r#"["the photo shot.png is gone"]"#);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_result_of_a_check_belongs_to_its_cut() {
        let slot = Slot::default();
        let mut files = Files { running: Some(("1".into(), slot.clone())), ..default() };
        assert_eq!((files.report("1")["state"].as_str(), files.report("2")), (Some("running"), Value::Null));
        *slot.lock().unwrap() =
            Some(json!([{"take": 1, "changed": [], "unknown": []}, {"take": 2, "changed": ["x was changed", "y is gone"], "unknown": ["z"]}]));
        assert_eq!(files.line(Some("1")), "Take 2: x was changed. y is gone\nTake 2: not known: z");
        assert_eq!((files.line(Some("2")), files.line(None)), (String::new(), String::new()));
        files.last = Some(("1".into(), json!([{"take": 1, "changed": [], "unknown": []}])));
        assert_eq!(files.line(Some("1")), "The files of all photos are as they were");
    }
}
