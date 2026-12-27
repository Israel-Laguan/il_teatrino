//! `cut.get` and `cut.change`: read a whole cut, and change several things in it as one undo step.
use super::*;

/// Why a node cannot have this value. Empty groups and names are caught here too.
pub fn check(world: &World, e: Entity, key: &str, value: &Value) -> Result<(), String> {
    if key == SHOWN {
        return value.as_bool().map(|_| ()).ok_or_else(|| "shown must be true or false".into());
    }
    let Some((group, field)) = key.split_once('.') else { return Err(format!("{key} is no setting. Use a group and a field, as character.clip")) };
    fn of<T: Component + Reflect + Default>(world: &World, e: Entity, field: &str, value: &Value, needs: Option<&str>) -> Result<(), String> {
        if let Some(needs) = needs.filter(|_| world.get::<T>(e).is_none()) {
            return Err(format!("the node has no {needs}"));
        }
        if Group::of::<T>().is_some_and(|g| g.is_fixed(field)) && object(&T::default(), &[]).get(field).is_some() {
            return Err("this is the same in every cut".into());
        }
        set_field(&mut T::default(), field, value)
    }
    match group {
        // A node gets a track with its first place.
        "track" => of::<IlTeatrinoTrack>(world, e, field, value, None),
        "pose" => {
            of::<IlTeatrinoPose>(world, e, field, value, Some("IlTeatrinoPose"))?;
            let words = value.as_str().unwrap_or_default();
            let read = parse_bone_overrides(words).iter().filter(|(_, v)| v.iter().all(|v| v.is_finite())).count();
            let whole = field != "bone_overrides" || read == words.split(';').filter(|s| !s.trim().is_empty()).count();
            whole.then_some(()).ok_or_else(|| "write each joint as head=x,y,z in degrees, separated by semicolons".into())
        }
        "variation" => of::<IlTeatrinoPoseVariation>(world, e, field, value, Some("IlTeatrinoPoseVariation")),
        "wardrobe" => {
            of::<IlTeatrinoWardrobe>(world, e, field, value, Some("IlTeatrinoWardrobe"))?;
            let words = value.as_str().unwrap_or_default();
            let wrong = field.ends_with("_color") && !words.is_empty() && canonical::parse_hex_color(words).is_none();
            if wrong { Err("a colour is written as #RRGGBB".into()) } else { Ok(()) }
        }
        "light" => {
            let lit = world.get::<DirectionalLight>(e).is_some() || world.get::<PointLight>(e).is_some() || world.get::<SpotLight>(e).is_some();
            if !lit {
                return Err("the node is no light".into());
            }
            of::<IlTeatrinoLightKey>(world, e, field, value, None)?;
            if field.ends_with("_color") && value.as_str().is_none_or(|v| Srgba::hex(v).is_err()) {
                return Err("a colour is written as #RRGGBB".into());
            }
            Ok(())
        }
        "material" => {
            let known = value.as_str().is_some_and(material_slots::is_value);
            known.then_some(()).ok_or_else(|| "a material takes a colour as #RRGGBB or the path of a texture in the project".into())
        }
        "clip" => match (key, value) {
            (clips::CLIP, Value::String(name)) if name.is_empty() => Ok(()),
            (clips::CLIP, Value::String(name)) => clips::read(world, e, name).map(|_| ()),
            (clips::START, value) if value.is_number() => Ok(()),
            _ => Err("a clip has a name and start_sec".into()),
        },
        "character" => {
            of::<IlTeatrinoCharacter>(world, e, field, value, Some("IlTeatrinoCharacter"))?;
            let words = value.as_str().unwrap_or_default();
            let unit = value.as_f64().unwrap_or_default();
            match field {
                "performance" if !words.is_empty() => performance::check_score(words, RigProfile::or_empty(world.get(e))).map(|_| ()),
                "contacts" => humanoid::check_contacts(words),
                "face" => humanoid::check_weights(words),
                "tint" if !words.is_empty() && Srgba::hex(words).is_err() => Err("tint must be a colour as #RRGGBB".into()),
                "weight" if !(0.0..=1.).contains(&unit) => Err("weight must be from 0 to 1".into()),
                "gaze_x" | "gaze_y" if !(-1.0..=1.).contains(&unit) => Err(format!("{field} must be from -1 to 1")),
                "fade" | "transition" if unit < 0. => Err(format!("{field} must be 0 or more")),
                _ => Ok(()),
            }
        }
        _ => Err(format!("there is no group {group}. Use track, pose, variation, character, wardrobe, material, light or clip")),
    }
}

/// Whether a cut can have this setting on some node.
pub(super) fn exists(key: &str) -> bool {
    fn field<T: Reflect + Default>(name: &str) -> bool {
        Group::of::<T>().is_some_and(|g| !g.is_fixed(name)) && object(&T::default(), &[]).get(name).is_some()
    }
    match key.split_once('.') {
        None => key == SHOWN,
        Some(("material", slot)) => !slot.is_empty(),
        Some(("clip", _)) => [clips::CLIP, clips::START].contains(&key),
        Some(("track", name)) => field::<IlTeatrinoTrack>(name),
        Some(("pose", name)) => field::<IlTeatrinoPose>(name),
        Some(("variation", name)) => field::<IlTeatrinoPoseVariation>(name),
        Some(("character", name)) => field::<IlTeatrinoCharacter>(name),
        Some(("wardrobe", name)) => field::<IlTeatrinoWardrobe>(name),
        Some(("light", name)) => field::<IlTeatrinoLightKey>(name),
        _ => false,
    }
}

/// `{"character": {"clip": "walk"}, "shown": true}` and `{"character.clip": "walk"}` mean the same.
fn flat(changes: &Value) -> Result<Vec<(String, Value)>, String> {
    let mut out = vec![];
    for (key, value) in changes.as_object().ok_or("the changes of a node are an object")? {
        match value {
            Value::Object(fields) if !key.contains('.') => out.extend(fields.iter().map(|(field, v)| (format!("{key}.{field}"), v.clone()))),
            _ => out.push((key.clone(), value.clone())),
        }
    }
    // A score is stored as text, but nobody wants to escape it.
    for (key, value) in &mut out {
        if key == "character.performance" && value.is_object() {
            *value = Value::String(if value.as_object().is_some_and(serde_json::Map::is_empty) { String::new() } else { value.to_string() });
        }
    }
    Ok(out)
}
pub(super) fn node(world: &mut World, name: &str) -> Result<Entity, String> {
    let mut all = world.query::<(Entity, &SceneNodeId, Option<&Name>)>();
    let all: Vec<_> = all
        .iter(world)
        .filter(|(e, ..)| world.get::<IlTeatrinoCut>(*e).is_none())
        .map(|(e, id, n)| (e, key(id) == name, n.is_some_and(|n| n.as_str() == name)))
        .collect();
    if let Some((e, ..)) = all.iter().find(|n| n.1) {
        return Ok(*e);
    }
    match all.iter().filter(|n| n.2).collect::<Vec<_>>()[..] {
        [(e, ..)] => Ok(*e),
        [] => Err(format!("the scene has no node {name}")),
        _ => Err(format!("several nodes are named {name}. Use the id of one")),
    }
}
/// Why a cut cannot have this name.
pub(super) fn check_name(world: &mut World, cut: Option<Entity>, name: &str) -> Result<(), String> {
    let taken = world.query::<(Entity, &IlTeatrinoCut)>().iter(world).any(|(e, c)| Some(e) != cut && c.name == name);
    if name.is_empty() || name.contains(char::is_control) || name == "scene" || taken {
        return Err(format!("cut: {name:?} cannot be its name. It is empty, taken, or means the scene"));
    }
    Ok(())
}
/// Whether a manifest finds the cast of this cut by its name. The copy of an imported cut does not say that it is one, so
/// without its manifest every cut counts in a scene that takes nodes from one.
pub(super) fn from_manifest(world: &mut World, name: &str) -> bool {
    let core = world.get_resource::<stage::core_eval::CoreSceneSource>().and_then(|s| s.state.as_ref()?.active_scene());
    if let Some(scene) = core {
        return scene.cuts.iter().any(|c| c.id == name);
    }
    let mut bound = world.query_filtered::<(), Or<(With<stage::core_eval::CorePlacementBinding>, With<stage::core_eval::CoreLightBinding>)>>();
    bound.iter(world).next().is_some()
}
/// Why a cut has to keep its name for now: something in the scene still names it, as before settings per cut.
pub(super) fn old_form(world: &mut World, name: &str) -> Option<String> {
    let found = world.query::<&IlTeatrinoTrack>().iter(world).any(|t| t.cut == name)
        || world.query::<&IlTeatrinoLightKey>().iter(world).any(|l| l.cut == name)
        || world.query::<&material_slots::MaterialSlots>().iter(world).any(|m| m.cuts.contains_key(name));
    (found && !name.is_empty()).then(|| {
        format!("cut: actors, lights or materials still name {name:?}, as in an older scene. Save the scene and open it again, which moves them to the cut, and then try again")
    })
}
/// Whether a node needs a track before a cut can move it. Without one, it stands in every cut.
pub(super) fn needs_track(world: &World, e: Entity) -> bool {
    world.get::<stage::core_eval::CorePlacementBinding>(e).is_none() && world.get::<IlTeatrinoTrack>(e).is_none()
}
/// Everything that a call changes, checked before anything is written.
pub(crate) struct Changes {
    pub(super) cut: Option<IlTeatrinoCut>,
    pub(super) lens: Option<camera::IlTeatrinoLens>,
    pub(super) settings: Option<CutSettings>,
    /// Nodes that stood in every cut and get a way in this one.
    placed: Vec<Entity>,
    /// What a material said about a cut before settings per cut, without what is cleared.
    pub(super) materials: Vec<(Entity, material_slots::MaterialSlots)>,
}
pub(crate) fn plan(world: &mut World, cut: Entity, changes: &Value) -> Result<Changes, String> {
    let all = changes.as_object().filter(|c| !c.is_empty()).ok_or("changes must be a JSON object with cut, lens or nodes")?;
    if let Some(other) = all.keys().find(|k| !["cut", "lens", "nodes"].contains(&k.as_str())) {
        return Err(format!("{other} is not cut, lens or nodes"));
    }
    let mut out = Changes { cut: None, lens: None, settings: None, placed: vec![], materials: vec![] };
    let before = world.get::<IlTeatrinoCut>(cut).map(|c| c.name.clone()).unwrap_or_default();
    if let Some(fields) = all.get("cut") {
        let mut new = world.get::<IlTeatrinoCut>(cut).cloned().ok_or("the cut is gone")?;
        let old = new.name.clone();
        for (name, value) in fields.as_object().ok_or("cut must be an object")? {
            set_field(&mut new, name, value).map_err(|e| format!("cut: {e}"))?;
        }
        if new.duration_frames == 0 {
            return Err("cut: duration_frames must be 1 or more".into());
        }
        if new.name != old {
            check_name(world, Some(cut), &new.name)?;
            if from_manifest(world, &old) {
                return Err("cut: a cut of a core scene keeps its name, because the manifest finds its cast by it. If the manifest is not loaded, load it with core.load_scene first".into());
            }
            if let Some(reason) = old_form(world, &old) {
                return Err(reason);
            }
        }
        out.cut = Some(new);
    }
    if let Some(fields) = all.get("lens") {
        let mut new = world.get::<camera::IlTeatrinoLens>(cut).cloned().unwrap_or_default();
        for (name, value) in fields.as_object().ok_or("lens must be an object")? {
            set_field(&mut new, name, value).map_err(|e| format!("lens: {e}"))?;
        }
        camera::check_lens(&new).map_err(|e| format!("lens: {e}"))?;
        out.lens = Some(new);
    }
    if let Some(nodes) = all.get("nodes") {
        let mut settings = world.get::<CutSettings>(cut).cloned().unwrap_or_default();
        let mut seen = bevy::platform::collections::HashSet::new();
        for (name, changes) in nodes.as_object().ok_or("nodes must be an object, by name or id")? {
            let changes = flat(changes).map_err(|e| format!("{name}: {e}"))?;
            // Settings of a node that is gone can still be cleared.
            let Ok(e) = node(world, name) else {
                let gone = settings.nodes.get_mut(name).filter(|_| changes.iter().all(|c| c.1.is_null()));
                let Some(values) = gone else { return Err(node(world, name).unwrap_err()) };
                changes.iter().for_each(|(k, _)| _ = values.remove(k));
                continue;
            };
            if !seen.insert(e) {
                return Err(format!("{name}: this node is here twice, by its name and by its id. Put all of its changes together"));
            }
            let id = key(world.get(e).expect("found by its id"));
            let values = settings.nodes.entry(id).or_default();
            let bends = changes.iter().any(|(k, _)| k == "track.via" || k == "track.via_t");
            let mut old = world.get::<material_slots::MaterialSlots>(e).cloned().unwrap_or_default();
            for (k, value) in changes {
                if value.is_null() {
                    let slot = k.strip_prefix(MATERIAL).and_then(|slot| old.cuts.get_mut(&before)?.remove(slot));
                    // Back to what the scene says.
                    if values.remove(&k).is_none() && slot.is_none() && !exists(&k) {
                        return Err(format!("{name} {k}: a cut has no such setting"));
                    }
                    continue;
                }
                check(world, e, &k, &value).map_err(|e| format!("{name} {k}: {e}"))?;
                values.insert(k, value.to_string());
            }
            // Without a point, the way would bend to the middle of the scene. The track of the actor can have one, also if it does not bend yet.
            let when = values.get("track.via_t").and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.);
            let bend = |t: f32| t > 0. && t < 1.;
            let own = world.get::<IlTeatrinoTrack>(e).is_some_and(|t| t.via != Vec3::ZERO || bend(t.via_t));
            if bends && bend(when) && !own && !values.contains_key("track.via") {
                return Err(format!("{name} track.via_t: set track.via too, the point where the way bends"));
            }
            old.cuts.retain(|_, slots| !slots.is_empty());
            if world.get::<material_slots::MaterialSlots>(e).is_some_and(|m| m.cuts != old.cuts) {
                out.materials.push((e, old));
            }
            let moves = values.keys().any(|k| k.starts_with("track."));
            if moves && needs_track(world, e) {
                out.placed.push(e);
            }
        }
        settings.nodes.retain(|_, values| !values.is_empty());
        out.settings = Some(settings);
    }
    Ok(out)
}

/// The cut that a command names, or the active one.
pub fn named(world: &mut World, params: &OperatorParameters) -> Result<Entity, String> {
    match params.as_str("cut") {
        Some(name) => find(world, name),
        None => active(world)?.ok_or_else(|| NO_CUT.into()),
    }
}

#[operator(
    id = "il_teatrino.cut.get",
    allows_undo = false,
    label = "Read cut",
    params(cut(String, doc = "Name or id of the cut. The active one if omitted"), path(String, doc = "Also write it to this file, ending in .json")),
    writes_disk,
    description = "Report a cut as JSON: camera, lens, every node in shot with the values that count there, what the cut itself sets, problems, and a fingerprint for cut.change."
)]
pub fn cut_get(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let cut = match named(world, &params) {
        Ok(cut) => cut,
        Err(reason) => return refused(world, "cut", &reason),
    };
    let state = state::read(world, cut);
    if params.as_str("path").is_some() && !write_json(world, &params, "cut", &state).is_finished() {
        return OperatorResult::Cancelled;
    }
    jackdaw_extension::op::report_to_caller(world, state.to_string());
    OperatorResult::Finished
}

#[operator(
    id = "il_teatrino.cut.change",
    allows_undo = false,
    label = "Change cut",
    params(
        cut(String, doc = "Name or id of the cut. The active one if omitted"),
        changes(
            String,
            doc = "JSON with cut, lens and nodes, as {\"nodes\":{\"Actor0\":{\"shown\":true,\"character\":{\"clip\":\"walk\"}}}}. null takes a value from the scene again"
        ),
        expect(String, doc = "The fingerprint that cut.get gave. The change is refused if the cut is another one by now")
    ),
    description = "Change several settings of one cut as one undo step, and report the cut as it is then. Nothing is changed if one of them is wrong."
)]
pub fn cut_change(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let read = |world: &mut World| -> Result<(Entity, Changes), String> {
        let cut = named(world, &params)?;
        if let Some(expected) = params.as_str("expect") {
            let now = state::read(world, cut)["fingerprint"].as_str().unwrap_or_default().to_owned();
            if now != expected {
                return Err(format!("the cut has changed since. Its fingerprint is {now} and not {expected}. Read it again with cut.get"));
            }
        }
        let changes = serde_json::from_str(params.as_str("changes").ok_or("changes is missing")?).map_err(|e| format!("changes is not JSON: {e}"))?;
        Ok((cut, plan(world, cut, &changes)?))
    };
    let (cut, changes) = match read(world) {
        Ok(found) => found,
        Err(reason) => return refused(world, "cut", &reason),
    };
    let was = world.get::<IlTeatrinoCut>(cut).map(|c| c.name.clone());
    let renamed = changes.cut.as_ref().map(|c| c.name.clone());
    let done = jackdaw_extension::op::with_history_span(world, "Change cut", |world| write(world, cut, changes));
    let Some(cut) = done else {
        // Undoing here could take back something else, if not even the first part was written.
        return refused(world, "cut", "the editor could not write all of the change. Look at the cut, and undo once if a part of it is there");
    };
    let mut state = world.resource_mut::<ActiveCutState>();
    if let Some(name) = renamed.filter(|_| state.cut_name == was) {
        state.cut_name = Some(name);
    }
    let state = state::read(world, cut);
    jackdaw_extension::op::report_to_caller(world, state.to_string());
    OperatorResult::Finished
}
/// Write a planned change, and return the cut in the document. The caller makes it one undo step.
pub(crate) fn write(world: &mut World, cut: Entity, changes: Changes) -> Option<Entity> {
    let cut = in_document(world, cut)?;
    let placed = changes.placed.into_iter().all(|e| {
        // It stays where it is in all other cuts.
        write_document(world, e, &IlTeatrinoTrack { cut: EVERYWHERE.into(), ..default() }).is_finished()
    });
    let cleared = changes.materials.into_iter().all(|(e, v)| material_slots::write_map(world, e, "cuts", json!(v.cuts)).is_finished());
    let written = placed
        && cleared
        && changes.settings.is_none_or(|v| set_component(world, cut, &v).is_finished())
        && changes.lens.is_none_or(|v| set_component(world, cut, &v).is_finished())
        && changes.cut.is_none_or(|v| set_component(world, cut, &v).is_finished());
    written.then_some(cut)
}
/// The cut in the document. An imported one is copied there first.
pub fn in_document(world: &mut World, cut: Entity) -> Option<Entity> {
    if !world.entity(cut).contains::<ImportedCut>() {
        return Some(cut);
    }
    let own = world.get::<IlTeatrinoCut>(cut)?.clone();
    if !set_component(world, cut, &own).is_finished() {
        return None;
    }
    let mut all = world.query_filtered::<(Entity, &IlTeatrinoCut), Without<ImportedCut>>();
    all.iter(world).find(|(_, c)| c.name == own.name).map(|c| c.0)
}
