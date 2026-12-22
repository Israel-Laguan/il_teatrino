use bevy::{gltf::GltfMaterialName, prelude::*};
use il_teatrino::{
    ActiveCutState,
    material_slots::{self, MaterialSlots},
    stage::{
        IlTeatrinoTrack,
        core_eval::{CoreFrameState, CorePlacementBinding},
    },
};
use std::collections::BTreeMap;

fn app() -> App {
    let mut app = App::new();
    app.add_plugins((bevy::app::TaskPoolPlugin::default(), AssetPlugin::default(), ImagePlugin::default()))
        .init_resource::<ActiveCutState>()
        .init_resource::<CoreFrameState>()
        .init_asset::<StandardMaterial>()
        .add_systems(Update, material_slots::apply);
    app
}

fn handle(app: &App, e: Entity) -> Handle<StandardMaterial> {
    app.world().get::<MeshMaterial3d<StandardMaterial>>(e).unwrap().0.clone()
}

fn material(app: &App, e: Entity) -> &StandardMaterial {
    app.world().resource::<Assets<StandardMaterial>>().get(&handle(app, e)).unwrap()
}

#[test]
fn shared_slots_restore_source_on_undo_cut_switch_respawn_and_lod_change() {
    let mut app = app();
    let source = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
        base_color_texture: Some(Handle::default()),
        metallic: 0.7,
        normal_map_texture: Some(Handle::default()),
        ..default()
    });
    let edits = MaterialSlots {
        slots: BTreeMap::from([("Brass".into(), "#00ff00".into())]),
        cuts: BTreeMap::from([("night".into(), BTreeMap::from([("Brass".into(), "textures/patina.png".into())]))]),
    };
    let root = app.world_mut().spawn(edits.clone()).id();
    let spawn = |world: &mut World| world.spawn((ChildOf(root), GltfMaterialName("Brass".into()), MeshMaterial3d(source.clone()))).id();
    let first = spawn(app.world_mut());
    let other = app.world_mut().spawn((GltfMaterialName("Brass".into()), MeshMaterial3d(source.clone()))).id();
    app.update();
    let clone = handle(&app, first);
    assert_ne!(clone, source);
    assert_eq!(handle(&app, other), source);
    assert_eq!(material(&app, first).base_color, Color::srgb(0., 1., 0.));
    assert!(material(&app, first).base_color_texture.is_none());
    assert!(material(&app, other).base_color_texture.is_some());
    app.update();
    assert_eq!(handle(&app, first), clone);
    app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some("night".into());
    app.update();
    let edited = material(&app, first);
    assert_eq!(edited.base_color, Color::WHITE);
    assert_eq!(edited.base_color_texture.as_ref().unwrap().path().unwrap().to_string(), "textures/patina.png");
    assert!(edited.normal_map_texture.is_some());
    assert_eq!(edited.metallic, 0.7);
    app.world_mut().despawn(first);
    let next = spawn(app.world_mut());
    app.update();
    assert_ne!(handle(&app, next), source);
    app.world_mut().entity_mut(root).remove::<MaterialSlots>();
    app.update();
    assert_eq!(handle(&app, next), source);
    app.world_mut().entity_mut(root).insert(edits);
    app.world_mut().resource_mut::<ActiveCutState>().cut_name = None;
    app.update();
    assert_eq!(material(&app, next).base_color, Color::srgb(0., 1., 0.));
    let lod = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
    app.world_mut().entity_mut(next).insert(MeshMaterial3d(lod.clone()));
    app.update();
    assert_ne!(handle(&app, next), lod);
    app.world_mut().entity_mut(root).remove::<MaterialSlots>();
    app.update();
    assert_eq!(handle(&app, next), lod);
}

#[test]
fn core_props_and_textured_legacy_clothing_share_a_source_safely() {
    let mut app = app();
    let source = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { base_color_texture: Some(Handle::default()), ..default() });
    let mut scene: il_teatrino_core::SceneDoc = serde_json::from_str(r#"{"schemaVersion":1,"id":"shot","name":"shot"}"#).unwrap();
    let mut p: il_teatrino_core::Placement =
        serde_json::from_str(r#"{"id":"train","assetId":"train","transform":{"pos":[0,0,0],"rot":[0,0,0],"scale":[1,1,1]}}"#).unwrap();
    p.material_overrides.insert("window".into(), "#ff0000".into());
    scene.placements.insert(p.id.clone(), p);
    let mut state = il_teatrino_core::AppState { active_scene_id: Some(scene.id.clone()), ..default() };
    state.scenes.insert(scene.id.clone(), scene);
    app.world_mut().resource_mut::<CoreFrameState>().state = Some(state);
    app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some("shot".into());
    let prop =
        app.world_mut().spawn((CorePlacementBinding { placement_id: "train".into() }, GltfMaterialName("window".into()), MeshMaterial3d(source.clone()))).id();
    let shirt = app
        .world_mut()
        .spawn((
            IlTeatrinoTrack { cut: "shot".into(), clothing: "#00ff00".into(), ..default() },
            GltfMaterialName("clothing".into()),
            MeshMaterial3d(source.clone()),
        ))
        .id();
    app.update();
    assert_eq!(material(&app, prop).base_color, Color::srgb(1., 0., 0.));
    assert_eq!(handle(&app, shirt), source);
    app.world_mut().resource_mut::<CoreFrameState>().state = None;
    app.update();
    assert_eq!(handle(&app, prop), source);
}

#[test]
fn placement_overrides_nested_wardrobe_and_tracks_reloaded_source() {
    let mut app = app();
    let source = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
    let placement = app.world_mut().spawn(MaterialSlots { slots: BTreeMap::from([("skin".into(), "#00ff00".into())]), ..default() }).id();
    let actor = app.world_mut().spawn((ChildOf(placement), il_teatrino::canonical::IlTeatrinoWardrobe { skin_color: "#ff0000".into(), ..default() })).id();
    let mesh = app.world_mut().spawn((ChildOf(actor), GltfMaterialName("skin".into()), MeshMaterial3d(source.clone()))).id();
    app.update();
    assert_eq!(material(&app, mesh).base_color, Color::srgb(0., 1., 0.));
    app.world_mut().resource_mut::<Assets<StandardMaterial>>().get_mut(&source).unwrap().metallic = 0.8;
    // Bevy publishes asset changes in PostUpdate. The next Update consumes them.
    app.update();
    app.update();
    assert_eq!(material(&app, mesh).metallic, 0.8);
    assert_eq!(material(&app, mesh).base_color, Color::srgb(0., 1., 0.));
    app.world_mut().entity_mut(placement).remove::<MaterialSlots>();
    app.update();
    assert_eq!(material(&app, mesh).base_color, Color::srgb(1., 0., 0.));
}
