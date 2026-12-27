use super::actions::{any, calls, live, note};
use super::*;
use jackdaw_extension::prelude::ParamSpec;

const ALL: [Action; 22] = [
    Action::AddActor,
    Action::Clip,
    Action::Put,
    Action::TakeOut,
    Action::AddProp,
    Action::NoProp,
    Action::Expression,
    Action::NoExpression,
    Action::Viseme,
    Action::Look,
    Action::NoLook,
    Action::Gesture,
    Action::NoGesture,
    Action::Finger,
    Action::Wrist,
    Action::PickUp,
    Action::Hold,
    Action::HoldUp,
    Action::Release,
    Action::HandOver,
    Action::HandOverUp,
    Action::Move,
];

fn specs(id: &str) -> &'static [ParamSpec] {
    macro_rules! find {
        ($($op:ty),+) => { $(if id == <$op>::ID { return <$op>::PARAMETERS; })+ };
    }
    use hands::interact::{HandoffPropOp, HoldPropOp, PickUpPropOp, ReleasePropOp, RepositionPropOp};
    use performance::{GestureOp, RemoveKeyframeOp, SetChannelOp, SetExpressionOp, SetVisemeOp, gaze};
    find!(HandoffPropOp, HoldPropOp, PickUpPropOp, ReleasePropOp, RepositionPropOp, GestureOp, RemoveKeyframeOp, SetChannelOp, SetExpressionOp, SetVisemeOp);
    find!(cast::AddOp, cast::PutOp, cast::GiveOp, cuts::change::CutChangeOp, humanoid::SetAnimationOp, performance::ClearTracksOp);
    find!(gaze::LookOp, gaze::LimitsOp, hands::FingerOp, hands::WristOp);
    panic!("{id} is not an operator of the window")
}

/// A form with every list on its first actor and a point.
fn form() -> Form {
    let look = |kind: &'static str, name: Option<&str>| Look { label: kind.into(), kind, name: name.map(str::to_owned) };
    let models = |name: &str| vec![(name.to_owned(), format!("{name}.glb"))];
    let targets = vec![look("camera", None), look("eyes", Some("Trinity")), look("point", None)];
    Form { targets, actors: models("neo"), props: models("spoon"), clips: vec!["walk".into()], node: Some("9".into()), ..default() }
}

#[test]
fn controls_call_operators_with_parameters_that_exist() {
    let mut form = form();
    for target in 0..3 {
        form.choices.insert("target", target);
        for side in 0..3 {
            form.choices.insert("hand", side);
            for action in ALL {
                let calls = calls(action, &form, 12.);
                assert_eq!(calls.len(), if side == 2 && matches!(action, Action::NoGesture | Action::Finger | Action::Wrist) { 2 } else { 1 }, "{action:?}");
                for (id, params) in calls {
                    for (name, value) in params {
                        let spec = specs(id).iter().find(|s| s.name == name).unwrap_or_else(|| panic!("{id} has no {name}"));
                        assert_eq!(matches!(value, PropertyValue::String(_)), spec.ty == "String", "{id} {name}");
                    }
                }
            }
        }
    }
    let sliders =
        performance::gaze::TRACKS.as_flattened().iter().map(|t| Live::Track(t)).chain(["inward", "outward", "up", "down", "converge"].map(Live::Limit));
    for slider in sliders.chain([Live::Channel("JawOpen".into())]) {
        let (id, params) = live(&slider, 0.5).pop().unwrap();
        assert!(params.iter().all(|(name, _)| specs(id).iter().any(|s| s.name == *name)), "{slider:?}");
    }
    let (id, params) = calls(Action::Look, &form, 0.).pop().unwrap();
    assert!(id == "il_teatrino.gaze.look" && params.iter().any(|p| p.0 == "x"));
}

#[test]
fn a_face_gets_sliders_for_what_it_has() {
    let [eyes, mouth, jaw, speech] =
        shapes(["JawOpen", "MouthSmileLeft", "PP", "aa", "BrowInnerUp", "EyeLookUpLeft", "EyeBlinkLeft", "JawOpen", "Wink"].map(String::from));
    assert_eq!(
        (eyes.join(" ").as_str(), mouth.join(" ").as_str(), jaw.join(" ").as_str(), speech.join(" ").as_str()),
        ("BrowInnerUp EyeBlinkLeft", "MouthSmileLeft", "JawOpen", "PP aa")
    );
}

fn window_app() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::world_serialization::WorldSerializationPlugin, bevy::scene::ScenePlugin))
        .init_asset::<Font>()
        .init_asset::<Image>()
        .init_asset::<Mesh>()
        .init_resource::<bevy::feathers::controls::UnitsRegistry>()
        .init_resource::<bevy::feathers::theme::UiTheme>()
        .init_resource::<bevy::input_focus::InputFocus>()
        .init_resource::<humanoid::Transport>()
        .init_resource::<cuts::OnStage>()
        .insert_resource(ActiveCutState { cut_name: Some("A".into()), t: 0.5 });
    install(&mut app);
    app.world_mut().spawn(IlTeatrinoCut { name: "A".into(), duration_frames: 41, ..default() });
    app.world_mut().spawn(Node::default()).with_children(window);
    app
}
fn line(app: &mut App, wanted: fn(&Line) -> bool) -> String {
    let world = app.world_mut();
    world.query::<(&Line, &Text)>().iter(world).find(|(l, _)| wanted(l)).unwrap().1.0.clone()
}

#[test]
fn the_window_tells_a_still_actor_from_one_out_of_shot() {
    let mut app = window_app();
    cuts::resolve_in(&mut app, PreUpdate);
    let track = IlTeatrinoTrack { cut: cuts::EVERYWHERE.into(), ..default() };
    app.world_mut().spawn((SceneNodeId(9), Name::new("Neo"), Selected, IlTeatrinoCharacter::default(), track, Transform::default()));
    let mut now = |shown: &str| {
        let nodes = [("9".to_owned(), [("shown".to_owned(), shown.to_owned())].into())].into();
        let cut = app.world_mut().query_filtered::<Entity, With<IlTeatrinoCut>>().single(app.world()).unwrap();
        app.world_mut().entity_mut(cut).insert(cuts::CutSettings { nodes });
        (0..3).for_each(|_| app.update());
        line(&mut app, |l| matches!(l, Line::Actor))
    };
    assert_eq!(
        [now("true"), now("false")],
        ["Neo stands still in this cut. Press Put in this cut to let it play", "Neo is not in this cut. Press Put in this cut"]
    );
}

#[test]
fn the_clip_list_keeps_a_choice_until_something_else_plays() {
    let mut app = window_app();
    cuts::resolve_in(&mut app, PreUpdate);
    let clips = ["idle", "talk", "walk"].map(|c| format!("cast/adult/{c}.glb")).to_vec();
    let mut library = app.world_mut().resource_mut::<cast::Library>();
    library.shelf = cast::Shelf { clips, ..default() };
    // Do not look at the real project.
    library.next = f32::INFINITY;
    let playing = |clip: &str| IlTeatrinoCharacter { family: "adult".into(), clip: clip.into(), ..default() };
    let actor =
        app.world_mut().spawn((SceneNodeId(9), Name::new("Neo"), Selected, playing("walk"), GltfSource { path: "cast/Neo.glb".into(), scene_index: 0 })).id();
    let chosen = |app: &mut App| {
        (0..2).for_each(|_| app.update());
        app.world().resource::<Form>().choice("clip")
    };
    assert_eq!(chosen(&mut app), 2);
    app.world_mut().resource_mut::<Form>().choices.insert("clip", 0);
    assert_eq!(chosen(&mut app), 0, "a choice waits for its button");
    app.world_mut().resource_mut::<cast::Library>().shelf.clips.push("cast/adult/angry.glb".into());
    assert_eq!(chosen(&mut app), 1, "also when a new file comes before it");
    app.world_mut().resource_mut::<cast::Library>().shelf.clips.pop();
    app.world_mut().entity_mut(actor).insert(playing("talk"));
    assert_eq!(chosen(&mut app), 1, "as after undo");
    // An actor with its model on a child.
    let rig = RigBindings { asset_dir: "cast/".into(), ..default() };
    app.world_mut().entity_mut(actor).remove::<GltfSource>().insert((rig, playing("walk")));
    assert_eq!(chosen(&mut app), 2);
}

#[test]
fn a_chosen_prop_stays_when_another_gets_its_name() {
    let mut app = window_app();
    let mut show = |all: &[(&str, &str)]| {
        let mut library = app.world_mut().resource_mut::<cast::Library>();
        library.next = f32::INFINITY;
        library.shelf.props = all.iter().map(|(name, path)| (name.to_string(), path.to_string())).collect();
        (0..2).for_each(|_| app.update());
        let mut form = app.world_mut().resource_mut::<Form>();
        if all.len() == 2 {
            form.choices.insert("prop", 1);
        }
        form.props[form.choice("prop")].1.clone()
    };
    assert_eq!(show(&[("apple", "props/apple.glb"), ("spoon", "props/spoon.glb")]), "props/spoon.glb");
    let more = [("apple", "props/apple.glb"), ("other/spoon.glb", "other/spoon.glb"), ("props/spoon.glb", "props/spoon.glb")];
    assert_eq!(show(&more), "props/spoon.glb");
}

#[test]
fn the_window_shows_the_selected_actor() {
    let mut app = window_app();
    app.update();
    app.update();
    assert_eq!(line(&mut app, |l| matches!(l, Line::Actor)), "Select an actor");
    let world = app.world_mut();
    let mesh = Mesh::from(Cuboid::default()).with_morph_target_names(vec!["jawOpen".into(), "MouthPucker".into()]);
    let mesh = world.resource_mut::<Assets<Mesh>>().add(mesh);
    let face = world.spawn(MorphWeights::new(vec![0.; 2], Some(mesh)).unwrap()).id();
    let profile = RigProfile::from_tag(&json!({"rig":{"aliases":{"jawOpen":"JawOpen"}}})).unwrap();
    let score =
        json!({"version":3,"eyes":{"up":12},"look":[{"frame":0,"at":{"eyes":"Smith"}}],"tracks":{"JawOpen":[[0,0],[20,0.6]],"gazeXR":[[0,-0.5]]}}).to_string();
    let track = IlTeatrinoTrack { cut: "A".into(), ..default() };
    let score_now = performance::read_score(&score, &profile).unwrap().1;
    let actor = (
        Name::new("Neo"),
        Selected,
        IlTeatrinoCharacter { performance: score, ..default() },
        track,
        RigBindings { faces: vec![face], ..default() },
        profile,
        score_now,
    );
    world.spawn(actor);
    world.spawn((Name::new("Trinity"), IlTeatrinoCharacter::default()));
    for _ in 0..3 {
        app.update();
    }
    assert_eq!(line(&mut app, |l| matches!(l, Line::Actor)), "Neo, frame 20 of 40");
    let lacks = line(&mut app, |l| matches!(l, Line::Missing));
    assert!(lacks.contains("there is no Smith"), "{lacks}");
    let world = app.world_mut();
    let mut shown: HashMap<String, f32> = world.query::<(&Live, &SliderValue)>().iter(world).map(|(l, v)| (format!("{l:?}"), v.0)).collect();
    let mut take = |k: &str| shown.remove(k).unwrap_or_else(|| panic!("no slider for {k}"));
    assert_eq!((take("Channel(\"JawOpen\")"), take("Channel(\"MouthPucker\")"), take("Track(\"gazeXR\")"), take("Limit(\"up\")")), (0.6, 0., -0.5, 12.));
    let labels: Vec<_> = world.resource::<Form>().targets.iter().map(|t| t.label.clone()).collect();
    assert_eq!(labels, ["Camera", "Own prop", "Trinity: eyes", "Trinity: prop", "Point below", "Nothing (clip)"]);
    // Another actor has its own report, and one that is not in the cut shows no values.
    let mut actors = world.query::<(Entity, &Name)>();
    let [neo, trinity] = ["Neo", "Trinity"].map(|name| actors.iter(world).find(|(_, n)| n.as_str() == name).unwrap().0);
    world.entity_mut(neo).remove::<Selected>();
    world.entity_mut(trinity).insert((Selected, RigBindings::default()));
    app.update();
    app.update();
    let world = app.world_mut();
    world.entity_mut(trinity).remove::<Selected>();
    world.entity_mut(neo).insert(Selected);
    app.update();
    assert!(line(&mut app, |l| matches!(l, Line::Missing)).contains("there is no Smith"));
    app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some("B".into());
    app.update();
    let world = app.world_mut();
    assert!(world.query::<(&Live, &SliderValue)>().iter(world).all(|(l, v)| matches!(l, Live::Limit(_)) || v.0 == 0.));
    world.resource_mut::<ActiveCutState>().cut_name = Some("A".into());
    // The chosen actor stays chosen when the list changes.
    world.resource_mut::<Form>().choices.insert("target", 2);
    world.spawn((Name::new("Cypher"), IlTeatrinoCharacter::default()));
    app.update();
    let form = app.world().resource::<Form>();
    assert_eq!(form.targets[form.choice("target")].label, "Trinity: eyes");
}

#[test]
fn controls_follow_the_mouse() {
    let mut app = window_app();
    app.update();
    let world = app.world_mut();
    let mut all = world.query::<(Entity, &Number)>();
    let [head, ease] = ["head", "ease"].map(|key| all.iter(world).find(|(_, n)| n.0 == key).unwrap().0);
    for (source, value) in [(head, 0.8f32), (ease, 7.)] {
        world.trigger(ValueChange { source, value, is_final: false });
    }
    world.flush();
    assert_eq!(world.get::<SliderValue>(head).unwrap().0, 0.8);
    assert_eq!(*world.get::<NumberInputValue>(ease).unwrap(), NumberInputValue::F32(7.));
    let form = world.resource::<Form>();
    assert_eq!((form.number("head"), form.number("ease")), (0.8, 7.));
}

#[test]
fn one_hand_does_not_stop_the_other() {
    let mut done = vec![];
    assert!(any(vec!["left", "right"], |hand| {
        done.push(hand);
        hand == "right"
    }));
    assert_eq!(done, ["left", "right"]);
    assert!(!any(vec!["left", "right"], |_| false));
}

#[test]
fn a_refused_command_says_why() {
    let mut app = window_app();
    let world = app.world_mut();
    let refuses = world.register_system(|_: In<OperatorParameters>, world: &mut World| {
        refuse(world, "look", "eyes needs a name");
        OperatorResult::Cancelled
    });
    assert!(!world.run_system_with(refuses, OperatorParameters::default()).unwrap().is_finished());
    assert_eq!(world.resource::<OperatorWarnings>().0, ["il-teatrino look: eyes needs a name"]);
    let refused = std::mem::take(&mut world.resource_mut::<OperatorWarnings>().0);
    assert_eq!(note(false, &refused), "il-teatrino look: eyes needs a name");
    assert!(note(false, &[]).starts_with("This does not work here") && note(true, &[]).is_empty());
}
