use super::*;

#[test]
fn contact_preserves_lengths_and_clamps_reach() {
    for goal in [Vec3::new(0., -1.4, 0.3), Vec3::new(0., -4., 0.)] {
        let (joint, end, clamped) = solve_bend(Vec3::ZERO, -Vec3::Y, -2. * Vec3::Y, goal, Vec3::Z, -Vec3::Y).unwrap();
        assert!((joint.length() - 1.).abs() < 1e-5 && (joint.distance(end) - 1.).abs() < 1e-5);
        assert!(end.distance(goal.clamp_length_max(2.)) < 1e-5);
        assert_eq!(clamped, goal.length() > 2.0);
    }
}

#[test]
fn windows_validate_intervals() {
    assert_eq!(window("foot.R@0.1:0.8"), Some(("foot.R", 0.1, 0.8)));
    assert!(window("hand.L@0.9:0.2").is_none());
    assert!(window("head").is_none());
}

#[test]
fn socket_attaches_gun_proxy_with_zero_gap_and_look_at_aim_at_order() {
    let mut app = App::new();
    app.init_resource::<ActiveCutState>();
    app.add_systems(PostUpdate, restore.before(bevy::app::AnimationSystems));
    app.add_systems(PostUpdate, apply.after(bevy::app::AnimationSystems));

    // Agent holding a gun proxy on hand.R (`AGENT-3SHOT`).
    let agent = app.world_mut().spawn((Name::new("agent"), Transform::from_xyz(1.0, 0.0, 2.0))).id();
    let hand_r = app.world_mut().spawn((Name::new("hand.R"), Transform::from_xyz(0.3, 1.2, 0.4), ChildOf(agent))).id();
    let head_a = app.world_mut().spawn((Name::new("head"), Transform::from_xyz(0.0, 1.6, 0.0), ChildOf(agent))).id();
    let gun = app.world_mut().spawn((Name::new("gun"), Transform::IDENTITY)).id();

    let mut rig_a = RigBindings::default();
    rig_a.bones.insert("hand.R".into(), hand_r);
    rig_a.bones.insert("head".into(), head_a);
    app.world_mut().entity_mut(agent).insert((
        rig_a,
        ConstraintRig {
            id: "agent".into(),
            sockets: vec![Socket {
                joint: "hand.R".into(),
                placement_id: "gun".into(),
                offset_m: [0.0, 0.0, 0.05],
                rot_deg: [0.0, 0.0, 0.0],
                offset_mode: SocketOffsetMode::Metric,
            }],
            look_at: None,
            aim_at: None,
            head_size_m: 0.22,
            bone_lengths_m: HashMap::new(),
        },
    ));

    // Watcher looking at agent:head and aiming right arm toward the gun socket.
    let watcher = app.world_mut().spawn((Name::new("watcher"), Transform::from_xyz(1.0, 0.0, 6.0))).id();
    let head_b = app.world_mut().spawn((Name::new("head"), Transform::from_xyz(0.0, 1.6, 0.0), ChildOf(watcher))).id();
    let arm_b = app.world_mut().spawn((Name::new("upper_arm.R"), Transform::from_xyz(-0.2, 1.3, 0.0), ChildOf(watcher))).id();
    let mut rig_b = RigBindings::default();
    rig_b.bones.insert("head".into(), head_b);
    rig_b.bones.insert("upper_arm.R".into(), arm_b);
    app.world_mut().entity_mut(watcher).insert((
        rig_b,
        ConstraintRig {
            id: "watcher".into(),
            sockets: vec![],
            look_at: Some(LookAt { target: RigTarget::Bone("agent:head".into()), joints: vec!["head".into()], weight: 1.0 }),
            aim_at: Some(AimAt { joint: "upper_arm.R".into(), target: RigTarget::Point([1.3, 1.2, 2.45]), axis: "+Z".into() }),
            head_size_m: 0.22,
            bone_lengths_m: HashMap::new(),
        },
    ));

    app.update();

    // Gun proxy attaches with zero gap at hand.R world position + [0, 0, 0.05].
    let gun_pos = app.world().get::<Transform>(gun).unwrap().translation;
    let expected_gun_pos = Vec3::new(1.3, 1.2, 2.45);
    assert!(gun_pos.distance(expected_gun_pos) < 1e-5, "gun gap too large: {gun_pos:?} vs {expected_gun_pos:?}");
    let diag_a = app.world().get::<ConstraintDiagnostics>(agent).unwrap();
    assert_eq!(diag_a.socket_gaps_m.len(), 1);
    assert!(diag_a.socket_gaps_m[0].1 < 1e-5);

    // Watcher LookAt and AimAt converged with near-zero angular error.
    let diag_b = app.world().get::<ConstraintDiagnostics>(watcher).unwrap();
    assert!(diag_b.look_at_error_deg.unwrap() < 0.05);
    assert!(diag_b.aim_at_error_deg.unwrap() < 0.05);
}

#[test]
fn contact_residual_reports_exact_error_for_reachable_and_clamped_targets() {
    let mut app = App::new();
    app.insert_resource(ActiveCutState { cut_name: Some("c".into()), t: 0.5 });
    app.add_systems(PostUpdate, apply);

    let root = app.world_mut().spawn((Name::new("actor"), Transform::IDENTITY, IlTeatrinoCharacter { contacts: "foot.R=0,-3,0".into(), ..default() })).id();
    let thigh = app.world_mut().spawn((Name::new("thigh.R"), Transform::IDENTITY, ChildOf(root))).id();
    let shin = app.world_mut().spawn((Name::new("shin.R"), Transform::from_xyz(0.0, -1.0, 0.0), ChildOf(thigh))).id();
    let foot = app.world_mut().spawn((Name::new("foot.R"), Transform::from_xyz(0.0, -1.0, 0.0), ChildOf(shin))).id();
    let mut rig = RigBindings::default();
    rig.bones.insert("thigh.R".into(), thigh);
    rig.bones.insert("shin.R".into(), shin);
    rig.bones.insert("foot.R".into(), foot);
    app.world_mut().entity_mut(root).insert(rig);

    app.update();
    let diag = app.world().get::<ConstraintDiagnostics>(root).unwrap();
    assert_eq!(diag.contact_residuals.len(), 1);
    let r = &diag.contact_residuals[0];
    assert_eq!(r.limb, "foot.R");
    assert!(r.clamped);
    assert!((r.residual_m - 1.0).abs() < 1e-3, "expected ~1.0m clamped residual, got {}", r.residual_m);
}

#[test]
fn contacts_follow_their_window_and_name_unsupported_anatomy() {
    let mut app = App::new();
    app.insert_resource(ActiveCutState { cut_name: Some("c".into()), t: 0.2 });
    app.add_systems(PostUpdate, (restore, apply).chain());
    let contacts = "foot.R@0:0.5=0,-1.5,0.4;hand.L=0,0,0;hand.R=0.1,0,0;head=0,0,0;foot.L=1,2;foot.L=0,NaN,0";
    let root = app.world_mut().spawn((Name::new("actor"), Transform::IDENTITY, IlTeatrinoCharacter { contacts: contacts.into(), ..default() })).id();
    let mut rig = RigBindings::default();
    let mut joint = |name: &str, y: f32, parent: Entity| {
        let e = app.world_mut().spawn((Name::new(name.to_owned()), Transform::from_xyz(0., y, 0.), ChildOf(parent))).id();
        rig.bones.insert(name.into(), e);
        e
    };
    let thigh = joint("thigh.R", 0., root);
    let shin = joint("shin.R", -1., thigh);
    joint("foot.R", -1., shin);
    // A native twist joint between the mapped joints would make the two-bone solution wrong.
    let arm = joint("upper_arm.R", 0., root);
    let twist = joint("twist", -0.5, arm);
    let forearm = joint("forearm.R", -0.5, twist);
    joint("hand.R", -1., forearm);
    joint("hand.L", 0., root);
    app.world_mut().entity_mut(root).insert(rig);

    app.update();
    let diag = app.world().get::<ConstraintDiagnostics>(root).unwrap();
    assert_eq!(diag.contact_residuals.len(), 1);
    assert!(!diag.contact_residuals[0].clamped && diag.contact_residuals[0].residual_m < 1e-4);
    let problems = [
        "head: unsupported limb or time window",
        "foot.L=1,2: expected a target as x,y,z",
        "foot.L=0,NaN,0: expected a target as x,y,z",
        "hand.L: missing joint upper_arm.L, forearm.L",
        "hand.R: upper_arm.R > forearm.R > hand.R is not a direct joint chain",
    ];
    assert_eq!(diag.contact_problems, problems);
    assert_ne!(app.world().get::<Transform>(thigh).unwrap().rotation, Quat::IDENTITY);

    app.world_mut().resource_mut::<ActiveCutState>().t = 0.6;
    app.update();
    let diag = app.world().get::<ConstraintDiagnostics>(root).unwrap();
    assert!(diag.contact_residuals.is_empty());
    assert_eq!(app.world().get::<Transform>(thigh).unwrap().rotation, Quat::IDENTITY);
}

/// An actor with a left arm along X and a left leg, both of two 1 m bones.
fn limbs(contacts: &str) -> (App, Entity, HashMap<&'static str, Entity>) {
    let mut app = App::new();
    app.insert_resource(ActiveCutState { cut_name: Some("c".into()), t: 0.5 });
    app.add_systems(PostUpdate, (restore, apply).chain());
    let root = app.world_mut().spawn((Name::new("actor"), Transform::IDENTITY, IlTeatrinoCharacter { contacts: contacts.into(), ..default() })).id();
    let mut rig = RigBindings::default();
    let mut joints = HashMap::new();
    let (arm, leg) = (Vec3::X, Vec3::NEG_Y);
    for (name, at, parent) in [
        ("chest", Vec3::Y * 2., None),
        ("upper_arm.L", Vec3::ZERO, Some("chest")),
        ("forearm.L", arm, Some("upper_arm.L")),
        ("hand.L", arm, Some("forearm.L")),
        ("thigh.L", Vec3::Y * 2., None),
        ("shin.L", leg, Some("thigh.L")),
        ("foot.L", leg, Some("shin.L")),
    ] {
        let parent = parent.map_or(root, |p| joints[p]);
        let e = app.world_mut().spawn((Name::new(name), Transform::from_translation(at), ChildOf(parent))).id();
        rig.bones.insert(name.into(), e);
        rig.rest.insert(e, Quat::IDENTITY);
        joints.insert(name, e);
    }
    app.world_mut().entity_mut(root).insert(rig);
    (app, root, joints)
}

#[test]
fn elbows_follow_their_target_and_shoulders_help_only_hands() {
    let run = |contacts: &str| {
        let (mut app, root, joints) = limbs(contacts);
        for _ in 0..3 {
            app.update();
        }
        let at = |name: &str| {
            let (mut e, mut m) = (joints[name], Mat4::IDENTITY);
            while e != root {
                m = app.world().get::<Transform>(e).unwrap().to_matrix() * m;
                e = app.world().get::<ChildOf>(e).unwrap().parent();
            }
            m.w_axis.truncate()
        };
        let diag = app.world().get::<ConstraintDiagnostics>(root).cloned().unwrap_or_default();
        (["upper_arm.L", "forearm.L", "hand.L", "thigh.L", "foot.L"].map(at), diag)
    };
    let near = |a: Vec3, b: Vec3| assert!(a.distance(b) < 1e-3, "{a} instead of {b}");
    // The hand stays on its target while the elbow points up or back.
    for side in [Vec3::Y, Vec3::NEG_Z] {
        let point = Vec3::new(0.7, 2., 0.) + side * 5.;
        let ([_, elbow, hand, ..], _) = run(&format!("hand.L=1.4,2,0;elbow.L={},{},{}", point.x, point.y, point.z));
        near(hand, Vec3::new(1.4, 2., 0.));
        assert!((elbow - Vec3::Y * 2.).dot(side) > 0.7, "{elbow}");
    }
    // Within reach, just out of reach, and too far even with the shoulder's help. Repeated frames do not add up.
    for (x, shoulder, clamped) in [(1.9, 0., false), (2.1, 0.1, false), (3., 0.15, true)] {
        let ([upper, _, hand, ..], diag) = run(&format!("hand.L={x},2,0"));
        near(upper, Vec3::new(shoulder, 2., 0.));
        near(hand, Vec3::new(if clamped { 2.15 } else { x }, 2., 0.));
        assert_eq!(diag.contact_residuals[0].clamped, clamped);
    }
    let ([.., thigh, foot], diag) = run("foot.L=0,-0.1,0");
    near(thigh, Vec3::Y * 2.);
    near(foot, Vec3::ZERO);
    assert!(diag.contact_residuals[0].clamped);
    // An elbow target alone leaves the hand where it is. A missing arm is reported.
    let ([_, elbow, hand, ..], diag) = run("elbow.L@0:0.4=0,9,0;elbow.R=0,0,0");
    near(hand, Vec3::new(2., 2., 0.));
    near(elbow, Vec3::new(1., 2., 0.));
    assert_eq!(diag.contact_problems, ["elbow.R: missing joint hand.R"]);
}

#[test]
fn a_grip_shares_its_twist_with_the_forearm() {
    let (mut app, root, joints) = limbs("");
    let raw = json!({"version":2,"grip":{"path":"props/test.glb","L":[0,0,0],"half":[0.01,0.2,0.01],"position":[0.6,2,1.2]},"tracks":{"gripL":[[0,1]]}});
    let score = performance::read_score(&raw.to_string(), &RigProfile::default()).unwrap().1;
    app.world_mut().entity_mut(root).insert((score, IlTeatrinoTrack { cut: "c".into(), ..default() }, hands::plain_hands()));
    app.update();
    let rotation = |name: &str| app.world().get::<Transform>(joints[name]).unwrap().rotation;
    let twist = |q| il_teatrino_core::twist_of(q, Vec3::X).angle_between(Quat::IDENTITY);
    let world = |names: &[&str]| names.iter().fold(Quat::IDENTITY, |q, n| q * rotation(n));
    // The palm still faces the pole.
    let palm = world(&["chest", "upper_arm.L", "forearm.L", "hand.L"]) * Vec3::NEG_Y;
    assert!(palm.distance(Vec3::NEG_X) < 1e-3, "{palm}");
    assert!(twist(rotation("hand.L")) > 0.3, "the grip needs no twist, so this shows nothing");
    assert!((twist(rotation("forearm.L")) - twist(rotation("hand.L"))).abs() < 1e-3);
    let diag = app.world().get::<ConstraintDiagnostics>(root).unwrap();
    assert!(diag.contact_residuals[0].residual_m < 1e-4);
}

#[test]
fn the_forearm_does_not_flip_when_a_twist_passes_half_a_turn() {
    let (mut app, root, joints) = limbs("");
    app.world_mut().entity_mut(root).insert((IlTeatrinoTrack { cut: "c".into(), ..default() }, hands::plain_hands()));
    let mut last = None;
    let steps = (0..=360).step_by(5).map(|turn| {
        let grip = json!({"path":"props/test.glb","L":[0,0,0],"half":[0.01,0.01,0.01],"position":[0.6,2,1.2],"rotation":[0,0,turn]});
        let raw = json!({"version":2,"grip":grip,"tracks":{"gripL":[[0,1]]}});
        app.world_mut().entity_mut(root).insert(performance::read_score(&raw.to_string(), &RigProfile::default()).unwrap().1);
        app.update();
        let now = app.world().get::<Transform>(joints["forearm.L"]).unwrap().rotation;
        now.angle_between(last.replace(now).unwrap_or(now)).to_degrees()
    });
    let largest = steps.fold(0f32, f32::max);
    assert!(largest < 20., "{largest} degrees at once");
}

/// An actor with two arms that hang, in a place of its own, and a performance.
fn two_arms(grip: serde_json::Value) -> (App, Entity, [Entity; 2], Entity) {
    let mut app = App::new();
    app.insert_resource(ActiveCutState { cut_name: Some("c".into()), t: 0. });
    app.add_systems(PostUpdate, (stage::restore, restore, apply, stage::pose, hands::place).chain());
    app.world_mut().spawn(IlTeatrinoCut { name: "c".into(), duration_frames: 201, ..default() });
    let place = Transform::from_xyz(3., 0., -2.).with_rotation(Quat::from_rotation_y(1.));
    let root = app.world_mut().spawn((Name::new("actor"), place, IlTeatrinoCharacter::default())).id();
    let mut rig = RigBindings::default();
    let mut joint = |app: &mut App, name: String, at: Vec3, turn: Quat, parent: Entity| {
        let e = app.world_mut().spawn((Name::new(name.clone()), Transform::from_translation(at).with_rotation(turn), ChildOf(parent))).id();
        rig.named_bones.push((name.clone(), e));
        rig.bones.insert(name, e);
        rig.rest.insert(e, Quat::IDENTITY);
        e
    };
    let hands = [("L", 1.), ("R", -1.)].map(|(name, side)| {
        // Down, with the elbows a little bent to the front.
        let upper = joint(&mut app, format!("upper_arm.{name}"), Vec3::new(0.18 * side, 1.4, 0.), Quat::from_rotation_z(-1.3 * side), root);
        let lower = joint(&mut app, format!("forearm.{name}"), Vec3::X * 0.28 * side, Quat::from_rotation_y(-0.5 * side), upper);
        joint(&mut app, format!("hand.{name}"), Vec3::X * 0.25 * side, Quat::IDENTITY, lower)
    });
    let raw = json!({"version":3,"grip":grip}).to_string();
    let score = performance::read_score(&raw, &RigProfile::default()).unwrap().1;
    app.world_mut().entity_mut(root).insert((rig, score, IlTeatrinoTrack { cut: "c".into(), ..default() }, hands::plain_hands()));
    let prop = app.world_mut().spawn((hands::Held::test(root), Transform::IDENTITY, ChildOf(root))).id();
    (app, root, hands, prop)
}
/// The place of an entity in the scene at a frame.
fn at(app: &mut App, frame: f32, entities: &[Entity]) -> Vec<Transform> {
    app.world_mut().resource_mut::<ActiveCutState>().t = frame / 200.;
    app.update();
    let place = |e: &Entity| {
        let mut t = *app.world().get::<Transform>(*e).unwrap();
        let mut e = *e;
        while let Some(p) = app.world().get::<ChildOf>(e) {
            e = p.parent();
            t = app.world().get::<Transform>(e).unwrap().mul_transform(t);
        }
        t
    };
    entities.iter().map(place).collect()
}

#[test]
fn a_prop_is_picked_up_passed_on_and_put_down() {
    // In front of the actor, who stands turned in the scene.
    let actor = Transform::from_xyz(3., 0., -2.).with_rotation(Quat::from_rotation_y(1.));
    let place = |x: f32, y: f32, z: f32| actor.transform_point(Vec3::new(x, y, z)).to_array();
    let turn = [0., 1f32.to_degrees() + 90., 0.];
    let grip = json!({"path":"props/test.glb","half":[0.015,0.015,0.2],"L":[0,0,0.1],"R":[0,0,-0.1],
        "holds":[{"hand":"R","start":30,"end":90},{"hand":"L","start":80,"end":150,"approach":20}],
        "carry":[{"frame":0,"by":"world","position":place(-0.1,1.1,0.3),"rotation":turn},{"frame":35,"by":"R"},
            {"frame":85,"by":"L","position":place(0.,1.2,0.3),"rotation":turn},{"frame":140,"by":"world","position":place(0.15,1.,0.3),"rotation":turn}]});
    let (mut app, root, [left, right], prop) = two_arms(grip);
    let all = [left, right, prop];
    let frames: Vec<_> = (0..=400).map(|f| at(&mut app, f as f32 / 2., &all)).collect();
    let gap = |a: Vec3, b: [f32; 3]| a.distance(b.into());
    for f in [0, 60, 70] {
        assert!(gap(frames[f][2].translation, place(-0.1, 1.1, 0.3)) < 1e-4, "frame {}", f as f32 / 2.);
    }
    assert!(gap(frames[170][2].translation, place(0., 1.2, 0.3)) < 1e-3);
    for f in [280, 300, 400] {
        assert!(gap(frames[f][2].translation, place(0.15, 1., 0.3)) < 1e-3, "frame {}", f as f32 / 2.);
    }
    // In between, the prop went with the hand.
    assert!(gap(frames[120][2].translation, place(-0.1, 1.1, 0.3)) > 0.1);
    // Nothing jumps, also when the prop changes hands.
    let fine: Vec<_> = (0..=1600).map(|f| at(&mut app, f as f32 / 8., &all)).collect();
    for (f, pair) in fine.windows(2).enumerate() {
        for (i, name) in ["left hand", "right hand", "prop"].into_iter().enumerate() {
            let (moved, turned) =
                (pair[0][i].translation.distance(pair[1][i].translation), pair[0][i].rotation.angle_between(pair[1][i].rotation).to_degrees());
            assert!(moved < 0.025 && turned < 6., "{name} moves {moved} m and {turned} degrees after frame {}", f as f32 / 8.);
        }
    }
    // While a hand holds on, the prop does not move in it.
    let fixed = |hand: usize, from: usize, to: usize| {
        let inside = |f: usize| frames[f][hand].rotation.inverse() * (frames[f][2].translation - frames[f][hand].translation);
        for f in from..=to {
            assert!(inside(f).distance(inside(from)) < 2e-3, "hand {hand} slips at frame {}", f as f32 / 2.);
        }
    };
    fixed(1, 60, 178);
    fixed(0, 160, 300);
    let diag = app.world().get::<ConstraintDiagnostics>(root).cloned().unwrap_or_default();
    assert!(diag.contact_problems.is_empty(), "{:?}", diag.contact_problems);
    // Any frame looks the same, whichever was shown before.
    for f in [380, 171, 65, 169, 300, 10, 200] {
        for (found, expected) in at(&mut app, f as f32 / 2., &all).iter().zip(&frames[f]) {
            assert!(
                found.translation.distance(expected.translation) < 1e-5 && found.rotation.angle_between(expected.rotation) < 2e-3,
                "frame {}",
                f as f32 / 2.
            );
        }
    }
}

#[test]
fn arms_do_not_jump_when_the_body_turns_away_from_a_prop() {
    // A static prop at several places, while the chest makes a full turn.
    let mut worst = (0f32, String::new());
    for place in [[0.6, 2., 1.2], [0.3, 1.2, 0.5], [0.9, 2.6, 0.4], [-0.4, 1.6, 0.8], [0.3, 0.6, 0.2]] {
        for half in [[0.01, 0.2, 0.01], [0.01, 0.01, 0.2], [0.05, 0.05, 0.05]] {
            let (mut app, root, joints) = limbs("");
            let raw = json!({"version":2,"grip":{"path":"props/test.glb","L":[0,0,0],"half":half,"position":place},"tracks":{"gripL":[[0,1]]}});
            let score = performance::read_score(&raw.to_string(), &RigProfile::default()).unwrap().1;
            app.world_mut().entity_mut(root).insert((score, IlTeatrinoTrack { cut: "c".into(), ..default() }, hands::plain_hands()));
            let mut last: Option<[Quat; 3]> = None;
            for step in 0..=720 {
                let turn = Quat::from_rotation_y((step as f32 / 2.).to_radians());
                app.world_mut().get_mut::<Transform>(joints["chest"]).unwrap().rotation = turn;
                app.update();
                // The one direction where an elbow has no good place.
                let reach = (turn.inverse() * (Vec3::from(place) - Vec3::Y * 2.)).normalize();
                let behind = reach.angle_between(-Vec3::new(0.3, -0.4, 0.85)) < 40f32.to_radians();
                // Seen from the actor, so that every joint counts with those above it.
                let turns = ["upper_arm.L", "forearm.L", "hand.L"].map(|name| {
                    let (mut e, mut q) = (joints[name], Quat::IDENTITY);
                    while e != root {
                        q = app.world().get::<Transform>(e).unwrap().rotation * q;
                        e = app.world().get::<ChildOf>(e).unwrap().parent();
                    }
                    q
                });
                if let Some(last) = last.replace(turns) {
                    for i in 0..3 {
                        let turned = last[i].angle_between(turns[i]).to_degrees();
                        if turned > worst.0 && !behind {
                            worst = (turned, format!("{place:?} {half:?} at {} degrees, joint {i}", step as f32 / 2.));
                        }
                    }
                }
            }
        }
    }
    assert!(worst.0 < 6., "{} degrees at once: {}", worst.0, worst.1);
}

#[test]
fn elbows_point_where_arms_can_bend() {
    let near = |reach: Vec3, expected: Vec3| {
        for (right, mirror) in [(false, Vec3::ONE), (true, Vec3::new(-1., 1., 1.))] {
            let found = elbow(reach * mirror, right) * mirror;
            assert!(found.dot(expected.normalize()) > 0.85 && found.dot(reach.normalize()).abs() < 1e-5, "{found} for {reach}");
        }
    };
    near(Vec3::Z, Vec3::new(0.3, -1., 0.));
    near(Vec3::X, Vec3::new(0., -1., -0.3));
    near(Vec3::NEG_Y, Vec3::new(0.3, 0., -1.));
    near(Vec3::Y, Vec3::new(0.8, 0., 0.7));
}

#[test]
fn a_prop_stays_in_the_scene_while_the_actor_moves() {
    let grip = json!({"path":"props/test.glb","half":[0.015,0.015,0.2],"L":[0,0,0.1],"R":[0,0,-0.1],"holds":[{"hand":"R","start":30,"end":80}],
        "carry":[{"frame":0,"by":"world","position":[0.2,1.1,0.4],"rotation":[0,90,0]},{"frame":35,"by":"R"},
            {"frame":70,"by":"world","position":[0.4,1.1,0.4],"rotation":[0,90,0]}]});
    let (mut app, root, [_, right], prop) = two_arms(grip);
    app.world_mut().entity_mut(root).insert(Transform::IDENTITY);
    // The cut moves the actor. Its own transform stays, as in the editor, so put the shown place on top.
    let mut shown = |f: f32, turn: f32| {
        let place = Transform::from_xyz(f / 200., 0., 0.).with_rotation(Quat::from_rotation_y(turn));
        app.world_mut().entity_mut(root).insert(stage::preview::PreviewPose {
            node_id: None,
            cut: "c".into(),
            t: 0.,
            translation: Some(place.translation),
            rotation: Some(place.rotation),
            scale: None,
            visible: None,
        });
        at(&mut app, f, &[right, prop]).into_iter().map(|t| place.mul_transform(t)).collect::<Vec<_>>()
    };
    for (f, x) in [(0., 0.2), (15., 0.2), (30., 0.2), (35., 0.2), (70., 0.4), (75., 0.4), (150., 0.4)] {
        let found = shown(f, 0.)[1].translation;
        assert!(found.distance(Vec3::new(x, 1.1, 0.4)) < 1e-3, "{found} at frame {f}");
    }
    // An actor that turns does not take the prop by its other side.
    let mut last: Option<Quat> = None;
    for step in -40..=40 {
        let hand = shown(32., step as f32 * 0.05)[0].rotation;
        let turned = hand.angle_between(last.replace(hand).unwrap_or(hand)).to_degrees();
        assert!(turned < 1., "{turned} degrees at step {step}");
    }
}

#[test]
fn a_carried_prop_follows_the_wrist_without_a_jump() {
    let actor = Transform::from_xyz(3., 0., -2.).with_rotation(Quat::from_rotation_y(1.));
    let place = |x: f32| actor.transform_point(Vec3::new(x, 1.1, 0.3)).to_array();
    let turn = [0., 1f32.to_degrees() + 90., 0.];
    let grip = json!({"path":"props/test.glb","half":[0.015,0.015,0.2],"R":[0,0,-0.1],"holds":[{"hand":"R","start":30,"end":80}],
        "carry":[{"frame":0,"by":"world","position":place(-0.1),"rotation":turn},{"frame":35,"by":"R"},{"frame":70,"by":"world","position":place(-0.2),"rotation":turn}]});
    let (mut app, root, [_, right], prop) = two_arms(grip);
    let plain = at(&mut app, 52., &[right, prop]);
    app.world_mut().entity_mut(root).insert(IlTeatrinoPose { bone_overrides: "hand.R=0,0,40".into(), ..default() });
    let bent = at(&mut app, 52., &[right, prop]);
    let inside = |found: &[Transform]| found[0].rotation.inverse() * (found[1].translation - found[0].translation);
    assert!(plain[0].rotation.angle_between(bent[0].rotation) > 0.6, "the offset does nothing");
    assert!(inside(&plain).distance(inside(&bent)) < 1e-4, "the prop does not follow the hand");
    let mut last: Option<Transform> = None;
    for step in 0..=800 {
        let now = at(&mut app, step as f32 / 8., &[prop])[0];
        let before = last.replace(now).unwrap_or(now);
        let (moved, turned) = (before.translation.distance(now.translation), before.rotation.angle_between(now.rotation).to_degrees());
        assert!(moved < 0.025 && turned < 6., "{moved} m and {turned} degrees at frame {}", step as f32 / 8.);
    }
}

#[test]
fn a_prop_that_a_hand_cannot_reach_does_not_jump() {
    let actor = Transform::from_xyz(3., 0., -2.).with_rotation(Quat::from_rotation_y(1.));
    // Further than an arm is long.
    let far = |x: f32| actor.transform_point(Vec3::new(x, 1.1, 0.9)).to_array();
    let turn = [0., 1f32.to_degrees() + 90., 0.];
    let grip = json!({"path":"props/test.glb","half":[0.015,0.015,0.2],"R":[0,0,-0.1],"holds":[{"hand":"R","start":30,"end":80}],
        "carry":[{"frame":0,"by":"world","position":far(-0.1),"rotation":turn},{"frame":35,"by":"R"},{"frame":70,"by":"world","position":far(-0.2),"rotation":turn}]});
    let (mut app, root, [_, right], prop) = two_arms(grip);
    let frames: Vec<_> = (0..=800).map(|step| at(&mut app, step as f32 / 8., &[right, prop])).collect();
    at(&mut app, 35., &[prop]);
    let missing = app.world().get::<ConstraintDiagnostics>(root).unwrap().contact_residuals[0].residual_m;
    assert!(missing > 0.1, "the hand reaches it, so this shows nothing");
    for (step, pair) in frames.windows(2).enumerate() {
        let moved = pair[0][1].translation.distance(pair[1][1].translation);
        assert!(moved < 0.04, "{moved} m after frame {}", step as f32 / 8.);
    }
    // It leaves and arrives where the keys say, and is in the hand in between.
    assert!(frames[35 * 8][1].translation.distance(far(-0.1).into()) < 1e-3 && frames[70 * 8][1].translation.distance(far(-0.2).into()) < 1e-3);
    let inside = |found: &[Transform]| found[0].rotation.inverse() * (found[1].translation - found[0].translation);
    let held = inside(&frames[52 * 8]);
    // The gap only gets smaller, and is gone when the hand has settled after 10 frames.
    let gap = |f: f32| {
        let now = &frames[(f * 8.) as usize];
        now[1].translation.distance(now[0].translation + now[0].rotation * held)
    };
    let gaps: Vec<_> = (0..=40).map(|i| gap(35. + i as f32 / 4.)).collect();
    assert!(gaps[0] > 0.1 && gaps[40] < 1e-3 && gaps.windows(2).all(|g| g[1] < g[0] + 1e-3), "{gaps:?}");
    // A wrist that bends takes the prop along.
    app.world_mut().entity_mut(root).insert(IlTeatrinoPose { bone_overrides: "hand.R=0,0,40".into(), ..default() });
    let bent = at(&mut app, 52., &[right, prop]);
    assert!(bent[0].rotation.angle_between(frames[52 * 8][0].rotation) > 0.6 && inside(&bent).distance(held) < 1e-3);
}

#[test]
fn an_arm_lifts_the_prop_for_the_other_hand() {
    // The arms hang down, so the prop is beside the right hip once the hand has settled.
    let grip = |meet: serde_json::Value| {
        let mut left = json!({"hand":"L","start":80,"end":100,"approach":20});
        left.as_object_mut().unwrap().extend(meet.as_object().unwrap().clone());
        json!({"path":"props/test.glb","half":[0.015,0.015,0.2],"L":[0,0,0.1],"R":[0,0,-0.1],"holds":[{"hand":"R","start":20},left],
            "carry":[{"frame":0,"by":"world","position":[3,1.1,-1.7],"rotation":[0,90,0]},{"frame":20,"by":"R"}]})
    };
    let place = json!({"meet":{"position":[0,1.2,0.3],"rotation":[0,90,0]}});
    let actor = Transform::from_xyz(3., 0., -2.).with_rotation(Quat::from_rotation_y(1.));
    let to = actor.transform_point(Vec3::new(0., 1.2, 0.3));
    let play = |meet| {
        let (mut app, root, [left, right], prop) = two_arms(grip(meet));
        let frames: Vec<_> = (0..=400).map(|f| at(&mut app, f as f32 / 2., &[left, right, prop])).collect();
        let gap = |app: &App| app.world().get::<ConstraintDiagnostics>(root).unwrap().contact_residuals.iter().map(|r| r.residual_m).fold(0., f32::max);
        at(&mut app, 80., &[prop]);
        (frames, gap(&app))
    };
    let ((up, near), (plain, far)) = (play(place), play(json!({})));
    assert!(near < 1e-3 && far > 0.02, "{near} {far}");
    for f in [160, 180, 200] {
        assert!(up[f][2].translation.distance(to) < 2e-3, "frame {}", f as f32 / 2.);
    }
    // Before the other hand comes and long after it left, nothing is different.
    for f in (0..=120).chain(260..=400) {
        assert!(up[f][2].translation.distance(plain[f][2].translation) < 1e-5, "frame {}", f as f32 / 2.);
    }
    // And no jump on the way, seen from the hand that has it.
    for w in up.windows(2).skip(80) {
        assert!(w[0][2].translation.distance(w[1][2].translation) < 0.06);
    }
}

#[test]
fn a_lifted_prop_stays_up_until_the_first_hand_is_off() {
    let [actor, turn] = [
        Transform::from_xyz(3., 0., -2.).with_rotation(Quat::from_rotation_y(1.)),
        Transform::from_rotation(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2)),
    ];
    let to = actor.transform_point(Vec3::new(0., 1.2, 0.3));
    let [x, y, z] = <[f32; 3]>::from((actor.rotation * turn.rotation).to_euler(EulerRot::XYZ)).map(f32::to_degrees);
    // The hand that takes it comes for that, or has held on since before the other one did.
    for (taken, approach) in [(80, 20), (20, 5), (10, 5)] {
        let grip = json!({"path":"props/test.glb","half":[0.015,0.015,0.2],"L":[0,0,0.1],"R":[0,0,-0.1],
            "holds":[{"hand":"R","start":20,"end":85},{"hand":"R","start":150,"end":160},{"hand":"L","start":taken,"approach":approach,"meet":{"position":[0,1.2,0.3],"rotation":[0,90,0]}}],
            "carry":[{"frame":0,"by":"world","position":[3,1.1,-1.7],"rotation":[0,90,0]},{"frame":20,"by":"R"},
                {"frame":80,"by":"L","position":to.to_array(),"rotation":[x,y,z],"settle":10}]});
        let (mut app, _, _, prop) = two_arms(grip);
        let mut off = |f: f32| at(&mut app, f, &[prop])[0].translation.distance(to);
        for f in [75., 80., 82., 85., 90.] {
            assert!(off(f) < 2e-3, "frame {f}: {}", off(f));
        }
        // Then it goes down, and a plain hold does not bring it up again.
        for f in [120., 150., 160.] {
            assert!(off(f) > 0.2, "frame {f}: {}", off(f));
        }
    }
}

#[test]
fn two_lifts_in_a_row_do_not_jump() {
    let meet = |x: f32| json!({"position":[x,1.2,0.3],"rotation":[0,90,0]});
    let left = |start: i32, x: f32| json!({"hand":"L","start":start,"end":start+10,"approach":10,"meet":meet(x)});
    let grip = json!({"path":"props/test.glb","half":[0.015,0.015,0.2],"L":[0,0,0.1],"R":[0,0,-0.1],
        "holds":[{"hand":"R","start":0},left(60,-0.15),left(92,0.15)],"carry":[{"frame":0,"by":"R"}]});
    let (mut app, _, _, prop) = two_arms(grip);
    let actor = Transform::from_xyz(3., 0., -2.).with_rotation(Quat::from_rotation_y(1.));
    let frames: Vec<_> = (0..=1500).map(|f| at(&mut app, f as f32 / 10., &[prop])[0].translation).collect();
    let step = frames.windows(2).map(|w| w[0].distance(w[1])).fold(0., f32::max);
    // The arm moves up to 2 cm in a tenth of a frame, as in any lift this short.
    assert!(step < 0.03, "{step}");
    for (f, x) in [(650, -0.15), (930, 0.15), (1000, 0.15)] {
        assert!(frames[f].distance(actor.transform_point(Vec3::new(x, 1.2, 0.3))) < 2e-3, "frame {}", f / 10);
    }
}
