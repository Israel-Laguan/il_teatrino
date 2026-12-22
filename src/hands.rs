//! Grip points are in prop metres. The hand frame has a mirrored X axis.
use super::*;
use humanoid::RigBindings;
use performance::Score;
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
    let angles = v.get("rotation").map_or(Some(Vec3::ZERO), vector)? * std::f32::consts::PI / 180.;
    Some(Grip {
        path: path.into(),
        pose: Transform::from_translation(vector(&v["position"])?).with_rotation(Quat::from_euler(EulerRot::XYZ, angles.x, angles.y, angles.z)),
        points,
        half,
        driver,
    })
}
fn palm(i: usize) -> Vec3 {
    Vec3::new(if i == 0 { 0.091 } else { -0.091 }, -0.058, 0.)
}
fn wrist(i: usize) -> Quat {
    Quat::from_rotation_y(if i == 0 { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::FRAC_PI_2 })
}
#[derive(Component)]
pub struct Held(Entity, String, Transform);
pub fn sync(mut cmds: Commands, server: Res<AssetServer>, actors: Query<(Entity, &Score, &RigBindings)>, props: Query<(Entity, &Held, &ChildOf)>) {
    for (e, h, parent) in &props {
        if !actors.get(h.0).is_ok_and(|(root, s, r)| s.grip.as_ref().is_some_and(|g| g.path == h.1 && g.local() == h.2 && parent.parent() == g.parent(root, r)))
        {
            cmds.entity(e).despawn();
        }
    }
    for (root, s, r) in &actors {
        let Some(g) = &s.grip else { continue };
        let parent = g.parent(root, r);
        if props.iter().any(|(_, h, p)| h.0 == root && h.1 == g.path && h.2 == g.local() && p.parent() == parent) {
            continue;
        }
        cmds.spawn((
            Held(root, g.path.clone(), g.local()),
            canonical::PropSocketRoot { base: root, socket: "performance".into(), path: g.path.clone() },
            WorldAssetRoot(server.load(format!("{}#Scene0", g.path))),
            g.local(),
            ChildOf(parent),
        ));
    }
}
impl Grip {
    fn parent(&self, root: Entity, r: &RigBindings) -> Entity {
        self.driver.and_then(|i| r.bones.get(["hand.L", "hand.R"][i]).copied()).unwrap_or(root)
    }
    fn local(&self) -> Transform {
        if let Some(i) = self.driver {
            let rot = self.pose.rotation;
            Transform::from_translation(palm(i) - rot * self.points[i].unwrap()).with_rotation(rot)
        } else {
            self.pose
        }
    }
    pub fn target(&self, i: usize, primary: Option<Transform>) -> Option<(Vec3, Quat)> {
        if self.driver == Some(i) {
            return None;
        }
        let prop = if self.driver.is_some() { primary?.mul_transform(self.local()) } else { self.pose };
        let rot = prop.rotation * wrist(i);
        Some((prop.transform_point(self.points[i]?) - rot * palm(i), rot))
    }
    // Fit a circular finger arc to the handle's cross-section and pad clearance.
    pub fn bend(&self, length: f32) -> f32 {
        let radius = self.half.x.min(self.half.y) + 0.009;
        (2. * (length / (2. * radius)).clamp(0., 1.).asin()).min(1.45)
    }
}
#[test]
fn grip_alignment() {
    let g = parse(&json!({"path":"props/test.glb","L":[0,0,0],"R":[0,0,0.2],"half":[0.015,0.015,0.18],"position":[0,1,0]})).unwrap();
    for i in 0..2 {
        let (p, q) = g.target(i, None).unwrap();
        assert!((p + q * palm(i)).distance(g.pose.transform_point(g.points[i].unwrap())) < 1e-6)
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
        spread(f64, default = 0.0, doc = "SPREAD rotation in degrees")
    ),
    description = "Set left/right finger curl in degrees on top of the pose or clip. Finger: thumb, index, middle, ring or little. Parameters: base, middle, tip, spread."
)]
pub fn finger(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = character(world, &params) else { return OperatorResult::Cancelled };
    let Some(profile) = world.get::<RigProfile>(root) else { return OperatorResult::Cancelled };
    let Some(names) = profile.finger(params.as_str("side").unwrap_or(""), params.as_str("finger").unwrap_or("")) else {
        return OperatorResult::Cancelled;
    };
    if names.iter().any(|n| joint(world, root, n).is_none()) {
        return OperatorResult::Cancelled;
    }
    let Some(pose) = world.get::<IlTeatrinoPose>(root) else { return OperatorResult::Cancelled };
    let preset = pose.preset.clone();
    let mut entries: Vec<_> = pose
        .bone_overrides
        .split(';')
        .filter(|s| !s.is_empty() && !s.split_once('=').is_some_and(|(key, _)| names.iter().any(|n| n == key.trim())))
        .map(str::to_owned)
        .collect();
    let [base, middle, tip, spread] = ["base", "middle", "tip", "spread"].map(|k| param_f32(&params, k, 0.));
    if [base, middle, tip, spread].iter().any(|v| !v.is_finite()) {
        return OperatorResult::Cancelled;
    }
    for ((name, curl), splay) in names.iter().zip([base, middle, tip]).zip([spread, 0., 0.]) {
        if curl != 0. || splay != 0. {
            entries.push(format!("{name}=0,{splay},{curl}"));
        }
    }
    commit_pose(world, root, &preset, &entries.join(";"))
}
