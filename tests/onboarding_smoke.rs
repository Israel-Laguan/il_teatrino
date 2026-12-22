//! Onboarding smoke test using the included midground mannequin GLB.
//! Exercises cut preview isolation, character detection/rigging/respawn, and
//! observable capture readiness + atomic PNG/sample publication.

use bevy::{
    asset::{RenderAssetUsages, io::{AssetSourceBuilder, AssetSourceId, file::FileAssetReader}},
    gltf::GltfPlugin,
    mesh::MeshPlugin,
    prelude::*,
    render::{
        render_resource::{Extent3d, TextureDimension, TextureFormat},
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
    world_serialization::WorldSerializationPlugin,
};
use il_teatrino::{
    ActiveCutState, IlTeatrinoCut, IlTeatrinoPose,
    camera::{self, IlTeatrinoLens},
    canonical::{self, CanonicalHumanoidActor, IlTeatrinoWardrobe, diagnostics, playback},
    capture::{self, CaptureReadiness, PipelineStatus, Still},
    humanoid::{self, IlTeatrinoCharacter, RigBindings},
    stage::{self, IlTeatrinoTrack, preview},
};
use jackdaw_extension::scene::{GltfSource, SceneNodeId};
use std::path::PathBuf;

const MANNEQUIN_REL: &str = "models/canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb";

fn until(app: &mut App, mut pred: impl FnMut(&mut World) -> bool, label: &str) {
    let start = std::time::Instant::now();
    loop {
        app.update();
        if pred(app.world_mut()) {
            return;
        }
        assert!(start.elapsed().as_secs() < 15, "timed out waiting for {label}");
        std::thread::yield_now();
    }
}

#[test]
fn mannequin_onboarding_smoke_cut_character_and_capture() {
    let assets_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/assets");
    assert!(assets_root.join(MANNEQUIN_REL).is_file(), "included mannequin GLB must exist");

    let mut app = App::new();
    let root_for_reader = assets_root.clone();
    app.register_asset_source(AssetSourceId::Default, AssetSourceBuilder::new(move || Box::new(FileAssetReader::new(&root_for_reader))))
        .add_plugins((
            MinimalPlugins,
            AssetPlugin::default(),
            WorldSerializationPlugin,
            MeshPlugin,
            bevy::image::ImagePlugin::default(),
            GltfPlugin::default(),
        ))
        .init_resource::<ActiveCutState>()
        .init_resource::<preview::PreviewLayer>()
        .init_resource::<PipelineStatus>()
        .init_resource::<CaptureReadiness>()
        .init_resource::<stage::GraphCache>()
        .init_resource::<humanoid::Transport>()
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<AnimationClip>>()
        .init_resource::<Assets<bevy::animation::graph::AnimationGraph>>()
        .add_observer(canonical::detect_canonical_actors)
        .add_systems(First, preview::restore)
        .add_systems(
            Update,
            (
                humanoid::index_rigs,
                diagnostics::update,
                stage::stage_tracks,
                stage::pose,
                capture::readback,
            )
                .chain(),
        )
        .add_systems(PostUpdate, preview::apply.before(TransformSystems::Propagate));
    app.finish();
    app.cleanup();

    // 1. Cut workflow: optical lens sampling + isolated PreviewPose bound to SceneNodeId.
    let cut = IlTeatrinoCut {
        name: "CUT-01".into(),
        duration_frames: 48,
        start_eye: Vec3::new(0.0, 1.4, 4.0),
        start_target: Vec3::new(0.0, 1.0, 0.0),
        end_eye: Vec3::new(0.0, 1.4, 2.0),
        end_target: Vec3::new(0.0, 1.0, 0.0),
        ..default()
    };
    let lens = IlTeatrinoLens { start_focal_length_mm: 35.0, end_focal_length_mm: 70.0, ..default() };
    let mid_cam = camera::sample_cut_camera(&cut, Some(&lens), 0.5, None);
    assert!(mid_cam.fov_deg > 10.0 && mid_cam.fov_deg < 60.0);
    app.world_mut().spawn((Name::new("CUT-01"), Transform::from_translation(mid_cam.eye), cut, lens));
    app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some("CUT-01".into());
    app.world_mut().resource_mut::<ActiveCutState>().t = 0.5;

    // 2. Character workflow: spawn included mannequin GLB and detect CanonicalHumanoidActor.
    let server = app.world().resource::<AssetServer>().clone();
    let actor_node_id = SceneNodeId(0x2_0000_0001);
    let authored_pos = Vec3::new(0.0, 0.0, 0.0);
    let actor = app
        .world_mut()
        .spawn((
            Name::new("Mannequin"),
            actor_node_id,
            Transform::from_translation(authored_pos),
            Visibility::Inherited,
            WorldAssetRoot(server.load(format!("{MANNEQUIN_REL}#Scene0"))),
            GltfSource { path: MANNEQUIN_REL.into(), scene_index: 0 },
            IlTeatrinoTrack { cut: "CUT-01".into(), start: Vec3::ZERO, end: Vec3::new(2.0, 0.0, 0.0), ..default() },
            IlTeatrinoCharacter::default(),
            IlTeatrinoPose { bone_overrides: "head=0,20,0;missing_joint=1,2,3".into(), ..default() },
        ))
        .id();

    until(&mut app, |w| w.get::<CanonicalHumanoidActor>(actor).is_some(), "canonical detection");
    assert!(app.world().get::<IlTeatrinoWardrobe>(actor).is_some());

    // Simulate a minimal rigged child set on the actor to check diagnostics & respawn deterministically.
    let player1 = app.world_mut().spawn((AnimationPlayer::default(), ChildOf(actor))).id();
    let skin1 = app.world_mut().spawn((bevy::mesh::skinning::SkinnedMesh { inverse_bindposes: default(), joints: vec![] }, ChildOf(actor))).id();
    let head1 = app.world_mut().spawn((Name::new("head"), Transform::IDENTITY, ChildOf(actor))).id();
    app.world_mut().entity_mut(actor).insert(playback::CanonicalPlayback {
        pose: Some(il_teatrino_core::CanonicalPose { id: "t".into(), label: "T".into(), ..default() }),
        ..default()
    });
    until(&mut app, |w| w.get::<RigBindings>(actor).is_some() && w.get::<diagnostics::FkDiagnostics>(actor).is_some(), "rig and FK diagnostics");

    let diag = app.world().get::<diagnostics::FkDiagnostics>(actor).unwrap();
    assert!(diag.unmapped_pose_joints.contains(&"missing_joint".to_owned()));
    assert!(diag.mapped_core >= 1);
    let builds_before = app.world().get::<RigBindings>(actor).unwrap().cache_builds;

    // PreviewPose isolates authored transform (restored in First before Update).
    assert_eq!(app.world().get::<Transform>(actor).unwrap().translation, Vec3::new(1.0, 0.0, 0.0));
    app.update();
    assert!(app.world().get::<RigBindings>(actor).unwrap().cache_builds >= builds_before);

    // Respawn the child rig entities under the same root and verify automatic rebinding.
    for e in [player1, skin1, head1] {
        app.world_mut().despawn(e);
    }
    let player2 = app.world_mut().spawn((AnimationPlayer::default(), ChildOf(actor))).id();
    let _skin2 = app.world_mut().spawn((bevy::mesh::skinning::SkinnedMesh { inverse_bindposes: default(), joints: vec![] }, ChildOf(actor))).id();
    let _head2 = app.world_mut().spawn((Name::new("head"), Transform::IDENTITY, ChildOf(actor))).id();
    until(&mut app, |w| w.get::<RigBindings>(actor).is_some_and(|r| r.players.contains(&player2)), "respawn rebind");

    // 3. Capture workflow: observable readiness + async BLAKE3 digest of the mannequin GLB + atomic publish.
    let out_png = std::env::temp_dir().join(format!("il-teatrino-smoke-{}.png", std::process::id()));
    let out_sample = out_png.with_extension("png.sample.json");
    let _ = std::fs::remove_file(&out_png);
    let _ = std::fs::remove_file(&out_sample);

    let required_epoch = app.world_mut().resource_mut::<preview::PreviewLayer>().bump_epoch();
    let still_cam = app
        .world_mut()
        .spawn(Still::new(
            "CUT-01".into(),
            0.5,
            required_epoch,
            1,
            out_png.to_string_lossy().into_owned(),
            serde_json::json!({"width": 1, "height": 1, "msaa": "off"}),
        ))
        .id();

    // Must wait while pipeline has not reported yet.
    app.update();
    assert!(!app.world().get::<Still>(still_cam).unwrap().dispatched);
    assert!(!app.world().resource::<CaptureReadiness>().pipeline_reported);

    // Report rendered epoch and wait until async digest completes and Screenshot spawns.
    app.world().resource::<PipelineStatus>().record_report(0, required_epoch);
    until(
        &mut app,
        |w| w.get::<Still>(still_cam).is_some_and(|s| s.dispatched),
        "async digest + capture dispatch",
    );
    let screenshot = app.world_mut().query_filtered::<Entity, With<Screenshot>>().single(app.world()).unwrap();
    let img = Image::new_fill(
        Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
        TextureDimension::D2,
        &[12, 180, 96, 255],
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    app.world_mut().trigger(ScreenshotCaptured { entity: screenshot, image: img });
    app.world_mut().flush();

    assert!(out_png.is_file());
    assert!(out_sample.is_file());
    let sample: serde_json::Value = serde_json::from_slice(&std::fs::read(&out_sample).unwrap()).unwrap();
    let expected_glb_hash = blake3::hash(&std::fs::read(assets_root.join(MANNEQUIN_REL)).unwrap()).to_hex().to_string();
    assert_eq!(sample["digest_status"], "complete");
    assert_eq!(sample["assets"][MANNEQUIN_REL]["blake3"], expected_glb_hash);
    assert_eq!(sample["png"]["blake3"], blake3::hash(&std::fs::read(&out_png).unwrap()).to_hex().to_string());
    assert!(sample["sample_id"].as_str().is_some_and(|s| s.len() == 64));
    assert!(sample["fk"].is_array() && !sample["fk"].as_array().unwrap().is_empty());

    let _ = std::fs::remove_file(&out_png);
    let _ = std::fs::remove_file(&out_sample);
}
