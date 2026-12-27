//! The `look` and `eyes` of a performance: what an actor looks at, how far each eye turns, and how the head follows.
use super::*;
use bevy::ecs::system::SystemParam;
use bevy::mesh::VertexAttributeValues;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use constraints::{ConstraintRig, world_pose};
use il_teatrino_core::gaze::{EyeLimits, Moment, NECK, blend, direction, turn_of, turned, weights};
use il_teatrino_model::channels::BLINK;
use std::f32::consts::PI;

/// Tracks that move one eye: sideways and up, for the left and the right eye.
pub const TRACKS: [[&str; 2]; 2] = [["gazeXL", "gazeYL"], ["gazeXR", "gazeYR"]];
/// Fields of `eyes`. All but the last are in degrees.
pub const LIMITS: [&str; 5] = ["in", "out", "up", "down", "converge"];
/// Kinds of targets, for the commands and the window.
pub const TARGETS: [&str; 6] = ["camera", "eyes", "prop", "object", "point", "none"];

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    /// Back to straight ahead, with the head as the clip has it.
    None,
    Camera,
    Point(Vec3),
    /// Between the eyes of an actor.
    Eyes(String),
    /// The prop that an actor holds, or that this actor holds.
    Prop(Option<String>),
    /// Any object with this name. An actor's head.
    Object(String),
}
impl Target {
    fn read(v: &Value) -> Option<Self> {
        match v {
            Value::String(name) => match name.as_str() {
                "none" => Some(Self::None),
                "camera" => Some(Self::Camera),
                "prop" => Some(Self::Prop(None)),
                _ => None,
            },
            Value::Object(o) if o.len() == 1 => {
                let (kind, name) = o.iter().next()?;
                let name = name.as_str().filter(|n| !n.is_empty())?.to_owned();
                match kind.as_str() {
                    "eyes" => Some(Self::Eyes(name)),
                    "prop" => Some(Self::Prop(Some(name))),
                    "object" => Some(Self::Object(name)),
                    _ => None,
                }
            }
            _ => serde_json::from_value(v.clone()).ok().map(Vec3::from_array).filter(|p| p.is_finite()).map(Self::Point),
        }
    }
    /// A target of the older `gaze` field.
    fn old(v: &Value) -> Option<Self> {
        match v.as_str() {
            Some("camera") => Some(Self::Camera),
            Some(name) => Some(Self::Object(name.to_owned())),
            None => Self::read(v),
        }
    }
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Eyes(name) | Self::Prop(Some(name)) | Self::Object(name) => Some(name),
            _ => None,
        }
    }
}

/// Everything that the new gaze needs from a score.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gaze {
    pub limits: EyeLimits,
    pub looks: Vec<(Moment, Target)>,
}

impl Gaze {
    /// The names that are looked at at a frame.
    pub fn names(&self, frame: f32) -> impl Iterator<Item = &str> {
        self.now(frame).filter_map(|(.., target)| target.name())
    }
    /// The looks that count at a frame, each with the progress of the eyes and the head. What a finished look replaced does not.
    fn now(&self, frame: f32) -> impl Iterator<Item = ([f32; 2], &Moment, &Target)> {
        let first = self.looks.iter().rposition(|(m, _)| m.progress(frame) == [1.; 2]).unwrap_or(0);
        self.looks[first..].iter().map(move |(m, target)| (m.progress(frame), m, target)).filter(|(progress, ..)| progress[0] > 0.)
    }
}

/// Read `look` and `eyes`, or say what is wrong with them. `gaze` is the older field, which `eyes` also applies to.
pub fn parse(look: Option<&Value>, eyes: Option<&Value>, gaze: Option<&Value>) -> Result<Gaze, String> {
    let mut out = Gaze::default();
    if let Some(eyes) = eyes {
        let all = eyes.as_object().ok_or("eyes is not an object")?;
        if let Some(k) = all.keys().find(|k| !LIMITS.contains(&k.as_str())) {
            return Err(format!("eyes has no {k}. Use {}", LIMITS.join(", ")));
        }
        let l = &mut out.limits;
        for (key, to) in LIMITS.into_iter().zip([&mut l.inward, &mut l.outward, &mut l.up, &mut l.down, &mut l.converge]) {
            let Some(v) = all.get(key) else { continue };
            let most = if key == "converge" { 1. } else { 60. };
            let v = num(v).filter(|v| (0. ..=most).contains(v)).ok_or_else(|| format!("{key} must be from 0 to {most}"))?;
            *to = if key == "converge" { v } else { v.to_radians() };
        }
    }
    if let Some(gaze) = gaze {
        if look.is_some() {
            return Err("look replaces gaze, so a performance cannot have both".into());
        }
        let target = Target::old(gaze).ok_or("gaze is not valid")?;
        out.looks.push((Moment { frame: 0., ease: 0., head: 0., follow: 0. }, target));
    }
    for (i, key) in look.map(|v| v.as_array().filter(|a| !a.is_empty()).ok_or("look is not a list with entries")).transpose()?.into_iter().flatten().enumerate()
    {
        let at = |e: &str| format!("look {i}: {e}");
        let frame = num(&key["frame"]).filter(|f| *f >= 0.).ok_or_else(|| at("frame is missing"))?;
        let since = out.looks.last().map_or(f32::MAX, |(m, _)| frame - m.frame);
        if since <= 0. {
            return Err(at("frames must increase"));
        }
        let field = |name: &str, default: f32, most: f32| match key.get(name) {
            None => Ok(default),
            Some(v) => num(v).filter(|v| (0. ..=most).contains(v)).ok_or_else(|| at(&format!("{name} is not valid"))),
        };
        let moment = Moment { frame, ease: field("ease", 4., f32::MAX)?.min(since), head: field("head", 0.5, 1.)?, follow: field("follow", 10., f32::MAX)? };
        let target = Target::read(&key["at"]).ok_or_else(|| at("at must be camera, prop, none, a point, or eyes, prop or object with a name"))?;
        out.looks.push((moment, target));
    }
    Ok(out)
}

/// Key what an actor looks at. The older `gaze` becomes the look at frame 0.
pub fn key(performance: &str, profile: &RigProfile, entry: Value) -> Result<String, String> {
    let mut v = if performance.is_empty() { fresh() } else { read_score(performance, profile).ok_or("the performance is not valid")?.0 };
    let frame = num(&entry["frame"]).ok_or("the frame is not valid")?;
    if let Some(gaze) = v.as_object_mut().and_then(|v| v.remove("gaze")) {
        let at = gaze.as_str().filter(|name| *name != "camera").map_or(gaze.clone(), |name| json!({"object": name}));
        v["look"] = json!([{"frame": 0, "at": at, "head": 0}]);
    }
    gestures::put(&mut v["look"], frame, entry, |k| num(&k["frame"]))?;
    v["version"] = json!(3);
    checked(&v, profile)
}
/// Set limits of the eyes. The others stay.
pub fn limit(performance: &str, profile: &RigProfile, limits: &[(&str, f32)]) -> Result<String, String> {
    let mut v = if performance.is_empty() { fresh() } else { read_score(performance, profile).ok_or("the performance is not valid")?.0 };
    if v["eyes"].is_null() {
        v["eyes"] = json!({});
    }
    for (key, value) in limits {
        v["eyes"][*key] = json!(value);
    }
    v["version"] = json!(3);
    checked(&v, profile)
}
fn checked(v: &Value, profile: &RigProfile) -> Result<String, String> {
    parse(v.get("look"), v.get("eyes"), v.get("gaze"))?;
    let v = v.to_string();
    read_score(&v, profile).ok_or("the performance would not be valid")?;
    Ok(v)
}

/// A shape that turns an eye.
#[derive(Clone, Debug, PartialEq)]
struct Shape {
    channel: String,
    /// How it changes the direction of the eye.
    turn: Vec3,
    /// It also turns the other eye.
    both: bool,
}
/// The shapes that turn one eye: to the left, to the right, up and down.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EyeShapes {
    shapes: [Option<Shape>; 4],
    /// The eyeball hangs on its joint, so the joint can turn it further than the shapes.
    jointed: bool,
    /// The shape that looks down leaves the upper lid where it is, so a blink has to lower it.
    lid: bool,
}
/// How far the lids close for an eye that looks straight down. Without it, the top of the eyeball shows.
const LID: f32 = 1.2;
/// One mesh of a face, with the place of both eye joints among its joints and how that joint turns the mesh.
pub struct Part<'a> {
    pub mesh: &'a Mesh,
    pub names: &'a [String],
    pub eyes: [Option<(usize, Quat)>; 2],
}
/// Measure how far the shapes of a face turn each eye. Models differ, and none turns as far as its name promises.
pub fn measure(parts: &[Part], joints: [bool; 2]) -> [EyeShapes; 2] {
    let has = |channel: &str| parts.iter().any(|p| p.names.iter().any(|n| n == channel));
    let names =
        [["EyeLookOutLeft", "EyeLookInLeft", "EyeLookUpLeft", "EyeLookDownLeft"], ["EyeLookInRight", "EyeLookOutRight", "EyeLookUpRight", "EyeLookDownRight"]];
    let both = ["EyeLookLeft", "EyeLookRight", "EyeLookUp", "EyeLookDown"];
    // The reference heads turn this far. Only for faces without an eyeball that can be measured.
    let usual = [Vec2::new(20., 0.), Vec2::new(-20., 0.), Vec2::new(0., 8.), Vec2::new(0., -10.)].map(|a| direction(a * (PI / 180.)) - Vec3::Z);
    [0, 1].map(|eye| {
        // The vertices of the eyeball, in each part.
        let balls: Vec<_> = parts.iter().filter_map(|p| Some((p, p.eyes[eye]?.1, ball(p.mesh, p.eyes[eye]?.0)?))).collect();
        let shapes = [0, 1, 2, 3].map(|k| {
            let own = names[eye][k];
            let channel = if has(own) { own } else { Some(both[k]).filter(|n| has(n))? };
            let measured = balls.iter().find_map(|(part, turn, ball)| {
                let index = part.names.iter().position(|n| n == channel)?;
                let morphs = part.mesh.try_morph_targets().ok()?;
                let count = morphs.len() / part.names.len();
                let vertices: Vec<_> = ball.iter().map(|(v, at)| [*at, morphs[index * count + v].position]).collect();
                turn_of(&vertices, turn.inverse() * Vec3::Z).map(|change| *turn * change)
            });
            Some(Shape { channel: channel.to_owned(), turn: measured.unwrap_or(usual[k]), both: channel != own })
        });
        // The lid is what a blink moves most. The first number is how far, the second how far the shape that looks down moves it.
        let lids = parts.iter().filter_map(|part| {
            let morphs = part.mesh.try_morph_targets().ok()?;
            let at = |channel: &str| part.names.iter().position(|n| n == channel);
            let (blink, down) = (at(BLINK[eye]).or_else(|| at("EyeBlink"))?, at(&shapes[3].as_ref()?.channel)?);
            let count = morphs.len() / part.names.len();
            let size = |shape: usize, v: usize| morphs[shape * count + v].position.length();
            let most = (0..count).max_by(|a, b| size(blink, *a).total_cmp(&size(blink, *b)))?;
            Some([size(blink, most), size(down, most)])
        });
        let lid = lids.max_by(|a, b| a[0].total_cmp(&b[0])).is_some_and(|[blink, down]| down < blink / 5.);
        // Without shapes only the joint is left, whatever hangs on it.
        EyeShapes { lid, jointed: joints[eye] && (!balls.is_empty() || shapes.iter().all(Option::is_none)), shapes }
    })
}

/// The vertices that follow only this joint, with their positions.
fn ball(mesh: &Mesh, joint: usize) -> Option<Vec<(usize, Vec3)>> {
    let VertexAttributeValues::Float32x3(at) = mesh.try_attribute(Mesh::ATTRIBUTE_POSITION).ok()? else { return None };
    let VertexAttributeValues::Uint16x4(joints) = mesh.try_attribute(Mesh::ATTRIBUTE_JOINT_INDEX).ok()? else { return None };
    let VertexAttributeValues::Float32x4(shares) = mesh.try_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT).ok()? else { return None };
    let only = |v: &usize| joints[*v].iter().zip(shares[*v]).filter(|(j, _)| usize::from(**j) == joint).map(|(_, w)| w).sum::<f32>() > 0.99;
    let found: Vec<_> = (0..at.len()).filter(only).map(|v| (v, Vec3::from_array(at[v]))).collect();
    (found.len() >= 8).then_some(found)
}

impl EyeShapes {
    /// The channels and the weights that come closest to a direction. In the order side and up.
    fn towards(&self, goal: Vec3) -> [Option<(&Shape, f32)>; 2] {
        let used = [&self.shapes[usize::from(goal.x < 0.)], &self.shapes[2 + usize::from(goal.y < 0.)]];
        let found = weights(used.map(|s| s.as_ref().map(|s| s.turn)), goal);
        [0, 1].map(|i| Some((used[i].as_ref()?, found[i])))
    }
}

/// Weights for all shapes of both eyes, and the rest of the way for each eye joint.
fn pose(eyes: &[EyeShapes; 2], goals: [Vec3; 2]) -> (Vec<(&str, f32)>, [Option<Quat>; 2]) {
    let mut found = [0, 1].map(|i| eyes[i].towards(goals[i]));
    let mean = (goals[0] + goals[1]).normalize_or(Vec3::Z);
    for k in 0..2 {
        // A shape for both eyes can only take them to the middle.
        if found.iter().any(|f| f[k].is_some_and(|(s, _)| s.both)) {
            for (i, eye) in found.iter_mut().enumerate() {
                eye[k] = eyes[i].towards(mean)[k];
            }
        }
    }
    let rest = [0, 1].map(|i| {
        let used = found[i];
        let now = turned(used.map(|u| u.map(|(s, _)| s.turn)), used.map(|u| u.map_or(0., |(_, w)| w)));
        eyes[i].jointed.then(|| Quat::from_rotation_arc(now, goals[i]))
    });
    (found.into_iter().flatten().flatten().map(|(s, w)| (s.channel.as_str(), w)).collect(), rest)
}

/// What the shapes and joints of an actor's eyes look like, for `bind`.
#[derive(SystemParam)]
pub struct Skins<'w, 's> {
    skins: Query<'w, 's, &'static SkinnedMesh>,
    binds: Option<Res<'w, Assets<SkinnedMeshInverseBindposes>>>,
    parents: Query<'w, 's, &'static ChildOf>,
}
impl Skins<'_, '_> {
    /// The place of a joint in a skin, and how the joint at rest turns the mesh.
    pub fn place(&self, primitive: Entity, joint: Entity, root: Entity, rig: &RigBindings) -> Option<(usize, Quat)> {
        let skin = self.skins.get(primitive).ok()?;
        let index = skin.joints.iter().position(|j| *j == joint)?;
        let bind = self
            .binds
            .as_ref()
            .and_then(|b| b.get(&skin.inverse_bindposes))
            .and_then(|b| b.get(index))
            .map_or(Quat::IDENTITY, |m| m.to_scale_rotation_translation().1);
        Some((index, (rest(joint, root, rig, &self.parents) * bind).normalize()))
    }
}
/// The turn of a joint at rest, in the actor's frame.
fn rest(joint: Entity, root: Entity, rig: &RigBindings, parents: &Query<&ChildOf>) -> Quat {
    std::iter::successors(Some(joint), |e| parents.get(*e).ok().map(ChildOf::parent).filter(|p| *p != root))
        .fold(Quat::IDENTITY, |q, e| rig.rest.get(&e).copied().unwrap_or_default() * q)
}

/// The rotation of a joint before the gaze turned it.
#[derive(Component)]
pub struct Before(Quat);
pub fn restore(mut cmds: Commands, mut joints: Query<(Entity, &Before, &mut Transform)>) {
    for (e, before, mut t) in &mut joints {
        t.rotation = before.0;
        cmds.entity(e).remove::<Before>();
    }
}

/// Finds targets where they are now.
#[derive(SystemParam)]
pub struct Scene<'w, 's> {
    names: Query<'w, 's, (Entity, &'static Name)>,
    rigs: Query<'w, 's, (&'static RigBindings, Option<&'static RigProfile>)>,
    scores: Query<'w, 's, &'static Score>,
    props: Query<'w, 's, (Entity, &'static hands::Held)>,
    sockets: Query<'w, 's, (Entity, &'static canonical::PropSocketRoot)>,
    placed: Query<'w, 's, &'static ConstraintRig>,
    parents: Query<'w, 's, &'static ChildOf>,
    lenses: Query<'w, 's, (&'static IlTeatrinoCut, Option<&'static camera::IlTeatrinoLens>)>,
}
impl Scene<'_, '_> {
    fn named(&self, name: &str) -> Option<Entity> {
        let mut found = self.names.iter().filter(|(_, n)| n.as_str() == name);
        let (e, _) = found.next()?;
        found.next().is_none().then_some(e)
    }
    fn at(&self, e: Entity, bones: &Query<&mut Transform>) -> Option<Vec3> {
        world_pose(e, None, &self.parents, bones).map(|t| t.translation)
    }
    fn camera(&self, cut: &str, t: f32, bones: &Query<&mut Transform>) -> Option<Vec3> {
        let (cut, lens) = self.lenses.iter().find(|(c, _)| c.name == cut)?;
        let place = |name: &str| self.names.iter().find(|(_, n)| n.as_str() == name).and_then(|(e, _)| self.at(e, bones));
        let follow = lens.filter(|l| !l.follow_entity.is_empty()).and_then(|l| Some((place(&l.follow_entity)?, place(&l.follow_look_entity))));
        Some(camera::sample_cut_camera(cut, lens, t, follow).eye)
    }
    /// The middle of the prop that an actor holds.
    fn prop(&self, root: Entity, bones: &Query<&mut Transform>) -> Option<Vec3> {
        if let Some((e, _)) = self.props.iter().find(|(_, held)| held.root == root) {
            let middle = self.scores.get(root).ok().and_then(|s| Some(s.grip.as_ref()?.middle())).unwrap_or_default();
            return Some(world_pose(e, None, &self.parents, bones)?.transform_point(middle));
        }
        if let Some((e, _)) = self.sockets.iter().find(|(_, socket)| socket.base == root && socket.socket.starts_with("hand")) {
            return self.at(e, bones);
        }
        let socket = self.placed.get(root).ok()?.sockets.iter().find(|s| s.joint.starts_with("hand."))?;
        self.at(self.named(&socket.placement_id)?, bones)
    }
    fn point(&self, target: &Target, root: Entity, state: &ActiveCutState, bones: &Query<&mut Transform>) -> Option<Vec3> {
        let head = |e: Entity| self.rigs.get(e).ok().and_then(|(rig, _)| rig.bones.get("head").copied()).unwrap_or(e);
        match target {
            Target::None => None,
            Target::Camera => self.camera(state.cut_name.as_deref()?, state.t, bones),
            Target::Point(at) => Some(*at),
            Target::Object(name) => self.at(head(self.named(name).filter(|e| *e != root)?), bones),
            Target::Prop(None) => self.prop(root, bones),
            Target::Prop(Some(name)) => self.prop(self.named(name)?, bones),
            Target::Eyes(name) => {
                let e = self.named(name).filter(|e| *e != root)?;
                let eyes = self.rigs.get(e).ok().and_then(|(rig, profile)| {
                    let [left, right] = profile?.eyes.as_ref()?.each_ref().map(|n| self.at(*rig.bones.get(n)?, bones));
                    Some((left? + right?) / 2.)
                });
                eyes.or_else(|| self.at(head(e), bones))
            }
        }
    }
}

/// The joints of one actor that the gaze turns, with the turn from their rest to how the mesh is modelled.
struct Joints {
    head: Entity,
    neck: Option<Entity>,
    eyes: [Option<Entity>; 2],
    /// The head at rest, in the actor's frame.
    rest: Quat,
}
fn joints(root: Entity, rig: &RigBindings, profile: &RigProfile, parents: &Query<&ChildOf>) -> Option<Joints> {
    let head = *rig.bones.get("head")?;
    let above = |e: Entity, name: &str| {
        rig.bones.get(name).is_some_and(|arm| std::iter::successors(Some(*arm), |e| parents.get(*e).ok().map(ChildOf::parent)).any(|p| p == e))
    };
    // Some rigs hang the arms on the neck. They must not move, because a hand can hold on to something.
    let neck = rig.bones.get("neck").copied().filter(|n| !["upper_arm.L", "upper_arm.R"].iter().any(|arm| above(*n, arm)));
    let eyes = profile.eyes.as_ref().map_or([None; 2], |names| names.each_ref().map(|n| rig.bones.get(n).copied()));
    Some(Joints { head, neck, eyes, rest: rest(head, root, rig, parents) })
}

/// Turn a joint in the scene, and remember how it was.
fn turn(cmds: &mut Commands, e: Entity, by: Quat, parents: &Query<&ChildOf>, bones: &mut Query<&mut Transform>) {
    let Some(world) = world_pose(e, None, parents, bones) else { return };
    let Ok(mut t) = bones.get_mut(e) else { return };
    let above = world.rotation * t.rotation.inverse();
    let next = (above.inverse() * by * world.rotation).normalize();
    if next.angle_between(t.rotation) > 1e-6 {
        cmds.entity(e).insert_if_new(Before(t.rotation));
        t.rotation = next;
    }
}

/// Turn heads and eyes after everything else has moved: actors are at their place in the cut, poses have their offsets and props
/// are in the hands. All heads turn first, so that actors can look each other in the eye.
#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub fn apply(
    mut cmds: Commands,
    actors: Query<(Entity, &Score, &Shown<Character>, &Shown<IlTeatrinoTrack>, &RigBindings, Option<&RigProfile>), Without<stage::suspend::Suspended>>,
    scene: Scene,
    offsets: Query<&RestBoneRotation>,
    cuts: Query<&IlTeatrinoCut>,
    state: Res<ActiveCutState>,
    mut holders: Query<&mut MorphWeights>,
    mut bones: Query<&mut Transform>,
) {
    let _time = metrics::clock(metrics::Part::Faces);
    let Some(cut) = cuts.iter().find(|c| Some(&c.name) == state.cut_name.as_ref()) else { return };
    let frame = state.t * cut.duration_frames.saturating_sub(1) as f32;
    let parents = &scene.parents;
    let playing: Vec<_> = actors
        .iter()
        .filter(|(_, _, _, track, ..)| track.cut == cut.name)
        .filter_map(|(root, s, c, _, rig, profile)| Some((root, s, s.aims(c)?, c, joints(root, rig, RigProfile::or_empty(profile), parents)?)))
        .collect();
    let mut heads = vec![];
    for (root, _, gaze, _, j) in &playing {
        // A constraint that already aims the head keeps it.
        let free = scene.placed.get(*root).ok().and_then(|c| c.look_at.as_ref()).map_or(1., |l| 1. - l.weight.clamp(0., 1.));
        let Some(now) = world_pose(j.head, None, parents, &bones) else { continue };
        // Offsets of the pose stay on top, so aim the head without them.
        let mut plain = Quat::IDENTITY;
        for e in std::iter::successors(Some(j.head), |e| parents.get(*e).ok().map(ChildOf::parent)) {
            let local = bones.get(e).map_or(Quat::IDENTITY, |t| t.rotation);
            let own = offsets.get(e).ok().filter(|o| o.active && (e == j.head || Some(e) == j.neck)).map_or(local, |o| o.base);
            plain = own * plain;
        }
        let facing = (plain * j.rest.inverse()).normalize();
        let looks = gaze.now(frame).map(|(progress, moment, target)| {
            let to = scene.point(target, *root, &state, &bones).map(|p| facing.inverse() * (p - now.translation));
            (progress[1], to.map(|to| gaze.limits.head(to, moment.head * free)))
        });
        let angles = blend(looks);
        let by = facing * Quat::from_euler(EulerRot::YXZ, angles.x, -angles.y, 0.) * facing.inverse();
        heads.push((j, by));
    }
    for (j, by) in heads {
        let part = if j.neck.is_some() { Quat::IDENTITY.slerp(by, NECK) } else { Quat::IDENTITY };
        if let Some(neck) = j.neck {
            turn(&mut cmds, neck, part, parents, &mut bones);
        }
        turn(&mut cmds, j.head, by * part.inverse(), parents, &mut bones);
    }
    for (root, s, gaze, c, j) in &playing {
        let Some(head) = world_pose(j.head, None, parents, &bones) else { continue };
        let facing = (head.rotation * j.rest.inverse()).normalize();
        let from = j.eyes.map(|e| e.and_then(|e| scene.at(e, &bones)).unwrap_or(head.translation));
        let mut looks = [vec![], vec![]];
        for (progress, _, target) in gaze.now(frame) {
            let to = scene.point(target, *root, &state, &bones).map(|p| gaze.limits.aim(from.map(|from| facing.inverse() * (p - from))));
            for i in 0..2 {
                looks[i].push((progress[0], to.map(|to| to[i])));
            }
        }
        let shared = Vec2::new(c.gaze_x + s.get("gazeX", frame) + s.saccade(c, frame), c.gaze_y + s.get("gazeY", frame));
        let goals = [0, 1].map(|i| {
            let own = shared + Vec2::from_array(TRACKS[i].map(|k| s.get(k, frame)));
            let at = blend(std::mem::take(&mut looks[i])) + gaze.limits.part(i, own.clamp(Vec2::NEG_ONE, Vec2::ONE));
            direction(gaze.limits.clamp(i, at))
        });
        let (shapes, rest) = pose(&s.eyes, goals);
        // A key for one of the shapes itself takes over the whole eye.
        let keyed = ["Left", "Right"].map(|side| s.curves.keys().any(|k| k.starts_with("EyeLook") && (face::base(k) == k || k.ends_with(side))));
        // The upper lids come down with the eyes.
        let lower = [0, 1].map(|i| if s.eyes[i].lid && !keyed[i] { (LID * -goals[i].y).clamp(0., 1.) } else { 0. });
        for face in &s.faces {
            let Ok(mut holder) = holders.get_mut(face.mesh) else { continue };
            for (name, slot) in face.names.iter().zip(holder.weights_mut()) {
                if name.starts_with("EyeLook") && !keyed[usize::from(name.ends_with("Right") && face::base(name) != name)] {
                    *slot = shapes.iter().filter(|(n, _)| n == name).map(|(_, w)| *w).fold(0., f32::max);
                }
            }
            lower_lids(&face.names, holder.weights_mut(), lower, face.limits.is_some());
        }
        for i in 0..2 {
            if let (Some(eye), Some(by), false) = (j.eyes[i], rest[i], keyed[i]) {
                turn(&mut cmds, eye, facing * by * facing.inverse(), parents, &mut bones);
            }
        }
    }
}

/// Bring the lids of the left and the right eye down by these shares. With `limits`, that takes back a wide or squinting eye, as any
/// other blink does.
fn lower_lids(names: &[String], weights: &mut [f32], lower: [f32; 2], limits: bool) {
    let most = lower[0].max(lower[1]);
    // A blink without a side closes both eyes.
    let shared = names.iter().any(|n| n == "EyeBlink");
    for (name, slot) in names.iter().zip(weights) {
        let base = face::base(name);
        let own = match name.strip_prefix(base) {
            Some("Left") => lower[0],
            Some("Right") => lower[1],
            _ => most,
        };
        match base {
            "EyeBlink" => *slot += (1. - *slot) * own,
            "EyeWide" | "EyeSquint" if limits => *slot *= 1. - if shared { most } else { own },
            _ => {}
        }
    }
}

/// Targets of the current performance that no single object has, for the report and the window.
pub fn lost(w: &mut World, root: Entity) -> Vec<String> {
    let score = w.get::<Shown<Character>>(root).and_then(|c| read_score(&c.performance, RigProfile::or_empty(w.get(root))));
    let names: std::collections::BTreeSet<_> = score.iter().flat_map(|(_, s)| s.gaze_names()).map(str::to_owned).collect();
    let mut query = w.query::<&Name>();
    let mut count = |name: &str| query.iter(w).filter(|n| n.as_str() == name).count();
    let mut found: Vec<_> = vec![];
    for name in &names {
        match count(name) {
            0 => found.push(format!("gaze target: there is no {name}")),
            1 => {}
            n => found.push(format!("gaze target: {n} objects are named {name}")),
        }
    }
    found
}

#[operator(
    id = "il_teatrino.gaze.look",
    allows_undo = false,
    label = "Look",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        target(String, default = "camera", doc = "camera, eyes (of an actor), prop (that an actor holds), object, point or none"),
        name(String, doc = "The actor or object to look at. Omit it with prop for the actor's own prop"),
        x(f64, doc = "A point in the scene in metres"),
        y(f64, doc = "Point Y"),
        z(f64, doc = "Point Z"),
        head(f64, doc = "How much of the turn the head takes, 0 to 1. 0.5 if omitted"),
        ease(f64, doc = "Frames that the eyes take, before this frame. 4 if omitted"),
        follow(f64, doc = "Frames after this one until the head is there. 10 if omitted")
    ),
    description = "Key what an actor looks at from this frame on. The eyes get there first, and the head follows. none goes back to the clip."
)]
pub fn look(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let entry = || -> Result<Value, String> {
        let name = || a.as_str("name").filter(|n| !n.is_empty());
        let at = match a.as_str("target").unwrap_or("camera") {
            kind @ ("eyes" | "object") => json!({kind: name().ok_or_else(|| format!("{kind} needs a name"))?}),
            "prop" => name().map_or(json!("prop"), |name| json!({"prop": name})),
            "point" => match ["x", "y", "z"].map(|k| a.as_float(k)) {
                [Some(x), Some(y), Some(z)] => json!([x, y, z]),
                _ => return Err("a point needs x, y and z".into()),
            },
            kind @ ("camera" | "none") => json!(kind),
            kind => return Err(format!("{kind} is not a target. Use {}", TARGETS.join(", "))),
        };
        let mut entry = json!({"at": at});
        for key in ["head", "ease", "follow"] {
            if let Some(v) = a.as_float(key) {
                entry[key] = json!(v);
            }
        }
        Ok(entry)
    };
    let found = entry().and_then(|e| Ok((e, cursor_for(w, &a)?)));
    humanoid::edit_performance(w, &a, "look", |performance, profile| {
        let (mut entry, frame) = found?;
        entry["frame"] = json!(frame);
        key(performance, profile, entry)
    })
}
#[operator(
    id = "il_teatrino.gaze.limits",
    allows_undo = false,
    label = "Eye limits",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        inward(f64, doc = "Most degrees towards the nose, 0 to 60. 35 at first"),
        outward(f64, doc = "Most degrees away from the nose. 35 at first"),
        up(f64, doc = "Most degrees up. 20 at first"),
        down(f64, doc = "Most degrees down. 20 at first"),
        converge(f64, doc = "How far the eyes turn towards each other for a near target, 0 to 1. 1 at first")
    ),
    description = "Set how far the eyes of an actor turn, for the whole performance. What is omitted stays."
)]
pub fn limits(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let given: Vec<_> =
        LIMITS.into_iter().zip(["inward", "outward", "up", "down", "converge"]).filter_map(|(k, name)| Some((k, a.as_float(name)? as f32))).collect();
    humanoid::edit_performance(w, &a, "eyes", |performance, profile| limit(performance, profile, &given))
}
/// Limits by the names that `gaze.limits` has for them.
#[derive(Default)]
pub struct Degrees(pub EyeLimits);
impl Degrees {
    pub fn get(&self, key: &str) -> f32 {
        let l = &self.0;
        // One slider step is a degree.
        match key {
            "inward" => l.inward.to_degrees().round(),
            "outward" => l.outward.to_degrees().round(),
            "up" => l.up.to_degrees().round(),
            "down" => l.down.to_degrees().round(),
            _ => l.converge,
        }
    }
}

#[cfg(test)]
pub(super) mod tests;
