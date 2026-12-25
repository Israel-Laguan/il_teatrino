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
