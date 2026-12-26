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
    cuts::resolve_in(&mut app, PreUpdate);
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
    assert!(compile(&score, &RigProfile::default()).is_err());
    assert!(compile(&json!({"tracks":{"native_open":[[0,1]],"JawOpen":[[0,0]]}}), &profile).is_err());
    let mut app = App::new();
    cuts::resolve_in(&mut app, PreUpdate);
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
    // One shape turns both eyes for gaze, but not for a track of one eye.
    let eyes = RigProfile::from_tag(&json!({"rig":{"aliases":{"a":"EyeLookLeft","b":"EyeLookRight","c":"EyeLookUp","d":"EyeLookDown"}}})).unwrap();
    let c = Character { gaze_x: 0.5, face: "EyeLookOutLeft=1".into(), ..default() };
    assert_eq!(channels::missing(&c, &eyes, &RigBindings::default(), &["a", "b", "c", "d"].map(String::from)), ["EyeLookOutLeft: EyeLookOutLeft"]);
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
    // The new gaze also turns eye joints, but one shape for both eyes cannot make them converge.
    c.performance = json!({"version":3,"eyes":{},"tracks":{"gazeXL":[[0,1]]}}).to_string();
    rig.bones.insert("head".into(), Entity::PLACEHOLDER);
    let both = ["EyeLookLeft", "EyeLookRight", "EyeLookUp", "EyeLookDown"].map(String::from);
    let each = "eye joints, or shapes for each eye";
    assert_eq!(channels::missing(&c, &profile, &rig, &both), [format!("gazeXL: {each}"), format!("converge: {each}")]);
    let jointed = RigProfile::from_tag(&json!({"rig":{"eyes":["i0","jaw"]}})).unwrap();
    assert!(channels::missing(&c, &jointed, &rig, &[]).is_empty());
    // One eye has a joint, the other one shapes of its own.
    let half = RigProfile::from_tag(&json!({"rig":{"eyes":["i0","none"]}})).unwrap();
    c.performance = json!({"version":3,"eyes":{"converge":0},"tracks":{"gazeXL":[[0,1]],"gazeXR":[[0,1]]}}).to_string();
    let right = il_teatrino_model::channels::GAZE.into_iter().filter(|k| k.ends_with("Right")).map(String::from).collect::<Vec<_>>();
    assert!(channels::missing(&c, &half, &rig, &right).is_empty());
    assert_eq!(channels::missing(&c, &half, &rig, &[]), [format!("gazeXR: {each}"), format!("look: {}", right.join(", "))]);
    c.performance = json!({"version":3,"eyes":{},"tracks":{"gazeX":[[0,1]]}}).to_string();
    c.gaze_y = 0.5;
    assert!(channels::missing(&c, &jointed, &rig, &[]).is_empty());
    c.gaze_y = 0.;
    c.performance = json!({"version":3,"tracks":{"gazeXL":[[0,1]]}}).to_string();
    assert_eq!(channels::missing(&c, &jointed, &rig, &[]), ["gazeXL: eyes or look in the performance"]);
    c.performance = "{".into();
    assert_eq!(channels::missing(&c, &profile, &rig, &morphs), ["performance: invalid document"]);
}

#[test]
fn face_playback_depends_only_on_the_sampled_time() {
    let mut app = App::new();
    cuts::resolve_in(&mut app, PreUpdate);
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

#[test]
fn versions_guard_the_new_fields() {
    let profile = RigProfile::default();
    let read = |v: Value| read_score(&v.to_string(), &profile).is_some();
    let pose = json!({"R":[{"frame":0,"pose":"fist"}]});
    assert!(read(json!({"version":3,"gestures":pose,"faceLimits":true,"tracks":{"fistL":[[0,1]]}})));
    assert!(!read(json!({"version":2,"gestures":pose})) && !read(json!({"version":1,"faceLimits":true})) && !read(json!({"version":3,"faceLimits":1})));
    assert!(!read(json!({"version":3,"gestures":pose,"tracks":{"fistR":[[0,1]]}})), "a hand with both kinds");
}

/// A face with shapes that move one vertex, and one finger joint, with a performance on 121 frames.
fn stage(performance: Value, sizes: &[(&str, f32)]) -> (App, Entity, Entity) {
    use bevy::mesh::morph::MorphAttributes;
    let mut app = App::new();
    cuts::resolve_in(&mut app, PreUpdate);
    app.init_resource::<Assets<Mesh>>().init_resource::<ActiveCutState>();
    app.add_systems(Update, (restore, learn, bind, detail::expressions, limit, apply).chain());
    let morphs = sizes.iter().map(|(_, size)| MorphAttributes { position: Vec3::X * *size, ..default() }).collect();
    let names = sizes.iter().map(|(name, _)| (*name).to_owned()).collect();
    let mesh = Mesh::new(bevy::render::render_resource::PrimitiveTopology::TriangleList, bevy::asset::RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0f32; 3]])
        .with_morph_targets(morphs)
        .with_morph_target_names(names);
    let handle = app.world_mut().resource_mut::<Assets<Mesh>>().add(mesh);
    let face = app.world_mut().spawn(MorphWeights::new(vec![0.; sizes.len()], Some(handle)).unwrap()).id();
    let tip = app.world_mut().spawn(Transform::default()).id();
    app.world_mut().spawn(IlTeatrinoCut { name: "c".into(), duration_frames: 121, ..default() });
    let mut rig = RigBindings { faces: vec![face], ..default() };
    rig.bones.insert("i1".into(), tip);
    app.world_mut().spawn((
        Character { performance: performance.to_string(), ..default() },
        IlTeatrinoTrack { cut: "c".into(), end_sec: 4., ..default() },
        rig,
        RigProfile::from_tag(&json!({"rig":{"fingers":{"index.R":["i0","i1","i2"]}}})).unwrap(),
        hands::plain_hands(),
    ));
    (app, face, tip)
}
fn show(app: &mut App, frame: f32) {
    *app.world_mut().resource_mut::<ActiveCutState>() = ActiveCutState { cut_name: Some("c".into()), t: frame / 120. };
    app.update();
}

#[test]
fn face_limits_are_opt_in() {
    let shapes = [("jawOpen", 1.), ("MouthClose", 1.), ("MouthFrownLeft", 2.), ("MouthFrownRight", 1.), ("EyeBlinkLeft", 1.), ("EyeSquintLeft", 1.)];
    let run = |more: Value| {
        let mut v = json!({"tracks":{"MouthClose":[[0,1]],"sad":[[0,1]],"EyeBlinkLeft":[[0,1]],"EyeSquintLeft":[[0,1]]}});
        v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let (mut app, face, _) = stage(v, &shapes);
        show(&mut app, 0.);
        app.world().get::<MorphWeights>(face).unwrap().weights().to_vec()
    };
    let plain = run(json!({"version":1}));
    assert_eq!(plain, [0., 1., 0.64, 0.64, 1., 1.]);
    assert_eq!(run(json!({"version":3})), plain);
    let limited = run(json!({"version":3,"faceLimits":true}));
    assert!(limited[1] < 0.05 && limited[5] == 0. && limited[4] == 1.);
    // Both sides of the frown move as far.
    assert!((limited[2] * 2. - limited[3]).abs() < 1e-5 && limited[3] > 0.64);
}

#[test]
fn faces_without_a_performance_can_have_limits() {
    let shapes = [("jawOpen", 1.), ("MouthClose", 1.), ("EyeBlinkLeft", 1.), ("EyeSquintLeft", 1.)];
    let run = |face_limits: bool, performance: &str| {
        let (mut app, face, _) = stage(json!({}), &shapes);
        let mut c = app.world_mut().query::<&mut Character>().single_mut(app.world_mut()).unwrap();
        *c = Character { face: "MouthClose=1;EyeBlinkLeft=1;EyeSquintLeft=0.8".into(), face_limits, performance: performance.into(), ..default() };
        // Again and again, because limits must not add up.
        (0..4).for_each(|f| show(&mut app, f as f32));
        app.world().get::<MorphWeights>(face).unwrap().weights().to_vec()
    };
    assert_eq!(run(false, ""), [0., 1., 1., 0.8]);
    let limited = run(true, "");
    assert!(limited[1] > 0. && limited[1] < 0.05 && limited[2..] == [1., 0.], "{limited:?}");
    // A performance decides for itself.
    assert_eq!(run(true, r#"{"version":3}"#), [0., 1., 1., 0.8]);
    assert_eq!(run(false, r#"{"version":3,"faceLimits":true}"#), limited);
}

#[test]
fn a_mix_replaces_the_expressions_before_it() {
    let profile = RigProfile::default();
    let run = |old: Value, mix: &str, frame: f32, ease: f32| -> Value {
        serde_json::from_str(&blend(&if old.is_null() { String::new() } else { old.to_string() }, &profile, mix, frame, ease).unwrap()).unwrap()
    };
    let first = run(Value::Null, "happy=0.6; surprised=0.3", 20., 10.);
    assert_eq!(
        first,
        json!({"version":3,"faceLimits":true,"tracks":{"happy":[[10.,0.],[20.,0.6]],"surprised":[[10.,0.],[20.,0.3]]}})
            .to_string()
            .parse::<Value>()
            .map(rounded)
            .unwrap()
    );
    // What played before fades out, from where it was. Other tracks stay.
    let mut old = first;
    old["tracks"]["JawOpen"] = json!([[0, 0.2]]);
    let next = run(old.clone(), "sad=1", 60., 15.);
    let score = compile(&next, &profile).unwrap();
    let at = |k: &str, f: f32| score.get(k, f);
    assert_eq!([at("happy", 45.), at("happy", 60.), at("surprised", 60.), at("sad", 45.), at("sad", 60.), at("sad", 99.)], [0.6, 0., 0., 0., 1., 1.]);
    assert_eq!((next["tracks"]["JawOpen"].clone(), next["tracks"].get("angry")), (old["tracks"]["JawOpen"].clone(), None));
    // A key in between is not lost, and the same call again changes nothing.
    let close = run(next.clone(), "sad=0.5", 62., 30.);
    assert_eq!(compile(&close, &profile).unwrap().get("sad", 60.), 1.);
    assert_eq!(run(close.clone(), "sad=0.5", 62., 30.), close);
    let calm = run(close, "neutral=1", 90., 10.);
    let calm = compile(&calm, &profile).unwrap();
    assert!(EXPRESSIONS.iter().skip(1).all(|(k, _)| calm.get(k, 90.) == 0.));
    // An old score keeps its version, because these are old tracks.
    assert_eq!(run(json!({"version":1,"tracks":{"happy":[[0,1]]}}), "sad=1", 9., 3.)["version"], 1);
}
/// JSON keeps the digits of an f32.
fn rounded(v: Value) -> Value {
    match v {
        Value::Number(n) if n.is_f64() => json!(n.as_f64().unwrap() as f32),
        Value::Array(a) => a.into_iter().map(rounded).collect(),
        Value::Object(o) => o.into_iter().map(|(k, v)| (k, rounded(v))).collect::<serde_json::Map<_, _>>().into(),
        v => v,
    }
}

#[test]
fn faces_without_sides_play_sided_channels() {
    let shapes = [("AU12", 1.), ("AU45", 1.), ("AU61", 1.), ("AU26", 1.), ("AU27", 1.)];
    let score =
        json!({"version":1,"tracks":{"MouthSmileLeft":[[0,1]],"EyeBlinkLeft":[[0,0.5]],"EyeBlinkRight":[[0,0.5]],"gazeX":[[0,0.3]],"JawOpen":[[0,0.4]]}});
    let (mut app, face, _) = stage(score, &shapes);
    show(&mut app, 0.);
    show(&mut app, 0.);
    assert_eq!(app.world().get::<MorphWeights>(face).unwrap().weights(), [0.5, 0.5, 0.3, 0.4, 0.]);
    // The same without a performance.
    let mut c = app.world_mut().query::<&mut Character>().single_mut(app.world_mut()).unwrap();
    *c = Character { face: "MouthSmileRight=0.6;JawOpen=0.2;EyeBlinkRight=0;EyeBlinkLeft=1".into(), gaze_x: 0.7, ..default() };
    show(&mut app, 0.);
    show(&mut app, 0.);
    assert_eq!(app.world().get::<MorphWeights>(face).unwrap().weights(), [0.3, 0.5, 0.7, 0.2, 0.]);
}

#[test]
fn gestures_play_from_any_frame() {
    let beats = json!([{"frame":0,"pose":"open"},{"frame":40,"pose":"fist","ease":20},{"frame":80,"pose":"fist","weight":0}]);
    let (mut app, _, tip) = stage(json!({"version":3,"gestures":{"R":beats}}), &[("JawOpen", 1.)]);
    let mut at = |frame: f32| {
        show(&mut app, frame);
        app.world().get::<Transform>(tip).unwrap().rotation.angle_between(Quat::IDENTITY).to_degrees()
    };
    let forward: Vec<_> = (0..=120).map(|f| at(f as f32)).collect();
    // The middle joint of a finger in a fist is bent by 100 degrees.
    assert!(forward[20] < 0.1 && (forward[40] - 100.).abs() < 0.1 && forward[30] > 30. && forward[120] < 0.1);
    for f in [80, 33, 40, 0, 27] {
        assert!((at(f as f32) - forward[f]).abs() < 0.05, "frame {f}");
    }
}

#[test]
fn gesture_keys_can_be_removed() {
    let run =
        |doc: &Value, channel: &str| without_key(&doc.to_string(), &RigProfile::default(), channel, 5.).map(|v| serde_json::from_str::<Value>(&v).unwrap());
    let doc = json!({"version":3,"gestures":{"R":[{"frame":5,"pose":"fist"},{"frame":9,"pose":"open"}],"L":"mirror"},"tracks":{"happy":[[5,1],[9,0]]}});
    let found = run(&doc, "gestures.R").unwrap();
    assert_eq!((found["gestures"]["R"].as_array().unwrap().len(), &found["tracks"]), (1, &doc["tracks"]));
    assert_eq!(run(&doc, "happy").unwrap()["tracks"]["happy"], json!([[9, 0]]));
    assert!(run(&doc, "gestures.L").is_none() && run(&doc, "gestures.X").is_none());
    // The last key goes too, and the other hand mirrors an empty list.
    let last = json!({"version":3,"gestures":{"R":[{"frame":5,"pose":"fist"}],"L":"mirror"}});
    let found = run(&last, "gestures.R").unwrap();
    assert!(found["gestures"].get("R").is_none());
    let score = read_score(&found.to_string(), &RigProfile::default()).unwrap().1;
    assert!(score.gestures.iter().all(Vec::is_empty));
}
