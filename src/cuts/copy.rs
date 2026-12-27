//! Copy and remove whole cuts, and copy an actor with what every cut says about it. Each is one undo step.
use super::*;
use jackdaw_extension::op::CallOperatorSettings;
use jackdaw_extension::scene::Tags;

/// Some operators of Jackdaw leave their undo to the caller. Without this, a span would miss what they did.
pub(crate) fn undone() -> CallOperatorSettings {
    CallOperatorSettings { creates_history_entry: true, ..default() }
}

/// Take a component off a node. Jackdaw does that only for what is selected.
pub(super) fn remove<T: Component + Reflect>(world: &mut World, e: Entity) -> bool {
    if world.get::<T>(e).is_none() {
        return true;
    }
    let before: Vec<_> = world.query_filtered::<Entity, With<Selected>>().iter(world).collect();
    let run = |world: &mut World, id: &'static str, e: Entity| world.operator(id).param("entity", e).call().is_ok_and(|r| r.is_finished());
    let path = std::any::type_name::<T>().to_owned();
    let done = run(world, "selection.select", e)
        && world.operator("component.remove").param("entity", e).param("type_path", path).settings(undone()).call().is_ok_and(|r| r.is_finished())
        && world.get::<T>(e).is_none();
    _ = world.operator("selection.clear").call();
    for (i, other) in before.into_iter().enumerate() {
        run(world, if i == 0 { "selection.select" } else { "selection.extend" }, other);
    }
    done
}

/// The same way somewhere else. Without a way of its own, an actor stands where its node is, which has moved already.
pub(super) fn along(mut track: IlTeatrinoTrack, offset: Vec3) -> IlTeatrinoTrack {
    if [track.start, track.via, track.end] != [Vec3::ZERO; 3] {
        track.start += offset;
        track.end += offset;
        if track.via != Vec3::ZERO || (track.via_t > 0. && track.via_t < 1.) {
            track.via += offset;
        }
    }
    track
}

/// A name that no cut and no node has.
fn free_name(world: &mut World, name: &str) -> String {
    let mut taken: Vec<String> = world.query::<&IlTeatrinoCut>().iter(world).map(|c| c.name.clone()).collect();
    taken.extend(world.query::<&Name>().iter(world).map(|n| n.to_string()));
    (2..).map(|i| format!("{name}-{i}")).find(|n| !taken.contains(n)).unwrap()
}

#[operator(
    id = "il_teatrino.cut.clone",
    allows_undo = false,
    label = "Clone cut",
    params(
        cut(String, doc = "Name or id of the cut. The active one if omitted"),
        name(String, doc = "Name of the new cut. The old one with a number if omitted")
    ),
    description = "Make another cut with the same camera, lens, settings and labels right behind the first, as one undo step. Notes and takes stay with the first. The new cut becomes active."
)]
pub fn cut_clone(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let cut = match change::named(world, &params) {
        Ok(cut) => cut,
        Err(reason) => return refused(world, "cut", &reason),
    };
    let own = world.get::<IlTeatrinoCut>(cut).cloned().unwrap_or_default();
    if change::from_manifest(world, &own.name) {
        return refused(
            world,
            "cut",
            "a cut of a core scene cannot be cloned, because the manifest finds its cast by its name. If the manifest is not loaded, load it with core.load_scene first",
        );
    }
    if let Some(reason) = change::old_form(world, &own.name) {
        return refused(world, "cut", &reason);
    }
    let name = params.as_str("name").map_or_else(|| free_name(world, &own.name), str::to_owned);
    if let Err(reason) = change::check_name(world, None, &name) {
        return refused(world, "cut", &reason);
    }
    let new = IlTeatrinoCut { name: name.clone(), notes: String::new(), ..own };
    let (lens, settings, tags) = (world.get::<camera::IlTeatrinoLens>(cut).cloned(), world.get::<CutSettings>(cut).cloned(), world.get::<Tags>(cut).cloned());
    let done = jackdaw_extension::op::with_history_span(world, "Clone cut", |world| {
        let e = add_cut_node(world, &new)?;
        let written = write_document(world, e, &new).is_finished()
            && lens.is_none_or(|v| write_document(world, e, &v).is_finished())
            && settings.is_none_or(|v| write_document(world, e, &v).is_finished())
            && tags.is_none_or(|v| write_document(world, e, &v).is_finished())
            && order::behind(world, cut, e);
        written.then_some(e)
    });
    let Some(e) = done else { return refused(world, "cut", "the cut cannot be added to the scene") };
    world.resource_mut::<ActiveCutState>().cut_name = Some(name);
    let state = state::read(world, e);
    jackdaw_extension::op::report_to_caller(world, state.to_string());
    OperatorResult::Finished
}

#[operator(
    id = "il_teatrino.cut.erase",
    allows_undo = false,
    label = "Erase cut",
    params(cut(String, doc = "Name or id of the cut. The active one if omitted")),
    description = "Remove a cut with its settings and takes, as one undo step. Image files stay, and the report lists them."
)]
pub fn cut_erase(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let cut = match change::named(world, &params) {
        Ok(cut) => cut,
        Err(reason) => return refused(world, "cut", &reason),
    };
    let name = world.get::<IlTeatrinoCut>(cut).map(|c| c.name.clone()).unwrap_or_default();
    if change::from_manifest(world, &name) {
        return refused(
            world,
            "cut",
            "a cut of a core scene cannot be erased, because its manifest brings it back. If the manifest is not loaded, load it with core.load_scene first",
        );
    }
    if let Some(reason) = change::old_form(world, &name) {
        return refused(world, "cut", &reason);
    }
    let takes = world.get::<takes::Takes>(cut).map(|t| t.all()).unwrap_or_default();
    let photos: Vec<_> = takes.iter().flat_map(|t| t.1["photos"].as_array().cloned().unwrap_or_default()).map(|p| p["path"].clone()).collect();
    let at = order::all(world).iter().position(|c| c.0 == cut).unwrap_or(0);
    let done = jackdaw_extension::op::with_history_span(world, "Erase cut", |world| {
        world.operator("entity.delete").param("entity", cut).call().is_ok_and(|r| r.is_finished()) && world.get_entity(cut).is_err()
    });
    if !done {
        return refused(world, "cut", "the editor did not remove the cut");
    }
    // The next one in the panel, or the last.
    let left = order::all(world);
    let mut state = world.resource_mut::<ActiveCutState>();
    if state.cut_name.as_deref() == Some(&name) {
        state.cut_name = left.get(at).or(left.last()).map(|c| c.1.clone());
        state.t = 0.;
    }
    let active = state.cut_name.clone();
    jackdaw_extension::op::report_to_caller(world, json!({"erased": name, "active": active, "takes": takes.len(), "photos_kept": photos}).to_string());
    OperatorResult::Finished
}

#[operator(
    id = "il_teatrino.character.duplicate",
    allows_undo = false,
    label = "Duplicate actor",
    params(
        entity(String, doc = "Name of the actor or prop. Omit to use the selection"),
        offset(Vec3, doc = "Where the copy stands, from the first one, in metres")
    ),
    description = "Copy an actor or prop with its settings in every cut, as one undo step. Jackdaw's own Duplicate leaves those out, so its copies start out of shot."
)]
pub fn duplicate(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let wanted = params.as_str("entity").map(str::to_owned);
    let mut all = world.query_filtered::<(Entity, &SceneNodeId, Option<&Name>, Has<Selected>), Without<IlTeatrinoCut>>();
    let found = all.iter(world).filter(|(_, _, name, selected)| wanted.as_deref().map_or(*selected, |w| name.is_some_and(|n| n.as_str() == w)));
    let found: Vec<_> = found.map(|(e, id, ..)| (e, key(id))).collect();
    let [(node, id)] = &found[..] else {
        return refused(world, "duplicate", "name one actor or prop, or select one");
    };
    if world.get::<stage::core_eval::CorePlacementBinding>(*node).is_some() || world.get::<stage::core_eval::CoreLightBinding>(*node).is_some() {
        return refused(world, "duplicate", "the manifest of a core scene places this node, and would put the copy at the same place");
    }
    let before: BTreeSet<Entity> = world.query_filtered::<Entity, With<SceneNodeId>>().iter(world).collect();
    let offset = params.as_vec3("offset").unwrap_or(Vec3::ZERO);
    let mut copy = None;
    let done = jackdaw_extension::op::with_history_span(world, "Duplicate actor", |world| {
        if !world.operator("entity.duplicate").param("entity", *node).param("offset", offset).settings(undone()).call().is_ok_and(|r| r.is_finished()) {
            return false;
        }
        let parent = world.get::<ChildOf>(*node).map(|p| p.0);
        let mut new = world.query::<(Entity, &SceneNodeId, Option<&ChildOf>)>();
        copy = new.iter(world).find(|(e, _, p)| !before.contains(e) && p.map(|p| p.0) == parent).map(|(e, id, _)| (e, key(id)));
        let Some((e, to)) = &copy else { return false };
        // A way of the actor itself, for every cut that sets none.
        if let Some(track) = world.get::<IlTeatrinoTrack>(*e).cloned()
            && let moved = along(track.clone(), offset)
            && moved != track
            && !write_document(world, *e, &moved).is_finished()
        {
            return false;
        }
        let mut cuts = world.query::<(Entity, &CutSettings)>();
        let cuts: Vec<_> = cuts.iter(world).filter_map(|(e, s)| Some((e, s.clone(), s.nodes.get(id)?.clone()))).collect();
        cuts.into_iter().all(|(e, mut settings, mut values)| {
            for name in ["track.start", "track.via", "track.end"] {
                let at = values.get(name).and_then(|v| serde_json::from_str::<[f32; 3]>(v).ok());
                if let Some(at) = at {
                    values.insert(name.into(), json!((Vec3::from_array(at) + offset).to_array()).to_string());
                }
            }
            settings.nodes.insert(to.clone(), values);
            write_document(world, e, &settings).is_finished()
        })
    });
    let Some((copy, id)) = copy.filter(|_| done) else {
        return refused(world, "duplicate", "the editor could not copy all of it. Undo once if a part of it is there");
    };
    let name = world.get::<Name>(copy).map(|n| n.to_string());
    jackdaw_extension::op::report_to_caller(world, json!({"name": name, "id": id}).to_string());
    OperatorResult::Finished
}
