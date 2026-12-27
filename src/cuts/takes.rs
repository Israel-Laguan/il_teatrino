//! Takes: numbered, frozen copies of everything a cut shows, with the photos of it. A photo makes one, and nothing changes it later.
use super::*;
use post_process::{ActivePostProcess, IlTeatrinoPostProcess};
use std::collections::BTreeSet;

/// The takes of a cut, on its node.
#[derive(Component, Reflect, Default, Clone, PartialEq, Debug)]
#[reflect(Component, Default)]
pub struct Takes {
    /// The frozen settings and photos of each take as JSON, by its number.
    pub takes: BTreeMap<String, String>,
    /// The take that was picked as the good one. Zero for none.
    pub chosen: u32,
    /// The take that was photographed or loaded last. Zero for none.
    pub current: u32,
    /// The last number that was given out, so that none is used again.
    pub last: u32,
}
/// What belongs to the cut itself and not to its picture.
const ABOUT: [&str; 3] = ["name", "beat", "notes"];

impl Takes {
    pub fn get(&self, number: u32) -> Option<Value> {
        serde_json::from_str(self.takes.get(&number.to_string())?).ok()
    }
    fn put(&mut self, number: u32, take: &Value) {
        self.takes.insert(number.to_string(), take.to_string());
    }
    /// All takes in the order of their numbers.
    pub fn all(&self) -> Vec<(u32, Value)> {
        let mut all: Vec<_> = self.takes.keys().filter_map(|k| k.parse().ok()).filter_map(|n| Some((n, self.get(n)?))).collect();
        all.sort_by_key(|t| t.0);
        all
    }
    /// The take that has these settings. The current one counts first.
    pub fn with(&self, print: &Value) -> Option<u32> {
        let is = |n: u32| self.get(n).is_some_and(|t| t["print"] == *print);
        if is(self.current) {
            return Some(self.current);
        }
        self.all().into_iter().find(|t| t.1["print"] == *print).map(|t| t.0)
    }
    /// Whether a take has all of these settings, also those of nodes that are not in shot.
    pub fn has(&self, frozen: &Value) -> bool {
        self.all().iter().any(|t| t.1["all"] == frozen["all"])
    }
    /// A photo goes to the take with the same picture, if there is one.
    pub fn keep(&mut self, frozen: &Value) -> u32 {
        let same = self.with(&frozen["print"]);
        self.keep_in(same, frozen)
    }
    fn keep_in(&mut self, same: Option<u32>, frozen: &Value) -> u32 {
        let number = same.unwrap_or_else(|| {
            self.last += 1;
            let mut take = frozen.clone();
            take["photos"] = json!([]);
            self.put(self.last, &take);
            self.last
        });
        self.current = number;
        number
    }
    fn add_photo(&mut self, number: u32, photo: Value) {
        let Some(mut take) = self.get(number) else { return };
        if let Some(photos) = take["photos"].as_array_mut() {
            photos.push(photo);
        }
        // Someone who photographs it again wants to see it.
        take["hidden"] = json!(false);
        self.put(number, &take);
    }
    /// For `cut.get` and the panel.
    pub fn summary(&self) -> Value {
        let one = |(n, t): (u32, Value)| json!({"take": n, "photos": t["photos"], "hidden": t["hidden"] == true, "chosen": n == self.chosen, "current": n == self.current});
        self.all().into_iter().map(one).collect()
    }
}

/// The settings of a node by their keys: those that a cut can have, and those that are the same in every cut.
fn split(now: &Value) -> (BTreeMap<String, Value>, BTreeMap<String, Value>) {
    let (mut free, mut fixed) = (BTreeMap::new(), BTreeMap::new());
    for (group, all) in now.as_object().into_iter().flatten() {
        let known = Group::by_name(group);
        for (name, value) in all.as_object().into_iter().flatten() {
            let to = if group == "clip" && name == "content" || known.is_some_and(|g| g.is_fixed(name)) { &mut fixed } else { &mut free };
            to.insert(format!("{group}.{name}"), value.clone());
        }
    }
    free.insert(SHOWN.into(), now[SHOWN].clone());
    (free, fixed)
}
/// Where a node is in the scene, as far as that counts. A way or `shown` of the cut wins over it.
fn place(world: &World, e: Entity, on_way: bool, shown: bool) -> Value {
    stage::preview::authored(world, e).map_or(Value::Null, |(t, seen)| {
        let seen = if on_way || shown { default() } else { seen };
        json!([(!on_way).then(|| t.translation.to_array()), t.rotation.to_array(), t.scale.to_array(), format!("{seen:?}")])
    })
}
/// The highest number that each cut gave out since the editor started. Undo takes back the count of the cut itself.
#[derive(Resource, Default)]
pub(super) struct Numbers(pub BTreeMap<String, u32>);
/// The takes of a cut, ready for a new one.
pub(super) fn open(world: &mut World, cut: Entity) -> Takes {
    let mut takes = world.get::<Takes>(cut).cloned().unwrap_or_default();
    let given = world.get::<SceneNodeId>(cut).map(key).and_then(|id| world.get_resource::<Numbers>()?.0.get(&id).copied());
    takes.last = takes.last.max(given.unwrap_or(0));
    takes
}
fn write(world: &mut World, cut: Entity, takes: &Takes) -> bool {
    if let Some(id) = world.get::<SceneNodeId>(cut).map(key) {
        world.get_resource_or_init::<Numbers>().0.insert(id, takes.last);
    }
    write_document(world, cut, takes).is_finished()
}

/// Everything that a cut shows, whether a value comes from the cut or from the scene.
pub fn freeze(world: &mut World, cut: Entity) -> Option<Value> {
    let own = world.get::<IlTeatrinoCut>(cut)?.clone();
    let settings = world.get::<CutSettings>(cut).cloned().unwrap_or_default();
    let mut all = world.query_filtered::<(Entity, &SceneNodeId, Option<&Name>), Without<IlTeatrinoCut>>();
    let mut all: Vec<_> = all.iter(world).map(|(e, id, name)| (key(id), e, name.map(|n| n.to_string()))).collect();
    all.sort();
    let (mut nodes, mut seen, mut unseen, mut rest) = (serde_json::Map::new(), vec![], vec![], vec![]);
    for (id, e, name) in all {
        let values = settings.nodes.get(&id);
        let now = state::effective(world, e, values, &own);
        if values.is_none() && now.as_object().is_none_or(|n| n.len() < 2) {
            // A cut cannot change it, but it can be moved.
            rest.push(json!([id, place(world, e, false, false)]));
            continue;
        }
        let (mut free, fixed) = split(&now);
        let shown = now[SHOWN] != false;
        if !shown {
            free.retain(|k, _| k == SHOWN);
        }
        let set: BTreeMap<_, Value> = values.into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), serde_json::from_str(v).ok()?))).collect();
        let keys: Vec<_> = set.keys().cloned().collect();
        // The resolved values come first: a cut can have 1 or 0.30000001 where the picture has 1.0 or 0.3.
        set.into_iter().for_each(|(k, v)| _ = free.entry(k).or_insert(v));
        let mut node = json!({"name": name, "values": free, "set": keys});
        if shown {
            node["fixed"] = json!(fixed);
            node["place"] = place(world, e, node["values"].get("track.start").is_some(), values.is_some_and(|v| v.contains_key(SHOWN)));
            seen.push(json!([id, node["values"], node["fixed"], node["place"]]));
        } else {
            unseen.push(json!([id, node["values"]]));
        }
        nodes.insert(id, node);
    }
    let camera = object(&own, &ABOUT);
    let lens = world.get::<camera::IlTeatrinoLens>(cut).map(|l| object(l, &[]));
    let post = world.get_resource::<ActivePostProcess>().map(|p| object(&p.0, &[]));
    let manifest = world.get_resource::<stage::core_eval::CoreSceneSource>().and_then(|s| s.print(&own.name));
    let rest = state::short(&json!(rest).to_string());
    let print = state::short(&json!([camera, lens, post, manifest, rest, seen]).to_string());
    // Work on a node that is not in shot changes no picture, but a retake must not lose it.
    let all = state::short(&json!([print, unseen]).to_string());
    Some(json!({"print": print, "all": all, "cut": camera, "lens": lens, "post": post, "manifest": manifest, "rest": rest, "nodes": nodes, "hidden": false}))
}

/// What a cut gets when it goes back to a take.
pub(super) struct Loaded {
    pub cut: IlTeatrinoCut,
    pub lens: Option<camera::IlTeatrinoLens>,
    pub settings: CutSettings,
    post: Option<IlTeatrinoPostProcess>,
    /// Nodes that got a way after the scene lost their track.
    pub placed: Vec<Entity>,
    /// What the take cannot bring back.
    pub notes: Vec<String>,
}
fn component<T: Reflect + Default>(from: &Value) -> Result<T, String> {
    let mut out = T::default();
    for (name, value) in from.as_object().into_iter().flatten() {
        set_field(&mut out, name, value)?;
    }
    Ok(out)
}
pub(super) fn thaw(world: &mut World, cut: Entity, take: &Value) -> Result<Loaded, String> {
    let mut own = world.get::<IlTeatrinoCut>(cut).cloned().ok_or("the cut is gone")?;
    for (name, value) in take["cut"].as_object().ok_or("the take is damaged")? {
        set_field(&mut own, name, value)?;
    }
    let lens = take["lens"].is_object().then(|| component(&take["lens"])).transpose()?;
    let post = take["post"].is_object().then(|| component(&take["post"])).transpose()?;
    let mut out = Loaded { cut: own, lens, settings: default(), post, placed: vec![], notes: vec![] };
    let mut all = world.query_filtered::<(Entity, &SceneNodeId, Option<&Name>), Without<IlTeatrinoCut>>();
    let all: Vec<_> = all.iter(world).map(|(e, id, name)| (key(id), e, name.map_or_else(|| key(id), |n| n.to_string()))).collect();
    let nodes = take["nodes"].as_object().ok_or("the take is damaged")?;
    let mut rest = vec![];
    for (id, e, name) in &all {
        let now = state::effective(world, *e, None, &out.cut);
        let Some(node) = nodes.get(id) else {
            if now.as_object().is_none_or(|n| n.len() < 2) {
                rest.push(json!([id, place(world, *e, false, false)]));
            } else if now[SHOWN] != false {
                out.notes.push(format!("{name} is new since the take"));
            }
            continue;
        };
        // What the take had from the scene stays that way, as long as it still comes out the same. One value can bring others: a
        // clip starts the way of an actor that stood still.
        let set: BTreeSet<_> = node["set"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let want = node["values"].as_object().ok_or("the take is damaged")?;
        let mut values: Values = want.iter().filter(|(k, _)| set.contains(k.as_str())).map(|(k, v)| (k.clone(), v.to_string())).collect();
        let (free, fixed) = loop {
            let (free, fixed) = split(&state::effective(world, *e, Some(&values), &out.cut));
            let before = values.len();
            values.extend(want.iter().filter(|(k, v)| !set.contains(k.as_str()) && free.get(*k) != Some(*v)).map(|(k, v)| (k.clone(), v.to_string())));
            if values.len() == before {
                break (free, fixed);
            }
        };
        if values.keys().any(|k| k.starts_with("track.")) && change::needs_track(world, *e) {
            out.placed.push(*e);
        }
        let forced = values.contains_key(SHOWN);
        if !values.is_empty() {
            out.settings.nodes.insert(id.clone(), values);
        }
        if node["values"][SHOWN] != false {
            let other: Vec<_> = fixed.iter().filter(|(k, v)| node["fixed"].get(k.as_str()).is_some_and(|old| old != *v)).map(|(k, _)| k.as_str()).collect();
            if !other.is_empty() {
                out.notes.push(format!("{name} has another {} since the take, in every cut", other.join(", ")));
            }
            let more: Vec<_> = free.keys().filter(|k| !want.contains_key(*k)).map(String::as_str).collect();
            if !more.is_empty() {
                out.notes.push(format!("{name} now also has {}", more.join(", ")));
            }
            if node["place"] != place(world, *e, want.contains_key("track.start"), forced) {
                out.notes.push(format!("{name} was moved, shown or hidden in the scene since the take"));
            }
        }
    }
    rest.sort_by_key(|r| r[0].as_str().map(str::to_owned));
    for (id, node) in nodes.iter().filter(|(id, _)| !all.iter().any(|n| n.0 == **id)) {
        out.notes.push(format!("{} is no longer in the scene", node["name"].as_str().unwrap_or(id)));
        let values = node["values"].as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.to_string()));
        out.settings.nodes.insert(id.clone(), values.collect());
    }
    if take["rest"] != state::short(&json!(rest).to_string()) {
        out.notes.push("other objects of the scene were added, removed or moved since the take".into());
    }
    let manifest = world.get_resource::<stage::core_eval::CoreSceneSource>().and_then(|s| s.print(&out.cut.name));
    if take["manifest"] != json!(manifest) {
        out.notes.push("the manifest of the core scene is another one than in the take".into());
    }
    out.notes.sort();
    Ok(out)
}

/// The photo that a capture made goes to the take with its settings. The take was frozen when the capture was asked for.
pub fn photographed(world: &mut World, cut: &str, frozen: &Value, photo: Value) -> Result<u32, String> {
    let cut = find(world, cut)?;
    let mut number = 0;
    let done = jackdaw_extension::op::with_history_span(world, "Take photo", |world| {
        let Some(cut) = change::in_document(world, cut) else { return false };
        let mut takes = open(world, cut);
        number = takes.keep(frozen);
        takes.add_photo(number, photo);
        write(world, cut, &takes)
    });
    done.then_some(number).ok_or_else(|| "the editor could not add the take to the cut".into())
}

pub(super) fn wanted(world: &World, cut: Entity, number: Option<i64>) -> Result<(u32, Value), String> {
    let takes = world.get::<Takes>(cut).cloned().unwrap_or_default();
    let number = match number {
        Some(n) => u32::try_from(n).unwrap_or(0),
        None if takes.chosen == 0 => return Err("no take is chosen. Name one with the parameter take".into()),
        None => takes.chosen,
    };
    let take = takes.get(number).ok_or_else(|| {
        let known: Vec<_> = takes.all().iter().map(|t| t.0.to_string()).collect();
        if known.is_empty() {
            "the cut has no takes yet. A photo makes the first".into()
        } else {
            format!("there is no take {number}. The cut has {}", known.join(", "))
        }
    })?;
    Ok((number, take))
}

/// Give the cut the settings of a take, or those of the scene. With `keep`, settings that no take has become one first.
fn go_back(world: &mut World, cut: Entity, to: Option<(u32, Value)>, keep: bool) -> OperatorResult {
    let Some(before) = freeze(world, cut) else { return refused(world, "take", "the cut is gone") };
    let mut takes = open(world, cut);
    let unsaved = !takes.has(&before);
    let kept = (keep && unsaved).then(|| takes.keep_in(None, &before));
    let loaded = match &to {
        Some((number, take)) => {
            takes.current = *number;
            thaw(world, cut, take)
        }
        None => {
            takes.current = 0;
            let mut settings = world.get::<CutSettings>(cut).cloned().unwrap_or_default();
            // Without it, an actor with a track would leave the picture.
            settings.nodes.values_mut().for_each(|v| v.retain(|k, _| k == SHOWN));
            settings.nodes.retain(|_, v| !v.is_empty());
            let own = world.get::<IlTeatrinoCut>(cut).cloned().unwrap_or_default();
            Ok(Loaded { cut: own, lens: world.get(cut).cloned(), settings, post: None, placed: vec![], notes: vec![] })
        }
    };
    let loaded = match loaded {
        Ok(loaded) => loaded,
        Err(reason) => return refused(world, "take", &reason),
    };
    let done = jackdaw_extension::op::with_history_span(world, "Go back to a take", |world| {
        let cut = change::in_document(world, cut)?;
        let placed = loaded.placed.iter().all(|e| write_document(world, *e, &IlTeatrinoTrack { cut: EVERYWHERE.into(), ..default() }).is_finished());
        let lens = match &loaded.lens {
            Some(lens) => write_document(world, cut, lens).is_finished(),
            None => copy::remove::<camera::IlTeatrinoLens>(world, cut),
        };
        let written = placed
            && lens
            && write_document(world, cut, &loaded.settings).is_finished()
            && write_document(world, cut, &loaded.cut).is_finished()
            && write(world, cut, &takes);
        written.then_some(cut)
    });
    let Some(cut) = done else {
        return refused(world, "take", "the editor could not write all of the take. Look at the cut, and undo once if a part of it is there");
    };
    if let (Some(post), Some(mut active)) = (loaded.post, world.get_resource_mut::<ActivePostProcess>()) {
        // It is not in the document, so undo does not bring the old one back.
        if active.0 != post {
            active.0 = post;
        }
    }
    let lost = (unsaved && !keep).then_some("the settings before this were in no take. Undo brings them back");
    let mut state = state::read(world, cut);
    state["loaded"] = json!({"take": to.map(|t| t.0), "kept_as": kept, "replaced": lost, "problems": loaded.notes});
    jackdaw_extension::op::report_to_caller(world, state.to_string());
    OperatorResult::Finished
}

#[operator(
    id = "il_teatrino.take.load",
    allows_undo = false,
    label = "Load take",
    params(cut(String, doc = "Name or id of the cut. The active one if omitted"), take(i64, doc = "Number of the take. The chosen one if omitted")),
    description = "Give a cut the settings, camera and post-processing of a take, as one undo step. Reports what the take cannot bring back."
)]
pub fn take_load(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    match change::named(world, &params).and_then(|cut| Ok((cut, wanted(world, cut, params.as_int("take"))?))) {
        Ok((cut, take)) => go_back(world, cut, Some(take), false),
        Err(reason) => refused(world, "take", &reason),
    }
}
#[operator(
    id = "il_teatrino.take.retake",
    allows_undo = false,
    label = "Retake",
    params(
        cut(String, doc = "Name or id of the cut. The active one if omitted"),
        take(i64, doc = "Number of the take to start from. The chosen one if omitted"),
        scene(bool, default = false, doc = "Start from the values of the scene instead. Camera and who is in shot stay")
    ),
    description = "Start again from a take, as one undo step. Settings that are in no take yet are first kept as one."
)]
pub fn take_retake(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let scene = params.as_bool("scene").unwrap_or(false);
    if scene && params.as_int("take").is_some() {
        return refused(world, "take", "start from a take or from the scene, and not from both");
    }
    let found = change::named(world, &params).and_then(|cut| Ok((cut, if scene { None } else { Some(wanted(world, cut, params.as_int("take"))?) })));
    match found {
        Ok((cut, take)) => go_back(world, cut, take, true),
        Err(reason) => refused(world, "take", &reason),
    }
}

/// Change what is said about a take, and never its settings.
fn mark(world: &mut World, params: &OperatorParameters, label: &str, how: impl FnOnce(&mut Takes, u32, Value)) -> OperatorResult {
    let found = change::named(world, params).and_then(|cut| {
        let number = params.as_int("take").or_else(|| world.get::<Takes>(cut).map(|t| t.current.into()).filter(|n| *n > 0));
        let number = number.ok_or("name a take. The settings of the cut are in none")?;
        Ok((cut, wanted(world, cut, Some(number))?))
    });
    let (cut, (number, take)) = match found {
        Ok(found) => found,
        Err(reason) => return refused(world, "take", &reason),
    };
    let mut takes = world.get::<Takes>(cut).cloned().unwrap_or_default();
    how(&mut takes, number, take);
    if !jackdaw_extension::op::with_history_span(world, label.to_owned(), |world| write_document(world, cut, &takes).is_finished()) {
        return refused(world, "take", "the editor did not accept the change");
    }
    jackdaw_extension::op::report_to_caller(world, takes.summary().to_string());
    OperatorResult::Finished
}
#[operator(
    id = "il_teatrino.take.choose",
    allows_undo = false,
    label = "Choose take",
    params(
        cut(String, doc = "Name or id of the cut. The active one if omitted"),
        take(i64, doc = "Number of the take. The current one if omitted"),
        chosen(bool, default = true, doc = "false to choose none")
    ),
    description = "Mark the good take of a cut. A retake starts from it. The settings of the cut stay as they are."
)]
pub fn take_choose(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let chosen = params.as_bool("chosen").unwrap_or(true);
    mark(world, &params, "Choose take", |takes, number, _| {
        if chosen {
            takes.chosen = number;
        } else if takes.chosen == number {
            takes.chosen = 0;
        }
    })
}
#[operator(
    id = "il_teatrino.take.hide",
    allows_undo = false,
    label = "Hide take",
    params(
        cut(String, doc = "Name or id of the cut. The active one if omitted"),
        take(i64, doc = "Number of the take. The current one if omitted"),
        hidden(bool, default = true, doc = "false to show it again")
    ),
    description = "Leave a take out of the panel. Its settings and image files stay."
)]
pub fn take_hide(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let hidden = params.as_bool("hidden").unwrap_or(true);
    mark(world, &params, "Hide take", |takes, number, mut take| {
        take["hidden"] = json!(hidden);
        takes.put(number, &take);
    })
}
#[operator(
    id = "il_teatrino.take.get",
    allows_undo = false,
    label = "Read take",
    params(
        cut(String, doc = "Name or id of the cut. The active one if omitted"),
        take(i64, doc = "Number of the take. The chosen one if omitted"),
        path(String, doc = "Also write it to this file, ending in .json")
    ),
    writes_disk,
    description = "Report a take as JSON: its camera, lens, post-processing, every node with its frozen values, and its photos."
)]
pub fn take_get(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let (number, mut take) = match change::named(world, &params).and_then(|cut| wanted(world, cut, params.as_int("take"))) {
        Ok(found) => found,
        Err(reason) => return refused(world, "take", &reason),
    };
    take["take"] = json!(number);
    if params.as_str("path").is_some() && !write_json(world, &params, "take", &take).is_finished() {
        return OperatorResult::Cancelled;
    }
    jackdaw_extension::op::report_to_caller(world, take.to_string());
    OperatorResult::Finished
}
