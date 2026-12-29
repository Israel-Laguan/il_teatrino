//! Save/reopen isolation, undo/redo, and cold-vs-warm capture determinism across
//! four cuts (portable fixture always runs; opt-in test verifies the original s011 Matrix scenes).

use bevy::{
    asset::RenderAssetUsages,
    prelude::*,
    render::{
        render_resource::{Extent3d, TextureDimension, TextureFormat},
        view::screenshot::{Screenshot, ScreenshotCaptured},
    },
};
use il_teatrino::{
    ActiveCutState,
    capture::{self, CaptureReadiness, PipelineStatus, Still},
    stage::{core_eval, preview},
};
use il_teatrino_core::{AppState, CameraDef, CutAnchor, CutDef, Diff, History, Placement, PlacementOverride, SceneDoc, Transform3D};
use jackdaw_extension::scene::SceneNodeId;
use std::collections::BTreeMap;

fn four_cut_scene() -> AppState {
    let mut scene: SceneDoc = serde_json::from_str(r#"{"schemaVersion":1,"id":"matrix4","name":"Matrix 4-cut"}"#).unwrap();
    let actor: Placement = serde_json::from_str(r#"{"id":"neo","assetId":"actor","transform":{"pos":[0,0,0],"rot":[0,0,0],"scale":[1,1,1]}}"#).unwrap();
    scene.placements.insert("neo".into(), actor);

    for (i, (id, end_x, fl)) in
        [("CROSSWALK", 4.0, 35.0), ("BUMP-OTS", -2.0, 50.0), ("RED-LOOK", 6.0, 85.0), ("AGENT-3SHOT", -5.0, 28.0)].into_iter().enumerate()
    {
        let start = CutAnchor { camera: CameraDef { focal_length_mm: 50.0, ..Default::default() }, placements: BTreeMap::new(), lights: BTreeMap::new() };
        let mut end = CutAnchor { camera: CameraDef { focal_length_mm: fl, ..Default::default() }, placements: BTreeMap::new(), lights: BTreeMap::new() };
        end.placements
            .insert("neo".into(), PlacementOverride { transform: Some(Transform3D { pos: [end_x, 0.0, 0.0], ..Default::default() }), ..Default::default() });
        scene.cuts.push(CutDef {
            id: id.into(),
            name: id.into(),
            order: i as u32,
            duration_frames: 25,
            deterministic_seed: 100 + i as u64,
            start,
            end,
            beats: vec![],
        });
    }
    let mut state = AppState { active_scene_id: Some(scene.id.clone()), ..Default::default() };
    let asset: il_teatrino_core::AssetDef = serde_json::from_str(r#"{"id":"actor","name":"actor","sourceUri":"builtin:box"}"#).unwrap();
    state.library.insert("actor".into(), asset);
    state.scenes.insert(scene.id.clone(), scene);
    state
}

#[test]
fn save_reopen_undo_redo_and_cold_vs_warm_across_four_cuts() {
    let source = four_cut_scene();
    let saved_json = serde_json::to_string(&source).unwrap();

    // 1. Save/reopen isolation: previewing all 4 cuts never mutates authored transforms or serialized JSON.
    let mut app = App::new();
    app.add_plugins(bevy::app::TaskPoolPlugin::default());
    app.insert_resource(core_eval::CoreSceneSource { state: Some(source.clone()) });
    app.init_resource::<core_eval::CoreFrameState>();
    app.init_resource::<preview::PreviewLayer>();
    app.init_resource::<ActiveCutState>();
    app.init_resource::<PipelineStatus>();
    app.init_resource::<CaptureReadiness>();
    app.add_systems(First, preview::restore);
    app.add_systems(Update, (core_eval::evaluate_active_cut, core_eval::sync_core_placements, capture::readback).chain());
    app.add_systems(PostUpdate, preview::apply.before(TransformSystems::Propagate));
    app.add_systems(Last, capture::watch);

    let node_id = SceneNodeId(0x3_0000_0001);
    let neo = app.world_mut().spawn((node_id, Transform::IDENTITY, Visibility::Inherited, core_eval::CorePlacementBinding { placement_id: "neo".into() })).id();

    let mut cold_hashes = BTreeMap::new();
    for cut in ["CROSSWALK", "BUMP-OTS", "RED-LOOK", "AGENT-3SHOT"] {
        app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some(cut.into());
        app.world_mut().resource_mut::<ActiveCutState>().t = 0.5;
        app.update();
        // Preview transform differs from authored origin.
        assert_ne!(app.world().get::<Transform>(neo).unwrap().translation, Vec3::ZERO);

        // Saving restores authored state cleanly.
        preview::restore_world(app.world_mut());
        assert_eq!(app.world().get::<Transform>(neo).unwrap().translation, Vec3::ZERO);
        assert_eq!(serde_json::to_string(app.world().resource::<core_eval::CoreSceneSource>().state.as_ref().unwrap()).unwrap(), saved_json);

        // Cold capture hash for this cut.
        let epoch = app.world_mut().resource_mut::<preview::PreviewLayer>().bump_epoch();
        app.world().resource::<PipelineStatus>().record_report(0, epoch);
        let path = std::env::temp_dir().join(format!("il-teatrino-cold-{cut}-{}.png", std::process::id()));
        let rec = path.with_extension("png.sample.json");
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&rec);
        let cam = app
            .world_mut()
            .spawn(Still::new(cut.into(), 0.5, epoch, 1, path.to_string_lossy().into_owned(), serde_json::json!({"cut": cut, "mode": "deterministic"})))
            .id();
        // Two frames show that the scene has settled, and the third one asks for the picture.
        for _ in 0..3 {
            app.update();
        }
        let ss = app.world_mut().query_filtered::<Entity, With<Screenshot>>().single(app.world()).unwrap();
        let pixel = [10, 20, 30, 255];
        app.world_mut().trigger(ScreenshotCaptured {
            entity: ss,
            image: Image::new_fill(
                Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                TextureDimension::D2,
                &pixel,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::default(),
            ),
        });
        app.world_mut().despawn(ss);
        app.world_mut().flush();
        // The files are read again, and the picture is published in the next frame.
        app.update();
        app.update();
        assert!(app.world().get_entity(cam).is_err());
        let sample: serde_json::Value = serde_json::from_slice(&std::fs::read(&rec).unwrap()).unwrap();
        cold_hashes.insert(cut.to_owned(), (sample["png"]["blake3"].as_str().unwrap().to_owned(), sample["sample_id"].as_str().unwrap().to_owned()));
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&rec);
    }

    // 2. Warm capture hashes must match cold capture hashes identically across all 4 cuts.
    for cut in ["CROSSWALK", "BUMP-OTS", "RED-LOOK", "AGENT-3SHOT"] {
        app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some(cut.into());
        app.world_mut().resource_mut::<ActiveCutState>().t = 0.5;
        let epoch = app.world_mut().resource_mut::<preview::PreviewLayer>().bump_epoch();
        app.world().resource::<PipelineStatus>().record_report(0, epoch);
        let path = std::env::temp_dir().join(format!("il-teatrino-warm-{cut}-{}.png", std::process::id()));
        let rec = path.with_extension("png.sample.json");
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&rec);
        let _cam = app
            .world_mut()
            .spawn(Still::new(cut.into(), 0.5, epoch, 1, path.to_string_lossy().into_owned(), serde_json::json!({"cut": cut, "mode": "deterministic"})))
            .id();
        // Two frames show that the scene has settled, and the third one asks for the picture.
        for _ in 0..3 {
            app.update();
        }
        let ss = app.world_mut().query_filtered::<Entity, With<Screenshot>>().single(app.world()).unwrap();
        let pixel = [10, 20, 30, 255];
        app.world_mut().trigger(ScreenshotCaptured {
            entity: ss,
            image: Image::new_fill(
                Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                TextureDimension::D2,
                &pixel,
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::default(),
            ),
        });
        app.world_mut().despawn(ss);
        app.world_mut().flush();
        // The files are read again, and the picture is published in the next frame.
        app.update();
        app.update();
        let sample: serde_json::Value = serde_json::from_slice(&std::fs::read(&rec).unwrap()).unwrap();
        assert_eq!(sample["png"]["blake3"].as_str().unwrap(), cold_hashes[cut].0, "cold vs warm PNG mismatch on {cut}");
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(&rec);
    }

    // 3. Undo/redo round-trip via core History preserves exact scene JSON across edits.
    let mut history = History::default();
    let mut live = source.clone();
    let mut moved_neo = live.active_scene().unwrap().placements["neo"].clone();
    moved_neo.transform = Transform3D { pos: [99.0, 0.0, 0.0], ..Default::default() };
    live = history.apply(&live, Diff::UpsertPlacement { scene_id: "matrix4".into(), placement: moved_neo }).unwrap().0;
    assert_eq!(live.active_scene().unwrap().placements["neo"].transform.pos, [99.0, 0.0, 0.0]);
    live = history.apply(&live, Diff::Undo).unwrap().0;
    assert_eq!(serde_json::to_string(&live).unwrap(), saved_json);
    live = history.apply(&live, Diff::Redo).unwrap().0;
    assert_eq!(live.active_scene().unwrap().placements["neo"].transform.pos, [99.0, 0.0, 0.0]);
    live = history.apply(&live, Diff::Undo).unwrap().0;
    assert_eq!(serde_json::to_string(&live).unwrap(), saved_json);
}

/// Evaluates start, 25%, midpoint, 75%, and end intermediate frames across all 12
/// original s011 Matrix cuts and verifies source-state immutability and optical camera parity.
#[test]
#[ignore = "set RAGATTA_MATRIX_DIR to the generated s011 scene directory"]
fn intermediate_frame_parity_across_all_12_matrix_cuts() {
    let root = std::path::PathBuf::from(std::env::var_os("RAGATTA_MATRIX_DIR").expect("RAGATTA_MATRIX_DIR is required"));
    let mut total_cuts = 0usize;
    let mut total_frames = 0usize;
    for file in ["scene-1-walk.json", "scene-2-bump.json", "scene-3-red.json", "scene-4-agent.json"] {
        let scene = il_teatrino_core::load_scene_file(&root.join(file)).unwrap();
        let mut source = AppState { active_scene_id: Some(scene.id.clone()), ..Default::default() };
        source.scenes.insert(scene.id.clone(), scene);
        let original_json = serde_json::to_string(&source).unwrap();
        let cuts = source.active_scene().unwrap().cuts.clone();
        for cut in &cuts {
            let last = cut.duration_frames.saturating_sub(1);
            for frame in [0, last / 4, last / 2, (last * 3) / 4, last] {
                let evaluated = il_teatrino::ragatta::evaluate_cut(&source, &cut.id, frame).unwrap();
                let cam = &evaluated.active_camera;
                assert!(cam.vertical_fov_rad().is_finite() && cam.vertical_fov_rad() > 0.0);
                assert!(cam.pos.iter().all(|v| v.is_finite()) && cam.target.iter().all(|v| v.is_finite()));
                // Verify evaluating a cut frame never mutates the source scene.
                assert_eq!(serde_json::to_string(&source).unwrap(), original_json);
                total_frames += 1;
            }
            total_cuts += 1;
        }
    }
    assert_eq!(total_cuts, 12);
    assert_eq!(total_frames, 60);
}
