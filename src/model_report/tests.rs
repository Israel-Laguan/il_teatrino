use super::*;
use bevy::{
    asset::io::{AssetSourceBuilder, AssetSourceId, file::FileAssetReader},
    gltf::GltfPlugin,
    mesh::MeshPlugin,
    world_serialization::WorldSerializationPlugin,
};
use std::path::{Path, PathBuf};

const MANNEQUIN: &str = "canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb";

fn shipped() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/assets/models")
}

fn editor(assets: PathBuf) -> App {
    let mut app = App::new();
    app.register_asset_source(AssetSourceId::Default, AssetSourceBuilder::new(move || Box::new(FileAssetReader::new(&assets))))
        .add_plugins((MinimalPlugins, AssetPlugin::default(), WorldSerializationPlugin, MeshPlugin, bevy::image::ImagePlugin::default(), GltfPlugin::default()))
        .init_resource::<Assets<StandardMaterial>>()
        .init_resource::<Assets<AnimationClip>>()
        .init_resource::<Assets<bevy::animation::graph::AnimationGraph>>()
        .init_resource::<Inspected>()
        .add_observer(canonical::detect_canonical_actors)
        .add_systems(Update, (humanoid::index_rigs, hands::measure, refresh).chain());
    app.finish();
    app.cleanup();
    app.world_mut().spawn((Text::new(""), ModelReportText));
    app
}

fn spawn(app: &mut App, name: &str, path: &str) -> Entity {
    let scene = app.world().resource::<AssetServer>().load(format!("{path}#Scene0"));
    app.world_mut().spawn((Name::new(name.to_owned()), Selected, WorldAssetRoot(scene))).id()
}

fn panel_until(app: &mut App, ready: impl Fn(&str) -> bool) -> String {
    let start = std::time::Instant::now();
    loop {
        app.update();
        let text = app.world_mut().query_filtered::<&Text, With<ModelReportText>>().single(app.world()).unwrap().0.clone();
        if ready(&text) {
            return text;
        }
        assert!(start.elapsed().as_secs() < 15, "the panel shows {text:?}");
        std::thread::yield_now();
    }
}

fn call(app: &mut App, op: fn(In<OperatorParameters>, &mut World) -> OperatorResult, entity: &str, out: &Path) -> Option<Value> {
    let _ = std::fs::remove_file(out);
    let mut params = OperatorParameters::default();
    params.insert("entity".into(), entity.to_owned().into());
    params.insert("path".into(), out.to_str().unwrap().to_owned().into());
    let result = op(In(params), app.world_mut());
    let written = std::fs::read(out).ok().map(|bytes| serde_json::from_slice(&bytes).unwrap());
    assert_eq!(result.is_finished(), written.is_some());
    written
}

#[test]
fn panel_and_operators_share_the_library_report() {
    let mut app = editor(shipped());
    let root = spawn(&mut app, "Mannequin", MANNEQUIN);
    app.world_mut().entity_mut(root).insert(humanoid::IlTeatrinoCharacter::default());
    // The mannequin has no clip, so Bevy creates no player and the editor binds no rig.
    panel_until(&mut app, |t| t.contains("Verified") && t.contains("Loaded: no rig bindings"));
    app.world_mut().spawn((AnimationPlayer::default(), ChildOf(root)));
    let text = panel_until(&mut app, |t| t.contains("Loaded: 17 of 17 controls"));
    assert!(text.starts_with(&format!("Model {MANNEQUIN}: canonical_humanoid\nVerified: ")) && text.contains("posing"), "{text}");

    let expected = inspect(&std::fs::read(shipped().join(MANNEQUIN)).unwrap(), &|_| None).unwrap();
    let out = std::env::temp_dir().join(format!("il-teatrino-report-{}.json", std::process::id()));
    let data = call(&mut app, inspect_model, "Mannequin", &out).unwrap();
    assert_eq!(data["report"], serde_json::to_value(&expected).unwrap());
    assert_eq!((&data["model"], &data["loaded"]["bound_controls"]), (&json!(MANNEQUIN), &json!(17)));
    // It has no finger joints.
    assert_eq!((&data["loaded"]["hands"]["L"]["measured"], &data["loaded"]["hands"]["L"]["digits"]), (&json!(false), &json!({})));
    let data = call(&mut app, model_capabilities, "Mannequin", &out).unwrap();
    assert_eq!(data["capabilities"], serde_json::to_value(&expected.capabilities).unwrap());
    assert_eq!(call(&mut app, validate_model, "Mannequin", &out).unwrap()["passed"], true);
    assert!(call(&mut app, validate_model, "Nobody", &out).is_none());
    // Without a name the selection decides, even when there is only one model.
    let mut params = OperatorParameters::default();
    params.insert("path".into(), out.to_str().unwrap().to_owned().into());
    assert!(validate_model(In(params.clone()), app.world_mut()).is_finished());
    app.world_mut().entity_mut(root).remove::<Selected>();
    assert!(!validate_model(In(params), app.world_mut()).is_finished());
    app.world_mut().entity_mut(root).insert(Selected);
    assert!(call(&mut app, validate_model, "Mannequin", &out.with_extension("txt")).is_none());

    // A joint that disappears from the scene fails validation although the file is fine.
    app.world_mut().get_mut::<RigBindings>(root).unwrap().bones.remove("head");
    let data = call(&mut app, validate_model, "Mannequin", &out).unwrap();
    assert_eq!((&data["passed"], &data["loaded"]["missing_controls"]), (&json!(false), &json!(["head"])));
    let _ = std::fs::remove_file(out);
}

#[test]
fn untagged_and_missing_models_are_explained() {
    let assets = std::env::temp_dir().join(format!("il-teatrino-untagged-{}", std::process::id()));
    std::fs::create_dir_all(&assets).unwrap();
    let doc = json!({"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"name":"crate"}]});
    std::fs::write(assets.join("plain.gltf"), doc.to_string()).unwrap();
    let mut app = editor(assets.clone());
    let plain = spawn(&mut app, "Plain", "plain.gltf");
    let text = panel_until(&mut app, |t| t.contains("Loaded: no rig bindings"));
    assert!(text.starts_with("Model plain.gltf: no Il Teatrino tag"), "{text}");
    let out = assets.join("report.json");
    assert_eq!(call(&mut app, validate_model, "Plain", &out).unwrap()["passed"], false);

    // Replacing the model replaces the report, and clearing the selection clears it.
    let missing = app.world().resource::<AssetServer>().load("missing.glb#Scene0");
    app.world_mut().entity_mut(plain).insert(WorldAssetRoot(missing));
    panel_until(&mut app, |t| t == "Model missing.glb: the file cannot be read");
    assert!(call(&mut app, inspect_model, "Plain", &out).is_none());
    app.world_mut().entity_mut(plain).remove::<Selected>();
    panel_until(&mut app, str::is_empty);
    let _ = std::fs::remove_dir_all(assets);
}
