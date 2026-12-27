//! Use settings of one cut in others. The first call only lists what would change, and gives a code. The second one with the code does it.
use super::*;

pub struct Plan {
    /// Everything that differs, for the caller and the panel.
    pub rows: Vec<Value>,
    /// It stands for the settings, the cuts and everything that they show now.
    pub code: String,
    pub(super) writes: Vec<(Entity, change::Changes)>,
}

/// A node with its id and its name.
type Node = (Entity, String, String);
/// The chosen settings as a change for another cut. What this cut has from the scene is null, which clears it there too.
fn changes(world: &mut World, from: Entity, settings: &Value) -> Result<(Value, Vec<Node>), String> {
    const WHAT: &str = r#"settings must be JSON with lists of names, as {"cut":["start_fov"],"nodes":{"Actor0":["character.clip"]}}"#;
    let all = settings.as_object().filter(|c| !c.is_empty()).ok_or(WHAT)?;
    if let Some(other) = all.keys().find(|k| !["cut", "lens", "nodes"].contains(&k.as_str())) {
        return Err(format!("{other} is not cut, lens or nodes"));
    }
    let words = |list: &Value| -> Result<Vec<String>, String> {
        let list: Option<Vec<String>> = list.as_array().and_then(|l| l.iter().map(|k| k.as_str().map(str::to_owned)).collect());
        list.filter(|l| !l.is_empty()).ok_or_else(|| WHAT.into())
    };
    let own = world.get::<IlTeatrinoCut>(from).cloned().ok_or("the cut is gone")?;
    let lens = world.get::<camera::IlTeatrinoLens>(from).cloned().unwrap_or_else(|| camera::IlTeatrinoLens::of_cut(&own));
    let mut out = json!({});
    for (group, now) in [("cut", object(&own, &["name"])), ("lens", object(&lens, &[]))] {
        for name in all.get(group).map(words).transpose()?.into_iter().flatten() {
            if group == "cut" && name == "name" {
                return Err("cut: each cut has a name of its own".into());
            }
            out[group][&name] = now.get(&name).cloned().ok_or_else(|| format!("{group}: there is no field {name}"))?;
        }
    }
    let values = world.get::<CutSettings>(from).cloned().unwrap_or_default();
    let mut nodes: Vec<Node> = vec![];
    if let Some(chosen) = all.get("nodes") {
        for (name, list) in chosen.as_object().ok_or(WHAT)? {
            let e = change::node(world, name)?;
            let id = key(world.get(e).expect("found by its id"));
            if nodes.iter().any(|n| n.0 == e) {
                return Err(format!("{name}: this node is here twice, by its name and by its id. Put all of its settings together"));
            }
            for setting in words(list)? {
                if !change::exists(&setting) {
                    return Err(format!("{name} {setting}: a cut has no such setting"));
                }
                let value = values.nodes.get(&id).and_then(|v| v.get(&setting)).map(|v| serde_json::from_str(v)).transpose();
                out["nodes"][&id][&setting] = value.map_err(|e| format!("{name} {setting}: its value in this cut is damaged: {e}"))?.unwrap_or_default();
            }
            let name = world.get::<Name>(e).map_or_else(|| id.clone(), |n| n.to_string());
            nodes.push((e, id, name));
        }
    }
    Ok((out, nodes))
}
/// The same change for a cut without a lens. It gets one that shows what the cut shows now, and none if that has the settings already.
/// The second value is whether it gets one.
fn with_lens(changes: &Value, own: &IlTeatrinoCut) -> (Value, bool) {
    let mut out = changes.clone();
    let Some(chosen) = changes["lens"].as_object() else { return (out, false) };
    let angle = |key: &str, now: f32| changes["cut"][key].as_f64().map_or(now, |v| v as f32);
    let cut = IlTeatrinoCut { start_fov: angle("start_fov", own.start_fov), end_fov: angle("end_fov", own.end_fov), ..own.clone() };
    let mut lens = object(&camera::IlTeatrinoLens::of_cut(&cut), &[]);
    if chosen.iter().all(|(k, v)| lens[k] == *v) {
        out.as_object_mut().map(|o| o.remove("lens"));
        return (out, false);
    }
    for (height, focal) in [("start_sensor_height_mm", "start_focal_length_mm"), ("end_sensor_height_mm", "end_focal_length_mm")] {
        // The same picture on another sensor.
        if let (Some(new), Some(old), Some(length)) = (chosen.get(height).and_then(Value::as_f64), lens[height].as_f64(), lens[focal].as_f64()) {
            lens[focal] = json!((length * new / old) as f32);
        }
    }
    chosen.iter().for_each(|(k, v)| lens[k] = v.clone());
    out["lens"] = lens;
    (out, true)
}
/// What the cut shows for a setting, whether it sets it or the scene does.
fn shown(world: &World, e: Entity, values: Option<&Values>, cut: &IlTeatrinoCut, setting: &str) -> Value {
    let now = state::effective(world, e, values, cut);
    let found = setting.split_once('.').map_or(&now[setting], |(group, field)| &now[group][field]);
    if found.is_null() { values.and_then(|v| serde_json::from_str(v.get(setting)?).ok()).unwrap_or_default() } else { found.clone() }
}
/// Everything that would change in the other cuts. All of them are checked before anything is written.
pub fn plan(world: &mut World, from: Entity, settings: &Value, to: &[Entity]) -> Result<Plan, String> {
    let (changes, nodes) = changes(world, from, settings)?;
    if to.is_empty() {
        return Err("there is no other cut".into());
    }
    let mut out = Plan { rows: vec![], code: String::new(), writes: vec![] };
    let mut before = vec![];
    for cut in std::iter::once(&from).chain(to) {
        let name = world.get::<IlTeatrinoCut>(*cut).map(|c| c.name.clone()).ok_or("a cut is gone")?;
        // There, a value can still be where this does not look.
        if let Some(reason) = change::old_form(world, &name) {
            return Err(reason.trim_start_matches("cut: ").to_owned());
        }
        // The fingerprint is that of the picture, so notes are not in it.
        let own = world.get::<IlTeatrinoCut>(*cut).map(|c| object(c, &[]));
        before.push(json!([compare::cut_id(world, *cut), own, state::read(world, *cut)["fingerprint"]]));
    }
    for cut in to {
        let own = world.get::<IlTeatrinoCut>(*cut).cloned().ok_or("a cut is gone")?;
        let lens = world.get::<camera::IlTeatrinoLens>(*cut).cloned();
        let chosen = &changes["lens"];
        let (changes, new_lens) = if lens.is_none() { with_lens(&changes, &own) } else { (changes.clone(), false) };
        if changes.as_object().is_none_or(serde_json::Map::is_empty) {
            continue;
        }
        let lens = lens.unwrap_or_else(|| camera::IlTeatrinoLens::of_cut(&own));
        let old = world.get::<CutSettings>(*cut).cloned().unwrap_or_default();
        let planned = change::plan(world, *cut, &changes).map_err(|e| format!("{}: {e}", own.name))?;
        let known = out.rows.len();
        let mut row = |node: Option<&str>, setting: &str, [from, to]: [Value; 2], scene: bool| {
            out.rows.push(json!({"cut": own.name, "node": node, "setting": setting, "old": from, "new": to, "from_the_scene": scene}));
        };
        let new = planned.cut.clone().unwrap_or_else(|| own.clone());
        for (group, a, b) in
            [("cut", object(&own, &[]), object(&new, &[])), ("lens", object(&lens, &[]), planned.lens.as_ref().map_or(Value::Null, |l| object(l, &[])))]
        {
            for field in changes[group].as_object().into_iter().flatten().map(|c| c.0) {
                // Between start and end, a lens zooms a little differently than the angles of the cut. So the list has the new one.
                let made = group == "lens" && new_lens && chosen.get(field).is_none() && field.contains("focal");
                if made || a[field.as_str()] != b[field.as_str()] {
                    row(None, &format!("{group}.{field}"), [if made { Value::Null } else { a[field].clone() }, b[field].clone()], false);
                }
            }
        }
        for (e, id, name) in &nodes {
            let (a, b) = (old.nodes.get(id), planned.settings.as_ref().and_then(|s| s.nodes.get(id)));
            for (setting, value) in changes["nodes"][id].as_object().into_iter().flatten() {
                if a.and_then(|v| v.get(setting)) != b.and_then(|v| v.get(setting)) {
                    row(Some(name), setting, [shown(world, *e, a, &own, setting), shown(world, *e, b, &new, setting)], value.is_null());
                }
            }
        }
        if out.rows.len() > known {
            out.writes.push((*cut, planned));
        }
    }
    if out.rows.is_empty() {
        return Err("the other cuts have these settings already".into());
    }
    out.code = state::short(&json!([changes, before, out.rows]).to_string());
    Ok(out)
}
/// Other cuts by their names, in the order of the cuts. All others without names.
pub fn others(world: &mut World, from: Entity, names: Option<&str>) -> Result<Vec<Entity>, String> {
    let all: Vec<_> = order::all(world).into_iter().map(|c| c.0).filter(|e| *e != from).collect();
    let Some(names) = names else { return Ok(all) };
    let names: Vec<String> = serde_json::from_str(names).unwrap_or_else(|_| vec![names.to_owned()]);
    let mut wanted = vec![];
    for name in names {
        let cut = find(world, &name)?;
        if cut == from {
            return Err(format!("{name} is the cut that the settings come from"));
        }
        wanted.push(cut);
    }
    Ok(all.into_iter().filter(|e| wanted.contains(e)).collect())
}

#[operator(
    id = "il_teatrino.cut.spread",
    allows_undo = false,
    label = "Use settings in other cuts",
    params(
        cut(String, doc = "Name or id of the cut that has the settings. The active one if omitted"),
        settings(
            String,
            doc = "JSON with the names of the settings, as {\"cut\":[\"start_fov\"],\"lens\":[\"seed\"],\"nodes\":{\"Actor0\":[\"character.clip\"]}}"
        ),
        to(String, doc = "Name or id of another cut, or a JSON list of them. All others if omitted"),
        confirm(String, doc = "The code from the call before. Without it, nothing is changed")
    ),
    description = "Give settings of one cut to others. First it only lists every old and new value, with a code. Call it again with the code to change them all as one undo step. Takes stay as they are."
)]
pub fn cut_spread(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let read = |world: &mut World| -> Result<Plan, String> {
        let from = change::named(world, &params)?;
        let settings = serde_json::from_str(params.as_str("settings").ok_or("settings is missing")?).map_err(|e| format!("settings is not JSON: {e}"))?;
        let to = others(world, from, params.as_str("to"))?;
        plan(world, from, &settings, &to)
    };
    let planned = match read(world) {
        Ok(planned) => planned,
        Err(reason) => return refused(world, "cut", &reason),
    };
    let mut report = json!({"changes": planned.rows, "cuts": planned.writes.len(), "done": false, "confirm": planned.code});
    if let Some(code) = params.as_str("confirm") {
        if code != planned.code {
            return refused(world, "cut", "something changed since the list, or the code is for another one. Make the list again, and use its new code");
        }
        let writes = planned.writes;
        let done = jackdaw_extension::op::with_history_span(world, "Use settings in other cuts", |world| {
            writes.into_iter().all(|(cut, changes)| change::write(world, cut, changes).is_some())
        });
        if !done {
            return refused(world, "cut", "the editor could not write all of it. Look at the cuts, and undo once if a part of it is there");
        }
        report["done"] = json!(true);
        report.as_object_mut().map(|r| r.remove("confirm"));
    }
    jackdaw_extension::op::report_to_caller(world, report.to_string());
    OperatorResult::Finished
}
