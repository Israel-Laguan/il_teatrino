//! What a cut shows, as JSON: its camera, and every node with the values that count there.
use super::*;

/// The whole cut as it plays, whether a value comes from the cut or from the scene.
pub fn read(world: &mut World, cut: Entity) -> Value {
    let Some(own) = world.get::<IlTeatrinoCut>(cut).cloned() else { return Value::Null };
    let settings = world.get::<CutSettings>(cut).cloned().unwrap_or_default();
    let mut nodes = world.query::<(Entity, &SceneNodeId, Option<&Name>)>();
    let nodes: Vec<_> = nodes.iter(world).map(|(e, id, name)| (e, key(id), name.map(|n| n.to_string()))).collect();
    let mut problems = vec![];
    let mut out = vec![];
    for (id, _) in settings.nodes.iter().filter(|(id, _)| !nodes.iter().any(|n| n.1 == **id)) {
        problems.push(format!("the scene has no node {id}. Its settings are kept, in case it comes back"));
    }
    for (e, id, name) in nodes {
        let values = settings.nodes.get(&id);
        let known = ["track", "pose", "character", "wardrobe"].iter().any(|g| has(world, e, g));
        if !known && values.is_none() {
            continue;
        }
        let now = effective(world, e, values, &own);
        let shown = now[SHOWN] != false;
        let set: serde_json::Map<_, _> = values.into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), serde_json::from_str(v).ok()?))).collect();
        for (k, v) in values.into_iter().flatten() {
            if let Err(reason) = serde_json::from_str(v).map_err(|_| "it is not JSON".into()).and_then(|v| change::check(world, e, k, &v)) {
                problems.push(format!("{} {k}: {reason}", name.as_deref().unwrap_or(&id)));
            }
        }
        let mut node = json!({"id": id, "name": name, "shown": shown, "set_here": set});
        // An actor that is not in shot has no part in the picture.
        if shown {
            node["now"] = now;
        }
        out.push(node);
    }
    out.sort_by_key(|n| (n["name"].to_string(), n["id"].to_string()));
    let id = world.get::<SceneNodeId>(cut).map(key);
    let imported = world.entity(cut).contains::<ImportedCut>();
    let lens = world.get::<camera::IlTeatrinoLens>(cut).map(|l| object(l, &[]));
    let mut state = json!({"id": id, "node_name": world.get::<Name>(cut).map(Name::as_str), "imported": imported, "cut": object(&own, &[]), "lens": lens, "nodes": out, "problems": problems});
    if imported {
        state["cast_from"] = json!("the manifest of core.load_scene, wherever the cut sets nothing");
    }
    state["fingerprint"] = json!(fingerprint(&state));
    state
}
/// The same for the same picture settings. Names and what is missing do not count.
pub fn fingerprint(state: &Value) -> String {
    let mut cut = state["cut"].clone();
    // Notes are about the cut, and not in it.
    ["notes", "beat"].iter().for_each(|k| _ = cut.as_object_mut().map(|c| c.remove(*k)));
    let nodes: Vec<_> = state["nodes"].as_array().into_iter().flatten().map(|n| json!([n["id"], n["shown"], n["now"], n["set_here"]])).collect();
    let all = json!([cut, state["lens"], nodes]).to_string();
    blake3::hash(all.as_bytes()).to_hex()[..16].to_owned()
}
fn has(world: &World, e: Entity, group: &str) -> bool {
    match group {
        "track" => world.get::<IlTeatrinoTrack>(e).is_some(),
        "pose" => world.get::<IlTeatrinoPose>(e).is_some(),
        "character" => world.get::<IlTeatrinoCharacter>(e).is_some(),
        "wardrobe" => world.get::<IlTeatrinoWardrobe>(e).is_some(),
        _ => false,
    }
}
fn effective(world: &World, e: Entity, values: Option<&Values>, cut: &IlTeatrinoCut) -> Value {
    fn part<T: Component + Reflect + Clone>(world: &World, e: Entity, values: Option<&Values>, out: &mut Value) {
        if let (Some(own), Some(group)) = (world.get::<T>(e), Group::of::<T>()) {
            out[group.name] = object(&over(own, values), &[]);
        }
    }
    let mut out = json!({});
    let mut shown = values.and_then(|v| v.get(SHOWN)).is_none_or(|v| v == "true");
    if let Some(own) = world.get::<IlTeatrinoTrack>(e).filter(|own| !still(own, values)) {
        let home = world.get::<Transform>(e).map_or(Vec3::ZERO, |t| t.translation);
        let (track, there) = track(own, home, values, &cut.name, cut.duration_frames);
        shown = there;
        out["track"] = object(&track, &["cut"]);
    }
    part::<IlTeatrinoPose>(world, e, values, &mut out);
    part::<IlTeatrinoPoseVariation>(world, e, values, &mut out);
    // Without an angle it turns nothing. An actor gets it with the first cut that uses it, and the other cuts stay the same.
    if ["max_deg", "group_max_deg"].iter().all(|k| out["variation"][k].as_f64().is_none_or(|v| v <= 0.)) {
        out.as_object_mut().map(|o| o.remove("variation"));
    }
    part::<IlTeatrinoCharacter>(world, e, values, &mut out);
    part::<IlTeatrinoWardrobe>(world, e, values, &mut out);
    if let Some(slots) = world.get::<material_slots::MaterialSlots>(e) {
        let mut all = slots.slots.clone();
        all.extend(slots.cuts.get(&cut.name).cloned().unwrap_or_default());
        out["material"] = json!(all);
    }
    for (k, v) in values.into_iter().flatten() {
        if let (Some(slot), Ok(v)) = (k.strip_prefix(MATERIAL), serde_json::from_str::<Value>(v)) {
            out["material"][slot] = v;
        }
    }
    let lit = values.is_some_and(|v| v.keys().any(|k| k.starts_with("light.")));
    let own = world.get::<IlTeatrinoLightKey>(e).cloned();
    if lit || own.as_ref().is_some_and(|l| l.cut == cut.name) {
        out["light"] = object(&over(&own.unwrap_or_default(), values), &["cut", "light_id"]);
    }
    out[SHOWN] = json!(shown);
    out
}
