use super::*;
use humanoid::Transport;

fn stage() -> App {
    let mut app = App::new();
    app.init_resource::<ActiveCutState>();
    resolve_in(&mut app, Update);
    app
}
fn cut(app: &mut App, id: u64, name: &str) -> Entity {
    app.world_mut().spawn((SceneNodeId(id), Name::new(name.to_owned()), IlTeatrinoCut { name: name.into(), duration_frames: 61, ..default() })).id()
}
fn values(pairs: &[(&str, Value)]) -> Values {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}
fn set_on(app: &mut App, cut: Entity, node: u64, pairs: &[(&str, Value)]) {
    let mut settings = app.world().get::<CutSettings>(cut).cloned().unwrap_or_default();
    settings.nodes.insert(node.to_string(), values(pairs));
    app.world_mut().entity_mut(cut).insert(settings);
}
fn go(app: &mut App, cut: &str) {
    app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some(cut.into());
    app.update();
}
fn character(performance: &str) -> IlTeatrinoCharacter {
    IlTeatrinoCharacter { avatar: "A".into(), clip: "idle".into(), performance: performance.into(), ..default() }
}

#[test]
fn every_field_of_an_actor_belongs_to_the_cut_or_to_the_actor() {
    // A new field has to be put on one of the two sides. Most belong to the cut, so those are the ones listed here.
    let free = |value: &dyn PartialReflect, group: &Group| -> Vec<String> {
        for name in group.fixed {
            assert!(fields(value).iter().any(|(n, _)| n == name), "{} has no field {name}", group.name);
        }
        for (name, field) in fields(value) {
            assert!(text(field).is_some(), "{}.{name} cannot be written", group.name);
        }
        fields(value).into_iter().map(|(n, _)| n).filter(|n| !group.is_fixed(n)).collect()
    };
    assert_eq!(free(&IlTeatrinoTrack::default(), &TRACK), ["start", "via", "via_t", "end", "clip", "start_sec", "end_sec", "clothing"]);
    assert_eq!(free(&IlTeatrinoPose::default(), &POSE), ["preset", "bone_overrides"]);
    assert_eq!(free(&IlTeatrinoPoseVariation::default(), &VARIATION), ["seed", "max_deg", "joints", "group_seed", "group_max_deg"]);
    assert_eq!(
        free(&IlTeatrinoCharacter::default(), &CHARACTER).join(" "),
        "clip previous transition fade speed once in_place layer mask weight face face_limits performance blink gaze_x gaze_y tint contacts"
    );
    assert_eq!(
        free(&IlTeatrinoWardrobe::default(), &WARDROBE).join(" "),
        "top bottom prop_hand_r eye_expr mouth_expr brow_expr fx_blush fx_tears fx_sweat skin_texture skin_color hair_color eye_color lip_color top_color bottom_color sheen_preset"
    );
    assert_eq!(free(&IlTeatrinoLightKey::default(), &LIGHT), ["start_intensity", "end_intensity", "start_color", "end_color"]);
}

#[test]
fn values_come_back_exactly() {
    let own = IlTeatrinoTrack { start: Vec3::new(0.1, -2.7182817, 1e-7), end_sec: 0.3, clip: "a \"b\"\\ null".into(), ..default() };
    let back = over(&IlTeatrinoTrack::default(), Some(&all(&own, &TRACK)));
    assert_eq!(back, own);
    let v = IlTeatrinoPoseVariation { seed: u64::MAX, max_deg: 1. / 3., ..default() };
    assert_eq!(over(&IlTeatrinoPoseVariation::default(), Some(&all(&v, &VARIATION))), v);
    assert_eq!(text(&f32::NAN), None);
    assert_eq!(text(&Vec3::new(0., f32::INFINITY, 0.)), None);
}

#[test]
fn two_cuts_show_one_actor_in_their_own_way() {
    let mut app = stage();
    let (a, b) = (cut(&mut app, 1, "a"), cut(&mut app, 2, "b"));
    cut(&mut app, 3, "c");
    let actor = (
        SceneNodeId(9),
        Transform::from_xyz(5., 0., 0.),
        IlTeatrinoTrack::default(),
        IlTeatrinoPose::default(),
        character("{}"),
        IlTeatrinoWardrobe::default(),
    );
    let e = app.world_mut().spawn(actor).id();
    let holds = r#"{"version":3,"look":[{"frame":0,"at":"camera"}]}"#;
    set_on(
        &mut app,
        a,
        9,
        &[
            ("shown", json!(true)),
            ("track.start", json!([1, 0, 0])),
            ("track.end", json!([2, 0, 0])),
            ("pose.bone_overrides", json!("head=0,40,0")),
            ("wardrobe.top", json!("coat.glb")),
        ],
    );
    set_on(
        &mut app,
        b,
        9,
        &[("shown", json!(true)), ("character.performance", json!(holds)), ("character.clip", json!("walk")), ("character.avatar", json!("Someone"))],
    );
    let seen = |app: &App| {
        let w = app.world();
        let (t, c) = (w.get::<Shown<IlTeatrinoTrack>>(e).unwrap(), w.get::<Shown<IlTeatrinoCharacter>>(e).unwrap());
        let shown = Some(&t.cut) == w.resource::<ActiveCutState>().cut_name.as_ref();
        (
            shown,
            t.start.x,
            w.get::<Shown<IlTeatrinoPose>>(e).unwrap().bone_overrides.clone(),
            c.clip.clone(),
            c.performance.clone(),
            w.get::<Shown<IlTeatrinoWardrobe>>(e).unwrap().top.clone(),
        )
    };
    let in_a = (true, 1., "head=0,40,0".into(), "idle".into(), "{}".into(), "coat.glb".into());
    let in_b = (true, 5., String::new(), "walk".into(), holds.into(), String::new());
    for _ in 0..2 {
        go(&mut app, "a");
        assert_eq!(seen(&app), in_a);
        go(&mut app, "b");
        assert_eq!(seen(&app), in_b);
        // Who the actor is does not follow the cut, and without a clip time the clip plays from its start.
        assert_eq!(app.world().get::<Shown<IlTeatrinoCharacter>>(e).unwrap().avatar, "A");
        assert_eq!(app.world().get::<Shown<IlTeatrinoTrack>>(e).unwrap().end_sec, 2.);
        go(&mut app, "c");
        assert!(!seen(&app).0);
    }
    // The scene reaches the cut that sets nothing, and not the one that does.
    app.world_mut().get_mut::<IlTeatrinoCharacter>(e).unwrap().clip = "run".into();
    go(&mut app, "a");
    assert_eq!(seen(&app).3, "run");
    go(&mut app, "b");
    assert_eq!(seen(&app).3, "walk");
    // Clearing a value goes back to the actor.
    set_on(&mut app, b, 9, &[("shown", json!(true))]);
    app.update();
    assert_eq!(seen(&app).3, "run");
    // The actor itself is never touched.
    assert_eq!(app.world().get::<IlTeatrinoPose>(e).unwrap().bone_overrides, "");
}

#[test]
fn unchanged_settings_wake_nothing() {
    #[derive(Resource, Default)]
    struct Changed(usize);
    let mut app = stage();
    let a = cut(&mut app, 1, "a");
    app.world_mut().spawn((SceneNodeId(9), Transform::IDENTITY, IlTeatrinoTrack::default(), IlTeatrinoPose::default(), character("")));
    set_on(&mut app, a, 9, &[("shown", json!(true)), ("character.clip", json!("walk"))]);
    app.init_resource::<Changed>().add_systems(
        Last,
        |c: Query<(), bevy::prelude::Changed<Shown<IlTeatrinoCharacter>>>,
         t: Query<(), bevy::prelude::Changed<Shown<IlTeatrinoTrack>>>,
         mut n: ResMut<Changed>| {
            n.0 = c.iter().count() + t.iter().count();
        },
    );
    go(&mut app, "a");
    assert_eq!(app.world().resource::<Changed>().0, 2);
    for t in [0.2, 0.4] {
        app.world_mut().resource_mut::<ActiveCutState>().t = t;
        app.update();
        assert_eq!(app.world().resource::<Changed>().0, 0);
    }
}

#[test]
fn an_old_scene_plays_the_same_after_it_moved() {
    let mut app = stage();
    let old = |cut: &str, clip: &str| IlTeatrinoTrack {
        cut: cut.into(),
        start: Vec3::X,
        via: Vec3::Y,
        via_t: 0.3,
        end: Vec3::Z,
        clip: clip.into(),
        start_sec: 0.,
        end_sec: 0.,
        clothing: "#ff0000".into(),
    };
    cut(&mut app, 1, "a");
    // Jackdaw's Duplicate leaves two cuts with one name inside, and both showed the actor.
    cut(&mut app, 2, "b");
    cut(&mut app, 3, "b");
    let actors: Vec<_> = [("a", 9), ("b", 10), ("imported", 11)]
        .map(|(cut, id)| app.world_mut().spawn((SceneNodeId(id), Transform::from_xyz(7., 7., 7.), old(cut, cut), character("{}"))).id())
        .into();
    let light = app.world_mut().spawn((SceneNodeId(12), PointLight::default(), IlTeatrinoLightKey { cut: "b".into(), end_intensity: 5., ..default() })).id();
    let slots = |v: &str| [("Paint".to_owned(), v.to_owned())].into();
    let car = material_slots::MaterialSlots { slots: slots("#111111"), cuts: [("a".into(), slots("#222222")), ("gone".into(), slots("#333333"))].into() };
    let car = app.world_mut().spawn((SceneNodeId(13), car)).id();
    let look = |app: &mut App| -> Vec<Vec<IlTeatrinoTrack>> {
        ["a", "b", "imported"]
            .map(|c| {
                go(app, c);
                actors.iter().map(|e| app.world().get::<Shown<IlTeatrinoTrack>>(*e).unwrap().0.clone()).filter(|t| t.cut == c).collect()
            })
            .into()
    };
    let before = look(&mut app);
    assert_eq!(before.iter().map(Vec::len).collect::<Vec<_>>(), [1, 1, 1]);
    let moves = migration(app.world_mut());
    // Two actors, a light and the car, and all three cuts.
    assert_eq!(moves.len(), 7);
    assert!(moves[..3].iter().all(|m| matches!(m, Move::Settings(..))));
    for m in moves {
        apply(app.world_mut(), m);
    }
    assert_eq!(look(&mut app), before);
    let w = app.world();
    assert!(w.get::<IlTeatrinoTrack>(actors[0]).unwrap() == &IlTeatrinoTrack::default());
    // Its cut may still come with a core scene.
    assert_eq!(w.get::<IlTeatrinoTrack>(actors[2]).unwrap().cut, "imported");
    assert!(w.get::<IlTeatrinoLightKey>(light).unwrap().cut.is_empty());
    assert_eq!(w.get::<material_slots::MaterialSlots>(car).unwrap().cuts.keys().collect::<Vec<_>>(), ["gone"]);
    let b = find(app.world_mut(), "3").unwrap();
    let settings = app.world().get::<CutSettings>(b).unwrap();
    assert_eq!(settings.nodes["12"]["light.end_intensity"], "5.0");
    assert_eq!(settings.nodes["12"].len(), 4);
    let a = find(app.world_mut(), "a").unwrap();
    assert_eq!(app.world().get::<CutSettings>(a).unwrap().nodes["13"]["material.Paint"], "\"#222222\"");
    // Nothing is left to move.
    assert!(migration(app.world_mut()).is_empty());
}
/// What the editor does through its document.
pub(crate) fn apply(w: &mut World, m: Move) {
    match m {
        Move::Settings(e, v) => _ = w.entity_mut(e).insert(v),
        Move::Track(e) => _ = w.entity_mut(e).insert(IlTeatrinoTrack::default()),
        Move::Light(e, v) => _ = w.entity_mut(e).insert(v),
        Move::Materials(e, v) => _ = w.entity_mut(e).insert(v),
    }
}

#[test]
fn a_command_finds_the_cut_it_is_for() {
    let mut app = stage();
    let (a, b) = (cut(&mut app, 1, "a"), cut(&mut app, 2, "b"));
    let plain = app.world_mut().spawn((SceneNodeId(8), IlTeatrinoPose::default())).id();
    let actor = app.world_mut().spawn((SceneNodeId(9), IlTeatrinoTrack::default(), character(""))).id();
    set_on(&mut app, a, 9, &[("shown", json!(true)), ("character.clip", json!("walk"))]);
    let w = app.world_mut();
    let aimed = |w: &mut World, active: Option<&str>, name: Option<&str>, node| {
        w.resource_mut::<ActiveCutState>().cut_name = active.map(str::to_owned);
        w.insert_resource(EditCut(name.map(str::to_owned)));
        target(w, node)
    };
    assert_eq!(aimed(w, None, None, actor), Ok(Target::Scene));
    assert_eq!(aimed(w, Some("a"), None, actor), Ok(Target::Cut(a)));
    assert_eq!(read::<IlTeatrinoCharacter>(w, actor).unwrap().clip, "walk");
    assert_eq!(aimed(w, Some("a"), Some("scene"), actor), Ok(Target::Scene));
    assert_eq!(read::<IlTeatrinoCharacter>(w, actor).unwrap().clip, "idle");
    // An actor that this cut does not show would change unseen.
    assert!(aimed(w, Some("b"), None, actor).unwrap_err().contains("not in the active cut b"));
    assert_eq!(aimed(w, Some("a"), Some("b"), actor), Ok(Target::Cut(b)));
    assert_eq!(aimed(w, Some("b"), None, plain), Ok(Target::Cut(b)));
    assert_eq!(find(w, "2"), Ok(b));
    assert!(find(w, "x").unwrap_err().contains("no cut x"));
    w.spawn((SceneNodeId(3), IlTeatrinoCut { name: "a".into(), ..default() }));
    assert!(find(w, "a").unwrap_err().contains("2 cuts are named a"));
    assert_eq!(find(w, "1"), Ok(a));
}

#[test]
fn a_node_without_a_track_can_be_out_of_shot() {
    let mut app = stage();
    app.add_systems(PostUpdate, hide_nodes);
    let (a, _) = (cut(&mut app, 1, "a"), cut(&mut app, 2, "b"));
    let lamp = app.world_mut().spawn((SceneNodeId(9), Visibility::Inherited)).id();
    set_on(&mut app, a, 9, &[("shown", json!(false))]);
    let visible = |app: &App| app.world().get::<stage::preview::PreviewPose>(lamp).map(|p| p.visible);
    go(&mut app, "a");
    assert_eq!(visible(&app), Some(Some(Visibility::Hidden)));
    go(&mut app, "b");
    assert_eq!(visible(&app), None);
}

#[test]
fn wrong_values_are_named_before_anything_is_written() {
    let mut app = stage();
    let e = app.world_mut().spawn((SceneNodeId(9), IlTeatrinoPose::default(), character(""))).id();
    let sun = app.world_mut().spawn((SceneNodeId(10), DirectionalLight::default())).id();
    let w = app.world();
    let no = |e, k: &str, v: Value, why: &str| {
        let found = change::check(w, e, k, &v).unwrap_err();
        assert!(found.contains(why), "{k}: {found}");
    };
    no(e, "shown", json!("yes"), "true or false");
    no(e, "clip", json!("walk"), "a group and a field");
    no(e, "character.avatar", json!("B"), "same in every cut");
    no(e, "character.speed", json!("fast"), "speed must be a number");
    no(e, "character.shoes", json!(1), "no field shoes");
    no(e, "character.performance", json!(r#"{"version":9}"#), "version must be");
    no(e, "character.contacts", json!("hand.L=1"), "write each target");
    no(e, "character.face", json!("JawOpen=2"), "from 0 to 1");
    no(e, "character.weight", json!(2), "from 0 to 1");
    no(e, "wardrobe.top", json!("a.glb"), "no IlTeatrinoWardrobe");
    no(e, "light.start_intensity", json!(1), "no light");
    no(e, "track.start", json!([1, 2]), "three numbers");
    no(e, "pose.bone_overrides", json!("head=1"), "write each joint");
    no(e, "shoes.size", json!(1), "no group shoes");
    no(e, "material.Paint", json!("../x"), "a colour");
    no(sun, "light.end_color", json!("blue"), "#RRGGBB");
    for (e, k, v) in [
        (e, "shown", json!(false)),
        (e, "character.clip", json!("walk")),
        (e, "track.end", json!([1, 2, 3.5])),
        (sun, "light.end_color", json!("#ff0000")),
        (e, "material.Paint", json!("#ff0000")),
    ] {
        assert_eq!(change::check(w, e, k, &v), Ok(()), "{k}");
    }
}

#[test]
fn a_fingerprint_follows_the_picture() {
    let mut app = stage();
    let (a, b) = (cut(&mut app, 1, "a"), cut(&mut app, 2, "b"));
    let e = app.world_mut().spawn((SceneNodeId(9), Name::new("Neo"), Transform::IDENTITY, IlTeatrinoTrack::default(), character(""))).id();
    set_on(&mut app, a, 9, &[("shown", json!(true))]);
    let print = |app: &mut App, cut| state::read(app.world_mut(), cut)["fingerprint"].as_str().unwrap().to_owned();
    let (one, other) = (print(&mut app, a), print(&mut app, b));
    app.world_mut().get_mut::<IlTeatrinoCut>(a).unwrap().notes = "warmer".into();
    app.world_mut().entity_mut(e).insert(Name::new("Smith"));
    assert_eq!(print(&mut app, a), one);
    // The scene reaches this cut, but not the one without the actor.
    app.world_mut().get_mut::<IlTeatrinoCharacter>(e).unwrap().clip = "run".into();
    assert_ne!(print(&mut app, a), one);
    assert_eq!(print(&mut app, b), other);
    // Neither does the order of the names.
    let second = app.world_mut().spawn((SceneNodeId(8), Name::new("A"), IlTeatrinoPose::default())).id();
    let with_two = print(&mut app, a);
    app.world_mut().entity_mut(second).insert(Name::new("Z"));
    assert_eq!(print(&mut app, a), with_two);
    app.world_mut().despawn(second);
    let state = state::read(app.world_mut(), a);
    assert_eq!((&state["nodes"][0]["now"]["character"]["clip"], &state["nodes"][0]["set_here"]), (&json!("run"), &json!({"shown": true})));
    set_on(&mut app, a, 77, &[("character.clip", json!("walk"))]);
    assert!(state::read(app.world_mut(), a)["problems"][0].as_str().unwrap().contains("no node 77"));
}

#[test]
fn clips_are_read_by_the_names_of_their_types() {
    // The types of the editor are not linked, so an app without them has no clip, and says so.
    let mut app = stage();
    app.init_resource::<AppTypeRegistry>().init_resource::<Transport>();
    let e = app.world_mut().spawn((SceneNodeId(9), Visibility::default())).id();
    assert!(clips::read(app.world(), e, "Door").unwrap_err().contains("no clip Door"));
}

/// An actor with one joint, as `index_rigs` leaves it.
fn rigged(app: &mut App, track: IlTeatrinoTrack) -> (Entity, Entity, Entity) {
    let e = app.world_mut().spawn((SceneNodeId(9), Transform::from_xyz(3., 0., 0.), Visibility::Inherited, track, character(""))).id();
    let place = Transform::from_xyz(0., 1., 0.);
    let joint = app.world_mut().spawn((place, ChildOf(e))).id();
    let player = app.world_mut().spawn((AnimationPlayer::default(), AnimationGraphHandle::default(), ChildOf(e))).id();
    let rest = humanoid::AtRest([(joint, place)].into_iter().collect());
    app.world_mut().entity_mut(e).insert((humanoid::RigBindings { players: vec![player], ..default() }, rest));
    (e, joint, player)
}
#[test]
fn an_actor_with_a_way_in_one_cut_stands_still_in_the_others() {
    let mut app = stage();
    app.add_systems(PostUpdate, (constraints::restore, hide_nodes));
    let (a, b) = (cut(&mut app, 1, "a"), cut(&mut app, 2, "b"));
    let (e, joint, player) = rigged(&mut app, IlTeatrinoTrack { cut: EVERYWHERE.into(), ..default() });
    set_on(&mut app, a, 9, &[("track.end", json!([1, 0, 0]))]);
    for _ in 0..2 {
        go(&mut app, "b");
        let w = app.world();
        assert!(w.get::<Shown<IlTeatrinoTrack>>(e).is_none() && w.get::<BoundTrack>(e).is_none() && w.get::<stage::suspend::Suspended>(e).is_none());
        assert_eq!(w.get::<Transform>(joint).unwrap().translation, Vec3::Y);
        go(&mut app, "a");
        // The start is where the scene has the actor. From here on, the clip and a contact move it, and then it leaves the view.
        assert_eq!(app.world().get::<Shown<IlTeatrinoTrack>>(e).unwrap().start, Vec3::X * 3.);
        app.world_mut().entity_mut(e).insert((BoundTrack::test(vec![player]), stage::suspend::Suspended));
        app.world_mut().entity_mut(player).insert(AnimationGraphHandle::default());
        app.world_mut().entity_mut(joint).insert((Transform::from_xyz(0., 0., 9.), constraints::BeforeContact(Transform::from_xyz(0., 0., 5.))));
    }
    go(&mut app, "b");
    assert!(app.world().get::<AnimationGraphHandle>(player).is_none());
    // A clip of its own needs no way: the actor plays where it stands.
    set_on(&mut app, b, 9, &[("character.clip", json!("walk"))]);
    app.update();
    assert_eq!(app.world().get::<Shown<IlTeatrinoTrack>>(e).unwrap().end, Vec3::X * 3.);
    // It can still be out of shot there.
    set_on(&mut app, b, 9, &[("shown", json!(false))]);
    app.update();
    assert_eq!(app.world().get::<stage::preview::PreviewPose>(e).unwrap().visible, Some(Visibility::Hidden));
}
#[test]
fn a_clip_leaves_nothing_behind_for_the_next_cut() {
    let mut app = stage();
    let (a, b) = (cut(&mut app, 1, "a"), cut(&mut app, 2, "b"));
    let (_, joint, _) = rigged(&mut app, IlTeatrinoTrack::default());
    for cut in [a, b] {
        set_on(&mut app, cut, 9, &[("shown", json!(true))]);
    }
    go(&mut app, "a");
    // The clip of the second cut does not move this joint.
    app.world_mut().get_mut::<Transform>(joint).unwrap().translation = Vec3::Z;
    app.update();
    assert_eq!(app.world().get::<Transform>(joint).unwrap().translation, Vec3::Z);
    go(&mut app, "b");
    assert_eq!(app.world().get::<Transform>(joint).unwrap().translation, Vec3::Y);
}
#[test]
fn a_cut_of_the_document_wins_over_the_imported_one() {
    let mut app = stage();
    app.world_mut().spawn((ImportedCut, IlTeatrinoCut { name: "a".into(), ..default() }));
    let mine = cut(&mut app, 1, "a");
    assert_eq!(find(app.world_mut(), "a"), Ok(mine));
}

/// Types with the names that Jackdaw gives its own.
mod editor {
    use super::*;
    macro_rules! part {
        ($name:ident { $($field:ident: $ty:ty),+ }) => {
            #[derive(Component, Reflect, Default, Clone)]
            #[reflect(Component, Default)]
            #[type_path = "jackdaw_animation::clip"]
            pub struct $name { $(pub $field: $ty),+ }
        };
    }
    #[derive(Reflect, Default, Clone)]
    #[type_path = "jackdaw_animation::clip"]
    pub enum LoopMode {
        #[default]
        Clamp,
        Wrap,
    }
    #[derive(Reflect, Default, Clone)]
    #[type_path = "jackdaw_animation::clip"]
    pub enum Interpolation {
        #[default]
        Linear,
        Cubic,
        Step,
    }
    part!(Clip { duration: f32, loop_mode: LoopMode, speed: f32 });
    part!(AnimationTrack { component_type_path: String, field_path: String, interpolation: Interpolation, enabled: bool });
    part!(Vec3Keyframe { time: f32, value: Vec3 });
}
#[test]
fn a_clip_wins_only_where_it_has_keys() {
    use editor::*;
    let mut app = stage();
    app.register_type::<Clip>().register_type::<AnimationTrack>().register_type::<Vec3Keyframe>().add_systems(PostUpdate, (clips::play, hide_nodes).chain());
    let (a, _) = (cut(&mut app, 1, "a"), cut(&mut app, 2, "b"));
    let turn = Some(Quat::from_rotation_y(1.));
    let placed = |cut: &str| stage::preview::PreviewPose {
        rotation: turn,
        visible: Some(Visibility::Hidden),
        ..stage::preview::PreviewPose::empty(SceneNodeId(9), cut, 0.)
    };
    let door = app.world_mut().spawn((SceneNodeId(9), Visibility::default(), stage::core_eval::CorePreview, placed("a"))).id();
    let clip = app.world_mut().spawn((Name::new("Open"), Clip { duration: 2., speed: 1., ..default() }, ChildOf(door))).id();
    let track = |field: &str, how| AnimationTrack {
        component_type_path: "bevy_transform::components::transform::Transform".into(),
        field_path: field.into(),
        interpolation: how,
        enabled: true,
    };
    let t = app.world_mut().spawn((track("translation", Interpolation::Linear), ChildOf(clip))).id();
    for (time, value) in [(2., Vec3::X * 2.), (0., Vec3::ZERO)] {
        app.world_mut().spawn((Vec3Keyframe { time, value }, ChildOf(t)));
    }
    set_on(&mut app, a, 9, &[("clip.name", json!("Open")), ("clip.start_sec", json!(0.5))]);
    app.world_mut().resource_mut::<ActiveCutState>().t = 0.5;
    go(&mut app, "a");
    let pose = app.world().get::<stage::preview::PreviewPose>(door).unwrap();
    // Half of 61 frames is a second, and the clip starts half a second in.
    assert_eq!((pose.translation, pose.rotation, pose.visible), (Some(Vec3::X * 1.5), turn, Some(Visibility::Hidden)));
    // Twice as fast, it still starts where the cut says.
    app.world_mut().get_mut::<Clip>(clip).unwrap().speed = 2.;
    app.world_mut().resource_mut::<ActiveCutState>().t = 0.;
    app.update();
    assert_eq!(app.world().get::<stage::preview::PreviewPose>(door).unwrap().translation, Some(Vec3::X * 0.5));
    // Its keys are part of the picture.
    app.world_mut().get_mut::<CutSettings>(a).unwrap().nodes.values_mut().for_each(|v| _ = v.remove(SHOWN));
    let before = state::read(app.world_mut(), a)["fingerprint"].clone();
    app.world_mut().get_mut::<Clip>(clip).unwrap().speed = 3.;
    assert_ne!(state::read(app.world_mut(), a)["fingerprint"], before);
    // The name of another clip can look like the id of this one.
    app.world_mut().entity_mut(clip).insert(SceneNodeId(77));
    let other = app.world_mut().spawn((Name::new("77"), Clip { duration: 9., ..default() }, ChildOf(door))).id();
    assert_eq!(clips::read(app.world(), door, "77"), clips::read(app.world(), door, "Open"));
    app.world_mut().despawn(other);
    assert_eq!(clips::read(app.world(), door, "Shut").unwrap_err(), "the object has no clip Shut");
    app.world_mut().spawn((track("skew", Interpolation::Step), ChildOf(clip)));
    assert!(clips::read(app.world(), door, "Open").unwrap_err().contains("Transform.skew"));
}

#[test]
fn clearing_needs_the_name_of_a_setting() {
    use change::exists;
    assert!(["shown", "character.clip", "track.via", "light.end_color", "material.Paint", "clip.start_sec"].into_iter().all(exists));
    assert!(!["clip", "character.clp", "character.seed", "track.cut", "shoes.size", "clip.speed", "material."].into_iter().any(exists));
}
#[test]
fn a_cut_that_does_not_exist_is_refused_even_without_a_change() {
    let mut app = stage();
    app.init_resource::<jackdaw_extension::op::OperatorWarnings>();
    let e = app.world_mut().spawn((SceneNodeId(9), character(""))).id();
    app.world_mut().insert_resource(EditCut(Some("typo".into())));
    assert!(!write(app.world_mut(), e, &character("")).unwrap().is_finished());
    assert!(app.world().resource::<jackdaw_extension::op::OperatorWarnings>().0[0].contains("no cut typo"));
}
#[test]
fn a_cut_reports_materials_and_lights_that_only_the_scene_sets() {
    let mut app = stage();
    let a = cut(&mut app, 1, "a");
    let slots = material_slots::MaterialSlots { slots: [("Paint".to_owned(), "#111111".to_owned())].into(), ..default() };
    let car = app.world_mut().spawn((SceneNodeId(9), slots)).id();
    app.world_mut().spawn((SceneNodeId(10), Name::new("Empty")));
    let key = stage::core_eval::IlTeatrinoLightKey { cut: "a".into(), end_intensity: 7., ..default() };
    app.world_mut().spawn((SceneNodeId(11), Name::new("Lamp"), key));
    let plain = app.world_mut().spawn((SceneNodeId(12), Name::new("Sun"), DirectionalLight { illuminance: 5., ..default() })).id();
    let before = state::read(app.world_mut(), a);
    let now = |id: &str| before["nodes"].as_array().unwrap().iter().find(|n| n["id"] == id).map(|n| n["now"].clone());
    assert_eq!((now("9").unwrap()["material"]["Paint"].clone(), now("10")), (json!("#111111"), None));
    assert_eq!((&now("11").unwrap()["light"]["end_intensity"], &now("12").unwrap()["light"]["end_intensity"]), (&json!(7.), &json!(5.)));
    app.world_mut().get_mut::<DirectionalLight>(plain).unwrap().illuminance = 6.;
    let brighter = state::read(app.world_mut(), a)["fingerprint"].clone();
    assert_ne!(brighter, before["fingerprint"]);
    app.world_mut().get_mut::<material_slots::MaterialSlots>(car).unwrap().slots.clear();
    assert_ne!(state::read(app.world_mut(), a)["fingerprint"], brighter);
}
#[test]
fn a_record_of_another_cut_needs_it_on_screen_only_if_an_actor_differs() {
    let mut app = stage();
    app.init_resource::<jackdaw_extension::op::OperatorWarnings>();
    let [a, b] = [(1, "a"), (2, "b")].map(|(id, name)| cut(&mut app, id, name));
    app.world_mut().spawn((SceneNodeId(9), Name::new("Neo"), IlTeatrinoPose::default(), Transform::default()));
    go(&mut app, "a");
    let write = app.world_mut().register_system(crate::write_provenance);
    let path = std::env::temp_dir().join(format!("il-teatrino-record-{}", std::process::id()));
    let mut record = |cut: Entity, node: u64, key: &str| {
        for c in [a, b] {
            app.world_mut().entity_mut(c).remove::<CutSettings>();
        }
        set_on(&mut app, cut, node, &[(key, json!("x"))]);
        let mut params = jackdaw_extension::op::OperatorParameters::default();
        params.insert("cut".into(), "b".into());
        params.insert("path".into(), path.display().to_string().into());
        app.world_mut().run_system_with(write, params).unwrap().is_finished()
    };
    // A light, and a material, which is not in the record.
    assert!(record(a, 10, "light.start_color") && record(b, 9, "material.Paint"));
    // The picture has the pose of a. The one of b would be missing, or the one of a would be in the record of b.
    assert!(!record(b, 9, "pose.preset") && !record(a, 9, "pose.preset"));
    std::fs::remove_file(format!("{}.provenance.json", path.display())).unwrap();
}
#[test]
fn a_light_has_its_own_values_where_a_cut_sets_none() {
    let mut app = stage();
    app.init_resource::<stage::core_eval::CoreFrameState>();
    app.add_systems(PostUpdate, (stage::core_eval::apply_keyed_lights, stage::core_eval::apply_cut_lights).chain());
    let [a, _] = [(1, "a"), (2, "b")].map(|(id, name)| cut(&mut app, id, name));
    let own = (700., Color::linear_rgb(0.123, 0.4, 0.9));
    let light = app.world_mut().spawn((SceneNodeId(9), PointLight { intensity: own.0, color: own.1, ..default() })).id();
    let key = stage::core_eval::IlTeatrinoLightKey { cut: "a".into(), ..default() };
    let old = app.world_mut().spawn((SceneNodeId(10), PointLight { intensity: 3., ..default() }, key)).id();
    let lit = |app: &App, e| app.world().get::<PointLight>(e).map(|l| (l.intensity, l.color)).unwrap();
    set_on(&mut app, a, 9, &[("light.start_intensity", json!(100.))]);
    let mut settings = app.world().get::<CutSettings>(a).cloned().unwrap();
    settings.nodes.insert("10".into(), values(&[("light.start_intensity", json!(100.))]));
    app.world_mut().entity_mut(a).insert(settings);
    go(&mut app, "a");
    // It ends with its own brightness, and has its own colour.
    assert_eq!(lit(&app, light), (100., own.1));
    app.world_mut().resource_mut::<ActiveCutState>().t = 1.;
    app.update();
    assert_eq!(lit(&app, light), own);
    app.world_mut().resource_mut::<ActiveCutState>().t = 0.;
    app.update();
    assert_eq!(state::read(app.world_mut(), a)["nodes"][1]["now"]["light"]["end_intensity"], 700.);
    go(&mut app, "b");
    assert_eq!(lit(&app, light), own);
    // A light with a key keeps the last values, as it always did.
    assert_eq!(lit(&app, old).0, 100.);
    go(&mut app, "a");
    app.world_mut().entity_mut(a).remove::<CutSettings>();
    app.update();
    assert_eq!(lit(&app, light), own);
    // Someone changes the light while a cut has its own value.
    set_on(&mut app, a, 9, &[("light.start_intensity", json!(100.)), ("light.start_color", json!("#ff0000"))]);
    app.update();
    assert_ne!(lit(&app, light).1, own.1);
    app.world_mut().get_mut::<PointLight>(light).unwrap().intensity = 900.;
    app.update();
    go(&mut app, "b");
    assert_eq!(lit(&app, light), (900., own.1));
}
#[test]
fn clearing_a_material_clears_what_an_older_scene_says_about_the_cut() {
    let mut app = stage();
    let a = cut(&mut app, 1, "a");
    let slots = |v: &str| [("Paint".to_owned(), v.to_owned())].into();
    let old = material_slots::MaterialSlots { slots: slots("#111111"), cuts: [("a".into(), slots("#222222")), ("b".into(), slots("#333333"))].into() };
    app.world_mut().spawn((SceneNodeId(9), old));
    let mut plan = |changes: Value| change::plan(app.world_mut(), a, &json!({"nodes": {"9": changes}})).unwrap().materials;
    let left = plan(json!({"material.Paint": null}));
    assert_eq!(left[0].1.cuts.keys().collect::<Vec<_>>(), ["b"]);
    assert!(plan(json!({"shown": false})).is_empty());
}
#[test]
fn a_change_names_a_node_only_once() {
    // Which of the two counts would depend on their order.
    let mut app = stage();
    let a = cut(&mut app, 1, "a");
    app.world_mut().spawn((SceneNodeId(9), Name::new("Car")));
    app.world_mut().spawn((SceneNodeId(10), Name::new("Door")));
    let mut plan = |nodes: Value| change::plan(app.world_mut(), a, &json!({"nodes": nodes})).err();
    let reason = plan(json!({"9": {"track.end": [1, 0, 0]}, "Car": {"track.end": null}})).unwrap();
    assert!(reason.contains("twice"), "{reason}");
    assert_eq!(plan(json!({"9": {"shown": true}, "Door": {"shown": true}})), None);
}
#[test]
fn a_cut_is_not_renamed_while_its_manifest_may_be_missing() {
    let mut app = stage();
    let a = cut(&mut app, 1, "a");
    let rename = json!({"cut": {"name": "z"}});
    assert!(change::plan(app.world_mut(), a, &rename).is_ok());
    app.world_mut().spawn(stage::core_eval::CorePlacementBinding { placement_id: "hero".into() });
    let reason = change::plan(app.world_mut(), a, &rename).err().unwrap();
    assert!(reason.contains("core.load_scene"), "{reason}");
    assert!(change::plan(app.world_mut(), a, &json!({"cut": {"name": "a", "beat": "x"}})).is_ok());
}
#[test]
fn a_cut_is_not_renamed_while_an_older_scene_names_it() {
    let mut app = stage();
    let a = cut(&mut app, 1, "a");
    let may = |app: &mut App| change::plan(app.world_mut(), a, &json!({"cut": {"name": "z"}})).err();
    let slots = |cut: &str| material_slots::MaterialSlots { cuts: [(cut.to_owned(), default())].into(), ..default() };
    app.world_mut().spawn((IlTeatrinoTrack::default(), IlTeatrinoLightKey { cut: "b".into(), ..default() }, slots("b")));
    assert_eq!(may(&mut app), None);
    let track = app.world_mut().spawn(IlTeatrinoTrack { cut: "a".into(), ..default() }).id();
    assert!(may(&mut app).unwrap().contains("open it again"));
    app.world_mut().despawn(track);
    let light = app.world_mut().spawn(IlTeatrinoLightKey { cut: "a".into(), ..default() }).id();
    assert!(may(&mut app).is_some());
    app.world_mut().despawn(light);
    app.world_mut().spawn(slots("a"));
    assert!(may(&mut app).is_some());
}
#[test]
fn a_way_bends_only_at_a_point() {
    let mut app = stage();
    let a = cut(&mut app, 1, "a");
    app.world_mut().spawn((SceneNodeId(9), stage::core_eval::CorePlacementBinding { placement_id: "hero".into() }));
    app.world_mut().spawn((SceneNodeId(10), IlTeatrinoTrack { via_t: 0.5, via: Vec3::X, ..default() }));
    let no = |app: &mut App, node: &str, changes: Value| change::plan(app.world_mut(), a, &json!({"nodes": {node: changes}})).err();
    assert!(no(&mut app, "9", json!({"track.via_t": 0.5})).unwrap().contains("set track.via too"));
    assert_eq!(no(&mut app, "9", json!({"track.via_t": 0.5, "track.via": [1, 0, 0]})), None);
    // Not on the way.
    assert_eq!(no(&mut app, "9", json!({"track.via_t": 1.})), None);
    app.world_mut().spawn((SceneNodeId(11), IlTeatrinoTrack { via: Vec3::X, ..default() }));
    app.world_mut().spawn((SceneNodeId(12), IlTeatrinoTrack::default()));
    assert_eq!(no(&mut app, "11", json!({"track.via_t": 0.3})), None);
    assert!(no(&mut app, "12", json!({"track.via_t": 0.3})).is_some());
    // The track of the actor has a point.
    assert_eq!(no(&mut app, "10", json!({"track.via_t": 0.3})), None);
    // An older track can bend at zero, which is left out when it moves to the cut. Other changes stay possible.
    set_on(&mut app, a, 9, &[("track.via_t", json!(0.5))]);
    assert_eq!(no(&mut app, "9", json!({"shown": false})), None);
}

fn print_of(app: &mut App, cut: Entity) -> Value {
    takes::freeze(app.world_mut(), cut).unwrap()["print"].clone()
}
#[test]
fn a_take_freezes_what_the_cut_shows() {
    let mut app = stage();
    let a = cut(&mut app, 1, "a");
    let e = app.world_mut().spawn((SceneNodeId(9), Name::new("Neo"), character(""), IlTeatrinoTrack::default(), Transform::from_xyz(1., 0., 0.))).id();
    app.world_mut().spawn((SceneNodeId(10), Name::new("Off"), character(""), IlTeatrinoTrack::default(), Transform::IDENTITY));
    let chair = app.world_mut().spawn((SceneNodeId(11), Name::new("Chair"), Transform::IDENTITY)).id();
    set_on(&mut app, a, 9, &[("shown", json!(true)), ("character.clip", json!("walk"))]);
    let frozen = takes::freeze(app.world_mut(), a).unwrap();
    let neo = &frozen["nodes"]["9"];
    assert_eq!((&neo["values"]["character.clip"], &neo["values"]["character.fade"]), (&json!("walk"), &json!(0.3)));
    assert_eq!((&neo["set"], &neo["fixed"]["character.avatar"]), (&json!(["character.clip", "shown"]), &json!("A")));
    // Who is not in shot has no part in it.
    assert_eq!(frozen["nodes"]["10"]["values"], json!({"shown": false}));
    let print = frozen["print"].clone();
    app.world_mut().get_mut::<IlTeatrinoCut>(a).unwrap().notes = "x".into();
    assert_eq!(print_of(&mut app, a), print);
    app.world_mut().get_mut::<Transform>(chair).unwrap().translation.x = 2.;
    assert_ne!(print_of(&mut app, a), print);
    app.world_mut().get_mut::<Transform>(chair).unwrap().translation.x = 0.;
    // The same value counts the same, whether the cut sets it or not.
    set_on(&mut app, a, 9, &[("shown", json!(true)), ("character.clip", json!("walk")), ("character.fade", json!(character("").fade))]);
    assert_eq!(print_of(&mut app, a), print);
    app.world_mut().get_mut::<IlTeatrinoCharacter>(e).unwrap().fade = 0.9;
    assert_eq!(print_of(&mut app, a), print);
}
#[test]
fn a_take_comes_back_after_the_scene_has_changed() {
    let mut app = stage();
    let a = cut(&mut app, 1, "a");
    let e = app.world_mut().spawn((SceneNodeId(9), Name::new("Neo"), character(""), IlTeatrinoTrack::default(), Transform::from_xyz(1., 0., 0.))).id();
    let gone = app.world_mut().spawn((SceneNodeId(10), Name::new("Hat"), IlTeatrinoPose::default(), Transform::IDENTITY)).id();
    set_on(&mut app, a, 9, &[("shown", json!(true)), ("character.speed", json!(2.))]);
    let take = takes::freeze(app.world_mut(), a).unwrap();
    // Nothing has changed, so only what was set is set again, and the rest still follows the scene.
    let same = takes::thaw(app.world_mut(), a, &take).unwrap();
    assert_eq!(same.settings, *app.world().get::<CutSettings>(a).unwrap());
    assert!(same.notes.is_empty() && same.lens.is_none(), "{:?}", same.notes);

    let mut neo = app.world_mut().get_mut::<IlTeatrinoCharacter>(e).unwrap();
    (neo.clip, neo.avatar) = ("run".into(), "B".into());
    app.world_mut().get_mut::<Transform>(e).unwrap().translation.x = 5.;
    app.world_mut().get_mut::<IlTeatrinoCut>(a).unwrap().start_eye = Vec3::splat(9.);
    app.world_mut().get_mut::<IlTeatrinoCut>(a).unwrap().notes = "mine".into();
    app.world_mut().despawn(gone);
    app.world_mut().spawn((SceneNodeId(12), Name::new("Lamp"), PointLight::default(), Transform::IDENTITY));
    app.world_mut().entity_mut(a).insert(CutSettings::default());
    let back = takes::thaw(app.world_mut(), a, &take).unwrap();
    let neo = &back.settings.nodes["9"];
    assert_eq!((neo["character.clip"].as_str(), neo["character.speed"].as_str(), neo["track.start"].as_str()), ("\"idle\"", "2.0", "[1.0,0.0,0.0]"));
    assert!(!neo.contains_key("character.fade"));
    assert_eq!((back.cut.start_eye, back.cut.notes.as_str(), back.cut.name.as_str()), (Vec3::ZERO, "mine", "a"));
    let notes = back.notes.join("; ");
    for part in ["Hat is no longer", "Lamp is new", "Neo has another character.avatar"] {
        assert!(notes.contains(part), "{notes}");
    }
}
#[test]
fn an_actor_can_lose_its_track_after_a_take() {
    let mut app = stage();
    let a = cut(&mut app, 1, "a");
    let e = app.world_mut().spawn((SceneNodeId(9), character(""), IlTeatrinoTrack { cut: EVERYWHERE.into(), ..default() }, Transform::IDENTITY)).id();
    set_on(&mut app, a, 9, &[("track.end", json!([1., 0., 0.]))]);
    let take = takes::freeze(app.world_mut(), a).unwrap();
    app.world_mut().entity_mut(e).remove::<IlTeatrinoTrack>();
    assert_eq!(takes::thaw(app.world_mut(), a, &take).unwrap().placed, [e]);
}
#[test]
fn numbers_of_takes_are_not_used_again() {
    let mut all = takes::Takes::default();
    let [one, two] = [json!({"print": "1"}), json!({"print": "2"})];
    assert_eq!((all.keep(&one), all.keep(&two), all.keep(&one), all.current), (1, 2, 1, 1));
    all.takes.remove("2");
    assert_eq!((all.keep(&two), all.last), (3, 3));
    // The current one counts first if two have the same settings.
    all.takes.insert("1".into(), two.to_string());
    all.current = 3;
    assert_eq!((all.with(&json!("2")), all.with(&json!("9"))), (Some(3), None));
    all.current = 0;
    assert_eq!(all.with(&json!("2")), Some(1));
}
#[test]
fn a_node_in_the_preview_counts_where_it_belongs() {
    use stage::preview::{PreviewLayer, PreviewRecord};
    let mut app = stage();
    let a = cut(&mut app, 1, "a");
    let e = app.world_mut().spawn((SceneNodeId(9), Name::new("Cube"), Transform::from_xyz(1., 0., 0.))).id();
    let print = print_of(&mut app, a);
    let [authored, written] = [1., 5.].map(|x| Transform::from_xyz(x, 0., 0.));
    app.world_mut().entity_mut(e).insert(written);
    let record =
        PreviewRecord { entity: e, authored_transform: authored, authored_visibility: default(), written_transform: written, written_visibility: default() };
    app.world_mut().insert_resource(PreviewLayer { by_node: [(SceneNodeId(9), record)].into_iter().collect(), ..default() });
    assert_eq!(print_of(&mut app, a), print);
    // Someone moves it meanwhile.
    app.world_mut().get_mut::<Transform>(e).unwrap().translation.x = 6.;
    assert_ne!(print_of(&mut app, a), print);
}
#[test]
fn a_copy_takes_the_way_of_the_actor_along() {
    let way = IlTeatrinoTrack { start: Vec3::X, end: Vec3::NEG_X, ..default() };
    let moved = copy::along(way.clone(), Vec3::X);
    assert_eq!((moved.start, moved.via, moved.end), (Vec3::X * 2., Vec3::ZERO, Vec3::ZERO));
    assert_eq!(copy::along(IlTeatrinoTrack { via_t: 0.5, ..way }, Vec3::X).via, Vec3::X);
    // It stands at its node, which was moved.
    assert_eq!(copy::along(default(), Vec3::X), IlTeatrinoTrack::default());
}
#[test]
fn a_take_notices_a_hidden_prop() {
    let mut app = stage();
    let a = cut(&mut app, 1, "a");
    let chair = app.world_mut().spawn((SceneNodeId(11), Name::new("Chair"), Transform::IDENTITY, Visibility::Inherited)).id();
    let take = takes::freeze(app.world_mut(), a).unwrap();
    app.world_mut().entity_mut(chair).insert(Visibility::Hidden);
    assert_ne!(print_of(&mut app, a), take["print"]);
    assert!(takes::thaw(app.world_mut(), a, &take).unwrap().notes[0].contains("other objects"));
}
#[test]
fn a_loaded_take_counts_as_saved_and_sets_no_more_than_it_must() {
    let mut app = stage();
    let a = cut(&mut app, 1, "a");
    let e = app
        .world_mut()
        .spawn((SceneNodeId(9), Name::new("Neo"), character(""), IlTeatrinoTrack { cut: EVERYWHERE.into(), ..default() }, Transform::from_xyz(1., 0., 0.)))
        .id();
    // The clip starts the way of an actor that stands still in other cuts.
    set_on(&mut app, a, 9, &[("character.clip", json!("walk"))]);
    let take = takes::freeze(app.world_mut(), a).unwrap();
    assert_eq!(take["nodes"]["9"]["values"]["track.start"], json!([1., 0., 0.]));
    let back = takes::thaw(app.world_mut(), a, &take).unwrap();
    assert_eq!(back.settings, *app.world().get::<CutSettings>(a).unwrap());
    // It moves in the scene. The take keeps its way, and the picture is the same again.
    app.world_mut().get_mut::<Transform>(e).unwrap().translation.x = 5.;
    let back = takes::thaw(app.world_mut(), a, &take).unwrap();
    assert!(back.notes.is_empty(), "{:?}", back.notes);
    app.world_mut().entity_mut(a).insert(back.settings);
    assert_eq!(print_of(&mut app, a), take["print"]);
    // Turning it is seen, because a way has no turn.
    app.world_mut().get_mut::<Transform>(e).unwrap().rotation = Quat::from_rotation_y(1.);
    assert!(takes::thaw(app.world_mut(), a, &take).unwrap().notes[0].contains("Neo was moved"));
}
#[test]
fn work_on_an_actor_out_of_shot_is_not_saved_yet() {
    let mut app = stage();
    let a = cut(&mut app, 1, "a");
    app.world_mut().spawn((SceneNodeId(9), character(""), IlTeatrinoTrack::default(), Transform::IDENTITY));
    let mut all = takes::Takes::default();
    let before = takes::freeze(app.world_mut(), a).unwrap();
    all.keep(&before);
    assert!(all.has(&before));
    set_on(&mut app, a, 9, &[("character.speed", json!(3.))]);
    let after = takes::freeze(app.world_mut(), a).unwrap();
    assert_eq!(after["print"], before["print"]);
    assert!(!all.has(&after));
}
#[test]
fn undo_gives_no_number_back() {
    let mut app = stage();
    let a = cut(&mut app, 1, "a");
    app.world_mut().get_resource_or_init::<takes::Numbers>().0.insert("1".into(), 4);
    assert_eq!(takes::open(app.world_mut(), a).keep(&json!({"print": "x"})), 5);
}

#[test]
fn takes_from_before_a_scene_change_are_marked_step_by_step() {
    use compare::Marks;
    let mut app = stage();
    let shot = cut(&mut app, 1, "a");
    let actor =
        app.world_mut().spawn((SceneNodeId(9), Name::new("Neo"), Transform::default(), IlTeatrinoTrack { cut: "*".into(), ..default() }, character(""))).id();
    app.update();
    let mut takes = takes::Takes::default();
    for clip in ["idle", "walk"] {
        set_on(&mut app, shot, 9, &[("character.clip", json!(clip))]);
        takes.keep(&takes::freeze(app.world_mut(), shot).unwrap());
    }
    let other = cut(&mut app, 2, "b");
    app.world_mut().entity_mut(shot).insert(takes.clone());
    app.world_mut().entity_mut(other).insert(takes);
    let look = |app: &mut App, cut: Entity| {
        Marks::look(app.world_mut(), cut, std::time::Duration::ZERO);
        app.world().resource::<Marks>().all.clone()
    };
    assert_eq!(look(&mut app, shot), [(1, vec![])].into());
    let marks = |app: &mut App| (0..2).map(|_| look(app, shot)).last().unwrap();
    assert_eq!(marks(&mut app), [(1, vec![]), (2, vec![])].into());
    app.world_mut().get_mut::<Transform>(actor).unwrap().rotation = Quat::from_rotation_y(1.);
    let found = marks(&mut app);
    let take = app.world().get::<takes::Takes>(shot).unwrap().get(1).unwrap();
    assert!(found[&1][0].contains("Neo was moved") && found[&1] == found[&2], "{found:?}");
    assert_eq!(found[&1], compare::since(app.world_mut(), shot, &take));
    // Another cut starts again.
    assert_eq!(look(&mut app, other).into_keys().collect::<Vec<_>>(), [1]);
    assert_eq!(app.world().resource::<Marks>().cut, Some(other));
}

#[test]
fn settings_for_other_cuts_are_listed_before_anything_changes() {
    let mut app = stage();
    let all = ["a", "b", "c", "d"].iter().zip(1..).map(|(n, i)| cut(&mut app, i, n)).collect::<Vec<_>>();
    app.world_mut().spawn((SceneNodeId(9), Name::new("Neo"), IlTeatrinoTrack { cut: "*".into(), ..default() }, character("")));
    app.world_mut().get_mut::<IlTeatrinoCut>(all[0]).unwrap().start_fov = 33.;
    set_on(&mut app, all[0], 9, &[("character.clip", json!("walk"))]);
    set_on(&mut app, all[1], 9, &[("character.clip", json!("run")), ("character.face", json!("smile=1"))]);
    set_on(&mut app, all[2], 9, &[("character.clip", json!("walk"))]);
    let settings = json!({"cut": ["start_fov"], "nodes": {"Neo": ["character.clip", "character.face"]}});
    let lines = |plan: &spread::Plan| {
        let line = |r: &Value| format!("{} {} {} {} {}", r["cut"].as_str().unwrap(), r["setting"].as_str().unwrap(), r["old"], r["new"], r["from_the_scene"]);
        plan.rows.iter().map(line).collect::<Vec<_>>()
    };
    let to = spread::others(app.world_mut(), all[0], Some(r#"["c", "b"]"#)).unwrap();
    let plan = spread::plan(app.world_mut(), all[0], &settings, &to).unwrap();
    // The face is that of the scene in the first cut, so it is that of the scene there too.
    let wanted =
        ["b cut.start_fov 0.0 33.0 false", r#"b character.clip "run" "walk" false"#, r#"b character.face "smile=1" "" true"#, "c cut.start_fov 0.0 33.0 false"];
    assert_eq!(lines(&plan), wanted);
    assert_eq!(app.world().get::<IlTeatrinoCut>(all[1]).unwrap().start_fov, 0.);
    let same = |app: &mut App| spread::plan(app.world_mut(), all[0], &settings, &to).unwrap().code;
    assert_eq!(same(&mut app), plan.code);
    // Anything new in a cut that would change makes the code old, also what is not in the list. Another cut does not.
    app.world_mut().get_mut::<IlTeatrinoCut>(all[3]).unwrap().end_fov = 5.;
    assert_eq!(same(&mut app), plan.code);
    app.world_mut().get_mut::<IlTeatrinoCut>(all[2]).unwrap().end_fov = 5.;
    assert_ne!(same(&mut app), plan.code);
    let mut why = |settings: Value, to: Option<&str>| {
        let w = app.world_mut();
        spread::others(w, all[0], to).and_then(|to| spread::plan(w, all[0], &settings, &to)).map(|p| p.rows.len()).unwrap_err()
    };
    let face = || json!({"nodes": {"9": ["character.face"]}});
    assert!(why(face(), Some("c")).contains("have these settings already"));
    assert!(why(face(), Some("a")).contains("the settings come from"));
    assert!(why(face(), Some("nobody")).contains("nobody"));
    assert!(why(json!({"cut": ["name"]}), None).contains("a name of its own"));
    assert!(why(json!({"lens": ["zoom"]}), None).contains("no field zoom"));
    assert!(why(json!({"nodes": {"Neo": ["character.avatar"]}}), None).contains("no such setting"));
    assert!(why(json!({"nodes": {"Neo": ["shown"], "9": ["shown"]}}), None).contains("here twice"));
    // A note is no part of the picture, but the list was made without it.
    let w = app.world_mut();
    let before = spread::plan(w, all[0], &settings, &to).unwrap().code;
    w.get_mut::<IlTeatrinoCut>(all[1]).unwrap().notes = "new".into();
    assert_ne!(spread::plan(w, all[0], &settings, &to).unwrap().code, before);
    let broken = [("9".to_owned(), [("character.clip".to_owned(), "walk".to_owned())].into())].into();
    app.world_mut().entity_mut(all[0]).insert(CutSettings { nodes: broken });
    let mut why = |settings: Value, to: Option<&str>| {
        let w = app.world_mut();
        spread::others(w, all[0], to).and_then(|to| spread::plan(w, all[0], &settings, &to)).map(|p| p.rows.len()).unwrap_err()
    };
    // Reading it as nothing would clear the clip in the other cuts.
    assert!(why(json!({"nodes": {"Neo": ["character.clip"]}}), None).contains("Neo character.clip: its value in this cut is damaged"));
    for bad in [json!({}), json!([]), json!({"cut": {"start_fov": 3}}), json!({"cut": []}), json!({"nodes": ["Neo"]})] {
        assert!(why(bad, None).contains("settings must be JSON"));
    }
}

#[test]
fn a_new_lens_shows_what_the_cut_showed_before() {
    let mut app = stage();
    let [a, b, c] = [(1, "a"), (2, "b"), (3, "c")].map(|(i, n)| cut(&mut app, i, n));
    let w = app.world_mut();
    for (e, start, end) in [(a, 40., 40.), (b, 30., 20.), (c, 50., 60.)] {
        let mut cut = w.get_mut::<IlTeatrinoCut>(e).unwrap();
        (cut.start_fov, cut.end_fov) = (start, end);
    }
    w.entity_mut(a).insert(camera::IlTeatrinoLens { seed: 7, ..default() });
    let seed = json!({"lens": ["seed"]});
    let plan = spread::plan(w, a, &seed, &[b, c]).unwrap();
    // The new lens is in the list, because it zooms a little differently between start and end.
    let rows: Vec<_> = plan.rows.iter().map(|r| format!("{} {}", r["cut"].as_str().unwrap(), r["setting"].as_str().unwrap())).collect();
    assert_eq!(
        rows,
        [
            "b lens.end_focal_length_mm",
            "b lens.seed",
            "b lens.start_focal_length_mm",
            "c lens.end_focal_length_mm",
            "c lens.seed",
            "c lens.start_focal_length_mm"
        ]
    );
    assert!(plan.rows[0]["old"].is_null() && plan.rows[1]["new"] == 7);
    for (e, (cut, changes)) in [b, c].into_iter().zip(&plan.writes) {
        assert_eq!(*cut, e);
        let own = w.get::<IlTeatrinoCut>(e).unwrap();
        let lens = changes.lens.as_ref().unwrap();
        assert_eq!(lens.seed, 7);
        for t in [0., 1.] {
            let [before, after] = [None, Some(lens)].map(|l| camera::sample_cut_camera(own, l, t, None).fov_deg);
            assert!((before - after).abs() < 1e-3, "{before} {after}");
        }
    }
    // An angle that is missing is drawn as another one.
    for (start, end) in [(40., 0.), (0., 30.), (0., 0.), (1., 1.), (178., 2.)] {
        let own = IlTeatrinoCut { start_fov: start, end_fov: end, duration_frames: 61, ..default() };
        let lens = camera::IlTeatrinoLens::of_cut(&own);
        for t in [0., 1.] {
            let [before, after] = [None, Some(&lens)].map(|l| camera::sample_cut_camera(&own, l, t, None).fov_deg);
            assert!((before - after).abs() < 1e-3, "{start} {end} at {t}: {before} {after}");
        }
    }
    // Another sensor needs another focal length for the same picture.
    w.get_mut::<camera::IlTeatrinoLens>(a).unwrap().start_sensor_height_mm = 12.;
    let plan = spread::plan(w, a, &json!({"lens": ["start_sensor_height_mm"]}), &[b]).unwrap();
    let (own, lens) = (w.get::<IlTeatrinoCut>(b).unwrap(), plan.writes[0].1.lens.as_ref().unwrap());
    assert!(lens.start_sensor_height_mm == 12. && plan.rows.iter().any(|r| r["setting"] == "lens.start_focal_length_mm"));
    for t in [0., 1.] {
        let [before, after] = [None, Some(lens)].map(|l| camera::sample_cut_camera(own, l, t, None).fov_deg);
        assert!((before - after).abs() < 1e-3, "{before} {after}");
    }
    // The other way round, a cut without a lens gives what it shows, and not the 50 mm of a new one.
    let plan = spread::plan(w, b, &json!({"lens": ["start_focal_length_mm"]}), &[a]).unwrap();
    let focal = plan.rows[0]["new"].as_f64().unwrap();
    assert!((focal - 44.785).abs() < 0.01, "{focal}");
    // Without a change there is no new lens.
    assert!(spread::plan(w, b, &json!({"lens": ["shake_roll_deg"]}), &[c]).is_err());
}

#[test]
fn a_search_looks_in_names_beats_notes_and_labels() {
    use jackdaw_extension::scene::Tags;
    let cut = IlTeatrinoCut { name: "CUT-01".into(), beat: "Arrival".into(), notes: "[ ] Fix the Hand".into(), ..default() };
    let tags = Tags(vec!["roof".into(), "night".into()]);
    let finds = |label: Option<&str>, text: &str| labels::Search { label: label.map(str::to_owned), text: text.into() }.finds(&cut, Some(&tags));
    assert!(finds(None, "") && finds(None, "cut-") && finds(None, " arr ") && finds(None, "HAND") && finds(None, "oof") && finds(Some("roof"), "arrival"));
    // A label is a whole word, and both have to fit.
    assert!(!finds(Some("oof"), "") && !finds(Some("Roof"), "") && !finds(Some("roof"), "street") && !finds(None, "street"));
    assert!(!labels::Search { label: Some("roof".into()), ..default() }.finds(&cut, None));
}
