//! Inspect only the scene Jackdaw is using, or the one requested by an operator.
use super::*;
use bevy::world_serialization::WorldInstanceReady;
use jackdaw_extension::scene::{GltfSource, SceneNodeId};

fn inspect(scene: &WorldAsset) -> Option<(IlTeatrinoTag, &'static str, serde_json::Value)> {
    let scenes = scene.world.iter_entities().filter_map(|e| Some(e.get::<GltfSceneExtras>()?.value.as_str()));
    let nodes = scene.world.iter_entities().filter_map(|e| Some(e.get::<GltfExtras>()?.value.as_str()));
    il_teatrino_model::tag::actor_tag(scenes, nodes)
}

type ModelRoots<'w, 's> = Query<
    'w,
    's,
    (&'static WorldAssetRoot, Option<&'static IlTeatrinoWardrobe>, Option<&'static CanonicalHumanoidActor>),
    (Without<GarmentSlotRoot>, Without<PropSocketRoot>),
>;

pub fn detect_canonical_actors(
    ready: On<WorldInstanceReady>,
    scenes: Res<Assets<WorldAsset>>,
    roots: ModelRoots,
    garments: Query<(Entity, &GarmentSlotRoot)>,
    mut commands: Commands,
) {
    detect(ready.entity, &scenes, &roots, &garments, &mut commands);
}

/// Undo rewrites an actor from the document, which drops the components detected on it but keeps the loaded model.
#[expect(clippy::type_complexity, clippy::too_many_arguments, reason = "Bevy system parameters")]
pub fn redetect(
    mut actors: RemovedComponents<CanonicalHumanoidActor>,
    mut wardrobes: RemovedComponents<IlTeatrinoWardrobe>,
    mut poses: RemovedComponents<IlTeatrinoPose>,
    complete: Query<(), (With<CanonicalHumanoidActor>, With<IlTeatrinoWardrobe>, With<IlTeatrinoPose>)>,
    scenes: Res<Assets<WorldAsset>>,
    roots: ModelRoots,
    garments: Query<(Entity, &GarmentSlotRoot)>,
    mut commands: Commands,
) {
    let lost: bevy::ecs::entity::EntityHashSet = actors.read().chain(wardrobes.read()).chain(poses.read()).collect();
    for root in lost.into_iter().filter(|root| !complete.contains(*root)) {
        detect(root, &scenes, &roots, &garments, &mut commands);
    }
}

fn detect(root: Entity, scenes: &Assets<WorldAsset>, roots: &ModelRoots, garments: &Query<(Entity, &GarmentSlotRoot)>, commands: &mut Commands) {
    let Ok((handle, wardrobe, previous)) = roots.get(root) else {
        return;
    };
    let Some(scene) = scenes.get(&handle.0) else {
        return;
    };
    let path = handle.0.path().map(|p| p.without_label().to_string()).unwrap_or_default();
    let tag = inspect(scene);
    let Some((
        IlTeatrinoTag::CanonicalHumanoid {
            skeleton,
            archetype,
            slots,
            sockets,
            hip_height_m,
            head_size_m,
            head_scale,
            hand_r_offset,
            prop_scale,
            quality,
            lod,
        },
        source,
        metadata,
    )) = tag
    else {
        commands.entity(root).remove::<RigProfile>();
        // Undo and reopening drop the detected actor. A wardrobe that names this billboard proves it was one,
        // and the next switch to a model fills in the rest.
        if previous.is_none()
            && let Some((IlTeatrinoTag::Billboard { archetype, .. }, ..)) = &tag
            && wardrobe.is_some_and(|w| w.lod == 2 && w.base_mesh == path)
        {
            let actor =
                CanonicalHumanoidActor { skeleton: CANONICAL_SKELETON_V1.into(), archetype: archetype.clone(), detected_from: "billboard".into(), ..default() };
            commands.entity(root).insert(actor).insert_if_new(IlTeatrinoPose::default());
            return;
        }
        // A billboard cannot establish a rig on its own. A saved LOD2 actor
        // can recover its package path even if the wardrobe still stores an ID.
        if let Some(actor) = previous {
            if let Some((IlTeatrinoTag::Billboard { archetype, quality }, ..)) = tag
                && let Some(w) = wardrobe
                && w.lod == 2
                && actor.skeleton == CANONICAL_SKELETON_V1
                && actor.archetype == archetype
            {
                let mut w = w.clone();
                follow_model(&mut w, path, quality, 2);
                commands.entity(root).insert(w);
                return;
            }
            commands.entity(root).remove::<CanonicalHumanoidActor>();
            // Garments are siblings of the spawned scene and survive asset replacement.
            for (entity, garment) in garments {
                if garment.base == root {
                    commands.entity(entity).despawn();
                }
            }
        }
        return;
    };
    // Replace any previous bindings, including when switching to an unprofiled model.
    let profile = RigProfile::from_tag(&metadata).unwrap_or_default();
    let mut w = wardrobe.cloned().unwrap_or_default();
    follow_model(&mut w, path, quality, lod);
    let actor = CanonicalHumanoidActor {
        skeleton,
        archetype,
        slots: slots.join(","),
        sockets: sockets.join(","),
        hip_height_m,
        head_size_m,
        head_scale: Vec3::from_array(head_scale),
        hand_r_offset: Vec3::from_array(hand_r_offset),
        prop_scale,
        detected_from: source.into(),
    };
    if !actor.supports("top") {
        w.top.clear();
    }
    if !actor.supports("bottom") {
        w.bottom.clear();
    }
    if !actor.supports("hand_r") {
        w.prop_hand_r.clear();
    }
    commands.entity(root).insert((actor, w, profile)).insert_if_new(IlTeatrinoPose::default());
}

pub(super) enum Target<'a> {
    Path(&'a str),
    Quality(&'a str),
    Lod(u8),
}

// Jackdaw runs a single modal operator at a time and supplies empty parameters
// on subsequent frames. Keep the original target even if selection changes.
#[derive(Resource)]
struct PendingSwitch {
    root: Entity,
    original: WorldAssetRoot,
    path: String,
    handle: Handle<WorldAsset>,
    variant: Option<(String, u8)>,
}

pub(super) fn cancel_switch(world: &mut World) {
    world.remove_resource::<PendingSwitch>();
}

pub(super) fn switch_model(world: &mut World, params: &OperatorParameters, target: Target) -> OperatorResult {
    switch_with_commit(world, params, target, commit_model)
}

/// Jackdaw saves, undoes and reloads the model from the source on imported roots. `WorldAssetRoot` changes only the live instance.
/// The wardrobe goes with it, as one undo step.
fn commit_model(world: &mut World, root: Entity, w: &IlTeatrinoWardrobe, clear: bool) -> OperatorResult {
    let cuts = clothes_in_cuts(world, root, w, clear);
    jackdaw_extension::op::with_history_span(world, "Change model", |world| {
        let result = write_document(world, root, w);
        for (cut, settings) in cuts {
            if !write_document(world, cut, &settings).is_finished() {
                return OperatorResult::Cancelled;
            }
        }
        if !result.is_finished() || !world.entity(root).contains::<GltfSource>() {
            return result;
        }
        write_document(world, root, &GltfSource { path: w.base_mesh.clone(), scene_index: 0 })
    })
}

/// The settings of all cuts that dress this actor, for its new model: clothes of the package follow it, and others go with the old body.
fn clothes_in_cuts(world: &mut World, root: Entity, new: &IlTeatrinoWardrobe, clear: bool) -> Vec<(Entity, cuts::CutSettings)> {
    let (Some(own), Some(id)) = (world.get::<IlTeatrinoWardrobe>(root).cloned(), world.get::<SceneNodeId>(root).map(cuts::key)) else { return vec![] };
    let mut out = vec![];
    for (cut, settings) in world.query::<(Entity, &cuts::CutSettings)>().iter(world) {
        let mut settings = settings.clone();
        let Some(values) = settings.nodes.get_mut(&id) else { continue };
        let before = values.clone();
        let mut there = cuts::over(&own, Some(values));
        follow_model(&mut there, new.base_mesh.clone(), new.quality.clone(), new.lod);
        for (key, now) in [("top", &there.top), ("bottom", &there.bottom), ("prop_hand_r", &there.prop_hand_r), ("skin_texture", &there.skin_texture)] {
            let key = format!("wardrobe.{key}");
            if clear && key != "wardrobe.skin_texture" {
                values.remove(&key);
            } else if let Some(value) = values.get_mut(&key) {
                *value = json!(now).to_string();
            }
        }
        if *values != before {
            settings.nodes.retain(|_, v| !v.is_empty());
            out.push((cut, settings));
        }
    }
    out
}

fn switch_with_commit(
    world: &mut World,
    params: &OperatorParameters,
    target: Target,
    commit: impl FnOnce(&mut World, Entity, &IlTeatrinoWardrobe, bool) -> OperatorResult,
) -> OperatorResult {
    if !world.contains_resource::<PendingSwitch>() {
        let Some(root) = canonical_character(world, params) else {
            return OperatorResult::Cancelled;
        };
        let Some(original) = world.get::<WorldAssetRoot>(root).cloned() else {
            return refused(world, "model", "the actor has no model");
        };
        // A model is the same in every cut.
        let Some(w) = world.get::<IlTeatrinoWardrobe>(root) else {
            return refused(world, "model", "the actor has no wardrobe yet. Try again when its model has loaded");
        };
        let variant_request = |q: &str, lod| Package::from_actor(w)?.variant(q, lod).map(|path| (path, Some((q.to_owned(), lod))));
        let request = match target {
            Target::Path(path) => Some((path.to_owned(), None)),
            Target::Quality(q) => variant_request(q, w.lod),
            Target::Lod(lod) => variant_request(&w.quality, lod),
        };
        let Some((path, variant)) = request else {
            return refused(world, "model", "the model of this actor is not from a generated package, or the package has no such variant");
        };
        if !project_model(&path) {
            return refused(world, "model", "path must be a .glb or .gltf model in the project");
        }
        let handle = world.resource::<AssetServer>().load(format!("{path}#Scene0"));
        world.insert_resource(PendingSwitch { root, original, path, handle, variant });
    }

    let pending = world.resource::<PendingSwitch>();
    let server = world.resource::<AssetServer>();
    let id = pending.handle.id();
    if world.get::<WorldAssetRoot>(pending.root) != Some(&pending.original) {
        cancel_switch(world);
        return refused(world, "model", "the actor changed while its model was loading");
    }
    if server.load_state(id).is_failed() || server.recursive_dependency_load_state(id).is_failed() {
        let path = pending.path.clone();
        cancel_switch(world);
        return refused(world, "model", &format!("{path} or a file that it needs cannot be loaded"));
    }
    if !server.is_loaded_with_dependencies(id) {
        return OperatorResult::Running;
    }
    let pending = world.remove_resource::<PendingSwitch>().unwrap();
    let Some(scene) = world.resource::<Assets<WorldAsset>>().get(id) else {
        return refused(world, "model", "the model is gone");
    };
    let Some(actor) = world.get::<CanonicalHumanoidActor>(pending.root) else {
        return refused(world, "model", "the actor is gone");
    };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(pending.root).cloned() else {
        return refused(world, "model", "the actor is gone");
    };
    let Some((quality, lod)) = compatible_target(inspect(scene).map(|(tag, ..)| tag), &actor.archetype, pending.variant.as_ref()) else {
        return refused(world, "model", &format!("{} has no compatible Il Teatrino humanoid", pending.path));
    };
    if pending.original.0 == pending.handle {
        return OperatorResult::Finished;
    }
    if pending.variant.is_none() {
        w.top.clear();
        w.bottom.clear();
        w.prop_hand_r.clear();
    }
    follow_model(&mut w, pending.path, quality, lod);
    if !commit(world, pending.root, &w, pending.variant.is_none()).is_finished() {
        return OperatorResult::Cancelled;
    }
    world.entity_mut(pending.root).insert(WorldAssetRoot(pending.handle));
    OperatorResult::Finished
}

fn compatible_target(tag: Option<IlTeatrinoTag>, current: &str, variant: Option<&(String, u8)>) -> Option<(String, u8)> {
    let (archetype, quality, lod) = match tag? {
        IlTeatrinoTag::CanonicalHumanoid { archetype, quality, lod, .. } => (archetype, quality, lod),
        IlTeatrinoTag::Billboard { archetype, quality } if variant.is_some() => (archetype, quality, 2),
        _ => return None,
    };
    if let Some((q, l)) = variant
        && (archetype != current || &quality != q || lod != *l)
    {
        return None;
    }
    Some((quality, lod))
}

/// Remove what hangs on the joints of a body that is about to be replaced.
///
/// Bevy 0.20.1 deletes the old body before it adds the models that have finished loading, and panics if one of them belongs under a joint
/// that has just gone. These parts would go with the old body anyway, and are made again on the new one.
pub fn drop_parts_of_old_bodies(mut commands: Commands, bodies: Query<(), Changed<WorldAssetRoot>>, parts: Query<(Entity, &PropSocketRoot, &ChildOf)>) {
    for (part, PropSocketRoot { base, .. }, parent) in &parts {
        if parent.parent() != *base && bodies.contains(*base) {
            commands.entity(part).despawn();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        app::{SceneSpawnerSystems, SpawnScene, TaskPoolPlugin},
        asset::io::{
            AssetSourceBuilder, AssetSourceId,
            memory::{Dir, MemoryAssetReader},
        },
        gltf::GltfPlugin,
        mesh::MeshPlugin,
        world_serialization::WorldSerializationPlugin,
    };
    use std::path::Path;

    #[test]
    fn only_supported_humanoids_pass() {
        let mut tag = json!({"schema":1,"kind":"canonical_humanoid","skeleton":CANONICAL_SKELETON_V1});
        assert!(is_canonical_humanoid(&json!({"il_teatrino":tag.to_string()}).to_string()));
        tag["skeleton"] = json!("other");
        assert!(!is_canonical_humanoid(&json!({"il_teatrino":tag}).to_string()));
        for invalid in [
            "{",
            "{}",
            r#"{"il_teatrino":{"schema":1,"kind":"prop","socket":"hand_r"}}"#,
            r#"{"il_teatrino":{"schema":1,"kind":"garment","slot":"top","skeleton":"il_teatrino_humanoid_v1"}}"#,
        ] {
            assert!(!is_canonical_humanoid(invalid));
        }
        for path in ["", "mannequin", "/tmp/hero.glb", "../hero.glb", "other://hero.glb", "hero.glb#Scene2"] {
            assert!(!project_model(path));
        }
    }

    fn until(app: &mut App, mut ready: impl FnMut(&mut World) -> bool) {
        let start = std::time::Instant::now();
        loop {
            app.update();
            if ready(app.world_mut()) {
                return;
            }
            assert!(start.elapsed().as_secs() < 5, "model loading timed out");
            std::thread::yield_now();
        }
    }

    fn test_app(dir: Dir) -> App {
        let reader = MemoryAssetReader { root: dir };
        let mut app = App::new();
        app.register_asset_source(AssetSourceId::Default, AssetSourceBuilder::new(move || Box::new(reader.clone())))
            .add_plugins((TaskPoolPlugin::default(), AssetPlugin::default(), WorldSerializationPlugin, MeshPlugin, GltfPlugin::default()))
            .add_observer(detect_canonical_actors)
            .add_systems(Update, redetect);
        app.finish();
        app.cleanup();
        app
    }

    #[test]
    fn saved_billboard_migrates_but_cannot_be_an_explicit_base() {
        let dir = Dir::default();
        let billboard = json!({"schema":1,"kind":"billboard","skeleton":CANONICAL_SKELETON_V1,"lod":2});
        let child = json!({"schema":1,"kind":"canonical_humanoid","skeleton":CANONICAL_SKELETON_V1});
        let doc = json!({
            "asset":{"version":"2.0"},"scene":0,
            "scenes":[{"nodes":[0],"extras":{"il_teatrino":billboard}}],
            "nodes":[{"extras":{"il_teatrino":child}}]
        });
        let path = "cast/actor_lod2.glb";
        dir.insert_asset_text(Path::new(path), &doc.to_string());
        let mut app = test_app(dir);
        let handle = WorldAssetRoot(app.world().resource::<AssetServer>().load(format!("{path}#Scene0")));
        let fresh = app.world_mut().spawn(handle.clone()).id();
        let saved = app
            .world_mut()
            .spawn((
                handle,
                CanonicalHumanoidActor { skeleton: CANONICAL_SKELETON_V1.into(), archetype: "adult".into(), ..default() },
                IlTeatrinoWardrobe { base_mesh: "mannequin".into(), lod: 2, ..default() },
            ))
            .id();
        until(&mut app, |world| world.get::<IlTeatrinoWardrobe>(saved).unwrap().base_mesh == path);
        assert!(app.world().get::<CanonicalHumanoidActor>(fresh).is_none());
        assert!(app.world().get::<CanonicalHumanoidActor>(saved).is_some());
        // Undo removes the detected actor and keeps the wardrobe of the document.
        app.world_mut().entity_mut(saved).remove::<CanonicalHumanoidActor>();
        app.update();
        app.update();
        assert_eq!(app.world().get::<CanonicalHumanoidActor>(saved).unwrap().archetype, "adult");
        let w = app.world().get::<IlTeatrinoWardrobe>(saved).unwrap();
        assert_eq!(Package::from_actor(w).unwrap().variant(&w.quality, 0).unwrap(), "cast/actor.glb");
        let params = OperatorParameters::default();
        assert!(matches!(switch_model(app.world_mut(), &params, Target::Path(path)), OperatorResult::Cancelled));
        assert!(switch_model(app.world_mut(), &params, Target::Lod(2)).is_finished());
    }

    // The headless Bevy app has no editor operator registry.
    fn apply_wardrobe(world: &mut World, root: Entity, w: &IlTeatrinoWardrobe, _: bool) -> OperatorResult {
        world.entity_mut(root).insert((w.clone(), GltfSource { path: w.base_mesh.clone(), scene_index: 0 }));
        OperatorResult::Finished
    }

    #[test]
    fn clothes_that_a_cut_sets_follow_the_model_or_go() {
        let mut world = World::new();
        let own = IlTeatrinoWardrobe { base_mesh: "p/il_teatrino_humanoid_v1.glb".into(), quality: "lowpoly".into(), ..default() };
        let old = Package::from_actor(&own).unwrap();
        let (jacket, skin) = (old.garment("top", "jacket"), old.skin("tan").unwrap());
        let root = world.spawn((SceneNodeId(9), own.clone())).id();
        let nodes = |top: &str| {
            [(
                "9".to_owned(),
                [("wardrobe.top", json!(top)), ("wardrobe.skin_texture", json!(skin)), ("wardrobe.top_color", json!("#ffffff"))]
                    .map(|(k, v)| (k.to_owned(), v.to_string()))
                    .into(),
            )]
            .into()
        };
        world.spawn(cuts::CutSettings { nodes: nodes(&jacket) });
        world.spawn(cuts::CutSettings { nodes: [("8".to_owned(), default())].into() });
        let mut new = own.clone();
        let path = old.variant("highpoly", 0).unwrap();
        follow_model(&mut new, path, "highpoly".into(), 0);
        let found = clothes_in_cuts(&mut world, root, &new, false);
        let wanted = Package::from_actor(&new).unwrap().garment("top", "jacket");
        assert_ne!(wanted, jacket);
        assert_eq!((found.len(), &found[0].1.nodes["9"]["wardrobe.top"]), (1, &json!(wanted).to_string()));
        // Another body takes nothing of the old one, but keeps its colours.
        let found = clothes_in_cuts(&mut world, root, &new, true);
        assert_eq!(found[0].1.nodes["9"].keys().collect::<Vec<_>>(), ["wardrobe.skin_texture", "wardrobe.top_color"]);
    }

    #[test]
    fn detect_and_switch_only_after_validation() {
        let dir = Dir::default();
        for (path, source) in [("a/actor.gltf", "scene"), ("b/actor.gltf", "node"), ("plain.gltf", "none")] {
            let mut doc = json!({"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{}]});
            let mut extras = json!({"il_teatrino":{"schema":1,"kind":"canonical_humanoid","skeleton":CANONICAL_SKELETON_V1,"archetype":source}});
            if source == "scene" {
                extras["il_teatrino"]["rig"] = json!({"aliases":{"custom":"JawOpen"}});
                extras["il_teatrino"] = json!(extras["il_teatrino"].to_string());
            }
            match source {
                "scene" => doc["scenes"][0]["extras"] = extras,
                "node" => doc["nodes"][0]["extras"] = extras,
                _ => {}
            }
            dir.insert_asset_text(Path::new(path), &doc.to_string());
        }
        let mut app = test_app(dir);
        let server = app.world().resource::<AssetServer>().clone();
        let original = WorldAssetRoot(server.load("a/actor.gltf#Scene0"));
        let root = app.world_mut().spawn((Name::new("Actor"), original.clone(), GltfSource { path: "a/actor.gltf".into(), scene_index: 0 })).id();
        until(&mut app, |world| world.get::<CanonicalHumanoidActor>(root).is_some());
        assert_eq!(app.world().get::<IlTeatrinoWardrobe>(root).unwrap().base_mesh, "a/actor.gltf");
        assert_eq!(app.world().get::<RigProfile>(root).unwrap().channel("custom"), "JawOpen");
        // Undo removes whatever the document does not hold.
        app.world_mut().entity_mut(root).remove::<(CanonicalHumanoidActor, IlTeatrinoWardrobe, IlTeatrinoPose, RigProfile)>();
        app.update();
        app.update();
        let actor = app.world().entity(root);
        assert!(actor.contains::<CanonicalHumanoidActor>() && actor.contains::<IlTeatrinoWardrobe>() && actor.contains::<IlTeatrinoPose>());
        assert_eq!(actor.get::<RigProfile>().unwrap().channel("custom"), "JawOpen");
        app.world_mut().get_mut::<IlTeatrinoWardrobe>(root).unwrap().top = "custom/shirt.glb".into();
        let params = OperatorParameters::default();
        assert!(switch_model(app.world_mut(), &params, Target::Path("a/actor.gltf")).is_finished());
        until(&mut app, |world| match switch_with_commit(world, &params, Target::Path("b/actor.gltf"), |_, _, _, _| OperatorResult::Cancelled) {
            OperatorResult::Running => false,
            OperatorResult::Cancelled => true,
            _ => panic!("a refused document edit must cancel the switch"),
        });
        assert_eq!(app.world().get::<GltfSource>(root).unwrap().path, "a/actor.gltf");
        assert_eq!(app.world().get::<IlTeatrinoWardrobe>(root).unwrap().top, "custom/shirt.glb");
        for path in ["missing.glb", "plain.gltf", "b/actor.gltf"] {
            let params = OperatorParameters::default();
            until(&mut app, |world| {
                let result = switch_with_commit(world, &params, Target::Path(path), apply_wardrobe);
                if matches!(result, OperatorResult::Running) {
                    return false;
                }
                assert_eq!(result.is_finished(), path == "b/actor.gltf");
                true
            });
            if path != "b/actor.gltf" {
                assert_eq!(app.world().get::<WorldAssetRoot>(root), Some(&original));
                assert_eq!(app.world().get::<CanonicalHumanoidActor>(root).unwrap().archetype, "scene");
            }
        }
        until(&mut app, |world| world.get::<CanonicalHumanoidActor>(root).is_some_and(|a| a.archetype == "node"));
        assert_eq!(app.world().get::<IlTeatrinoWardrobe>(root).unwrap().base_mesh, "b/actor.gltf");
        assert_eq!(app.world().get::<GltfSource>(root).unwrap().path, "b/actor.gltf");
        assert!(app.world().get::<IlTeatrinoWardrobe>(root).unwrap().top.is_empty());
        assert_eq!(app.world().get::<RigProfile>(root).unwrap().channel("custom"), "custom");
        app.world_mut().entity_mut(root).insert(WorldAssetRoot(server.load("plain.gltf#Scene0")));
        until(&mut app, |world| world.get::<CanonicalHumanoidActor>(root).is_none());
        assert!(app.world().get::<RigProfile>(root).is_none());
    }

    #[test]
    fn a_body_can_be_replaced_while_its_parts_load() {
        let dir = Dir::default();
        for (file, node) in [("one.gltf", "head"), ("two.gltf", "head"), ("eyes.gltf", "eyes")] {
            let doc = json!({"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"name":node}]});
            dir.insert_asset_text(Path::new(file), &doc.to_string());
        }
        let mut app = test_app(dir);
        app.add_systems(SpawnScene, drop_parts_of_old_bodies.before(SceneSpawnerSystems::WorldInstanceSpawn));
        let server = app.world().resource::<AssetServer>().clone();
        let [one, two, eyes] = ["one", "two", "eyes"].map(|file| server.load::<WorldAsset>(format!("{file}.gltf#Scene0")));
        until(&mut app, |_| [&one, &two, &eyes].iter().all(|h| server.is_loaded_with_dependencies(*h)));
        let base = app.world_mut().spawn(WorldAssetRoot(one)).id();
        let mut head = None;
        until(&mut app, |world| {
            head = world.query::<(Entity, &Name)>().iter(world).find(|(_, name)| name.as_str() == "head").map(|(e, _)| e);
            head.is_some()
        });
        let world = app.world_mut();
        let part = |parent| (WorldAssetRoot(eyes.clone()), PropSocketRoot { base, socket: "eyes".into(), path: "eyes.gltf".into() }, ChildOf(parent));
        // A prop that stands in the scene belongs to the actor itself and stays.
        let [on_head, beside] = [head.unwrap(), base].map(|parent| world.spawn(part(parent)).id());
        world.entity_mut(base).insert(WorldAssetRoot(two));
        app.update();
        assert!(app.world().get_entity(on_head).is_err() && app.world().get_entity(head.unwrap()).is_err());
        assert!(app.world().get::<Children>(beside).is_some());
    }
}
