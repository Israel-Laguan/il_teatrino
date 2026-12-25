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
    app.init_resource::<Assets<Mesh>>().add_systems(Update, bind);
    let mesh = Mesh::from(Cuboid::default()).with_morph_target_names(vec!["MouthSmileLeft".into()]);
    let handle = app.world_mut().resource_mut::<Assets<Mesh>>().add(mesh);
    let face = app.world_mut().spawn(MorphWeights::new(vec![0.], Some(handle)).unwrap()).id();
    let original = performance("models//props/./mug.glb").to_string();
    let actor = app.world_mut().spawn((Character { performance: original.clone(), ..default() }, RigBindings { faces: vec![face], ..default() })).id();
    app.update();
    let score = app.world().get::<Score>(actor).unwrap();
    assert_eq!(score.grip.as_ref().unwrap().path, "models/props/mug.glb");
    assert_eq!(score.get("happy", 15.), 0.5);
    assert_eq!(score.speech(6.)[1], 1.);
    assert_eq!(app.world().get::<Character>(actor).unwrap().performance, original);
    app.world_mut().get_mut::<Character>(actor).unwrap().performance = performance("../mug.glb").to_string();
    app.update();
    assert!(app.world().get::<Score>(actor).is_none());
}

#[test]
fn project_grips_round_trip_as_v2() {
    let profile = RigProfile::default();
    let (mut v, _) = read_score(&performance("props/mug.gltf").to_string(), &profile).unwrap();
    assert_eq!(v["version"], 2);
    let (copy, score) = read_score(&v.to_string(), &profile).unwrap();
    assert_eq!(copy, v);
    assert_eq!(score.grip.unwrap().path, "props/mug.gltf");
    v["grip"]["path"] = json!("props//mug.gltf");
    assert!(read_score(&v.to_string(), &profile).is_none());
    for path in ["/bad.glb", "props/../bad.gltf", "user://bad.glb", "prop.glb#Scene1"] {
        assert!(read_score(&performance(path).to_string(), &profile).is_none());
    }
    assert!(read_score(r#"{"version":4}"#, &profile).is_none());
    assert_eq!(read_score(r#"{"version":1}"#, &profile).unwrap().0, json!({"version":1}));
}

#[test]
fn invalid_copy_does_not_overwrite_destination() {
    let mut world = World::new();
    world.spawn((Name::new("source"), Character { performance: performance("../bad.glb").to_string(), ..default() }));
    let original = json!({"version":1,"tracks":{"happy":[[0,1]]}}).to_string();
    let target = world.spawn((Name::new("target"), IlTeatrinoPose::default(), Character { performance: original.clone(), ..default() })).id();
    let mut params = OperatorParameters::default();
    params.insert("source".into(), "source".into());
    params.insert("entity".into(), "target".into());
    assert!(matches!(copy_acting(In(params), &mut world), OperatorResult::Cancelled));
    assert_eq!(world.get::<Character>(target).unwrap().performance, original);
}

#[test]
fn custom_fingers_and_channels_use_the_actors_profile() {
    let profile = RigProfile::from_tag(&json!({"rig":{
        "fingers":{"little.R":["joint-a","joint-b","joint-c"]},
        "aliases":{"native_open":"JawOpen"}
    }}))
    .unwrap();
    let score = json!({"tracks":{"joint-c":[[0,-0.3]],"native_open":[[0,0.5]]}});
    assert!(compile(&score, &RigProfile::default()).is_none());
    assert!(compile(&json!({"tracks":{"native_open":[[0,1]],"JawOpen":[[0,0]]}}), &profile).is_none());
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>().add_systems(Update, bind);
    let tip = app.world_mut().spawn(Transform::default()).id();
    let mut bindings = RigBindings::default();
    bindings.bones.insert("joint-c".into(), tip);
    let actor = app.world_mut().spawn((Character { performance: score.to_string(), ..default() }, bindings, profile)).id();
    app.update();
    let bound = app.world().get::<Score>(actor).unwrap();
    assert_eq!(bound.get("JawOpen", 0.), 0.5);
    assert_eq!(bound.get("joint-c", 0.), -0.3);
    assert_eq!(bound.bones[0].3, Bone::Finger { left: false, digit: 4, segment: 2 });
}

#[test]
fn missing_channels_are_named_per_control() {
    let profile = RigProfile::from_tag(&json!({"rig":{
        "eyes":["eye.a","eye.b"], "mouth_bones":["jaw"], "fingers":{"index.R":["i0","i1","i2"]},
        "aliases":{"AK_44_MouthSmileLeft":"MouthSmileLeft","AK_25_JawOpen":"JawOpen"}
    }}))
    .unwrap();
    let morphs = ["AK_44_MouthSmileLeft", "AK_25_JawOpen", "EyeBlinkLeft"].map(String::from);
    let mut rig = RigBindings::default();
    rig.bones.insert("i0".into(), Entity::PLACEHOLDER);
    rig.bones.insert("jaw".into(), Entity::PLACEHOLDER);
    let mut c = Character { face: "jawopen=1;AK_44_MouthSmileLeft=1;Wink=1".into(), blink: true, performance: String::new(), ..default() };
    assert_eq!(channels::missing(&c, &profile, &rig, &morphs), ["Wink: Wink", "blink: EyeBlinkRight"]);
    c.face.clear();
    c.blink = false;
    c.performance = json!({"version":1,"gaze":"camera",
        "tracks":{"JawOpen":[[0,1]],"broad_smile":[[0,1]],"fistR":[[0,1]],"fistL":[[0,1]],"gripR":[[0,1]],"i2":[[0,1]],"jaw":[[0,1]],"Dimple":[[0,1]]},
        "visemes":[{"startSec":0,"endSec":1,"viseme":"PP","weight":1}]})
    .to_string();
    let found = channels::missing(&c, &profile, &rig, &morphs);
    assert_eq!(found[..7], ["viseme: PP", "Dimple: Dimple", "broad_smile: CheekSquint", "fistL: finger joints", "gripR: grip target", "i2: joint", "jaw: jaw"]);
    assert!(found[7].starts_with("gaze target: EyeLookUpLeft") && found[8] == "gaze target: head or eye joints");
    c.performance = "{".into();
    assert_eq!(channels::missing(&c, &profile, &rig, &morphs), ["performance: invalid document"]);
}

#[test]
fn face_playback_depends_only_on_the_sampled_time() {
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>().init_resource::<ActiveCutState>();
    app.add_systems(Update, (bind, detail::expressions, apply).chain());
    let names = ["raw_blink", "EyeLookOutLeft", "EyeLookUpLeft", "JawOpen", "MouthSmileLeft", "PP"].map(String::from).to_vec();
    let mesh = Mesh::from(Cuboid::default()).with_morph_target_names(names);
    let handle = app.world_mut().resource_mut::<Assets<Mesh>>().add(mesh);
    let face = app.world_mut().spawn(MorphWeights::new(vec![0.; 6], Some(handle)).unwrap()).id();
    app.world_mut().spawn(IlTeatrinoCut { name: "c".into(), duration_frames: 241, ..default() });
    app.world_mut().spawn((
        Character {
            face: "MouthSmileLeft=0.2".into(),
            blink: true,
            gaze_x: 0.4,
            gaze_y: 0.3,
            performance: json!({"version":1,"tracks":{"JawOpen":[[0,0],[240,1]],"autoBlink":[[0,1]],"gazeX":[[0,-0.2],[240,0.3]]},
                "visemes":[{"startSec":2,"endSec":3,"viseme":"PP","weight":1}]})
            .to_string(),
            ..default()
        },
        IlTeatrinoTrack { cut: "c".into(), end_sec: 8., ..default() },
        RigBindings { faces: vec![face], ..default() },
        RigProfile::from_tag(&json!({"rig":{"aliases":{"raw_blink":"EyeBlinkLeft"}}})).unwrap(),
    ));
    let mut at = |frame: usize| {
        *app.world_mut().resource_mut::<ActiveCutState>() = ActiveCutState { cut_name: Some("c".into()), t: frame as f32 / 240. };
        app.update();
        app.world().get::<MorphWeights>(face).unwrap().weights().to_vec()
    };
    let forward: Vec<_> = (0..241).step_by(3).map(&mut at).collect();
    let mut backward: Vec<_> = (0..241).step_by(3).rev().map(&mut at).collect();
    backward.reverse();
    assert_eq!(forward, backward);
    assert!(forward.iter().any(|w| w[0] > 0.5) && forward.iter().any(|w| w[0] == 0.), "the aliased eyelid blinks");
    assert!(forward.iter().all(|w| w[2] > 0.29));
}

#[test]
fn documented_grips_are_valid() {
    let guide = include_str!("../../docs/SILENT_ACTING.md");
    let blocks: Vec<_> = guide.split("```json\n").skip(1).map(|b| b.split("```").next().unwrap()).collect();
    let profile = RigProfile::default();
    assert_eq!(blocks.iter().filter(|b| b.contains("\"grip\"")).inspect(|b| assert!(read_score(b, &profile).is_some(), "{b}")).count(), 2);
    let shapes = blocks.iter().find(|b| b.starts_with("\"shapes\"")).unwrap();
    let grip = format!(r#"{{"path":"props/test.glb","L":[0,0,0],"position":[0,1,0],{shapes}}}"#);
    hands::grip::parse(&serde_json::from_str(&grip).unwrap()).unwrap();
}

#[test]
fn holds_need_version_3_and_replace_the_grip_tracks() {
    let profile = RigProfile::default();
    let read = |version: u32, grip: Value, tracks: Value| {
        let mut g = json!({"path":"props/test.glb","half":[0.015,0.015,0.2],"L":[0,0,0],"position":[0,1,0]});
        g.as_object_mut().unwrap().extend(grip.as_object().unwrap().clone());
        read_score(&json!({"version":version,"grip":g,"tracks":tracks}).to_string(), &profile).map(|(_, s)| s)
    };
    let holds = json!({"holds":[{"hand":"L","start":20,"strength":0.5}]});
    assert!(read(2, holds.clone(), json!({})).is_none());
    assert!(read(3, holds.clone(), json!({"gripL":[[0,1]]})).is_none());
    let s = read(3, holds, json!({"closeL":[[0,0.5]]})).unwrap();
    assert_eq!((s.grip_phase(0, 30.).reach, s.grip_phase(0, 30.).close, s.grip_phase(1, 30.)), (1., 0.25, Phase::default()));
    // A hold can start in the frame in which the last one has moved away.
    let s = read(3, json!({"holds":[{"hand":"L","end":20},{"hand":"L","start":30,"approach":0}]}), json!({})).unwrap();
    assert_eq!([25., 30.].map(|f| s.grip_phase(0, f).close), [0., 1.]);
    // A track moves everything at once, unless the digits have their own.
    let s = read(2, json!({}), json!({"gripL":[[0,0.6]]})).unwrap();
    assert_eq!(s.grip_phase(0, 0.), Phase::even(0.6, 0.6));
    let s = read(2, json!({}), json!({"gripL":[[0,1]],"closeL":[[0,0.2]]})).unwrap();
    assert_eq!(s.grip_phase(0, 0.), Phase::even(1., 0.2));
}
