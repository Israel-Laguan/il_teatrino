//! The editor loads what `canonicalize` and `optimize` write: Bevy's glTF loader, rig bindings and clip playback.
use bevy::{
    animation::{AnimationPlugin, graph::AnimationGraph},
    asset::io::{AssetSourceBuilder, AssetSourceId, file::FileAssetReader},
    gltf::GltfPlugin,
    mesh::{
        MeshPlugin,
        morph::MorphWeights,
        skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    },
    prelude::*,
    world_serialization::WorldSerializationPlugin,
};
use il_teatrino::{
    canonical::{self, CanonicalHumanoidActor},
    humanoid::{self, IlTeatrinoCharacter, RigBindings},
};
use il_teatrino_core::CanonicalBone;
use std::{path::Path, process::Command};

fn editor(assets: &Path) -> App {
    let (mut app, assets) = (App::new(), assets.to_owned());
    app.register_asset_source(AssetSourceId::Default, AssetSourceBuilder::new(move || Box::new(FileAssetReader::new(&assets))))
        .add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            WorldSerializationPlugin,
            MeshPlugin,
            bevy::image::ImagePlugin::default(),
            AnimationPlugin,
            GltfPlugin::default(),
        ))
        .init_resource::<Assets<StandardMaterial>>()
        .add_observer(canonical::detect_canonical_actors)
        .add_systems(Update, humanoid::index_rigs);
    app.finish();
    app.cleanup();
    app
}

fn until(app: &mut App, what: &str, ready: impl Fn(&World) -> bool) {
    let start = std::time::Instant::now();
    while !ready(app.world()) {
        assert!(start.elapsed().as_secs() < 20, "timed out waiting for {what}");
        app.update();
        std::thread::yield_now();
    }
}

#[test]
fn converted_models_load_bind_and_play() {
    let out = std::env::temp_dir().join(format!("il-teatrino-exports-{}", std::process::id()));
    let tools = Path::new(env!("CARGO_MANIFEST_DIR")).join("tools/Cargo.toml");
    let run =
        Command::new(env!("CARGO")).args(["run", "--quiet", "--locked", "--example", "exports", "--manifest-path"]).arg(tools).arg("--").arg(&out).status();
    assert!(run.unwrap().success());

    let mut app = editor(&out);
    for (file, fingers, primitives, moves) in [
        ("rocketbox.glb", 10, 3, true),
        ("mixamo.glb", 2, 8, true),
        ("still.glb", 2, 8, false),
        ("small/rocketbox.glb", 10, 3, true),
        ("small/mixamo.glb", 2, 8, true),
        ("small/still.glb", 2, 8, false),
    ] {
        let server = app.world().resource::<AssetServer>().clone();
        // Asking for a part of a file that is not there yet loads the file again, and that respawns the scene.
        let whole: Handle<bevy::gltf::Gltf> = server.load(file);
        until(&mut app, file, |w| w.resource::<Assets<bevy::gltf::Gltf>>().contains(&whole));
        let clip = server.load(format!("{file}#Animation0"));
        let scene = WorldAssetRoot(server.load(format!("{file}#Scene0")));
        let actor = app.world_mut().spawn((scene, Transform::default(), Visibility::default(), IlTeatrinoCharacter::default())).id();
        until(&mut app, file, |w| w.get::<RigBindings>(actor).is_some() && w.get::<CanonicalHumanoidActor>(actor).is_some());

        let rig = app.world().get::<RigBindings>(actor).unwrap();
        let (skins, faces, player) = (rig.primitives.clone(), rig.faces.clone(), rig.players[0]);
        assert_eq!((skins.len(), rig.players.len()), (primitives, 1), "{file}");
        let bones = CanonicalBone::CORE_BONES.map(|b| rig.bones[b.crosswalk_name()]);
        for (bone, entity) in CanonicalBone::CORE_BONES.iter().zip(bones) {
            assert!(app.world().get::<Transform>(entity).unwrap().rotation.angle_between(Quat::IDENTITY) < 1e-3, "{file} {bone:?}");
        }
        for skin in skins.iter().map(|e| app.world().get::<SkinnedMesh>(*e).unwrap()) {
            let inverse = &**app.world().resource::<Assets<SkinnedMeshInverseBindposes>>().get(&skin.inverse_bindposes).unwrap();
            assert!(skin.joints.len() >= 17 && skin.joints.len() == inverse.len(), "{file}");
            let world = |joint: Entity| {
                let (mut place, mut above) = (Mat4::IDENTITY, Some(joint));
                while let Some(e) = above.filter(|e| *e != actor) {
                    place = app.world().get::<Transform>(e).unwrap().to_matrix() * place;
                    above = app.world().get::<ChildOf>(e).map(|c| c.parent());
                }
                place
            };
            let moves: Vec<_> = skin.joints.iter().zip(inverse).map(|(joint, inverse)| world(*joint) * *inverse).collect();
            for (j, (joint, inverse)) in skin.joints.iter().zip(inverse).enumerate() {
                let name = app.world().get::<Name>(*joint);
                // The rest pose may turn a limb of the bind pose into the T pose, but never stretch it.
                let turn = Mat3::from_mat4(moves[j]);
                assert!((turn.transpose() * turn).abs_diff_eq(Mat3::IDENTITY, 1e-3) && turn.determinant() > 0., "{file} {name:?} stretches the skin");
                // It also stays where the joint above it carries that point of the skin.
                let mut above = app.world().get::<ChildOf>(*joint).map(|c| c.parent());
                while let Some(e) = above.filter(|e| *e != actor) {
                    if let Some(p) = skin.joints.iter().position(|other| *other == e) {
                        let pivot = inverse.inverse().w_axis.truncate();
                        let gap = moves[p].transform_point3(pivot).distance(moves[j].transform_point3(pivot));
                        assert!(gap < 1e-3, "{file} {name:?} is {gap} m from its parent");
                        break;
                    }
                    above = app.world().get::<ChildOf>(e).map(|c| c.parent());
                }
            }
            // Nothing turns the torso, so its bind matrices have to match exactly.
            for (joint, moved) in skin.joints.iter().zip(&moves) {
                let torso = app.world().get::<Name>(*joint).is_some_and(|n| ["Hips", "Pelvis", "Spine", "Neck", "Head"].iter().any(|t| n.ends_with(t)));
                assert!(!torso || moved.abs_diff_eq(Mat4::IDENTITY, 1e-4), "{file}: {moved}");
            }
        }
        assert!(faces.iter().any(|e| app.world().get::<MorphWeights>(*e).is_some_and(|m| m.weights().len() >= 10)), "{file}");
        let glb = gltf_json(&out.join(file));
        let chains = glb["scenes"][0]["extras"]["il_teatrino"]["rig"]["fingers"].as_object().unwrap();
        assert_eq!(chains.len(), fingers);
        for joint in chains.values().flat_map(|c| c.as_array().unwrap()) {
            assert!(app.world().get::<RigBindings>(actor).unwrap().bones.contains_key(joint.as_str().unwrap()), "{file} {joint}");
        }

        let (graph, index) = AnimationGraph::from_clip(clip.clone());
        until(&mut app, "the clip", |w| w.resource::<Assets<AnimationClip>>().contains(&clip));
        let graph = app.world_mut().resource_mut::<Assets<AnimationGraph>>().add(graph);
        let mut entity = app.world_mut().entity_mut(player);
        entity.insert(AnimationGraphHandle(graph));
        entity.get_mut::<AnimationPlayer>().unwrap().play(index).pause().seek_to(1.);
        let place = |app: &App, i: usize| *app.world().get::<Transform>(bones[i]).unwrap();
        let (pelvis, arm) = (place(&app, 0), place(&app, 8));
        for _ in 0..5 {
            app.update();
        }
        // The test clip lifts the pelvis by a tenth and turns the right arm.
        let expected = if moves { pelvis.translation.y * 1.1 } else { pelvis.translation.y };
        assert!((place(&app, 0).translation.y - expected).abs() < 2e-3, "{file}");
        assert_eq!(place(&app, 8).rotation.angle_between(arm.rotation) > 0.1, moves, "{file}");
        app.world_mut().despawn(actor);
    }
    let _ = std::fs::remove_dir_all(out);
}

fn gltf_json(file: &Path) -> serde_json::Value {
    let bytes = std::fs::read(file).unwrap();
    let length = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    serde_json::from_slice(&bytes[20..20 + length]).unwrap()
}
