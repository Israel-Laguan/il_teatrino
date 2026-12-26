use super::*;
use il_teatrino_core::LookAt;
use il_teatrino_core::gaze::{angles, change_of};

const MODELS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/assets/models/rocketbox/v2");

/// The systems that move an actor, in the order of the editor, for a cut of 101 frames. Only `real` ones are indexed and bound.
pub fn stage(real: bool) -> App {
    let mut app = App::new();
    cuts::resolve_in(&mut app, PreUpdate);
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin { file_path: MODELS.into(), ..default() },
        bevy::world_serialization::WorldSerializationPlugin,
        bevy::mesh::MeshPlugin,
        bevy::image::ImagePlugin::default(),
        bevy::animation::AnimationPlugin,
        bevy::gltf::GltfPlugin::default(),
    ))
    .init_resource::<Assets<StandardMaterial>>()
    .init_resource::<stage::preview::PreviewLayer>()
    .init_resource::<stage::GraphCache>()
    .init_resource::<humanoid::Transport>()
    .insert_resource(ActiveCutState { cut_name: Some("c".into()), t: 0. })
    .add_observer(canonical::detect_canonical_actors)
    .add_systems(First, stage::preview::restore)
    .add_systems(Update, (humanoid::index_rigs, learn, hands::measure, bind, hands::skin::fit, hands::sync, stage::stage_tracks).chain().run_if(move || real))
    .add_systems(PostUpdate, (super::restore, stage::restore, performance::restore, constraints::restore).chain().before(bevy::app::AnimationSystems))
    .add_systems(
        PostUpdate,
        (constraints::apply, detail::expressions, performance::limit, performance::apply, stage::pose, hands::place, stage::preview::apply, super::apply)
            .chain()
            .after(bevy::app::AnimationSystems),
    );
    app.finish();
    app.cleanup();
    app.world_mut().spawn(IlTeatrinoCut {
        name: "c".into(),
        duration_frames: 101,
        start_eye: Vec3::new(1., 1.7, 3.),
        end_eye: Vec3::new(-2., 1.2, 3.),
        ..default()
    });
    app
}
pub fn show(app: &mut App, frame: f32) {
    app.world_mut().resource_mut::<ActiveCutState>().t = frame / 100.;
    app.update();
}
pub fn world(app: &App, e: Entity) -> Transform {
    std::iter::successors(Some(e), |e| app.world().get::<ChildOf>(*e).map(ChildOf::parent))
        .skip(1)
        .fold(*app.world().get::<Transform>(e).unwrap(), |t, e| app.world().get::<Transform>(e).unwrap().mul_transform(t))
}
fn score(v: Value) -> Score {
    read_score(&v.to_string(), &RigProfile::default()).unwrap().1
}
fn joint(app: &App, actor: Entity, name: &str) -> Entity {
    app.world().get::<RigBindings>(actor).unwrap().bones[name]
}

/// An actor with a neck, a head and two eyes that only have joints. The cut moves it to `at`.
fn figure(app: &mut App, name: &str, at: Vec3, turn: f32, performance: Value) -> Entity {
    let root = app.world_mut().spawn((Name::new(name.to_owned()), Transform::from_rotation(Quat::from_rotation_y(turn)), Visibility::default())).id();
    let mut rig = RigBindings::default();
    for (name, parent, at) in [
        ("chest", "", Vec3::Y * 1.3),
        ("upper_arm.R", "chest", Vec3::new(-0.2, 0.1, 0.)),
        ("neck", "chest", Vec3::Y * 0.15),
        ("head", "neck", Vec3::Y * 0.1),
        ("eye.L", "head", Vec3::new(0.03, 0.07, 0.08)),
        ("eye.R", "head", Vec3::new(-0.03, 0.07, 0.08)),
    ] {
        let parent = rig.bones.get(parent).copied().unwrap_or(root);
        // Joints that are turned at rest, as in most models.
        let rest = if name.starts_with("eye") { Quat::from_rotation_x(1.) } else { Quat::IDENTITY };
        let e = app.world_mut().spawn((Transform::from_translation(at).with_rotation(rest), ChildOf(parent))).id();
        rig.rest.insert(e, rest);
        rig.named_bones.push((name.into(), e));
        rig.bones.insert(name.into(), e);
    }
    let profile = RigProfile::from_tag(&json!({"rig":{"eyes":["eye.L","eye.R"]}})).unwrap();
    let character = Character { performance: performance.to_string(), ..default() };
    let mut s = score(performance);
    s.eyes = measure(&[], [true; 2]);
    // As `bind` does.
    s.bones = ["eye.L", "eye.R"].map(|name| (rig.bones[name], rig.rest[&rig.bones[name]], name.to_owned(), Bone::Eye)).into();
    let track = IlTeatrinoTrack { cut: "c".into(), ..default() };
    let place = stage::preview::PreviewPose { node_id: None, cut: "c".into(), t: 0., translation: Some(at), rotation: None, scale: None, visible: None };
    app.world_mut().entity_mut(root).insert((rig, profile, s, track, place, IlTeatrinoPose::default(), character));
    root
}

/// Where each eye of a figure looks, and how far that is from a point, in degrees.
fn off(app: &App, actor: Entity, at: Vec3) -> [f32; 2] {
    ["eye.L", "eye.R"].map(|name| {
        let eye = world(app, joint(app, actor, name));
        (eye.rotation * Quat::from_rotation_x(-1.) * Vec3::Z).angle_between(at - eye.translation).to_degrees()
    })
}
fn facing(app: &App, actor: Entity) -> Vec3 {
    world(app, joint(app, actor, "head")).rotation * Vec3::Z
}

#[test]
fn new_fields_are_checked() {
    let read = |v: Value| read_score(&v.to_string(), &RigProfile::default()).is_some();
    let look = json!([{"frame":0,"at":"camera"},{"frame":30,"at":{"eyes":"Neo"},"head":0.6,"ease":4},{"frame":60,"at":{"prop":"Neo"}},{"frame":70,"at":"prop"},{"frame":90,"at":[0,1.2,2]}]);
    assert!(read(json!({"version":3,"look":look,"eyes":{"in":20,"converge":0.5}})) && read(json!({"version":3,"eyes":{},"gaze":"Neo"})));
    for version in [1, 2] {
        assert!(!read(json!({"version":version,"look":look})) && !read(json!({"version":version,"eyes":{}})));
    }
    for (look, eyes, gaze, reason) in [
        (Some(json!([])), None, None, "not a list"),
        (Some(json!([{"at":"camera"}])), None, None, "frame is missing"),
        (Some(json!([{"frame":5,"at":"none"},{"frame":5,"at":"camera"}])), None, None, "increase"),
        (Some(json!([{"frame":0,"at":"Neo"}])), None, None, "at must be"),
        (Some(json!([{"frame":0,"at":{"eyes":""}}])), None, None, "at must be"),
        (Some(json!([{"frame":0,"at":"camera","head":2}])), None, None, "head is not valid"),
        (Some(json!([{"frame":0,"at":"camera"}])), None, Some(json!("camera")), "cannot have both"),
        (None, Some(json!({"in":90})), None, "in must be from 0 to 60"),
        (None, Some(json!({"left":9})), None, "eyes has no left"),
    ] {
        let found = parse(look.as_ref(), eyes.as_ref(), gaze.as_ref()).unwrap_err();
        assert!(found.contains(reason), "{found}");
    }
}

#[test]
fn keys_keep_the_rest_of_a_score() {
    let profile = RigProfile::default();
    let read = |s: String| serde_json::from_str::<Value>(&s).unwrap();
    let old = json!({"version":1,"gaze":"Neo","tracks":{"happy":[[0,1]]}}).to_string();
    let v = read(key(&old, &profile, json!({"frame":20.,"at":"camera"})).unwrap());
    let look = json!([{"frame":0,"at":{"object":"Neo"},"head":0},{"frame":20.,"at":"camera"}]);
    assert_eq!(v, json!({"version":3,"tracks":{"happy":[[0,1]]},"look":look}));
    let v = read(limit(&v.to_string(), &profile, &[("up", 10.)]).unwrap());
    let v = read(limit(&v.to_string(), &profile, &[("converge", 0.5)]).unwrap());
    assert_eq!((&v["eyes"], &v["look"]), (&json!({"up":10.,"converge":0.5}), &look));
    assert!(limit("", &profile, &[("up", 100.)]).unwrap_err().contains("up must be"));
    // Limits apply to an older target as well.
    assert_eq!(read(limit(&old, &profile, &[]).unwrap())["gaze"], "Neo");
    let v = read(without_key(&v.to_string(), &profile, "look", 0.).unwrap());
    assert_eq!(v["look"].as_array().unwrap().len(), 1);
    assert!(read(without_key(&v.to_string(), &profile, "look", 20.).unwrap()).get("look").is_none());
    // A track of one eye goes on without the look.
    let v = json!({"version":3,"look":[{"frame":0,"at":"camera"}],"tracks":{"gazeXL":[[0,1]]}}).to_string();
    assert_eq!(read(without_key(&v, &profile, "look", 0.).unwrap()), json!({"version":3,"eyes":{},"tracks":{"gazeXL":[[0,1]]}}));
}

#[test]
fn eyes_reach_every_kind_of_target() {
    let mut app = stage(false);
    let point = Vec3::new(2.5, 1.2, 1.4);
    app.world_mut().spawn((Name::new("lamp"), Transform::from_translation(point)));
    let looks = json!([{"frame":0,"at":"camera"},{"frame":20,"at":{"eyes":"Trinity"}},{"frame":40,"at":{"object":"lamp"}},{"frame":60,"at":[2.5,1.2,1.4]},{"frame":80,"at":"none"}]);
    let neo = figure(&mut app, "Neo", Vec3::new(2., 0., 0.), 0.3, json!({"version":3,"look":looks}));
    let trinity = figure(&mut app, "Trinity", Vec3::new(2.4, 0.1, 1.5), PI, json!({"version":3,"look":[{"frame":0,"at":{"eyes":"Neo"},"head":1}]}));
    let near = |found: [f32; 2]| assert!(found.iter().all(|a| *a < 0.05), "{found:?}");
    show(&mut app, 10.);
    near(off(&app, neo, Vec3::new(0.7, 1.65, 3.)));
    show(&mut app, 35.);
    let between = |app: &App, actor: Entity| ["eye.L", "eye.R"].map(|n| world(app, joint(app, actor, n)).translation).iter().sum::<Vec3>() / 2.;
    near(off(&app, neo, between(&app, trinity)));
    near(off(&app, trinity, between(&app, neo)));
    for frame in [55., 75.] {
        show(&mut app, frame);
        near(off(&app, neo, point));
    }
    show(&mut app, 100.);
    assert!(facing(&app, neo).angle_between(Quat::from_rotation_y(0.3) * Vec3::Z) < 1e-3);
    // A second lamp makes the name useless.
    app.world_mut().spawn((Name::new("lamp"), Transform::IDENTITY));
    assert_eq!(lost(app.world_mut(), neo), ["gaze target: 2 objects are named lamp"]);
    show(&mut app, 55.);
    assert!(off(&app, neo, point)[0] > 5.);
}

#[test]
fn eyes_lead_and_the_head_follows_without_a_jump() {
    let mut app = stage(false);
    let target = Vec3::new(0.8, 1.5, 1.4);
    let looks = json!([{"frame":0,"at":[0,1.62,3]},{"frame":30,"at":target.to_array(),"head":0.6,"ease":4,"follow":12},{"frame":70,"at":"none"}]);
    let neo = figure(&mut app, "Neo", Vec3::ZERO, 0., json!({"version":3,"look":looks}));
    let mut at = |frame: f32| {
        show(&mut app, frame);
        (off(&app, neo, target)[0], facing(&app, neo))
    };
    let frames: Vec<_> = (0..=400).map(|f| at(f as f32 / 4.)).collect();
    let turned = |f: usize| frames[f * 4].1.angle_between(Vec3::Z).to_degrees();
    assert!(frames[30 * 4..66 * 4].iter().all(|f| f.0 < 0.05), "the eyes leave the target while the head arrives");
    assert!(turned(26) < 0.1 && turned(30) < 5. && turned(42) > 10. && turned(100) < 0.1, "{} {}", turned(30), turned(42));
    for (f, pair) in frames.windows(2).enumerate() {
        assert!(pair[0].1.angle_between(pair[1].1).to_degrees() < 2.5 && (pair[0].0 - pair[1].0).abs() < 8., "after frame {}", f as f32 / 4.);
    }
    for f in [160, 33, 280, 0, 121] {
        let again = at(f as f32 / 4.);
        assert!(again.1.distance(frames[f].1) < 1e-4 && (again.0 - frames[f].0).abs() < 0.05, "frame {f} depends on what was shown before");
    }
}

#[test]
fn the_head_respects_constraints_offsets_and_arms() {
    let target = Vec3::new(2., 1.6, 0.5);
    let look = json!({"version":3,"look":[{"frame":0,"at":target.to_array(),"head":1}]});
    let run = |change: &dyn Fn(&mut App, Entity)| {
        let mut app = stage(false);
        let neo = figure(&mut app, "Neo", Vec3::ZERO, 0., look.clone());
        change(&mut app, neo);
        show(&mut app, 0.);
        show(&mut app, 0.);
        (app, neo)
    };
    let (plain, neo) = run(&|_, _| ());
    let (alone, arm) = (facing(&plain, neo), world(&plain, joint(&plain, neo, "upper_arm.R")));
    assert!(alone.x > 0.6 && off(&plain, neo, target)[0] < 0.05);
    // A constraint that aims the head somewhere else wins, and the eyes do what they can.
    let constraint = |weight: f32| {
        move |app: &mut App, neo: Entity| {
            let look_at = Some(LookAt { target: il_teatrino_core::RigTarget::Point([0., 1.55, 5.]), joints: vec!["neck".into(), "head".into()], weight });
            app.world_mut().entity_mut(neo).insert(ConstraintRig { look_at, ..default() });
        }
    };
    let (app, neo) = run(&constraint(1.));
    assert!(facing(&app, neo).angle_between(Vec3::Z) < 0.02);
    // An offset stays on top of the turn, and the eyes make up for it.
    let (app, neo) = run(&|app, neo| app.world_mut().get_mut::<IlTeatrinoPose>(neo).unwrap().bone_overrides = "head=0,0,12".into());
    let up = |app: &App, neo: Entity| world(app, joint(app, neo, "head")).rotation * Vec3::Y;
    assert!(facing(&app, neo).distance(alone) < 1e-3 && (up(&app, neo).angle_between(up(&plain, neo)).to_degrees() - 12.).abs() < 0.1);
    assert!(off(&app, neo, target)[0] < 0.05);
    // Arms on the neck stay where they are.
    let (app, neo) = run(&|app, neo| {
        let [arm, neck] = ["upper_arm.R", "neck"].map(|n| joint(app, neo, n));
        app.world_mut().entity_mut(arm).insert((ChildOf(neck), Transform::from_xyz(-0.2, -0.05, 0.)));
    });
    let moved = world(&app, joint(&app, neo, "upper_arm.R"));
    assert!(moved.translation.distance(arm.translation) < 1e-5 && moved.rotation.angle_between(arm.rotation) < 1e-3);
    assert!(off(&app, neo, target)[0] < 0.05);
}

#[test]
fn the_middle_of_a_prop_is_the_target() {
    let mut app = stage(false);
    let neo = figure(&mut app, "Neo", Vec3::ZERO, 0., json!({"version":3,"look":[{"frame":0,"at":{"prop":"Trinity"}}]}));
    let grip = json!({"path":"props/test.glb","shapes":[{"type":"sphere","radius":0.05,"position":[0,0,0.2]}],"position":[0,1,0],"L":[0,0,0.2],
        "carry":[{"frame":0,"by":"world","position":[0.3,1.2,1]},{"frame":50,"by":"world","position":[-0.4,1.6,1]}]});
    let trinity = figure(&mut app, "Trinity", Vec3::new(0., 0., 2.), PI, json!({"version":3,"grip":grip,"look":[{"frame":0,"at":"prop"}]}));
    let prop = app.world_mut().spawn((hands::Held::test(trinity), Transform::from_xyz(0.1, 1.4, 0.4), ChildOf(trinity))).id();
    // Hair is an attachment as well, but not a prop.
    let hair = canonical::PropSocketRoot { base: neo, socket: "head_top".into(), path: String::new() };
    app.world_mut().spawn((hair, Transform::default(), ChildOf(neo)));
    let bald = figure(&mut app, "Bald", Vec3::new(1., 0., 1.), 0., json!({"version":3,"look":[{"frame":0,"at":{"prop":"Neo"},"head":1}]}));
    show(&mut app, 0.);
    assert!(facing(&app, bald).distance(Vec3::Z) < 1e-3);
    for x in [0.1, -0.3] {
        app.world_mut().get_mut::<Transform>(prop).unwrap().translation.x = x;
        show(&mut app, 0.);
        let middle = world(&app, prop).transform_point(Vec3::Z * 0.2);
        for actor in [neo, trinity] {
            let found = off(&app, actor, middle);
            assert!(found.iter().all(|a| *a < 0.05), "{found:?}");
        }
    }
}

#[test]
fn a_prop_is_followed_from_the_table_into_the_hand_and_back() {
    let mut app = stage(false);
    let neo = figure(&mut app, "Neo", Vec3::ZERO, 0., json!({"version":3,"look":[{"frame":0,"at":{"prop":"Trinity"}}]}));
    let grip = json!({"path":"props/test.glb","half":[0.01,0.01,0.1],"R":[0,0,0],"holds":[{"hand":"R","start":30,"end":70}],
        "carry":[{"frame":0,"by":"world","position":[0.1,1.45,1.6]},{"frame":30,"by":"R"},{"frame":70,"by":"world","position":[0.25,1.55,1.65]}]});
    let trinity = figure(
        &mut app,
        "Trinity",
        Vec3::new(0., 0., 2.),
        PI,
        json!({"version":3,"grip":grip,"eyes":{"in":50,"out":50,"down":50},"look":[{"frame":0,"at":"prop","head":1}]}),
    );
    let upper = joint(&app, trinity, "upper_arm.R");
    let mut above = upper;
    for (name, at) in [("forearm.R", Vec3::new(-0.15, -0.2, 0.05)), ("hand.R", Vec3::new(0., -0.1, 0.22))] {
        above = app.world_mut().spawn((Transform::from_translation(at), ChildOf(above))).id();
        let mut rig = app.world_mut().get_mut::<RigBindings>(trinity).unwrap();
        rig.rest.insert(above, Quat::IDENTITY);
        rig.bones.insert(name.into(), above);
    }
    app.world_mut().entity_mut(trinity).insert(hands::plain_hands());
    let prop = app.world_mut().spawn((hands::Held::test(trinity), Transform::IDENTITY, ChildOf(trinity))).id();
    let mut held = vec![];
    for frame in [0., 25., 45., 50., 55., 90.] {
        // The arm moves with its clip.
        app.world_mut().get_mut::<Transform>(upper).unwrap().rotation = Quat::from_rotation_x(-0.2 - frame * 0.004);
        show(&mut app, frame);
        let (at, hand) = (world(&app, prop).translation, world(&app, above));
        if (45. ..=55.).contains(&frame) {
            held.push((at, hand.rotation.inverse() * (at - hand.translation)));
        }
        for actor in [neo, trinity] {
            let found = off(&app, actor, at);
            assert!(found.iter().all(|a| *a < 0.05), "{found:?} at frame {frame}");
        }
    }
    assert!(held[0].0.distance(held[2].0) > 0.005 && held[0].1.distance(held[2].1) < 1e-4, "the hand does not carry it: {held:?}");
    let left = world(&app, prop).translation;
    assert!(left.distance(Vec3::new(0.25, 1.55, 1.65)) < 1e-4, "{left}");
}

#[test]
fn only_looks_that_still_count_are_used() {
    let look = |frame: u32| json!({"frame":frame,"at":"camera","ease":4,"follow":10});
    let gaze = parse(Some(&json!([look(0), look(20), look(40)])), None, None).unwrap();
    let at = |frame: f32| gaze.now(frame).map(|(_, m, _)| m.frame).collect::<Vec<_>>();
    assert_eq!((at(0.), at(16.), at(25.), at(30.), at(38.), at(60.)), (vec![0.], vec![0.], vec![0., 20.], vec![20.], vec![20., 40.], vec![40.]));
}

#[test]
fn each_eye_has_its_own_track_and_limits() {
    let mut app = stage(false);
    let tracks = json!({"gazeXL":[[0,1]],"gazeYR":[[0,-0.5]],"gazeX":[[0,-0.5]]});
    let neo = figure(&mut app, "Neo", Vec3::ZERO, 0., json!({"version":3,"eyes":{"in":20,"out":40,"down":10},"tracks":tracks}));
    show(&mut app, 0.);
    let seen = ["eye.L", "eye.R"].map(|n| angles(world(&app, joint(&app, neo, n)).rotation * Quat::from_rotation_x(-1.) * Vec3::Z) * (180. / PI));
    assert!(seen[0].distance(Vec2::new(20., 0.)) < 0.01 && seen[1].distance(Vec2::new(-20., -5.)) < 0.01, "{seen:?}");
    // Limits alone leave the eyes to the clip.
    let still = figure(&mut app, "Still", Vec3::ZERO, 0., json!({"version":3,"eyes":{"in":20}}));
    let eye = joint(&app, still, "eye.L");
    let clip = Quat::from_rotation_y(0.2);
    app.world_mut().get_mut::<Transform>(eye).unwrap().rotation = clip;
    show(&mut app, 0.);
    assert_eq!(app.world().get::<Transform>(eye).unwrap().rotation, clip);
    // Without one of the new fields these tracks do nothing, as before.
    let old = figure(&mut app, "Old", Vec3::ZERO, 0., json!({"version":3,"tracks":tracks}));
    show(&mut app, 0.);
    assert!(off(&app, old, world(&app, joint(&app, old, "eye.L")).translation + Vec3::Z)[0] < 0.01);
}

#[test]
fn a_shape_for_both_eyes_takes_them_to_the_middle() {
    let turn = |yaw: f32| Quat::from_rotation_y(yaw) * Vec3::Z - Vec3::Z;
    let shape = |channel: &str, yaw: f32| Some(Shape { channel: channel.into(), turn: turn(yaw), both: true });
    let eyes = |jointed| [0, 1].map(|_| EyeShapes { shapes: [shape("EyeLookLeft", 0.4), shape("EyeLookRight", -0.4), None, None], lid: false, jointed });
    let goals = [0.1, 0.3].map(|yaw| direction(Vec2::new(yaw, 0.)));
    let loose = eyes(false);
    let (weights, rest) = pose(&loose, goals);
    let used = weights[0].1;
    assert!(weights.iter().all(|(n, w)| *n == "EyeLookLeft" && *w == used) && (angles(Vec3::Z + turn(0.4) * used).x - 0.2).abs() < 1e-3);
    assert_eq!(rest, [None; 2]);
    // Joints still make them converge.
    let (_, rest) = pose(&eyes(true), goals);
    for (rest, by) in rest.into_iter().zip([-0.1, 0.1]) {
        assert!((angles(rest.unwrap() * Vec3::Z).x - by).abs() < 1e-3);
    }
}

/// Directions of the eyeballs of a loaded model in the scene, from its skinned vertices.
fn eyeballs(app: &App, actor: Entity) -> [(Vec3, Vec3); 2] {
    let w = app.world();
    let rig = w.get::<RigBindings>(actor).unwrap();
    let names = w.get::<RigProfile>(actor).unwrap().eyes.clone().unwrap();
    names.map(|name| {
        let joint = rig.bones[&name];
        rig.primitives
            .iter()
            .find_map(|&e| {
                let skin = w.get::<SkinnedMesh>(e)?;
                let index = skin.joints.iter().position(|j| *j == joint)?;
                let mesh = w.resource::<Assets<Mesh>>().get(&w.get::<Mesh3d>(e)?.0)?;
                let bind = w.resource::<Assets<SkinnedMeshInverseBindposes>>().get(&skin.inverse_bindposes)?[index];
                let to = world(app, joint).to_matrix() * bind;
                let holder = w.get::<ChildOf>(e)?.parent();
                let morphs = mesh.try_morph_targets().ok().zip(w.get::<MorphWeights>(holder));
                let found: Vec<_> = ball(mesh, index)?
                    .into_iter()
                    .map(|(v, at)| {
                        let count = morphs.map_or(0, |(m, h)| m.len() / h.weights().len());
                        let shift =
                            morphs.iter().flat_map(|(m, h)| h.weights().iter().enumerate().map(move |(i, x)| m[i * count + v].position * *x)).sum::<Vec3>();
                        [at, to.transform_point3(at + shift) - at]
                    })
                    .collect();
                let place = found.iter().map(|[at, by]| *at + *by).sum::<Vec3>() / found.len() as f32;
                Some((place, Vec3::Z + change_of(&found)? * Vec3::Z))
            })
            .expect("an eyeball")
    })
}
pub fn model(app: &mut App, file: &str, at: Vec3, turn: f32, performance: Value) -> Entity {
    let scene = WorldAssetRoot(app.world().resource::<AssetServer>().load(format!("{file}#Scene0")));
    let character = Character { performance: performance.to_string(), ..default() };
    let track = IlTeatrinoTrack { cut: "c".into(), start: at, end: at, ..default() };
    let actor = app
        .world_mut()
        .spawn((
            scene,
            Name::new(file.to_owned()),
            Transform::from_rotation(Quat::from_rotation_y(turn)),
            Visibility::default(),
            character,
            track,
            IlTeatrinoPose::default(),
        ))
        .id();
    let start = std::time::Instant::now();
    while app.world().get::<Score>(actor).is_none() || app.world().get::<RigProfile>(actor).is_none() {
        assert!(start.elapsed().as_secs() < 20, "{file} does not load");
        app.update();
        std::thread::yield_now();
    }
    actor
}

#[test]
fn eyes_of_a_real_head_meet_at_the_target() {
    let mut app = stage(true);
    let (at, turn) = (Vec3::new(1., 0., -2.), 0.5);
    let actor = model(&mut app, "Female_Adult_01.low.glb", at, turn, json!({"version":3,"look":[{"frame":0,"at":[0,0,0]}]}));
    assert!(app.world().get::<Score>(actor).unwrap().eyes.iter().all(|e| e.jointed && e.shapes.iter().flatten().count() == 4));
    for (x, y, z) in [(0., 0., 0.25), (0.1, -0.1, 0.5), (-0.3, 0.2, 1.), (1.5, -0.4, 2.), (-0.1, 0., 6.)] {
        let target = at + Quat::from_rotation_y(turn) * Vec3::new(x, 1.6 + y, 0.1 + z);
        app.world_mut().get_mut::<Character>(actor).unwrap().performance =
            json!({"version":3,"faceLimits":true,"tracks":{"EyeWideLeft":[[0,1]]},"look":[{"frame":0,"at":target.to_array()}]}).to_string();
        show(&mut app, 0.);
        show(&mut app, 0.);
        for (place, ahead) in eyeballs(&app, actor) {
            let off = ahead.angle_between(target - place).to_degrees();
            assert!(off < 0.6, "{off} degrees off at {x}, {y}, {z}");
        }
        // This head does not lower its lids by itself.
        let face = app.world().get::<RigBindings>(actor).unwrap().faces[0];
        let names = &app.world().get::<Score>(actor).unwrap().faces.iter().find(|f| f.mesh == face).unwrap().names;
        let lid = app.world().get::<MorphWeights>(face).unwrap().weights()[names.iter().position(|n| n == "EyeBlinkLeft").unwrap()];
        let wide = app.world().get::<MorphWeights>(face).unwrap().weights()[names.iter().position(|n| n == "EyeWideLeft").unwrap()];
        // The lid that comes down takes back a wide eye, as a blink does.
        assert!((wide - (1. - lid)).abs() < 1e-5, "{wide} with {lid}");
        assert!(y == 0. || (y < 0.) == (0.05..0.5).contains(&lid), "{lid} at {y}");
    }
}

#[test]
fn a_lid_that_comes_down_takes_back_a_wide_eye() {
    let lids = |names: &[&str], limits: bool| {
        let names: Vec<_> = names.iter().map(|n| n.to_string()).collect();
        let mut weights: Vec<_> = names.iter().map(|n| if n.starts_with("EyeBlink") { 0. } else { 1. }).collect();
        // Only the left eye looks down.
        lower_lids(&names, &mut weights, [0.25, 0.], limits);
        weights
    };
    let sides = ["EyeBlinkLeft", "EyeBlinkRight", "EyeWideLeft", "EyeWideRight", "EyeSquint"];
    assert_eq!(lids(&sides, true), [0.25, 0., 0.75, 1., 0.75]);
    assert_eq!(lids(&sides, false), [0.25, 0., 1., 1., 1.]);
    // One blink for both eyes also closes the right one.
    assert_eq!(lids(&["EyeBlink", "EyeWideLeft", "EyeWideRight", "EyeSquintRight"], true), [0.25, 0.75, 0.75, 0.75]);
}
