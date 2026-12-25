//! Grip points are in prop metres. The hand frame has a mirrored X axis.
use super::*;
use humanoid::RigBindings;
use il_teatrino_core::{Grasp, HandProfile, twist_of};
use il_teatrino_model::rig::DIGITS;
use performance::Score;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
pub mod skin;
/// Bars up to twice this thick, in distances from wrist to knuckles, are held as a handle.
const HANDLE: f32 = 0.35;
#[derive(Clone)]
pub struct Grip {
    pub path: String,
    pub pose: Transform,
    pub points: [Option<Vec3>; 2],
    pub half: Vec3,
    pub driver: Option<usize>,
}
fn vector(v: &serde_json::Value) -> Option<Vec3> {
    let p = Vec3::from_array(serde_json::from_value(v.clone()).ok()?);
    p.is_finite().then_some(p)
}
pub fn parse(v: &serde_json::Value) -> Option<Grip> {
    let path = v["path"].as_str()?;
    if !asset_paths::project_model(path) {
        return None;
    }
    let mut points = [None; 2];
    for (i, k) in ["L", "R"].iter().enumerate() {
        if let Some(p) = v.get(*k) {
            points[i] = Some(vector(p)?)
        }
    }
    if points == [None; 2] {
        return None;
    }
    let driver = match v["driver"].as_str() {
        Some("L") => Some(0),
        Some("R") => Some(1),
        None | Some("actor") => None,
        _ => return None,
    };
    if driver.is_some_and(|i| points[i].is_none()) {
        return None;
    }
    let half = vector(&v["half"])?;
    if half.min_element() <= 0. {
        return None;
    }
    let angles = v.get("rotation").map_or(Some(Vec3::ZERO), vector)? * PI / 180.;
    Some(Grip {
        path: path.into(),
        pose: Transform::from_translation(vector(&v["position"])?).with_rotation(Quat::from_euler(EulerRot::XYZ, angles.x, angles.y, angles.z)),
        points,
        half,
        driver,
    })
}
/// Left and right hand, measured from the joints that the scene has.
#[derive(Component)]
pub struct HandRig {
    hands: [HandProfile; 2],
    held: [Fit; 2],
    /// Both hands around a handle, with the half extents and the skin that they were solved for.
    grasps: Option<(Vec3, skin::Parts, [Option<Grasp>; 2])>,
}
/// The digits around a held prop, with the prop's turn in the hand and its size.
#[derive(Clone, Copy, Default)]
struct Fit(Quat, Vec3, [[Quat; 3]; 5]);
pub fn measure(
    mut cmds: Commands,
    actors: Query<(Entity, Ref<RigBindings>, Option<Ref<RigProfile>>)>,
    mut removed: RemovedComponents<RigProfile>,
    parents: Query<&ChildOf>,
    transforms: Query<&Transform>,
) {
    let removed: Vec<_> = removed.read().collect();
    for (root, rig, profile) in &actors {
        if !rig.is_changed() && !profile.as_ref().is_some_and(|p| p.is_changed()) && !removed.contains(&root) {
            continue;
        }
        let profile = RigProfile::or_empty(profile.as_deref());
        let hands = ["L", "R"].map(|side| {
            let hand = rig.bones.get(&format!("hand.{side}"));
            let joint = |name: &String| rest_in(*hand?, *rig.bones.get(name)?, &rig, &parents, &transforms);
            HandProfile::measure(
                side == "L",
                DIGITS.map(|digit| {
                    let [a, b, c] = profile.fingers.get(&format!("{digit}.{side}"))?;
                    Some([joint(a)?, joint(b)?, joint(c)?])
                }),
            )
        });
        cmds.entity(root).insert(HandRig { hands, held: default(), grasps: None });
    }
}
/// A joint in the frame of one above it, with every joint between them at rest.
fn rest_in(above: Entity, mut e: Entity, rig: &RigBindings, parents: &Query<&ChildOf>, transforms: &Query<&Transform>) -> Option<Mat4> {
    let mut m = Mat4::IDENTITY;
    while e != above {
        let t = transforms.get(e).ok()?;
        m = t.with_rotation(rig.rest.get(&e).copied().unwrap_or(t.rotation)).to_matrix() * m;
        e = parents.get(e).ok()?.parent();
    }
    Some(m)
}
impl HandRig {
    pub fn hand(&self, i: usize) -> &HandProfile {
        &self.hands[i]
    }
    /// How far a joint turns from rest to hold the prop.
    pub fn hold(&self, i: usize, digit: usize, segment: usize) -> Quat {
        self.held[i].2[digit][segment]
    }
    // Fitting takes many steps, so keep the result while the prop does not turn in the hand.
    fn close(&mut self, i: usize, prop: Quat, half: Vec3) {
        if self.held[i].1 != half || self.held[i].0.dot(prop).abs() < 1. - 1e-6 {
            self.held[i] = Fit(prop, half, self.hands[i].close(prop, half));
        }
    }
    /// Millimetres and degrees, for reports.
    pub fn report(&self) -> serde_json::Value {
        let round = |v: f32| (f64::from(v) * 10.).round() / 10.;
        let mm = |v: Vec3| v.to_array().map(|c| round(c * 1000.));
        let unit = |v: Vec3| v.to_array().map(|c| (f64::from(c) * 1000.).round() / 1000.);
        let hand = |h: &HandProfile| {
            let digits: serde_json::Map<_, _> = DIGITS
                .iter()
                .zip(h.digits)
                .filter_map(|(name, d)| {
                    let d = d?;
                    let lengths = d.lengths.map(|v| round(v * 1000.));
                    Some((
                        name.to_string(),
                        json!({"knuckle_mm": mm(d.knuckle), "lengths_mm": lengths, "rest_bend_deg": d.bend.map(|v| round(v.to_degrees()))}),
                    ))
                })
                .collect();
            json!({"measured": h.measured, "palm_mm": mm(h.palm), "normal": unit(h.normal), "along": unit(h.along), "across": unit(h.across),
                "width_mm": round(h.width * 1000.), "digits": digits})
        };
        json!({"L": hand(&self.hands[0]), "R": hand(&self.hands[1])})
    }
}
#[derive(Component)]
pub struct Held(Entity, String, Transform);
pub fn sync(mut cmds: Commands, server: Res<AssetServer>, actors: Query<(Entity, &Score, &RigBindings, &HandRig)>, props: Query<(Entity, &Held, &ChildOf)>) {
    for (e, h, parent) in &props {
        if !actors
            .get(h.0)
            .is_ok_and(|(root, s, r, hands)| s.grip.as_ref().is_some_and(|g| g.path == h.1 && g.local(hands) == h.2 && parent.parent() == g.parent(root, r)))
        {
            cmds.entity(e).despawn();
        }
    }
    for (root, s, r, hands) in &actors {
        let Some(g) = &s.grip else { continue };
        let local = g.local(hands);
        let parent = g.parent(root, r);
        if props.iter().any(|(_, h, p)| h.0 == root && h.1 == g.path && h.2 == local && p.parent() == parent) {
            continue;
        }
        cmds.spawn((
            Held(root, g.path.clone(), local),
            canonical::PropSocketRoot { base: root, socket: "performance".into(), path: g.path.clone() },
            WorldAssetRoot(server.load(format!("{}#Scene0", g.path))),
            local,
            ChildOf(parent),
        ));
    }
}
impl Grip {
    fn parent(&self, root: Entity, r: &RigBindings) -> Entity {
        self.driver.and_then(|i| r.bones.get(["hand.L", "hand.R"][i]).copied()).unwrap_or(root)
    }
    fn local(&self, hands: &HandRig) -> Transform {
        if let Some(i) = self.driver {
            let rot = self.pose.rotation;
            Transform::from_translation(hands.hands[i].contact(rot, self.half) - rot * self.points[i].unwrap()).with_rotation(rot)
        } else {
            self.pose
        }
    }
    /// Whether two hands hold a bar along Z that they can wrap. They grip it palm first.
    // shortcut: one hand, wide props and bars along other axes still use `HandProfile::close`. Move them over in PR-010.
    fn handle(&self, hands: &HandRig) -> bool {
        let thick = self.half.x.max(self.half.y);
        self.driver.is_none()
            && self.points.iter().all(Option::is_some)
            && self.half.z > thick
            && hands.hands.iter().all(|h| h.measured && thick <= HANDLE * h.size())
    }
    /// Turn a hand in the prop's frame so that its palm crosses the longest side. At rest the fingers point along X, away from
    /// the body, the palm faces down and the thumb is on the +Z side.
    fn wrist(&self, i: usize, prop: Quat) -> Quat {
        let side = if i == 0 { 1. } else { -1. };
        let quarter = |n: f32| Quat::from_rotation_y(n * FRAC_PI_2);
        // Along X, and for props without a longest side, the palm comes from above.
        let (base, turns): (_, &[f32]) = if self.half.z > self.half.x.max(self.half.y) {
            (Quat::IDENTITY, &[0., 2.])
        } else if self.half.y > self.half.x.max(self.half.z) {
            // Upright, with the thumb at the top and the palm on any of the four sides.
            (Quat::from_mat3(&Mat3::from_cols(Vec3::Z * side, Vec3::X * side, Vec3::Y)), &[0., 1., 2., 3.])
        } else {
            return quarter(-side);
        };
        // Fingers point forward and a little inward, as the arms reach. Fixed to the actor, so a grip never flips while it moves.
        let ahead = |q: Quat| (prop * q * (Vec3::X * side)).dot(Vec3::new(-0.5 * side, 0., 1.));
        turns.iter().map(|n| quarter(*n) * base).max_by(|a, b| ahead(*a).total_cmp(&ahead(*b))).unwrap()
    }
    /// Fit a hand to the prop. Return where the wrist goes, unless this hand carries the prop.
    pub fn target(&self, hands: &mut HandRig, i: usize, primary: Option<Transform>) -> Option<(Vec3, Quat)> {
        let point = self.points[i]?;
        if self.driver == Some(i) {
            hands.close(i, self.pose.rotation, self.half);
            return None;
        }
        let prop = if self.driver.is_some() { primary?.mul_transform(self.local(hands)) } else { self.pose };
        let hand = hands.hands[i];
        // From the measured palm to the one that `wrist` assumes.
        let side = if i == 0 { 1. } else { -1. };
        let level = Quat::from_mat3(&Mat3::from_cols(hand.along * side, -hand.normal, -hand.across)).inverse();
        let turn = self.wrist(i, prop.rotation) * level;
        if self.handle(hands)
            && let Some((half, _, grasps)) = &hands.grasps
            && *half == self.half
            && let Some(grasp) = grasps[i]
        {
            // The palm comes from above. Keep the thumb on the side where `wrist` has it.
            let over = if (turn * hand.across).z < 0. { Quat::from_rotation_z(PI) } else { Quat::from_rotation_x(PI) };
            // No prop has this size, so another grip is fitted again.
            hands.held[i] = Fit(Quat::IDENTITY, Vec3::ZERO, grasp.turns);
            let rot = prop.rotation * (grasp.handle * over).inverse();
            return Some((prop.transform_point(point) - rot * grasp.middle, rot));
        }
        hands.close(i, turn.inverse(), self.half);
        let rot = prop.rotation * turn;
        Some((prop.transform_point(point) - rot * hand.contact(turn.inverse(), self.half), rot))
    }
}
#[cfg(test)]
pub fn plain_hands() -> HandRig {
    HandRig { hands: [true, false].map(|left| HandProfile::measure(left, [None; 5])), held: default(), grasps: None }
}
#[test]
fn grip_alignment() {
    let g = parse(&json!({"path":"props/test.glb","L":[0,0,0],"R":[0,0,0.2],"half":[0.015,0.015,0.18],"position":[0,1,0]})).unwrap();
    for i in 0..2 {
        let mut hands = plain_hands();
        let (p, q) = g.target(&mut hands, i, None).unwrap();
        // The palm lies on the surface, above the grip point.
        let above = p + q * hands.hands[i].palm - g.pose.transform_point(g.points[i].unwrap());
        assert!(above.distance(Vec3::Y * 0.015) < 1e-6, "{above}");
    }
}
#[test]
fn hands_are_measured_at_rest() {
    let mut app = App::new();
    app.add_systems(Update, measure);
    let (mut rig, mut tag) = (RigBindings::default(), serde_json::Map::new());
    let mut joint = |name: String, at: Vec3, turn: f32, parent: Option<Entity>| {
        let e = app.world_mut().spawn(Transform::from_translation(at).with_rotation(Quat::from_rotation_x(turn))).id();
        if let Some(parent) = parent {
            app.world_mut().entity_mut(parent).add_child(e);
        }
        rig.rest.insert(e, Quat::from_rotation_x(turn));
        rig.bones.insert(name, e);
        e
    };
    let hand = joint("hand.L".into(), Vec3::ONE, 0.3, None);
    // Avatars have their own joint between the control and the fingers.
    let native = joint("native".into(), Vec3::ZERO, 0., Some(hand));
    let mut bent = vec![native];
    for (digit, z) in [("index", 0.03), ("little", -0.03)] {
        let mut above = native;
        // A quarter turn puts the curl axis across the palm.
        for (segment, (at, turn)) in [(Vec3::new(0.08, 0., z), -std::f32::consts::PI), (Vec3::X * 0.04, 0.), (Vec3::X * 0.03, 0.)].into_iter().enumerate() {
            above = joint(format!("{digit}{segment}"), at, turn, Some(above));
            bent.push(above);
        }
        tag.insert(format!("{digit}.L"), json!([0, 1, 2].map(|s| format!("{digit}{s}"))));
    }
    let profile = RigProfile::from_tag(&json!({"rig": {"fingers": tag}})).unwrap();
    let root = app.world_mut().spawn((rig, profile)).id();
    app.update();
    let hands = app.world().get::<HandRig>(root).unwrap();
    let first = hands.report();
    assert_eq!((&first["L"]["measured"], &first["R"]["measured"]), (&json!(true), &json!(false)));
    assert_eq!(first["L"]["digits"]["index"]["lengths_mm"], json!([40., 30., 20.]));
    assert_eq!(first["L"]["digits"]["index"]["rest_bend_deg"], json!([0., 0., 0.]));
    assert!(hands.hands[0].palm.distance(Vec3::new(0.052, -0.0268, 0.)) < 1e-4);
    for e in bent {
        app.world_mut().get_mut::<Transform>(e).unwrap().rotate_z(1.);
    }
    app.world_mut().get_mut::<RigBindings>(root).unwrap().set_changed();
    app.world_mut().entity_mut(root).remove::<HandRig>();
    app.update();
    assert_eq!(app.world().get::<HandRig>(root).unwrap().report(), first);
    // Without a profile, no joint is known to be a finger.
    app.world_mut().entity_mut(root).remove::<RigProfile>();
    app.update();
    assert_eq!(app.world().get::<HandRig>(root).unwrap().report()["L"]["measured"], false);
}
#[test]
fn palms_cross_the_longest_side() {
    let at = |half: [f32; 3], turn: f32| {
        let g = json!({"path":"props/test.glb","L":[0,0,0],"R":[0,0,0],"half":half,"position":[0,1,0],"rotation":[0,turn,0]});
        [0, 1].map(|i| parse(&g).unwrap().target(&mut plain_hands(), i, None).unwrap().1)
    };
    let close = |a: Vec3, b: Vec3| assert!(a.distance(b) < 1e-5, "{a} instead of {b}");
    // A bar held in front, whichever way the prop was modelled. Fingers point forward, palms down and thumbs inward.
    for hands in [at([0.2, 0.01, 0.01], 0.), at([0.01, 0.01, 0.2], 90.), at([0.01, 0.01, 0.2], -90.)] {
        for (q, side) in hands.into_iter().zip([1., -1.]) {
            close(q * Vec3::X * side, Vec3::Z);
            close(q * Vec3::NEG_Y, Vec3::NEG_Y);
            close(q * Vec3::Z, Vec3::NEG_X * side);
        }
    }
    // An upright pole. Palms face each other and the thumbs are at the top.
    for (q, side) in at([0.01, 0.2, 0.01], 0.).into_iter().zip([1., -1.]) {
        close(q * Vec3::X * side, Vec3::Z);
        close(q * Vec3::NEG_Y, Vec3::NEG_X * side);
        close(q * Vec3::Z, Vec3::Y);
    }
    // Props along X or without a longest side keep the turn that saved scores were made with.
    for half in [[0.2, 0.01, 0.01], [0.1, 0.1, 0.1]] {
        for (q, y) in at(half, 30.).into_iter().zip([-60f32, 120.]) {
            assert!(q.angle_between(Quat::from_rotation_y(y.to_radians())) < 1e-3);
        }
    }
}

// Local deltas after clip evaluation, persisted with the pose.
#[operator(
    id = "il_teatrino.hand.finger",
    allows_undo = false,
    label = "Finger",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        side(String, doc = "left or right"),
        finger(String, doc = "thumb, index, middle, ring or little"),
        base(f64, default = 0.0, doc = "BASE rotation in degrees"),
        middle(f64, default = 0.0, doc = "MIDDLE rotation in degrees"),
        tip(f64, default = 0.0, doc = "TIP rotation in degrees"),
        spread(f64, default = 0.0, doc = "SPREAD rotation in degrees, -30 to 30"),
        oppose(f64, default = 0.0, doc = "Swing the thumb in front of the palm, 0 to 45 degrees")
    ),
    description = "Set left/right finger curl in degrees on top of the pose or clip. Finger: thumb, index, middle, ring or little. Parameters: base, middle, tip, spread, and oppose for the thumb. Values beyond what a finger can do are limited with a warning."
)]
pub fn finger(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = character(world, &params) else { return OperatorResult::Cancelled };
    let Some(profile) = world.get::<RigProfile>(root) else { return OperatorResult::Cancelled };
    let (side, digit) = (params.as_str("side").unwrap_or(""), params.as_str("finger").unwrap_or(""));
    let Some(names) = profile.finger(side, digit) else {
        return OperatorResult::Cancelled;
    };
    if names.iter().any(|n| joint(world, root, n).is_none()) {
        return OperatorResult::Cancelled;
    }
    let Some(pose) = world.get::<IlTeatrinoPose>(root) else { return OperatorResult::Cancelled };
    let hand = hand_profile(world, root, side == "left");
    let limits = hand.finger_limits(DIGITS.iter().position(|d| *d == digit).unwrap());
    let Some([base, middle, tip, spread, oppose]) = limited(&params, ["base", "middle", "tip", "spread", "oppose"], limits) else {
        return OperatorResult::Cancelled;
    };
    let mut spec = pose.bone_overrides.clone();
    for ((name, curl), splay) in names.iter().zip([base, middle, tip]).zip([spread, 0., 0.]) {
        spec = without_joint(&spec, name);
        if name == &names[0] && oppose != 0. {
            let turn = hand.oppose(oppose.to_radians()) * Quat::from_rotation_y(splay.to_radians()) * Quat::from_rotation_z(curl.to_radians());
            spec = replace_joint(&spec, name, degrees(turn));
        } else if curl != 0. || splay != 0. {
            spec = replace_joint(&spec, name, [0., splay, curl]);
        }
    }
    let preset = pose.preset.clone();
    commit_pose(world, root, &preset, &spec)
}
/// The measured hand, or the mannequin's while the actor has no rig bindings.
fn hand_profile(world: &World, root: Entity, left: bool) -> HandProfile {
    world.get::<HandRig>(root).map_or_else(|| HandProfile::measure(left, [None; 5]), |rig| rig.hands[usize::from(!left)])
}
/// Read angles in degrees. None if one is not a number.
fn limited<const N: usize>(params: &OperatorParameters, keys: [&str; N], limits: [[f32; 2]; N]) -> Option<[f32; N]> {
    let mut values = keys.map(|k| param_f32(params, k, 0.));
    if values.iter().any(|v| !v.is_finite()) {
        return None;
    }
    for ((value, key), [low, high]) in values.iter_mut().zip(keys).zip(limits) {
        if *value < low || *value > high {
            warn!("{key} is limited to {:.1} degrees instead of {value}", value.clamp(low, high));
            *value = value.clamp(low, high);
        }
    }
    Some(values)
}
fn degrees(q: Quat) -> [f32; 3] {
    let (x, y, z) = q.normalize().to_euler(EulerRot::XYZ);
    [x, y, z].map(f32::to_degrees)
}
#[operator(
    id = "il_teatrino.hand.wrist",
    allows_undo = false,
    label = "Wrist",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        side(String, doc = "left or right"),
        flexion(f64, default = 0.0, doc = "Towards the palm, -70 to 80 degrees. Negative extends."),
        deviation(f64, default = 0.0, doc = "Towards the thumb, -30 to 20 degrees. Negative is towards the little finger."),
        twist(f64, default = 0.0, doc = "Turn a lowered palm forward and up, -80 to 80 degrees. Half is on the forearm.")
    ),
    description = "Bend and turn a wrist in degrees on top of the pose, clip or grip. Each call replaces the hand's offset, and omitting all angles clears it. Values beyond what a wrist can do are limited with a warning."
)]
pub fn wrist(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = character(world, &params) else { return OperatorResult::Cancelled };
    let (left, [forearm, hand]) = match params.as_str("side") {
        Some("left") => (true, ["forearm.L", "hand.L"]),
        Some("right") => (false, ["forearm.R", "hand.R"]),
        _ => return OperatorResult::Cancelled,
    };
    let (Some(_), Some(e)) = (joint(world, root, forearm), joint(world, root, hand)) else { return OperatorResult::Cancelled };
    let (Some(place), Some(pose)) = (world.get::<Transform>(e), world.get::<IlTeatrinoPose>(root)) else { return OperatorResult::Cancelled };
    let Some(angles) = limited(&params, ["flexion", "deviation", "twist"], il_teatrino_core::WRIST_LIMITS) else {
        return OperatorResult::Cancelled;
    };
    let profile = hand_profile(world, root, left);
    let axis = place.translation.normalize_or(profile.along);
    let (preset, spec) = (pose.preset.clone(), set_wrist(&pose.bone_overrides, [forearm, hand], &profile, axis, angles.map(f32::to_radians)));
    commit_pose(world, root, &preset, &spec)
}
/// The rig has no twist joints, so the forearm takes half of the twist. Its own bend stays.
fn set_wrist(spec: &str, [forearm, hand]: [&str; 2], profile: &HandProfile, axis: Vec3, [flexion, deviation, twist]: [f32; 3]) -> String {
    let saved = |name: &str| {
        let found = parse_bone_overrides(spec).into_iter().find(|(n, _)| *n == name);
        found.map_or(Quat::IDENTITY, |(_, v)| {
            let [x, y, z] = v.map(f32::to_radians);
            Quat::from_euler(EulerRot::XYZ, x, y, z)
        })
    };
    let moved = |q: Quat| q.angle_between(Quat::IDENTITY) > 1e-3;
    let half = profile.twist(axis, twist / 2.);
    let mut out = without_joint(spec, hand);
    // An earlier call left the same twist on both joints, and editing the elbow since then can change the forearm's.
    // A twist that is far from the hand's is someone's pose.
    let [lower, upper] = [hand, forearm].map(|name| twist_of(saved(name), axis));
    if twist != 0. || (moved(lower) && lower.angle_between(upper) < FRAC_PI_4) {
        let bend = saved(forearm) * upper.inverse();
        out = without_joint(&out, forearm);
        if moved(bend * half) {
            out = replace_joint(&out, forearm, degrees(bend * half));
        }
    }
    let turn = half * profile.bend_wrist(axis, flexion, deviation);
    if moved(turn) { replace_joint(&out, hand, degrees(turn)) } else { out }
}
#[test]
fn wrist_offsets_keep_the_rest_of_the_pose() {
    let read = |spec: &str, bone: &str| parse_bone_overrides(spec).into_iter().find(|(n, _)| *n == bone).map(|(_, v)| Vec3::from(v));
    let near = |found: Option<Vec3>, x: f32, y: f32, z: f32| assert!(found.unwrap().distance(Vec3::new(x, y, z)) < 0.01, "{found:?}");
    for (left, names, side) in [(true, ["forearm.L", "hand.L"], 1.), (false, ["forearm.R", "hand.R"], -1.)] {
        let profile = HandProfile::measure(left, [None; 5]);
        let set = |spec: &str, angles: [f32; 3]| set_wrist(spec, names, &profile, Vec3::X * side, angles.map(f32::to_radians));
        let pose = format!("head=1,2,3;{}=0,-65,0", names[0]);
        // The bend stays while the forearm takes half of the twist, however often it is set.
        let twisted = set(&set(&pose, [0., 0., 30.]), [0., 0., 60.]);
        near(read(&twisted, names[1]), -30., 0., 0.);
        let [x, y, z] = degrees(Quat::from_rotation_y(-65f32.to_radians()) * Quat::from_rotation_x(-30f32.to_radians()));
        near(read(&twisted, names[0]), x, y, z);
        let cleared = set(&twisted, [0.; 3]);
        near(read(&cleared, names[0]), 0., -65., 0.);
        assert_eq!((read(&cleared, "head"), read(&cleared, names[1])), (Some(Vec3::new(1., 2., 3.)), None));
        // Editing the elbow or the hand in between does not hide the forearm's half.
        let elbow = Vec3::from(degrees(Quat::from_rotation_y(-65f32.to_radians()) * Quat::from_rotation_x(-30f32.to_radians()))) - Vec3::Y * 20.;
        for edited in [replace_joint(&twisted, names[0], elbow.into()), replace_joint(&twisted, names[1], [-10., 0., 0.])] {
            let [x, y, z] = read(&set(&edited, [0.; 3]), names[0]).unwrap().to_array().map(f32::to_radians);
            let left = twist_of(Quat::from_euler(EulerRot::XYZ, x, y, z), Vec3::X);
            assert!(left.angle_between(Quat::IDENTITY) < 1e-3, "{edited}");
        }
        // Without a twist the forearm entry is not even rewritten.
        let own = format!("{}=65,0,0", names[0]);
        assert_eq!(set(&set(&own, [40., 10., 0.]), [0.; 3]), own);
        let both = format!("{own};{}=10,0,0", names[1]);
        assert_eq!(set(&both, [0.; 3]), own);
        assert_eq!(set("", [0.; 3]), "");
    }
}
