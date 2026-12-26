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
        let now = effective(world, e, values, &own);
        // Only whether it is in shot: nothing here can differ between cuts.
        if values.is_none() && now.as_object().is_none_or(|n| n.len() < 2) {
            continue;
        }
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
    if let Some(print) = world.get_resource::<stage::core_eval::CoreSceneSource>().and_then(|s| s.print(&own.name)) {
        state["manifest"] = json!(print);
    }
    state["fingerprint"] = json!(fingerprint(&state));
    let takes = world.get::<takes::Takes>(cut).cloned().unwrap_or_default();
    let frozen = takes::freeze(world, cut).unwrap_or_default();
    state["takes"] = takes.summary();
    // Whether a take has what the cut shows now.
    state["saved_as"] = json!(takes.with(&frozen["print"]));
    state
}
/// The same for the same picture settings. Names and what is missing do not count.
pub fn fingerprint(state: &Value) -> String {
    let mut cut = state["cut"].clone();
    // Notes are about the cut, and not in it.
    ["notes", "beat"].iter().for_each(|k| _ = cut.as_object_mut().map(|c| c.remove(*k)));
    let mut nodes: Vec<_> = state["nodes"].as_array().into_iter().flatten().map(|n| json!([n["id"], n["shown"], n["now"], n["set_here"]])).collect();
    // The report is in the order of the names, which do not count.
    nodes.sort_by_key(|n| n[0].to_string());
    let all = json!([cut, state["lens"], nodes, state["manifest"]]).to_string();
    short(&all)
}
pub fn short(all: &str) -> String {
    blake3::hash(all.as_bytes()).to_hex()[..16].to_owned()
}
pub(super) fn effective(world: &World, e: Entity, values: Option<&Values>, cut: &IlTeatrinoCut) -> Value {
    fn part<T: Component + Reflect + Clone>(world: &World, e: Entity, values: Option<&Values>, out: &mut Value) {
        if let (Some(own), Some(group)) = (world.get::<T>(e), Group::of::<T>()) {
            out[group.name] = object(&over(own, values), &[]);
        }
    }
    let mut out = json!({});
    let mut shown = values.and_then(|v| v.get(SHOWN)).is_none_or(|v| v == "true");
    if let Some(own) = world.get::<IlTeatrinoTrack>(e).filter(|own| !still(own, values)) {
        let home = stage::preview::authored(world, e).map_or(Vec3::ZERO, |(t, _)| t.translation);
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
    // One with a key for another cut has no value of its own here.
    if lit || own.as_ref().is_some_and(|l| l.cut == cut.name) || stage::core_eval::is_plain(world, e) {
        out["light"] = object(&over(&stage::core_eval::light_in(world, e, &cut.name), values), &["cut", "light_id"]);
    }
    let text = |k: &str| values.and_then(|v| serde_json::from_str::<Value>(v.get(k)?).ok());
    if let Some(Ok(clip)) = text(clips::CLIP).and_then(|v| Some(clips::read(world, e, v.as_str()?))) {
        // The keys are Jackdaw's. This only tells whether they are still the same.
        out["clip"] = json!({"name": text(clips::CLIP), "start_sec": text(clips::START).unwrap_or(json!(0.)), "content": short(&format!("{clip:?}"))});
    }
    out[SHOWN] = json!(shown);
    out
}
