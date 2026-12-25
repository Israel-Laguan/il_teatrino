//! A score that uses everything plays the same after saving, reloading and jumping around, and two actors leave each other alone.
use super::gaze::tests::{model, show, stage, world};
use super::*;
use bevy::reflect::serde::{TypedReflectDeserializer, TypedReflectSerializer};
use serde::de::DeserializeSeed;

const FILE: &str = "Female_Adult_01.low.glb";

/// Eyes, look, holds, gestures, speech, expressions and face limits.
fn everything() -> Value {
    json!({"version":3,"faceLimits":true,
        "eyes":{"up":15,"converge":0.8},
        "look":[{"frame":0,"at":"camera"},{"frame":25,"at":{"eyes":"Other"},"head":0.6},{"frame":50,"at":"prop"},{"frame":80,"at":[0.4,1.2,2]}],
        "tracks":{"happy":[[0,0],[30,0.7],[90,0]],"MouthClose":[[40,0],[60,1]],"autoBlink":[[0,1]],"saccade":[[0,1]]},
        "visemes":[{"startSec":0.3,"endSec":0.7,"viseme":"PP","weight":1},{"startSec":0.7,"endSec":1.2,"viseme":"aa","weight":0.8}],
        "gestures":{"L":[{"frame":0,"pose":"relaxed"},{"frame":30,"pose":"fist"}]},
        "grip":{"path":"props/none.glb","half":[0.015,0.015,0.18],"R":[0,0,-0.1],"L":[0,0,0.1],
            "holds":[{"hand":"R","start":30,"end":60},{"hand":"L","start":55}],
            "carry":[{"frame":0,"by":"world","position":[0,1.1,0.4],"rotation":[0,90,0]},{"frame":30,"by":"R"},{"frame":55,"by":"L","position":[0,1.2,0.4],"rotation":[0,90,0]}]}})
}
fn ready(app: &mut App) {
    // Grips and gestures are fitted in the frames after loading.
    (0..5).for_each(|_| app.update());
}
fn scene(performance: Value) -> (App, Entity, Entity) {
    let mut app = stage(true);
    let actor = model(&mut app, FILE, Vec3::ZERO, 0.3, performance);
    let other = model(&mut app, FILE, Vec3::new(0.3, 0., 1.6), 3., json!({"version":3}));
    app.world_mut().entity_mut(other).insert(Name::new("Other"));
    ready(&mut app);
    (app, actor, other)
}
/// The place of every joint and of the prop, and every weight, at a frame.
fn seen(app: &mut App, actor: Entity, frame: f32) -> Vec<f32> {
    show(app, frame);
    let props: Vec<_> = app.world_mut().query::<(Entity, &hands::Held)>().iter(app.world()).filter(|(_, h)| h.root == actor).map(|(e, _)| e).collect();
    let rig = app.world().get::<RigBindings>(actor).unwrap();
    let mut joints: Vec<_> = rig.named_bones.iter().filter(|(_, e)| app.world().get::<Transform>(*e).is_some()).collect();
    joints.sort_by_key(|(name, _)| name);
    let mut out = vec![];
    for e in joints.into_iter().map(|(_, e)| *e).chain(props) {
        let t = world(app, e);
        out.extend(t.translation.to_array().into_iter().chain(t.rotation.to_array()));
    }
    for e in &rig.faces {
        out.extend(app.world().get::<MorphWeights>(*e).unwrap().weights());
    }
    out
}
const FRAMES: [f32; 9] = [0., 12., 28., 33., 45., 55., 58., 77., 100.];
fn film(app: &mut App, actor: Entity) -> Vec<Vec<f32>> {
    FRAMES.map(|f| seen(app, actor, f)).into()
}
fn same(a: &[Vec<f32>], b: &[Vec<f32>], what: &str) {
    for ((a, b), frame) in a.iter().zip(b).zip(FRAMES) {
        assert_eq!(a.len(), b.len(), "{what}, frame {frame}");
        assert!(a.iter().chain(b).all(|v| v.is_finite()), "{what}, frame {frame}");
        let off = a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0., f32::max);
        assert_eq!(off, 0., "{what}, frame {frame}");
    }
}

#[test]
fn frames_look_the_same_in_any_order_and_in_another_session() {
    let (mut app, actor, _) = scene(everything());
    let first = film(&mut app, actor);
    assert!(first.windows(2).all(|w| w[0] != w[1]), "the score does not move anything");
    let mut again: Vec<_> = FRAMES.iter().rev().map(|f| seen(&mut app, actor, *f)).collect();
    again.reverse();
    same(&first, &again, "backwards");
    for i in [4, 0, 8, 2, 6, 1, 7, 3, 5] {
        same(&first[i..=i], &[seen(&mut app, actor, FRAMES[i])], "out of order");
    }
    let (mut app, actor, _) = scene(everything());
    same(&first, &film(&mut app, actor), "another session");
}

#[test]
fn a_saved_actor_plays_the_same() {
    let mut registry = bevy::reflect::TypeRegistry::default();
    registry.register::<Character>();
    let (mut app, actor, _) = scene(everything());
    let first = film(&mut app, actor);
    let c = app.world().get::<Character>(actor).unwrap();
    let text = serde_json::to_string(&TypedReflectSerializer::new(c, &registry)).unwrap();
    let read = |text: &str| -> Character {
        let kind = registry.get(std::any::TypeId::of::<Character>()).unwrap();
        let found = TypedReflectDeserializer::new(kind, &registry).deserialize(&mut serde_json::Deserializer::from_str(text)).unwrap();
        bevy::reflect::FromReflect::from_reflect(&*found).unwrap()
    };
    let saved = read(&text);
    assert_eq!(saved.performance, c.performance);
    let (mut app, actor, _) = scene(serde_json::from_str(&saved.performance).unwrap());
    same(&first, &film(&mut app, actor), "reopened");
    // A scene from before `face_limits` opens without them.
    let mut old: Value = serde_json::from_str(&text).unwrap();
    old.as_object_mut().unwrap().remove("face_limits").unwrap();
    assert!(!read(&old.to_string()).face_limits);
}

#[test]
fn editing_one_actor_leaves_the_other_alone() {
    let mut score = everything();
    // Looking at the other one is the only thing that connects them.
    score["look"][1]["at"] = json!("camera");
    let (mut app, actor, other) = scene(score);
    let first = film(&mut app, actor);
    let before = film(&mut app, other);
    let mut c = app.world_mut().get_mut::<Character>(other).unwrap();
    c.performance = everything().to_string().replace("Other", FILE);
    c.gaze_x = 0.5;
    app.world_mut().get_mut::<IlTeatrinoPose>(other).unwrap().bone_overrides = "upper_arm.R=40,0,0;head=0,20,0".into();
    ready(&mut app);
    assert_ne!(before, film(&mut app, other));
    same(&first, &film(&mut app, actor), "after editing the other actor");
}

#[test]
fn a_reloaded_model_and_another_mesh_play_the_same() {
    let (mut app, actor, _) = scene(everything());
    let first = film(&mut app, actor);
    // The same shapes in another mesh, as after a change of the detail level. The repository has only one level of this avatar, so
    // `tools/verification/acting.py replay` changes the real ones in the editor.
    let w = app.world_mut();
    let rig = w.get::<RigBindings>(actor).unwrap();
    let (faces, parts) = (rig.faces.clone(), rig.primitives.clone());
    for e in parts {
        let mesh = w.resource::<Assets<Mesh>>().get(&w.get::<Mesh3d>(e).unwrap().0).unwrap().clone();
        let mesh = w.resource_mut::<Assets<Mesh>>().add(mesh);
        w.get_mut::<Mesh3d>(e).unwrap().0 = mesh.clone();
        let holder = w.get::<ChildOf>(e).unwrap().parent();
        if faces.contains(&holder) {
            let count = w.get::<MorphWeights>(holder).unwrap().weights().len();
            w.entity_mut(holder).insert(MorphWeights::new(vec![0.; count], Some(mesh)).unwrap());
        }
    }
    let mut detail = detail::Detail::default();
    detail.current = "mid".into();
    w.entity_mut(actor).insert(detail);
    ready(&mut app);
    same(&first, &film(&mut app, actor), "another mesh");
    app.world_mut().entity_mut(actor).remove::<detail::Detail>();
    // Jackdaw replaces everything below the actor when a model changes on disk.
    let head = app.world().get::<RigBindings>(actor).unwrap().bones["head"];
    let scene = app.world().get::<WorldAssetRoot>(actor).unwrap().clone();
    app.world_mut().entity_mut(actor).despawn_related::<Children>().remove::<(WorldAssetRoot, Score)>();
    app.update();
    app.world_mut().entity_mut(actor).insert(scene);
    let start = std::time::Instant::now();
    while app.world().get::<Score>(actor).is_none() {
        assert!(start.elapsed().as_secs() < 20, "the model does not come back");
        app.update();
        std::thread::yield_now();
    }
    ready(&mut app);
    assert_ne!(app.world().get::<RigBindings>(actor).unwrap().bones["head"], head);
    same(&first, &film(&mut app, actor), "reloaded");
}

type Params<'a> = &'a [(&'a str, Value)];
/// Call an operator as an MCP client does. Returns whether it finished, and what it told the caller.
fn call<O: Operator>(app: &mut App, params: Params) -> (bool, Vec<String>) {
    let mut a = OperatorParameters::default();
    for (k, v) in params {
        assert!(O::PARAMETERS.iter().any(|p| p.name == *k), "{} has no {k}", O::ID);
        match v {
            Value::String(s) => _ = a.insert((*k).into(), s.clone().into()),
            v => _ = a.insert((*k).into(), v.as_f64().unwrap().into()),
        }
    }
    let w = app.world_mut();
    w.get_resource_or_init::<jackdaw_extension::op::OperatorWarnings>().0.clear();
    let system = O::register_execute(&mut w.commands());
    w.flush();
    let done = w.run_system_with(system, a).unwrap().is_finished();
    (done, std::mem::take(&mut w.resource_mut::<jackdaw_extension::op::OperatorWarnings>().0))
}

#[test]
fn inspecting_changes_nothing_and_says_what_plays() {
    let (mut app, actor, _) = scene(everything());
    app.world_mut().get_mut::<IlTeatrinoPose>(actor).unwrap().bone_overrides = "hand.R=0,0,12;Bip01 L Finger1=0,5,20".into();
    app.world_mut().get_mut::<Character>(actor).unwrap().contacts = "foot.L@0:0.2=0.1,0.1,0;hand.L@0.5:1=0.2,1,0.3;foot.R=1;hand.R=1".into();
    let state = |app: &mut App| {
        let frame = seen(app, actor, 58.);
        let c = app.world().get::<Character>(actor).unwrap();
        (frame, c.performance.clone(), c.contacts.clone(), app.world().get::<IlTeatrinoPose>(actor).unwrap().bone_overrides.clone())
    };
    let before = state(&mut app);
    let folder = std::env::temp_dir().join(format!("il-teatrino-inspect-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let read = |app: &mut App, name: &str, op: fn(&mut App, Params) -> (bool, Vec<String>)| {
        let path = folder.join(format!("{name}.json"));
        let look = |app: &App| app.world().entity(actor).archetype().id();
        let before = look(app);
        let (done, said) = op(app, &[("entity", json!(FILE)), ("path", json!(path.to_str().unwrap()))]);
        assert!(done && said.is_empty(), "{name}: {said:?}");
        assert_eq!(look(app), before);
        serde_json::from_slice::<Value>(&std::fs::read(path).unwrap()).unwrap()
    };
    let hand = read(&mut app, "hands", call::<hands::InspectHandsOp>);
    assert_eq!((&hand["frame"], &hand["hands"]["L"]["gesture"]["pose"]), (&json!(58.), &json!({"fist": 1.})));
    assert_eq!(hand["hands"]["R"]["offsets_deg"]["wrist"], json!([0., 0., 12.]));
    assert_eq!(hand["hands"]["L"]["offsets_deg"]["fingers"], json!({"index": [[0., 5., 20.], [0., 0., 0.], [0., 0., 0.]]}));
    assert!(hand["hands"]["R"]["measured"]["measured"] == true && hand["hands"]["R"]["grip"]["touches"] == true);
    // Before its first key, a hand already has that gesture.
    let late = json!({"version":3,"gestures":{"L":[{"frame":80,"pose":"fist"}]}}).to_string();
    let played = std::mem::replace(&mut app.world_mut().get_mut::<Character>(actor).unwrap().performance, late);
    show(&mut app, 58.);
    let early = read(&mut app, "early", call::<hands::InspectHandsOp>);
    assert_eq!((&early["hands"]["L"]["gesture"]["frame"], &early["hands"]["L"]["next_gesture_frame"]), (&json!(80.), &json!(80.)));
    app.world_mut().get_mut::<Character>(actor).unwrap().performance = played;
    ready(&mut app);
    let grip = read(&mut app, "grip", call::<hands::interact::InspectGripOp>);
    assert_eq!((&grip["carried_by"], &grip["hands"]["L"]["touches"], &grip["hands"]["L"]["hold"]["end"]), (&json!("L"), &json!(true), &Value::Null));
    assert_eq!(grip["grip"]["path"], "props/none.glb");
    let problems = |v: &Value| v["problems"].as_array().unwrap().iter().map(|p| p.as_str().unwrap()[..6].to_owned()).collect::<Vec<_>>();
    assert_eq!(problems(&grip), ["hand.R"]);
    let contacts = read(&mut app, "contacts", call::<humanoid::InspectContactsOp>);
    assert_eq!(problems(&contacts), ["foot.R", "hand.R"]);
    let active: Vec<_> = contacts["targets"].as_array().unwrap().iter().map(|t| (t["limb"].as_str().unwrap(), t["active"] == true)).collect();
    assert_eq!(active, [("foot.L", false), ("hand.L", true)]);
    let face = read(&mut app, "face", call::<InspectOp>);
    assert_eq!(face["performance"]["version"], 3);
    std::fs::remove_dir_all(folder).unwrap();
    assert_eq!(state(&mut app), before);
}

#[test]
fn every_refusal_has_a_reason() {
    let (mut app, actor, _) = scene(json!({"version":3,"tracks":{"happy":[[0,1]]}}));
    show(&mut app, 0.);
    let before = |app: &App| {
        let (c, p) = (app.world().get::<Character>(actor).unwrap(), app.world().get::<IlTeatrinoPose>(actor).unwrap());
        (c.performance.clone(), c.face.clone(), c.contacts.clone(), p.bone_overrides.clone())
    };
    let old = before(&app);
    app.world_mut().spawn((stage::core_eval::ImportedCut, IlTeatrinoCut { name: "imported".into(), ..default() }, camera::IlTeatrinoLens::default()));
    let broken = IlTeatrinoCut { name: "broken".into(), start_fov: f32::NAN, ..default() };
    app.world_mut().spawn((stage::core_eval::ImportedCut, broken, camera::IlTeatrinoLens::default()));
    type Op = fn(&mut App, Params) -> (bool, Vec<String>);
    let me = ("entity", json!(FILE));
    type Case<'a> = (Op, Vec<(&'a str, Value)>, &'a str);
    let cases: Vec<Case> = vec![
        (call::<LoadOp>, vec![me.clone()], "json is missing"),
        (call::<LoadOp>, vec![me.clone(), ("json", json!("{"))], "not JSON"),
        (call::<LoadOp>, vec![me.clone(), ("json", json!(r#"{"version":2,"look":[]}"#))], "look or eyes needs version 3"),
        (call::<LoadOp>, vec![me.clone(), ("json", json!(r#"{"tracks":{"happy":[[0,2]]}}"#))], "track happy: the weight 2 must be from 0 to 1"),
        (call::<LoadOp>, vec![me.clone(), ("json", json!(r#"{"visemes":[{"startSec":0,"endSec":1,"viseme":"Q","weight":1}]}"#))], "viseme must be one of"),
        (call::<LoadOp>, vec![("entity", json!("Nobody")), ("json", json!("{}"))], "no single actor"),
        (call::<SetKeyframeOp>, vec![me.clone()], "channel is missing"),
        (call::<SetKeyframeOp>, vec![me.clone(), ("channel", json!("happy")), ("weight", json!(-1))], "must be from 0 to 1"),
        (call::<SetExpressionOp>, vec![me.clone(), ("preset", json!("glad"))], "there is no glad. Use neutral, happy"),
        (call::<SetVisemeOp>, vec![me.clone(), ("viseme", json!("Q"))], "there is no Q"),
        (call::<BlendExpressionsOp>, vec![me.clone()], "mix is missing"),
        (call::<BlendExpressionsOp>, vec![me.clone(), ("mix", json!("glad=1"))], "there is no glad"),
        (call::<BlendExpressionsOp>, vec![me.clone(), ("mix", json!("happy=2"))], "must be from 0 to 1"),
        (call::<BlendExpressionsOp>, vec![me.clone(), ("mix", json!(""))], "names no expression"),
        (call::<GestureOp>, vec![me.clone(), ("side", json!("up"))], "side must be"),
        (call::<RemoveKeyframeOp>, vec![me.clone(), ("channel", json!("happy")), ("frame", json!(3))], "no key at frame 3"),
        (call::<CopyActingOp>, vec![me.clone(), ("source", json!("Nobody"))], "there is no actor Nobody"),
        (call::<ExportActingOp>, vec![me.clone(), ("path", json!("/tmp/x.txt"))], "end in .json"),
        (call::<ClearTracksOp>, vec![me.clone(), ("region", json!("mouth"))], "mouth is not a region. Use face, eyes"),
        (call::<InspectOp>, vec![me.clone()], "end in .json"),
        (call::<hands::InspectHandsOp>, vec![me.clone()], "end in .json"),
        (call::<hands::interact::InspectGripOp>, vec![me.clone(), ("path", json!("/tmp/x.json"))], "the actor has no prop"),
        (call::<hands::FingerOp>, vec![me.clone(), ("side", json!("left")), ("finger", json!("toe"))], "finger one of thumb"),
        (call::<hands::WristOp>, vec![me.clone(), ("side", json!("both"))], "left or right"),
        (call::<humanoid::FaceOp>, vec![me.clone(), ("weights", json!("JawOpen"))], "not a name with a weight"),
        (call::<humanoid::FaceOp>, vec![me.clone(), ("gaze_x", json!(3))], "from -1 to 1"),
        (call::<humanoid::ContactOp>, vec![me.clone(), ("targets", json!("tail=1,2,3"))], "tail is not foot"),
        (call::<humanoid::ContactOp>, vec![me.clone(), ("targets", json!("hand.L=1,2"))], "write each target as"),
        (call::<humanoid::InspectContactsOp>, vec![me.clone()], "end in .json"),
        (call::<humanoid::SetLodOp>, vec![me.clone(), ("mode", json!("best"))], "best is not a mode"),
        (call::<CreateCutFromCameraOp>, vec![("name", json!("c"))], "there is already a cut c"),
        (call::<CreateCutFromCameraOp>, vec![("name", json!("new"))], "there is no 3D viewport"),
        // As a 32-bit number it is infinite.
        (call::<camera::SetLensOp>, vec![("name", json!("imported")), ("start_focal_mm", json!(1e39))], "a number is not finite"),
        (call::<camera::SetLensOp>, vec![("name", json!("broken")), ("start_focal_mm", json!(50))], "a number is not finite"),
        (call::<SetBoneOp>, vec![me.clone(), ("bone", json!("tail"))], "no joint tail"),
        (call::<ApplyPresetOp>, vec![me.clone(), ("preset", json!("dance"))], "there is no preset dance"),
    ];
    for (op, params, reason) in cases {
        let (done, said) = op(&mut app, &params);
        assert!(!done && said.iter().any(|s| s.contains(reason)), "{params:?} said {said:?}, not {reason}");
        assert_eq!(before(&app), old, "{params:?}");
    }
    // Without a cut there is no current frame.
    app.world_mut().resource_mut::<ActiveCutState>().cut_name = None;
    for (op, params) in [
        (call::<SetChannelOp> as Op, vec![me.clone()]),
        (call::<GestureOp>, vec![me.clone()]),
        (call::<BlendExpressionsOp>, vec![me.clone(), ("mix", json!("happy=1"))]),
    ] {
        let (done, said) = op(&mut app, &params);
        assert!(!done && said.iter().any(|s| s.contains("no cut is active")), "{said:?}");
    }
}

#[test]
fn a_face_keeps_its_limits_when_the_last_other_region_goes() {
    let gestures = json!({"L":[{"frame":0,"pose":"fist"}]});
    for limits in [true, false] {
        let (mut app, actor, _) = scene(json!({"version":3,"faceLimits":limits,"gestures":gestures}));
        app.world_mut().get_mut::<Character>(actor).unwrap().face_limits = !limits;
        app.world_mut().get_mut::<Character>(actor).unwrap().face = "EyeBlinkLeft=1;EyeSquintLeft=0.8".into();
        let c = app.world().get::<Character>(actor).unwrap().clone();
        let new = region::reset(&c, RigProfile::or_empty(app.world().get(actor)), region::Region::Hand(0)).unwrap();
        assert_eq!((new.performance.as_str(), new.face.as_str(), new.face_limits), ("", c.face.as_str(), limits));
    }
}
