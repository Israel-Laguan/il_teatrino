//! Grip points are in prop metres. The hand frame has a mirrored X axis.
use super::*;
use humanoid::RigBindings;
use il_teatrino_core::{Bends, Gesture, Grasp, HandProfile, Shape, twist_of};
use il_teatrino_model::rig::DIGITS;
use performance::Score;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
pub mod grip;
pub mod interact;
pub mod skin;
/// Left and right hand, measured from the joints that the scene has.
#[derive(Component)]
pub struct HandRig {
    hands: [HandProfile; 2],
    held: [Fit; 2],
    solved: Option<Solved>,
    /// Gestures fitted to the skin of each hand. The others use their preset.
    gestures: [Vec<(Gesture, [Bends; 5])>; 2],
    /// The skin that they were fitted to, and which ones.
    posed: Option<(skin::Parts, [Vec<Gesture>; 2])>,
    /// Where the prop goes at this frame, until `place` moves it there.
    pub prop: Option<(Transform, Option<grip::Carrier>)>,
    /// The cut and the time that the prop was last placed for.
    placed: Option<(String, f32)>,
}
/// The palm-first grips of a prop, with the bars and the skin that they were solved for.
struct Solved {
    bars: Vec<Option<grip::Bar>>,
    skin: skin::Parts,
    grasps: Vec<Option<Grasp>>,
}
/// The digits around a held prop, with the prop's turn in the hand and its shape from the grip point.
#[derive(Clone, Default)]
struct Fit(Quat, Option<Shape>, [[Quat; 3]; 5]);
pub fn measure(
    mut cmds: Commands,
    actors: Query<(Entity, Ref<RigBindings>, Option<Ref<RigProfile>>)>,
    mut removed: RemovedComponents<RigProfile>,
    parents: Query<&ChildOf>,
    transforms: Query<&Transform>,
) {
    let _time = metrics::clock(metrics::Part::Hands);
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
            .with_palm(profile.palm_depth_m)
        });
        cmds.entity(root).insert(HandRig::new(hands));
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
    fn new(hands: [HandProfile; 2]) -> Self {
        Self { hands, held: default(), solved: None, gestures: default(), posed: None, prop: None, placed: None }
    }
    /// The degrees of a gesture from straight digits.
    pub fn gesture(&self, i: usize, gesture: Gesture) -> [Bends; 5] {
        self.gestures[i].iter().find(|(g, _)| *g == gesture).map_or(gesture.bends(), |(_, bends)| *bends)
    }
    pub fn hand(&self, i: usize) -> &HandProfile {
        &self.hands[i]
    }
    /// How far a joint turns from rest to hold the prop.
    pub fn hold(&self, i: usize, digit: usize, segment: usize) -> Quat {
        self.held[i].2[digit][segment]
    }
    // Fitting takes many steps, so keep the result while the prop does not turn in the hand.
    fn close(&mut self, i: usize, prop: Quat, middle: Vec3, shape: Shape) {
        if self.held[i].1.as_ref() != Some(&shape) || self.held[i].0.dot(prop).abs() < 1. - 1e-6 {
            self.held[i] = Fit(prop, None, self.hands[i].close(prop, middle, &shape));
            self.held[i].1 = Some(shape);
        }
    }
    /// How deep the two hands are in each other as they hold a prop, for their places seen from it.
    fn overlap(&self, places: [Transform; 2]) -> f32 {
        let [left, right] =
            [0, 1].map(|i| self.hands[i].volume(&self.held[i].2).into_iter().map(move |(at, r)| (places[i].transform_point(at), r)).collect::<Vec<_>>());
        left.iter().flat_map(|(a, r)| right.iter().map(move |(b, s)| r + s - a.distance(*b))).fold(f32::MIN, f32::max)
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
/// A prop that follows the performance of an actor.
#[derive(Component)]
pub struct Held {
    pub root: Entity,
    path: String,
    /// Where the grip put it. None if it is placed every frame.
    local: Option<Transform>,
}
/// Move the props with holds, after everything that turns a hand.
pub fn place(
    state: Res<ActiveCutState>,
    mut actors: Query<(Entity, &mut HandRig, &RigBindings, &Shown<IlTeatrinoTrack>), Without<stage::suspend::Suspended>>,
    props: Query<(Entity, &Held)>,
    parents: Query<&ChildOf>,
    mut transforms: Query<&mut Transform>,
) {
    let _time = metrics::clock(metrics::Part::Hands);
    for (root, mut hands, rig, track) in &mut actors {
        if Some(&track.cut) != state.cut_name.as_ref() {
            continue;
        }
        hands.placed = Some((track.cut.clone(), state.t));
        let Some((mut to, carrier)) = hands.prop.take() else { continue };
        let Some((e, _)) = props.iter().find(|(_, held)| held.root == root) else { continue };
        if let Some(c) = carrier
            && let Some(hand) = rig.bones.get(["hand.L", "hand.R"][c.hand]).and_then(|e| constraints::world_pose(*e, Some(root), &parents, &transforms))
        {
            // The arm may not reach as far as planned. The prop stays in the hand, except where the hand takes or leaves it: there
            // it is in its place, and what the arm lacks shows as a gap instead of a jump.
            let last = hand.mul_transform(c.held);
            to.translation = to.translation.lerp(last.translation, c.free);
            to.rotation = to.rotation.slerp(last.rotation, c.free);
        }
        if let Ok(mut transform) = transforms.get_mut(e) {
            let scale = transform.scale;
            transform.set_if_neq(Transform { scale, ..to });
        }
    }
}
#[cfg(test)]
impl Held {
    pub fn test(root: Entity) -> Self {
        Self { root, path: String::new(), local: None }
    }
}
pub fn sync(
    mut cmds: Commands,
    server: Res<AssetServer>,
    actors: Query<(Entity, &Score, &RigBindings, &HandRig)>,
    mut props: Query<(Entity, &mut Held, &mut Transform, &ChildOf)>,
) {
    let _time = metrics::clock(metrics::Part::Hands);
    let mut kept = vec![];
    for (e, mut held, mut transform, parent) in &mut props {
        let grip = actors.get(held.root).ok().and_then(|(root, s, r, hands)| Some((s.grip.as_ref()?, root, r, hands)));
        let Some((g, root, _, hands)) = grip.filter(|(g, root, r, _)| g.path == held.path && g.parent(*root, r) == parent.parent()) else {
            cmds.entity(e).despawn();
            continue;
        };
        kept.push(root);
        // A better fit moves the prop. Loading the model again would hide it for some frames.
        let local = (!g.timed()).then(|| g.local(hands));
        if held.local != local {
            if let Some(local) = local {
                *transform = local;
            }
            held.local = local;
        }
    }
    for (root, s, r, hands) in &actors {
        let Some(g) = s.grip.as_ref().filter(|_| !kept.contains(&root)) else { continue };
        let local = g.local(hands);
        cmds.spawn((
            Held { root, path: g.path.clone(), local: (!g.timed()).then_some(local) },
            canonical::PropSocketRoot { base: root, socket: "performance".into(), path: g.path.clone() },
            WorldAssetRoot(server.load(format!("{}#Scene0", g.path))),
            local,
            ChildOf(g.parent(root, r)),
        ));
    }
}
#[cfg(test)]
pub fn plain_hands() -> HandRig {
    HandRig::new([true, false].map(|left| HandProfile::measure(left, [None; 5])))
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
// Local deltas after clip evaluation, persisted with the pose.
#[operator(
    id = "il_teatrino.hand.finger",
    allows_undo = false,
    label = "Finger",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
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
    let Some(root) = one_actor(world, &params, "finger") else { return OperatorResult::Cancelled };
    let (side, digit) = (params.as_str("side").unwrap_or(""), params.as_str("finger").unwrap_or(""));
    if !matches!(side, "left" | "right") || !DIGITS.contains(&digit) {
        return refused(world, "finger", "side must be left or right, and finger one of thumb, index, middle, ring and little");
    }
    let Some(names) = world.get::<RigProfile>(root).and_then(|p| p.finger(side, digit)).cloned() else {
        return refused(world, "finger", &format!("the model names no joints for the {side} {digit}"));
    };
    if let Some(name) = names.iter().find(|n| joint(world, root, n).is_none()) {
        return refused(world, "finger", &format!("the actor has no joint {name}, or several"));
    }
    let hand = hand_profile(world, root, side == "left");
    let limits = hand.finger_limits(DIGITS.iter().position(|d| *d == digit).unwrap());
    let Some([base, middle, tip, spread, oppose]) = limited(world, "finger", &params, ["base", "middle", "tip", "spread", "oppose"], limits) else {
        return OperatorResult::Cancelled;
    };
    let Some(pose) = cuts::read::<IlTeatrinoPose>(world, root) else { return refused(world, "finger", NO_ACTOR) };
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
/// Read angles in degrees, and tell the caller which of them are limited. None if one is not a number.
fn limited<const N: usize>(world: &mut World, what: &str, params: &OperatorParameters, keys: [&str; N], limits: [[f32; 2]; N]) -> Option<[f32; N]> {
    let mut values = keys.map(|k| param_f32(params, k, 0.));
    if values.iter().any(|v| !v.is_finite()) {
        refuse(world, what, "an angle is not a number");
        return None;
    }
    for ((value, key), [low, high]) in values.iter_mut().zip(keys).zip(limits) {
        if *value < low || *value > high {
            refuse(world, what, &format!("{key} is limited to {:.1} degrees instead of {value}", value.clamp(low, high)));
            *value = value.clamp(low, high);
        }
    }
    Some(values)
}
pub fn degrees(q: Quat) -> [f32; 3] {
    let (x, y, z) = q.normalize().to_euler(EulerRot::XYZ);
    [x, y, z].map(f32::to_degrees)
}
#[operator(
    id = "il_teatrino.hand.wrist",
    allows_undo = false,
    label = "Wrist",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        side(String, doc = "left or right"),
        flexion(f64, default = 0.0, doc = "Towards the palm, -70 to 80 degrees. Negative extends."),
        deviation(f64, default = 0.0, doc = "Towards the thumb, -30 to 20 degrees. Negative is towards the little finger."),
        twist(f64, default = 0.0, doc = "Turn a lowered palm forward and up, -80 to 80 degrees. Half is on the forearm.")
    ),
    description = "Bend and turn a wrist in degrees on top of the pose, clip or grip. Each call replaces the hand's offset, and omitting all angles clears it. Values beyond what a wrist can do are limited with a warning."
)]
pub fn wrist(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = one_actor(world, &params, "wrist") else { return OperatorResult::Cancelled };
    let (left, [forearm, hand]) = match params.as_str("side") {
        Some("left") => (true, ["forearm.L", "hand.L"]),
        Some("right") => (false, ["forearm.R", "hand.R"]),
        _ => return refused(world, "wrist", "side must be left or right"),
    };
    let (Some(_), Some(e)) = (joint(world, root, forearm), joint(world, root, hand)) else {
        return refused(world, "wrist", &format!("the actor has no joint {forearm} or {hand}"));
    };
    let Some(angles) = limited(world, "wrist", &params, ["flexion", "deviation", "twist"], il_teatrino_core::WRIST_LIMITS) else {
        return OperatorResult::Cancelled;
    };
    let (Some(pose), Some(place)) = (cuts::read::<IlTeatrinoPose>(world, root), world.get::<Transform>(e)) else { return refused(world, "wrist", NO_ACTOR) };
    let profile = hand_profile(world, root, left);
    let axis = place.translation.normalize_or(profile.along);
    let (preset, spec) = (pose.preset.clone(), set_wrist(&pose.bone_overrides, [forearm, hand], &profile, axis, angles.map(f32::to_radians)));
    commit_pose(world, root, &preset, &spec)
}
/// The pose of an actor without the finger and wrist angles of one hand: its preset and its joints.
pub fn without_offsets(world: &mut World, root: Entity, i: usize) -> Option<(String, String)> {
    let pose = cuts::read::<IlTeatrinoPose>(world, root)?;
    let (forearm, hand) = [("forearm.L", "hand.L"), ("forearm.R", "hand.R")][i];
    let profile = hand_profile(world, root, i == 0);
    let axis = joint(world, root, hand).and_then(|e| world.get::<Transform>(e)).map_or(profile.along, |t| t.translation.normalize_or(profile.along));
    let mut spec = set_wrist(&pose.bone_overrides, [forearm, hand], &profile, axis, [0.; 3]);
    let side = ["left", "right"][i];
    for name in DIGITS.iter().filter_map(|digit| world.get::<RigProfile>(root)?.finger(side, digit)).flatten() {
        spec = without_joint(&spec, name);
    }
    Some((pose.preset.clone(), spec))
}
#[operator(
    id = "il_teatrino.hand.inspect",
    allows_undo = false,
    label = "Inspect hands",
    params(entity(String, doc = "Target name. Omit to use selection."), path(String, doc = "Output file path, ending in .json")),
    writes_disk,
    description = "Write both hands of an actor: palm and fingers as measured, the angles that hand.finger, hand.wrist and pose.set_bone saved, and the gesture and the grip at the current frame."
)]
pub fn inspect_hands(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = one_actor(world, &params, "hands") else { return OperatorResult::Cancelled };
    let Some(frame) = performance::cursor(world) else { return refused(world, "hands", NO_CUT) };
    let Some(rig) = world.get::<HandRig>(root) else { return refused(world, "hands", NOT_READY) };
    let measured = rig.report();
    let saved = world.get::<Shown<IlTeatrinoPose>>(root).map(|p| parse_bone_overrides(&p.bone_overrides)).unwrap_or_default();
    // Joints as x, y and z in degrees. Fingers curl around z and spread around y.
    let angle = |name: &str| saved.iter().rfind(|(n, _)| *n == name).map(|(_, v)| *v);
    let score = world.get::<Score>(root);
    let hands = [("L", "left"), ("R", "right")].into_iter().enumerate().map(|(i, (key, side))| {
        let fingers: serde_json::Map<_, _> = DIGITS
            .iter()
            .filter_map(|digit| {
                let chain = world.get::<RigProfile>(root)?.finger(side, digit)?.each_ref().map(|n| angle(n));
                chain.iter().any(Option::is_some).then(|| (digit.to_string(), json!(chain.map(Option::unwrap_or_default))))
            })
            .collect();
        let beats = score.map(|s| s.gestures[i].as_slice()).unwrap_or_default();
        // The first key counts before its frame too.
        let beat = beats.iter().rfind(|b| b.frame <= frame).or(beats.first()).map(|b| {
            let mix: serde_json::Map<_, _> = b.mix.iter().map(|(g, w)| (g.name().to_owned(), json!(w))).collect();
            json!({"frame": b.frame, "pose": mix, "weight": b.weight})
        });
        let next = beats.iter().find(|b| b.frame > frame).map(|b| b.frame);
        let tracks: Vec<_> = performance::hand_tracks(score, i, frame);
        let offsets = json!({"forearm": angle(&format!("forearm.{key}")), "wrist": angle(&format!("hand.{key}")), "fingers": fingers});
        let hand = json!({"measured": measured[key], "offsets_deg": offsets, "gesture": beat, "next_gesture_frame": next, "gesture_tracks": tracks,
            "grip": score.map(|s| interact::phase(s, i, frame))});
        (key.to_owned(), hand)
    });
    let data = json!({"cut": cuts::origin(world, root), "frame": frame, "hands": hands.collect::<serde_json::Map<_, _>>()});
    write_json(world, &params, "hands", &data)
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
