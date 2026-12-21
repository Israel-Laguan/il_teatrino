use super::*;

fn performance(path: &str) -> Value {
    json!({
        "version": 1,
        "tracks":{"happy":[[0,0],[30,1]]},
        "visemes":[{"startSec":0.1,"endSec":0.4,"viseme":"PP","weight":1}],
        "grip":{"path":path,"R":[0,0,0],"half":[0.1,0.1,0.1],"position":[0,1,0]}
    })
}

#[test]
fn legacy_grip_binds_without_losing_expression_or_speech() {
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>()
        .add_systems(Update, bind);
    let mesh = Mesh::from(Cuboid::default()).with_morph_target_names(vec!["MouthSmileLeft".into()]);
    let handle = app.world_mut().resource_mut::<Assets<Mesh>>().add(mesh);
    let face = app
        .world_mut()
        .spawn(MorphWeights::new(vec![0.], Some(handle)).unwrap())
        .id();
    let original = performance("models//props/./mug.glb").to_string();
    let actor = app
        .world_mut()
        .spawn((
            Character {
                performance: original.clone(),
                ..default()
            },
            RigBindings {
                faces: vec![face],
                ..default()
            },
        ))
        .id();
    app.update();
    let score = app.world().get::<Score>(actor).unwrap();
    assert_eq!(score.grip.as_ref().unwrap().path, "models/props/mug.glb");
    assert_eq!(score.get("happy", 15.), 0.5);
    assert_eq!(score.speech(6.)[1], 1.);
    assert_eq!(
        app.world().get::<Character>(actor).unwrap().performance,
        original
    );
    app.world_mut()
        .get_mut::<Character>(actor)
        .unwrap()
        .performance = performance("../mug.glb").to_string();
    app.update();
    assert!(app.world().get::<Score>(actor).is_none());
}

#[test]
fn project_grips_round_trip_as_v2() {
    let (mut v, _) = read_score(&performance("props/mug.gltf").to_string()).unwrap();
    assert_eq!(v["version"], 2);
    let (copy, score) = read_score(&v.to_string()).unwrap();
    assert_eq!(copy, v);
    assert_eq!(score.grip.unwrap().path, "props/mug.gltf");
    v["grip"]["path"] = json!("props//mug.gltf");
    assert!(read_score(&v.to_string()).is_none());
    for path in [
        "/bad.glb",
        "props/../bad.gltf",
        "user://bad.glb",
        "prop.glb#Scene1",
    ] {
        assert!(read_score(&performance(path).to_string()).is_none());
    }
    assert!(read_score(r#"{"version":3}"#).is_none());
    assert_eq!(
        read_score(r#"{"version":1}"#).unwrap().0,
        json!({"version":1})
    );
}

#[test]
fn invalid_copy_does_not_overwrite_destination() {
    let mut world = World::new();
    world.spawn((
        Name::new("source"),
        Character {
            performance: performance("../bad.glb").to_string(),
            ..default()
        },
    ));
    let original = json!({"version":1,"tracks":{"happy":[[0,1]]}}).to_string();
    let target = world
        .spawn((
            Name::new("target"),
            IlTeatrinoPose::default(),
            Character {
                performance: original.clone(),
                ..default()
            },
        ))
        .id();
    let mut params = OperatorParameters::default();
    params.insert("source".into(), "source".into());
    params.insert("entity".into(), "target".into());
    assert!(matches!(
        copy_acting(In(params), &mut world),
        OperatorResult::Cancelled
    ));
    assert_eq!(
        world.get::<Character>(target).unwrap().performance,
        original
    );
}
