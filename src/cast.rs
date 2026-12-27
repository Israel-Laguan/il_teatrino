//! Put actors and props into a scene: which models the project has, a new actor from one of them, an actor into a cut, and a prop
//! into its hands. The Acting window and MCP call the same operators.
use super::*;
use bevy::asset::io::AssetSource;
use bevy::platform::collections::HashSet;
use bevy::tasks::futures_lite::{AsyncReadExt, StreamExt};
use bevy::tasks::{IoTaskPool, Task, block_on, poll_once};
use cuts::change;
use humanoid::IlTeatrinoCharacter;
use il_teatrino_model::shelf::{self, Block, Kind};
use jackdaw_extension::op::{report_to_caller, with_history_span};
use jackdaw_extension::scene::{GltfSource, SceneNodeId};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// The detail levels of a packaged avatar, the best one to start with first.
const LEVELS: [&str; 4] = ["mid", "high", "low", "full"];
/// A folder with more files than this is not searched to its end.
const FILES: usize = 20_000;
/// Metres between new actors.
const APART: f32 = 0.9;

/// The models of the project that a scene can use, by the names in the lists of the Acting window.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Shelf {
    pub actors: Vec<(String, String)>,
    pub props: Vec<(String, String)>,
    /// The files of all clips.
    pub clips: Vec<String>,
    /// Actors with a clip in their own file.
    pub moving: Vec<String>,
}
impl Shelf {
    /// The clips of an actor: those of its family, or else the one in its file.
    pub fn clips_of(&self, folder: &str, model: Option<&str>, family: &str) -> Vec<String> {
        let beside = names(&self.clips, folder, family);
        if beside.is_empty() { model.filter(|m| self.moving.iter().any(|o| o == m)).map(own_clip).into_iter().collect() } else { beside }
    }
}
/// The clips of a family. A character finds `family/clip.glb` by its name, and any other file only by its path.
fn names(files: &[String], folder: &str, family: &str) -> Vec<String> {
    let beside = format!("{folder}{family}/");
    let name = |path: &String| {
        let name = path.strip_prefix(&beside)?;
        Some(name.strip_suffix(".glb").filter(|n| !n.contains(['/', '#'])).map_or_else(|| own_clip(path), str::to_owned))
    };
    let mut all: Vec<_> = files.iter().filter(|_| !family.is_empty()).filter_map(name).collect();
    all.sort_by_key(|n| (n.contains('/'), n.clone()));
    all
}
fn own_clip(model: &str) -> String {
    format!("{model}#Animation0")
}
/// The last search, and the one that runs.
#[derive(Resource, Default)]
pub(crate) struct Library {
    pub shelf: Shelf,
    known: HashMap<PathBuf, Kind>,
    task: Option<Task<(Shelf, HashMap<PathBuf, Kind>)>>,
    /// When to search again, in seconds.
    pub next: f32,
}

fn is_model(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("glb") || e.eq_ignore_ascii_case("gltf"))
}
fn text(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}
fn stem(path: &str) -> &str {
    let file = &path[asset_paths::directory(path).len()..];
    file.rfind('.').map_or(file, |i| &file[..i])
}
/// Only the head of a GLB is read, so that a search does not load every model.
async fn look(source: &AssetSource, path: &Path) -> Option<Kind> {
    let mut reader = source.reader().read(path).await.ok()?;
    let mut bytes = vec![0; 20];
    let start = reader.read_exact(&mut bytes).await.is_ok();
    match shelf::head(&bytes).filter(|_| start) {
        // A file that is still being written can have any number here.
        Some(end) if end < 1 << 26 => {
            bytes.resize(end, 0);
            reader.read_exact(&mut bytes[20..]).await.ok()?;
        }
        Some(_) => return None,
        None => bytes = capture::read_source_bytes(source, path).await?,
    }
    Some(shelf::kind(&shelf::document(&bytes)?))
}
async fn files(source: &AssetSource, folder: PathBuf) -> Vec<PathBuf> {
    let (mut open, mut found) = (vec![folder], vec![]);
    let mut seen = 0;
    while let Some(folder) = open.pop() {
        let Ok(mut entries) = source.reader().read_directory(&folder).await else { continue };
        while let Some(path) = entries.next().await {
            seen += 1;
            if seen > FILES {
                return found;
            }
            let hidden = path.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
            if !hidden && is_model(&path) {
                found.push(path);
            } else if !hidden && source.reader().is_directory(&path).await.unwrap_or(false) {
                open.push(path);
            }
        }
    }
    found
}
fn sort(kinds: &HashMap<PathBuf, Kind>) -> Shelf {
    let mut out = Shelf::default();
    let mut avatars: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut all: Vec<_> = kinds.iter().map(|(p, k)| (text(p), k)).collect();
    all.sort_by(|a, b| a.0.cmp(&b.0));
    for (path, kind) in all {
        let folder = asset_paths::directory(&path).to_owned();
        if matches!(kind, Kind::Actor { clips: true, .. }) {
            out.moving.push(path.clone());
        }
        match kind {
            Kind::Actor { avatar, .. } => match level(&path, avatar) {
                // One entry for all levels.
                Some(i) => {
                    let best = avatars.entry((folder, avatar.clone())).or_insert(i);
                    *best = i.min(*best);
                }
                None => out.actors.push((stem(&path).to_owned(), path)),
            },
            Kind::Clip => out.clips.push(path),
            Kind::Prop => out.props.push((stem(&path).to_owned(), path)),
            Kind::Other => {}
        }
    }
    out.actors.extend(avatars.into_iter().map(|((folder, avatar), i)| (avatar.clone(), format!("{folder}{avatar}.{}.glb", LEVELS[i]))));
    for list in [&mut out.actors, &mut out.props] {
        list.sort();
        // Two models with the same name are told apart by their folders.
        let names: Vec<_> = list.iter().map(|(n, _)| n.clone()).collect();
        for (i, entry) in list.iter_mut().enumerate() {
            if names.iter().enumerate().any(|(k, n)| k != i && *n == entry.0) {
                entry.0.clone_from(&entry.1);
            }
        }
    }
    out
}
/// Which level of a packaged avatar a file is.
fn level(path: &str, avatar: &str) -> Option<usize> {
    let folder = asset_paths::directory(path);
    (!avatar.is_empty()).then(|| LEVELS.iter().position(|l| path == format!("{folder}{avatar}.{l}.glb"))).flatten()
}
/// Whether an avatar has the files of all detail levels. Without them, it keeps the one it has.
fn complete(path: &str, avatar: &str, there: impl Fn(&str) -> bool) -> bool {
    let folder = asset_paths::directory(path);
    level(path, avatar).is_some() && LEVELS.iter().all(|l| there(&format!("{folder}{avatar}.{l}.glb")))
}
/// Search the project again every few seconds while a window shows its models. A known file is not read again.
pub(crate) fn search(windows: Query<(), With<ui::acting::Panel>>, server: Option<Res<AssetServer>>, time: Res<Time<Real>>, mut library: ResMut<Library>) {
    let Some(server) = server.filter(|_| !windows.is_empty()) else { return };
    if let Some((shelf, known)) = library.task.as_mut().and_then(|t| block_on(poll_once(t))) {
        library.task = None;
        library.known = known;
        if library.shelf != shelf {
            library.shelf = shelf;
        }
    }
    let now = time.elapsed_secs();
    if library.task.is_some() || now < library.next {
        return;
    }
    library.next = now + 5.;
    let (server, mut known) = (server.clone(), library.known.clone());
    library.task = Some(IoTaskPool::get().spawn(async move {
        let Ok(source) = server.get_source(bevy::asset::io::AssetSourceId::Default) else { return default() };
        let found = files(source, PathBuf::new()).await;
        let there: HashSet<_> = found.iter().cloned().collect();
        known.retain(|p, _| there.contains(p));
        for path in found {
            if !known.contains_key(&path)
                && let Some(kind) = look(source, &path).await
            {
                known.insert(path, kind);
            }
        }
        (sort(&known), known)
    }));
}

fn source(world: &World) -> Option<&AssetSource> {
    world.get_resource::<AssetServer>()?.get_source(bevy::asset::io::AssetSourceId::Default).ok()
}
fn read(world: &World, path: &str) -> Result<Vec<u8>, String> {
    if !asset_paths::project_model(path) {
        return Err(format!("{path} is not a GLB or glTF file in the project"));
    }
    let source = source(world).ok_or("the project has no files")?;
    block_on(capture::read_source_bytes(source, Path::new(path))).ok_or_else(|| format!("{path} cannot be read"))
}
/// The settings of a new actor. It breathes, if there is a clip for that.
fn settings(world: &World, path: &str, clip: Option<&str>) -> Result<IlTeatrinoCharacter, String> {
    let doc = shelf::document(&read(world, path)?).ok_or_else(|| format!("{path} is not a glTF file"))?;
    let Kind::Actor { avatar, family, clips } = shelf::kind(&doc) else {
        return Err(format!("{path} is not an actor. It needs the tag that canonicalize writes"));
    };
    let folder = if family.is_empty() { vec![] } else { motions(world, asset_paths::directory(path), &family) };
    let clip = match clip {
        // As in `IlTeatrinoCharacter::path`.
        Some(clip)
            if clip.contains(['/', '#'])
                || clip.ends_with(".glb")
                || clip.ends_with(".gltf")
                || folder.iter().any(|c| c == clip.strip_suffix("_in_place").unwrap_or(clip)) =>
        {
            clip.to_owned()
        }
        Some(clip) => return Err(format!("{path} has no clip {clip}. It has {}", if folder.is_empty() { "none".into() } else { folder.join(", ") })),
        None => first(&folder).cloned().unwrap_or_else(|| if clips { own_clip(path) } else { String::new() }),
    };
    let there = |path: &str| source(world).is_some_and(|s| block_on(s.reader().read(Path::new(path))).is_ok());
    let avatar = if complete(path, &avatar, there) { avatar } else { String::new() };
    Ok(IlTeatrinoCharacter { avatar, family, clip, ..default() })
}
fn first(clips: &[String]) -> Option<&String> {
    clips.iter().find(|c| stem(c) == "idle_breathe").or_else(|| clips.iter().find(|c| stem(c).starts_with("idle"))).or(clips.first())
}
/// The clips of a family, from the folder beside its model.
fn motions(world: &World, folder: &str, family: &str) -> Vec<String> {
    let Some(source) = source(world) else { return vec![] };
    let found: Vec<_> = block_on(files(source, PathBuf::from(format!("{folder}{family}")))).iter().map(|p| text(p)).collect();
    names(&found, folder, family)
}

/// The cut to put something in. None without an active one, unless the caller names it.
fn target(world: &mut World, params: &OperatorParameters) -> Result<Option<Entity>, String> {
    if params.as_str("cut").is_none() && world.resource::<ActiveCutState>().cut_name.is_none() {
        return Ok(None);
    }
    change::named(world, params).map(Some)
}
/// A way that stays where the actor is, for the length of the cut.
fn stay(world: &World, cut: Entity, at: Vec3) -> serde_json::Value {
    let seconds = world.get::<IlTeatrinoCut>(cut).map_or(0., |c| c.duration_frames as f32 / sequence::FPS);
    json!({"shown": true, "track": {"start": at.to_array(), "end": at.to_array(), "start_sec": 0., "end_sec": seconds}})
}
fn place(world: &mut World, cut: Entity, actor: Entity, change: &serde_json::Value) -> bool {
    let Some(id) = world.get::<SceneNodeId>(actor).map(cuts::key) else { return false };
    let planned = change::plan(world, cut, &json!({"nodes": {id: change}}));
    planned.is_ok_and(|changes| change::write(world, cut, changes).is_some())
}

#[operator(
    id = "il_teatrino.character.add",
    allows_undo = false,
    label = "Add actor",
    params(
        model(String, doc = "Project path of a tagged character, such as models/rocketbox/v2/Female_Adult_01.mid.glb"),
        name(String, doc = "Name of the new actor. The name of the avatar if omitted"),
        clip(String, doc = "Clip of its family, such as walk. A calm one if omitted"),
        position(Vec3, doc = "Where it stands, in metres. A free place near the middle if omitted"),
        cut(String, doc = "Name or id of the cut to put it in. The active one if omitted. Without one, the actor is only in the scene")
    ),
    description = "Add an actor from a model with its settings, and put it in the cut, as one undo step. It is selected then."
)]
pub(crate) fn add(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let read = |world: &mut World| {
        let model = params.as_str("model").ok_or("model is missing")?;
        Ok::<_, String>((model, settings(world, model, params.as_str("clip"))?, target(world, &params)?))
    };
    let (model, character, cut) = match read(world) {
        Ok(found) => found,
        Err(reason) => return refused(world, "actor", &reason),
    };
    let at = match params.as_vec3("position") {
        Some(at) if at.is_finite() => at,
        Some(_) => return refused(world, "actor", "position is not finite"),
        None => free_place(&others(world)),
    };
    let name = params.as_str("name").filter(|n| !n.trim().is_empty()).map(str::to_owned);
    let name = name.unwrap_or_else(|| if character.avatar.is_empty() { stem(model).to_owned() } else { character.avatar.clone() });
    let taken: Vec<_> = world.query::<&Name>().iter(world).map(Name::to_string).collect();
    let name = free_name(&name, &taken);
    let before: HashSet<Entity> = world.query_filtered::<Entity, With<GltfSource>>().iter(world).collect();
    let mut actor = None;
    let done = with_history_span(world, "Add actor", |world| {
        let put = world.operator("entity.place_gltf").param("path", model.to_owned()).settings(cuts::copy::undone());
        let put = put.param("pos_x", f64::from(at.x)).param("pos_y", f64::from(at.y)).param("pos_z", f64::from(at.z));
        if !put.call().is_ok_and(|r| r.is_finished()) {
            return false;
        }
        actor = world.query_filtered::<Entity, With<GltfSource>>().iter(world).find(|e| !before.contains(e));
        let Some(e) = actor else { return false };
        world.operator("entity.rename").param("entity", e).param("name", name.clone()).call().is_ok_and(|r| r.is_finished())
            && write_document(world, e, &character).is_finished()
            && cut.is_none_or(|cut| {
                let change = stay(world, cut, at);
                place(world, cut, e, &change)
            })
    });
    let Some(e) = actor.filter(|_| done) else {
        return refused(world, "actor", "the editor could not add all of it. Undo once if a part of it is there");
    };
    let id = world.get::<SceneNodeId>(e).map(cuts::key);
    report_to_caller(world, json!({"name": name, "id": id, "clip": character.clip}).to_string());
    OperatorResult::Finished
}
/// Where the actors of the scene stand.
fn others(world: &mut World) -> Vec<Vec3> {
    // A model from the asset browser has no settings, and a new actor no pose until its model is there.
    let actors: Vec<_> = world.query_filtered::<Entity, Or<(With<IlTeatrinoPose>, With<IlTeatrinoCharacter>)>>().iter(world).collect();
    actors.into_iter().filter_map(|e| stage::preview::authored(world, e)).map(|(t, _)| t.translation).collect()
}
/// The middle, then one step to the left, one to the right, and so on.
fn free_place(others: &[Vec3]) -> Vec3 {
    let steps = (0..).map(|i: i32| (i + 1) / 2 * if i % 2 == 0 { -1 } else { 1 });
    let mut places = steps.map(|n| Vec3::X * n as f32 * APART);
    places.find(|p| others.iter().all(|o| o.xz().distance(p.xz()) > APART * 0.7)).unwrap_or_default()
}
fn free_name(name: &str, taken: &[String]) -> String {
    let free = |n: &String| !taken.contains(n);
    std::iter::once(name.to_owned()).chain((2..).map(|i| format!("{name}-{i}"))).find(free).unwrap_or_default()
}

#[operator(
    id = "il_teatrino.cut.add_actor",
    allows_undo = false,
    label = "Put in this cut",
    params(entity(String, doc = "Target name. Omit to use selection."), cut(String, doc = "Name or id of the cut. The active one if omitted")),
    description = "Let an actor play in a cut, where it stands in the scene, as one undo step. A model from the asset browser also gets the settings of an actor. Every other cut keeps it as it was."
)]
pub(crate) fn put(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(actor) = one_actor(world, &params, "cut") else { return OperatorResult::Cancelled };
    let plan = |world: &mut World| -> Result<_, String> {
        let cut = target(world, &params)?.ok_or("make a cut first, or choose one")?;
        if world.get::<stage::core_eval::CorePlacementBinding>(actor).is_some() {
            return Err("the manifest of a core scene places this actor".into());
        }
        let id = world.get::<SceneNodeId>(actor).map(cuts::key).ok_or("the actor is not in the document")?;
        let set = world.get::<cuts::CutSettings>(cut).and_then(|s| s.nodes.get(&id)).cloned().unwrap_or_default();
        let hidden = set.get(cuts::SHOWN).is_some_and(|v| v == "false");
        let own = world.get::<IlTeatrinoTrack>(actor).filter(|t| t.cut != cuts::EVERYWHERE);
        let moves = own.is_some_and(|t| t.end_sec > t.start_sec) || set.keys().any(|k| k.starts_with("track."));
        if moves && !hidden && (set.contains_key(cuts::SHOWN) || own.is_none()) {
            return Err("the actor plays in this cut already".into());
        }
        let character = match world.get::<IlTeatrinoCharacter>(actor) {
            Some(_) => None,
            None => {
                let path = world.get::<GltfSource>(actor).map(|s| s.path.clone()).ok_or("the actor has no model")?;
                Some(settings(world, &path, None)?)
            }
        };
        let at = stage::preview::authored(world, actor).map(|(t, _)| t.translation).ok_or("the actor has no place")?;
        // What it did here before it was taken out is still there.
        let change = if moves { json!({"shown": true}) } else { stay(world, cut, at) };
        Ok((cut, character, change))
    };
    let (cut, character, change) = match plan(world) {
        Ok(found) => found,
        Err(reason) => return refused(world, "cut", &reason),
    };
    let done = with_history_span(world, "Put in cut", |world| {
        character.is_none_or(|c| write_document(world, actor, &c).is_finished()) && place(world, cut, actor, &change)
    });
    if done { OperatorResult::Finished } else { refused(world, "cut", "the editor could not write all of the change. Undo once if a part of it is there") }
}

#[operator(
    id = "il_teatrino.grip.add",
    allows_undo = false,
    label = "Add prop",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        path(String, doc = "Project path of the prop, a GLB or glTF file")
    ),
    description = "Give an actor a prop to pick up. It lies in front of the actor, long side across, with its shapes and a grip point for each hand measured from the model. Then use grip.pick_up."
)]
pub(crate) fn give(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let read = |world: &mut World| -> Result<_, String> {
        let path = params.as_str("path").ok_or("path is missing")?.to_owned();
        let bytes = read(world, &path)?;
        let beside = |uri: &str| read_beside(world, &path, uri);
        let blocks = shelf::blocks(&bytes, &beside).ok_or_else(|| format!("{path} has no mesh to hold"))?;
        let actor = character(world, &params).ok_or(NO_ACTOR)?;
        Ok((path, blocks, hands::interact::waist(world, actor).ok_or(NOT_READY)?))
    };
    let (path, blocks, at) = match read(world) {
        Ok(found) => found,
        Err(reason) => return refused(world, "grip", &reason),
    };
    humanoid::edit_performance(world, &params, "grip", |old, profile| {
        let mut score = if old.is_empty() { performance::fresh() } else { performance::read_score(old, profile).ok_or("the performance is not valid")?.0 };
        if score.get("grip").is_some() {
            return Err("the actor has a prop already. Remove it first".into());
        }
        // Without a prop, keys of an older one did nothing. Now they would move the hands.
        if ["gripL", "gripR", "closeL", "closeR"].iter().any(|k| score["tracks"].get(*k).is_some()) {
            return Err("the performance has gripL, gripR, closeL or closeR tracks of another prop. Remove their keys first".into());
        }
        score["grip"] = grip(&path, &blocks, at);
        score["version"] = json!(3);
        let score = score.to_string();
        performance::read_score(&score, profile).ok_or("the performance would not be valid")?;
        Ok(score)
    })
}
fn read_beside(world: &World, path: &str, uri: &str) -> Option<Vec<u8>> {
    block_on(capture::read_source_bytes(source(world)?, Path::new(&beside(path, uri)?)))
}
/// The file that a model refers to, also in a folder above its own, but never outside the project.
fn beside(path: &str, uri: &str) -> Option<String> {
    let mut depth = asset_paths::directory(path).matches('/').count();
    for part in uri.split('/') {
        match part {
            "" | "." => {}
            ".." => depth = depth.checked_sub(1)?,
            _ => depth += 1,
        }
    }
    Some(capture::normalize_relative(&format!("{}{uri}", asset_paths::directory(path)))).filter(|p| asset_paths::project_asset(p))
}
/// Bars up to this half width are gripped palm first.
const BAR: f32 = 0.03;
/// How a prop lies before a hand takes it. With these turns, no wrist of the four measured bodies passes its limits.
fn lying(half: [f32; 3]) -> Quat {
    let mut order = [0, 1, 2];
    order.sort_by(|a, b| half[*b].total_cmp(&half[*a]));
    let [long, wide, thin] = order;
    let turned = |x: f32, y: f32, z: f32| {
        // The long side along Z and the thin one along Y.
        let (z_axis, y_axis) = (Vec3::AXES[long], Vec3::AXES[thin]);
        let from = Quat::from_mat3(&Mat3::from_cols(y_axis.cross(z_axis), y_axis, z_axis));
        Quat::from_euler(EulerRot::XYZ, x.to_radians(), y.to_radians(), z.to_radians()) * from.inverse()
    };
    if half[wide] <= BAR && half[long] > half[wide] * 2. {
        // Across the actor, and a little towards the hand.
        turned(15., 75., 0.)
    } else if half[thin] < half[wide] * 0.4 {
        // Flat on its upper side, like a phone on its screen, because a hand comes from above.
        turned(-30., -30., 180.)
    } else {
        Quat::IDENTITY
    }
}
/// A grip with the middle of the longest part at `at`. The left hand gets the left half of a bar.
fn grip(path: &str, blocks: &[Block], at: Vec3) -> serde_json::Value {
    let round = |v: Vec3| v.to_array().map(|v| (f64::from(v) * 1e4).round() / 1e4);
    let main = blocks[0];
    let long = (0..3).max_by(|a, b| main.half[*a].total_cmp(&main.half[*b])).unwrap_or(0);
    let half = main.half[long];
    // Two hands need about 9 cm each, and more room looks better.
    let apart = (half - 0.045).max(half * 0.3).min(0.1);
    let (middle, turn) = (Vec3::from_array(main.at), lying(main.half));
    let point = |to: f32| round(middle + Vec3::AXES[long] * apart * to);
    let shapes: Vec<_> =
        blocks.iter().map(|b| json!({"type": "box", "half": round(Vec3::from_array(b.half)), "position": round(Vec3::from_array(b.at))})).collect();
    let rotation = Vec3::from_array(hands::degrees(turn));
    json!({"path": path, "shapes": shapes, "position": round(at - turn * middle), "rotation": round(rotation), "L": point(1.), "R": point(-1.)})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor(avatar: &str, family: &str) -> Kind {
        Kind::Actor { avatar: avatar.into(), family: family.into(), clips: false }
    }
    #[test]
    fn the_lists_have_one_entry_for_each_avatar_and_tell_equal_names_apart() {
        let files = [
            ("cast/Ana.low.glb", actor("Ana", "adult")),
            ("cast/Ana.mid.glb", actor("Ana", "adult")),
            ("cast/Ana.full.glb", actor("Ana", "adult")),
            ("cast/Ben.full.glb", actor("Ben", "adult")),
            ("cast/copy.glb", actor("Ana", "adult")),
            ("cast/adult/walk.glb", Kind::Clip),
            ("cast/adult/idle.glb", Kind::Clip),
            ("a/mug.glb", Kind::Prop),
            ("b/mug.glb", Kind::Prop),
            ("b/pen.gltf", Kind::Prop),
            ("city.glb", Kind::Other),
        ];
        let shelf = sort(&files.into_iter().map(|(p, k)| (PathBuf::from(p), k)).collect());
        let pairs = |all: &[(String, String)]| all.iter().map(|(a, b)| format!("{a}={b}")).collect::<Vec<_>>().join(" ");
        assert_eq!(pairs(&shelf.actors), "Ana=cast/Ana.mid.glb Ben=cast/Ben.full.glb copy=cast/copy.glb");
        assert_eq!(pairs(&shelf.props), "a/mug.glb=a/mug.glb b/mug.glb=b/mug.glb pen=b/pen.gltf");
        assert_eq!(shelf.clips_of("cast/", None, "adult"), ["idle", "walk"]);
    }
    #[test]
    fn an_actor_without_a_family_has_the_clip_of_its_own_file() {
        let own = |clips| Kind::Actor { avatar: String::new(), family: String::new(), clips };
        let files = [("dancer.glb", own(true)), ("statue.glb", own(false)), ("walk.glb", Kind::Clip)];
        let shelf = sort(&files.into_iter().map(|(p, k)| (PathBuf::from(p), k)).collect());
        assert_eq!(shelf.clips_of("", Some("dancer.glb"), ""), ["dancer.glb#Animation0"]);
        assert!(shelf.clips_of("", Some("statue.glb"), "").is_empty());
    }
    #[test]
    fn clips_that_a_name_cannot_find_have_their_path() {
        let files = ["cast/adult/walk.glb", "cast/adult/idle.gltf", "cast/adult/more/idle.glb", "cast/adults/run.glb", "cast/fly.glb"].map(String::from);
        let found = names(&files, "cast/", "adult");
        assert_eq!(found, ["walk", "cast/adult/idle.gltf#Animation0", "cast/adult/more/idle.glb#Animation0"]);
        assert_eq!(first(&found), Some(&found[1]));
        // The character has to play the same files.
        let c = IlTeatrinoCharacter { family: "adult".into(), ..default() };
        let played = found.iter().map(|clip| c.path("cast/", &default(), clip)).collect::<Vec<_>>();
        assert_eq!(played, ["cast/adult/walk.glb", "cast/adult/idle.gltf", "cast/adult/more/idle.glb"].map(own_clip));
        assert!(names(&files, "cast/", "").is_empty());
    }
    #[test]
    fn detail_levels_need_all_of_their_files() {
        let has = |all: &'static [&str]| complete("cast/Ana.mid.glb", "Ana", move |p: &str| all.contains(&p));
        assert!(has(&["cast/Ana.low.glb", "cast/Ana.mid.glb", "cast/Ana.high.glb", "cast/Ana.full.glb"]));
        assert!(!has(&["cast/Ana.mid.glb"]));
        assert!(!complete("cast/copy.glb", "Ana", |_| true));
    }
    #[test]
    fn a_model_can_refer_to_files_above_its_folder_but_not_outside_the_project() {
        let at = |uri| beside("props/cups/mug.gltf", uri);
        assert_eq!(at("mug.bin").as_deref(), Some("props/cups/mug.bin"));
        assert_eq!(at("../shared/mug.bin").as_deref(), Some("props/shared/mug.bin"));
        assert_eq!(at("../../mug.bin").as_deref(), Some("mug.bin"));
        assert_eq!((at("../../../mug.bin"), at("a/../../../../mug.bin"), at("https://a.b/mug.bin")), (None, None, None));
    }
    #[test]
    fn a_new_actor_gets_a_calm_clip_a_free_place_and_a_free_name() {
        let clips = |all: &[&str]| all.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>();
        assert_eq!(first(&clips(&["idle", "idle_breathe", "walk"])).unwrap(), "idle_breathe");
        assert_eq!(first(&clips(&["drink", "idle_look"])).unwrap(), "idle_look");
        assert_eq!(first(&clips(&["drink", "walk"])).unwrap(), "drink");
        let mut all = vec![];
        for _ in 0..4 {
            all.push(free_place(&all));
        }
        assert_eq!(all.iter().map(|p| (p.x / APART).round() as i32).collect::<Vec<_>>(), [0, 1, -1, 2]);
        assert_eq!(free_name("Ana", &clips(&["Ana", "Ana-2"])), "Ana-3");
    }
    #[test]
    fn an_actor_that_was_added_in_the_same_frame_has_its_place() {
        let mut world = World::new();
        assert_eq!(free_place(&others(&mut world)), Vec3::ZERO);
        // The model is not loaded yet, which adds the rest.
        world.spawn((IlTeatrinoCharacter::default(), Transform::default()));
        assert_eq!(free_place(&others(&mut world)), Vec3::X * APART);
    }
    #[test]
    fn a_prop_lies_so_that_a_hand_can_take_it() {
        let placed = |half: [f32; 3]| {
            let v = grip("props/it.glb", &[Block { at: [0.01, 0.02, 0.16], half }], Vec3::new(-0.1, 1., 0.35));
            assert!(hands::grip::parse(&v).is_ok());
            let read = |k: &str| Vec3::from_array(serde_json::from_value(v[k].clone()).unwrap());
            let r = read("rotation") * std::f32::consts::PI / 180.;
            let turn = Quat::from_euler(EulerRot::XYZ, r.x, r.y, r.z);
            let [left, right] = ["L", "R"].map(|k| read("position") + turn * read(k));
            // The middle is where it was asked for, whatever the origin of the model.
            assert!(((left + right) / 2. - Vec3::new(-0.1, 1., 0.35)).length() < 1e-3, "{half:?}");
            (turn, left, right)
        };
        for long in 0..3 {
            let mut half = [0.015; 3];
            half[long] = 0.18;
            let (_, left, right) = placed(half);
            assert!((left.distance(right) - 0.2).abs() < 1e-3 && left.x - right.x > 0.19, "{long}: {left} {right}");
            // A phone lies on the side that is up in the model.
            let (wide, thin) = ((long + 1) % 3, (long + 2) % 3);
            half[wide] = 0.036;
            half[thin] = 0.006;
            half[long] = 0.073;
            let (turn, left, right) = placed(half);
            assert!((turn * Vec3::AXES[thin]).y < -0.8 && left.z > right.z, "{long}: {turn}");
        }
        // A mug stands, and both hands stay on it.
        let (turn, left, right) = placed([0.035, 0.045, 0.035]);
        assert_eq!(turn, Quat::IDENTITY);
        assert!((left.distance(right) - 0.027).abs() < 1e-3);
    }
}
