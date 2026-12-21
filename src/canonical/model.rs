//! Inspect only the scene Jackdaw is using, or the one requested by an operator.
use super::*;
use bevy::world_serialization::WorldInstanceReady;

/// Scene metadata takes precedence over a tag duplicated on the armature.
fn inspect(scene: &WorldAsset) -> Option<(IlTeatrinoTag, &'static str)> {
    let scene_tags = scene.world.iter_entities().filter_map(|e| {
        Some((
            parse_extras_json(&e.get::<GltfSceneExtras>()?.value)?,
            "scene_extras",
        ))
    });
    let node_tags = scene.world.iter_entities().filter_map(|e| {
        Some((
            parse_extras_json(&e.get::<GltfExtras>()?.value)?,
            "node_extras",
        ))
    });
    scene_tags.chain(node_tags).find(|(tag, _)| {
        matches!(
            tag,
            IlTeatrinoTag::CanonicalHumanoid { .. } | IlTeatrinoTag::Billboard { .. }
        )
    })
}

pub fn detect_canonical_actors(
    ready: On<WorldInstanceReady>,
    scenes: Res<Assets<WorldAsset>>,
    roots: Query<
        (
            &WorldAssetRoot,
            Option<&IlTeatrinoWardrobe>,
            Option<&CanonicalHumanoidActor>,
        ),
        (Without<GarmentSlotRoot>, Without<PropSocketRoot>),
    >,
    garments: Query<(Entity, &GarmentSlotRoot)>,
    mut commands: Commands,
) {
    let root = ready.entity;
    let Ok((handle, wardrobe, previous)) = roots.get(root) else {
        return;
    };
    let Some(scene) = scenes.get(&handle.0) else {
        return;
    };
    let path = handle
        .0
        .path()
        .map(|p| p.without_label().to_string())
        .unwrap_or_default();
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
    )) = tag
    else {
        // Only an explicitly selected LOD can retain the rig controls on a billboard.
        if previous.is_some()
            && !(wardrobe.is_some_and(|w| w.lod == 2 && w.base_mesh == path)
                && matches!(tag, Some((IlTeatrinoTag::Billboard { .. }, _))))
        {
            commands.entity(root).remove::<CanonicalHumanoidActor>();
            // Garments are siblings of the spawned scene and survive asset replacement.
            for (entity, garment) in &garments {
                if garment.base == root {
                    commands.entity(entity).despawn();
                }
            }
        }
        return;
    };
    let mut w = wardrobe.cloned().unwrap_or_default();
    if project_model(&w.base_mesh) && w.base_mesh != path {
        w.top.clear();
        w.bottom.clear();
        w.prop_hand_r.clear();
    }
    w.base_mesh = path;
    w.quality = quality;
    w.lod = lod;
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
    commands
        .entity(root)
        .insert((actor, w))
        .insert_if_new(IlTeatrinoPose::default());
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

pub(super) fn switch_model(
    world: &mut World,
    params: &OperatorParameters,
    target: Target,
) -> OperatorResult {
    if !world.contains_resource::<PendingSwitch>() {
        let Some(root) = canonical_character(world, params) else {
            return OperatorResult::Cancelled;
        };
        let Some(original) = world.get::<WorldAssetRoot>(root).cloned() else {
            return OperatorResult::Cancelled;
        };
        let Some(w) = world.get::<IlTeatrinoWardrobe>(root) else {
            return OperatorResult::Cancelled;
        };
        let variant_request = |q: &str, lod| {
            Package::from_actor(w)?
                .variant(q, lod)
                .map(|path| (path, Some((q.to_owned(), lod))))
        };
        let request = match target {
            Target::Path(path) => Some((path.to_owned(), None)),
            Target::Quality(q) => variant_request(q, w.lod),
            Target::Lod(lod) => variant_request(&w.quality, lod),
        };
        let Some((path, variant)) = request else {
            return OperatorResult::Cancelled;
        };
        if !project_model(&path) {
            warn!("Set Base Mesh requires a project-relative .glb or .gltf path");
            return OperatorResult::Cancelled;
        }
        if original
            .0
            .path()
            .is_some_and(|p| p.to_string() == format!("{path}#Scene0"))
        {
            return OperatorResult::Finished;
        }
        let handle = world
            .resource::<AssetServer>()
            .load(format!("{path}#Scene0"));
        world.insert_resource(PendingSwitch {
            root,
            original,
            path,
            handle,
            variant,
        });
    }

    let pending = world.resource::<PendingSwitch>();
    let server = world.resource::<AssetServer>();
    let id = pending.handle.id();
    if world.get::<WorldAssetRoot>(pending.root) != Some(&pending.original) {
        cancel_switch(world);
        return OperatorResult::Cancelled;
    }
    if server.load_state(id).is_failed() || server.recursive_dependency_load_state(id).is_failed() {
        warn!("Unable to load {} or its dependencies", pending.path);
        cancel_switch(world);
        return OperatorResult::Cancelled;
    }
    if !server.is_loaded_with_dependencies(id) {
        return OperatorResult::Running;
    }
    let pending = world.remove_resource::<PendingSwitch>().unwrap();
    let Some(scene) = world.resource::<Assets<WorldAsset>>().get(id) else {
        return OperatorResult::Cancelled;
    };
    let Some(actor) = world.get::<CanonicalHumanoidActor>(pending.root) else {
        return OperatorResult::Cancelled;
    };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(pending.root).cloned() else {
        return OperatorResult::Cancelled;
    };
    let Some((quality, lod)) = compatible_target(
        inspect(scene).map(|(tag, _)| tag),
        &actor.archetype,
        pending.variant.as_ref(),
    ) else {
        warn!(
            "{} has no compatible Il Teatrino humanoid for this operation",
            pending.path
        );
        return OperatorResult::Cancelled;
    };
    let previous = Package::from_actor(&w);
    let top = previous.and_then(|p| p.garment_variant("top", &w.top));
    let bottom = previous.and_then(|p| p.garment_variant("bottom", &w.bottom));
    w.base_mesh = pending.path;
    w.quality = quality;
    w.lod = lod;
    if pending.variant.is_none() {
        w.top.clear();
        w.bottom.clear();
        w.prop_hand_r.clear();
    } else if let Some(package) = Package::from_actor(&w) {
        let top = top.map(|v| package.garment("top", v));
        let bottom = bottom.map(|v| package.garment("bottom", v));
        if let Some(path) = top {
            w.top = path;
        }
        if let Some(path) = bottom {
            w.bottom = path;
        }
    }
    world
        .entity_mut(pending.root)
        .insert((WorldAssetRoot(pending.handle), w));
    OperatorResult::Finished
}

fn compatible_target(
    tag: Option<IlTeatrinoTag>,
    current: &str,
    variant: Option<&(String, u8)>,
) -> Option<(String, u8)> {
    let (archetype, quality, lod) = match tag? {
        IlTeatrinoTag::CanonicalHumanoid {
            archetype,
            quality,
            lod,
            ..
        } => (archetype, quality, lod),
        IlTeatrinoTag::Billboard { archetype, quality } if variant.is_some() => {
            (archetype, quality, 2)
        }
        _ => return None,
    };
    if let Some((q, l)) = variant
        && (archetype != current || &quality != q || lod != *l)
    {
        return None;
    }
    Some((quality, lod))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        app::TaskPoolPlugin,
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
        let mut tag =
            json!({"schema":1,"kind":"canonical_humanoid","skeleton":CANONICAL_SKELETON_V1});
        assert!(is_canonical_humanoid(
            &json!({"il_teatrino":tag.to_string()}).to_string()
        ));
        tag["skeleton"] = json!("other");
        assert!(!is_canonical_humanoid(
            &json!({"il_teatrino":tag}).to_string()
        ));
        for invalid in [
            "{",
            "{}",
            r#"{"il_teatrino":{"schema":1,"kind":"prop","socket":"hand_r"}}"#,
            r#"{"il_teatrino":{"schema":1,"kind":"garment","slot":"top","skeleton":"il_teatrino_humanoid_v1"}}"#,
        ] {
            assert!(!is_canonical_humanoid(invalid));
        }
        for path in [
            "",
            "mannequin",
            "/tmp/hero.glb",
            "../hero.glb",
            "other://hero.glb",
            "hero.glb#Scene2",
        ] {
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

    #[test]
    fn detect_and_switch_only_after_validation() {
        let dir = Dir::default();
        for (path, source) in [
            ("a/actor.gltf", "scene"),
            ("b/actor.gltf", "node"),
            ("plain.gltf", "none"),
        ] {
            let mut doc =
                json!({"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{}]});
            let extras = json!({"il_teatrino":{"schema":1,"kind":"canonical_humanoid","skeleton":CANONICAL_SKELETON_V1,"archetype":source}});
            match source {
                "scene" => doc["scenes"][0]["extras"] = extras,
                "node" => doc["nodes"][0]["extras"] = extras,
                _ => {}
            }
            dir.insert_asset_text(Path::new(path), &doc.to_string());
        }
        let reader = MemoryAssetReader { root: dir };
        let mut app = App::new();
        app.register_asset_source(
            AssetSourceId::Default,
            AssetSourceBuilder::new(move || Box::new(reader.clone())),
        )
        .add_plugins((
            TaskPoolPlugin::default(),
            AssetPlugin::default(),
            WorldSerializationPlugin,
            MeshPlugin,
            GltfPlugin::default(),
        ))
        .add_observer(detect_canonical_actors);
        app.finish();
        app.cleanup();
        let server = app.world().resource::<AssetServer>().clone();
        let original = WorldAssetRoot(server.load("a/actor.gltf#Scene0"));
        let root = app
            .world_mut()
            .spawn((Name::new("Actor"), original.clone()))
            .id();
        until(&mut app, |world| {
            world.get::<CanonicalHumanoidActor>(root).is_some()
        });
        assert_eq!(
            app.world()
                .get::<IlTeatrinoWardrobe>(root)
                .unwrap()
                .base_mesh,
            "a/actor.gltf"
        );
        for path in ["missing.glb", "plain.gltf", "b/actor.gltf"] {
            let params = OperatorParameters::default();
            until(&mut app, |world| {
                let result = switch_model(world, &params, Target::Path(path));
                if matches!(result, OperatorResult::Running) {
                    return false;
                }
                assert_eq!(result.is_finished(), path == "b/actor.gltf");
                true
            });
            if path != "b/actor.gltf" {
                assert_eq!(app.world().get::<WorldAssetRoot>(root), Some(&original));
                assert_eq!(
                    app.world()
                        .get::<CanonicalHumanoidActor>(root)
                        .unwrap()
                        .archetype,
                    "scene"
                );
            }
        }
        until(&mut app, |world| {
            world
                .get::<CanonicalHumanoidActor>(root)
                .is_some_and(|a| a.archetype == "node")
        });
        assert_eq!(
            app.world()
                .get::<IlTeatrinoWardrobe>(root)
                .unwrap()
                .base_mesh,
            "b/actor.gltf"
        );
        app.world_mut()
            .entity_mut(root)
            .insert(WorldAssetRoot(server.load("plain.gltf#Scene0")));
        until(&mut app, |world| {
            world.get::<CanonicalHumanoidActor>(root).is_none()
        });
    }
}
