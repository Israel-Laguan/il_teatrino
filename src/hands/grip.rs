//! Which prop an actor holds, where its hands go on it, and what carries it.
use super::*;
use il_teatrino_core::hold::{Key, Pose};
use il_teatrino_core::{Carried, Carry, Hold, Part, Phase, Shape, Solid};
use serde_json::Value;

/// Bars up to twice this thick, in distances from wrist to knuckles, are held as a handle.
const HANDLE: f32 = 0.35;
/// How far the palm stays off a prop before it touches, in distances from wrist to knuckles.
const STANDOFF: f32 = 0.6;
/// Hands whose rough volumes overlap less than this can still pass, in metres.
const OVERLAP: f32 = 0.004;

#[derive(Clone)]
pub struct Grip {
    pub path: String,
    pub pose: Transform,
    /// Whether the document has a rotation. The hand that carries a prop keeps it.
    turned: bool,
    pub driver: Option<usize>,
    shape: Shape,
    /// A plain box counts as centred on every grip point, as if it went on in both directions.
    plain: bool,
    /// One for each hold, or one for each hand without holds.
    places: Vec<Place>,
    timing: Option<Timing>,
}
#[derive(Clone, Copy)]
struct Place {
    hand: usize,
    point: Vec3,
    /// Where the arm that carries the prop brings it for this hand, in the actor's frame.
    meet: Option<Transform>,
}
#[derive(Clone)]
struct Timing {
    holds: Vec<Hold>,
    carry: Option<Carry>,
}
/// What the solver fits a hand to: a bar with its long side along Z, its head at the thumb and the palm on its -Y side, or any
/// other prop as it is.
#[derive(Clone, PartialEq)]
pub struct Bar {
    /// In the frame of the prop.
    pub turn: Quat,
    /// The middle of the bar at the grip point, seen from that point.
    at: Vec3,
    pub half: Vec3,
    /// The whole prop, seen from the bar.
    pub shape: Shape,
    /// For other props: the turn in the hand, which stays, and where the grip point is before the skin is known.
    pub wide: Option<(Quat, Vec3)>,
}
/// What the arms do at one frame, in the actor's frame.
#[derive(Default)]
pub struct Plan {
    /// Where each wrist goes, and how much of the grip that is.
    pub wrists: [Option<(Transform, f32)>; 2],
    /// Where the prop is, unless a hand has it as a child.
    pub prop: Option<(Transform, Option<Carrier>)>,
    pub problem: Option<String>,
}

/// The hand that carries a prop.
#[derive(Clone, Copy)]
pub struct Carrier {
    pub hand: usize,
    /// The prop in that hand.
    pub held: Transform,
    /// How much the prop follows what still moves the hand after the grip. Not at all where the hand takes or leaves it.
    pub free: f32,
}

fn vector(v: &Value) -> Option<Vec3> {
    let p = Vec3::from_array(serde_json::from_value(v.clone()).ok()?);
    p.is_finite().then_some(p)
}
/// A field that may be missing, but not wrong.
fn field<T>(v: &Value, key: &str, default: T, read: impl Fn(&Value) -> Option<T>) -> Result<T, String> {
    v.get(key).map_or(Ok(default), |v| read(v).ok_or_else(|| format!("{key} is not valid")))
}
fn number(v: &Value) -> Option<f32> {
    v.as_f64().map(|v| v as f32).filter(|v| v.is_finite())
}
fn turn(v: &Value) -> Option<Quat> {
    let [x, y, z] = (vector(v)? * PI / 180.).to_array();
    // Large numbers overflow on the way.
    Some(Quat::from_euler(EulerRot::XYZ, x, y, z)).filter(|q| q.is_finite())
}
fn side(v: &Value) -> Option<usize> {
    match v.as_str()? {
        "L" => Some(0),
        "R" => Some(1),
        _ => None,
    }
}
fn list<'a>(v: &'a Value, key: &str) -> Result<Option<&'a Vec<Value>>, String> {
    v.get(key).map(|v| v.as_array().filter(|a| !a.is_empty()).ok_or_else(|| format!("{key} is not a list with entries"))).transpose()
}
fn part(v: &Value) -> Option<Part> {
    let size = |key: &str| number(v.get(key)?);
    let solid = match v["type"].as_str()? {
        "box" => Solid::Box { half: vector(&v["half"])? },
        "cylinder" => Solid::Cylinder { radius: size("radius")?, half: size("length")? / 2. },
        "capsule" => Solid::Capsule { radius: size("radius")?, half: size("length")? / 2. },
        "sphere" => Solid::Sphere { radius: size("radius")? },
        _ => return None,
    };
    Some(Part { solid, at: field(v, "position", Vec3::ZERO, vector).ok()?, turn: field(v, "rotation", Quat::IDENTITY, turn).ok()? })
}
/// A place in front of the actor, in the actor's frame.
pub fn meet(v: &Value) -> Option<Transform> {
    v.as_object().filter(|v| v.keys().all(|k| k == "position" || k == "rotation"))?;
    Some(Transform::from_translation(vector(v.get("position")?)?).with_rotation(field(v, "rotation", Quat::IDENTITY, turn).ok()?))
}
fn timing(v: &Value, points: [Option<Vec3>; 2]) -> Result<Option<(Timing, Vec<Place>)>, String> {
    let (holds, carry) = (list(v, "holds")?, list(v, "carry")?);
    if holds.is_none() && carry.is_none() {
        return Ok(None);
    }
    let mut read = vec![];
    for (i, h) in holds.into_iter().flatten().enumerate() {
        let at = |e: String| format!("hold {i}: {e}");
        let hand = side(&h["hand"]).ok_or_else(|| at("hand must be L or R".into()))?;
        let frames = |key: &str, default: f32| field(h, key, default, |v| number(v).filter(|v| *v >= 0.)).map_err(at);
        let hold = Hold {
            hand,
            start: frames("start", 0.)?,
            end: frames("end", f32::INFINITY)?,
            approach: frames("approach", 15.)?,
            release: frames("release", 10.)?,
            strength: frames("strength", 1.)?,
        };
        if hold.end < hold.start || hold.strength > 1. {
            return Err(at("it ends before it starts, or its strength is above 1".into()));
        }
        let point = field(h, "point", points[hand], |v| vector(v).map(Some)).map_err(at)?;
        let meet = field(h, "meet", None, |v| meet(v).map(Some)).map_err(at)?;
        read.push((hold, Place { hand, point: point.ok_or_else(|| at("this hand has no grip point".into()))?, meet }));
    }
    read.sort_by(|a, b| a.0.start.total_cmp(&b.0.start));
    for i in 0..2 {
        let spans: Vec<_> = read.iter().filter(|(h, _)| h.hand == i).map(|(h, _)| h.span()).collect();
        if spans.windows(2).any(|w| w[1].0 < w[0].1) {
            return Err(format!("two holds of the {} hand overlap, with their approach and release", ["left", "right"][i]));
        }
    }
    let (holds, places): (Vec<_>, Vec<_>) = read.into_iter().unzip();
    let mut keys = vec![];
    for (i, k) in carry.into_iter().flatten().enumerate() {
        let at = |e: String| format!("carry key {i}: {e}");
        let hand = match k["by"].as_str() {
            Some("world") => None,
            _ => Some(side(&k["by"]).ok_or_else(|| at("by must be world, L or R".into()))?),
        };
        let pose = field(k, "position", None, |v| vector(v).map(Some)).map_err(at)?;
        let turn = field(k, "rotation", Quat::IDENTITY, turn).map_err(at)?;
        let frame = number(&k["frame"]).ok_or_else(|| at("frame is missing".into()))?;
        keys.push(Key { frame, hand, pose: pose.map(|at| Pose { at, turn }), settle: field(k, "settle", 10., number).map_err(at)? });
    }
    let carry = (!keys.is_empty()).then(|| Carry::new(keys, &holds)).transpose()?;
    Ok(Some((Timing { holds, carry }, places)))
}
/// Read the `grip` of a performance, or say what is wrong with it.
pub fn parse(v: &Value) -> Result<Grip, String> {
    let path = v["path"].as_str().filter(|p| asset_paths::project_model(p)).ok_or("path must name a model in the project")?;
    let points = [field(v, "L", None, |v| vector(v).map(Some))?, field(v, "R", None, |v| vector(v).map(Some))?];
    let driver = field(v, "driver", None, |v| if v == "actor" { Some(None) } else { side(v).map(Some) })?;
    if driver.is_some_and(|i| points[i].is_none()) {
        return Err("the hand that drives the prop has no grip point".into());
    }
    let (shape, plain) = match (v.get("half"), list(v, "shapes")?) {
        (Some(half), None) => (vector(half).and_then(Shape::cuboid).ok_or("half is not valid")?, true),
        (None, Some(parts)) => {
            let parts = parts.iter().enumerate().map(|(i, p)| part(p).ok_or(format!("shape {i} is not valid"))).collect::<Result<_, _>>()?;
            (Shape::new(parts).ok_or("a shape has no size, or a capsule is shorter than it is wide")?, false)
        }
        _ => return Err("the prop needs either half or shapes".into()),
    };
    if v.get("meet").is_some() {
        return Err("meet belongs to a hold".into());
    }
    let (timing, places) = match timing(v, points)? {
        Some(_) if driver.is_some() => return Err("a prop with holds or carry cannot have a driver".into()),
        Some((timing, places)) => (Some(timing), places),
        None => (None, points.iter().enumerate().filter_map(|(hand, p)| p.map(|point| Place { hand, point, meet: None })).collect()),
    };
    if places.is_empty() && timing.is_none() {
        return Err("no hand has a grip point".into());
    }
    // A carried prop starts at its first key instead.
    let at = match v.get("position") {
        None if timing.as_ref().is_some_and(|t| t.carry.is_some()) => Vec3::ZERO,
        position => position.and_then(vector).ok_or("position is not valid")?,
    };
    Ok(Grip {
        path: path.into(),
        pose: Transform::from_translation(at).with_rotation(field(v, "rotation", Quat::IDENTITY, turn)?),
        turned: v.get("rotation").is_some(),
        driver,
        shape,
        plain,
        places,
        timing,
    })
}

impl Grip {
    /// The middle of the prop's shapes, in the frame of the prop.
    pub fn middle(&self) -> Vec3 {
        self.shape.middle()
    }
    /// Whether this hand ever holds the prop.
    pub fn has(&self, i: usize) -> bool {
        self.places.iter().any(|p| p.hand == i)
    }
    /// Whether holds say when the hands move, instead of tracks.
    pub fn timed(&self) -> bool {
        self.timing.is_some()
    }
    /// Fields that version 2 does not have.
    pub fn is_new(v: &Value) -> bool {
        ["shapes", "holds", "carry"].iter().any(|k| v.get(*k).is_some())
    }
    /// The hold of a hand at a frame. None without holds.
    pub fn hold(&self, i: usize, frame: f32) -> Option<&Hold> {
        // Of two holds that meet at a frame, the first has ended.
        self.timing.as_ref()?.holds.iter().rfind(|h| h.hand == i && (h.span().0..=h.span().1).contains(&frame))
    }
    fn place(&self, i: usize, frame: f32) -> Option<usize> {
        match &self.timing {
            Some(timing) => timing.holds.iter().rposition(|h| h.hand == i && (h.span().0..=h.span().1).contains(&frame)),
            None => self.places.iter().position(|p| p.hand == i),
        }
    }
    /// The held part and the whole prop, seen from a grip point.
    fn seen(&self, k: usize) -> (Part, Shape) {
        let origin = if self.plain { Vec3::ZERO } else { self.places[k].point };
        (self.shape.nearest(origin).seen_from(origin, Quat::IDENTITY), self.shape.seen_from(origin, Quat::IDENTITY))
    }
    /// The turn of the prop in the actor's frame that a hand takes hold of. `scene` is the turn of the actor outside of any cut,
    /// so this never changes while a cut plays, and a grip never flips.
    fn facing(&self, k: usize, hands: &HandRig, scene: Quat) -> Quat {
        // The other arm brings it there.
        if let Some(meet) = self.places[k].meet {
            return meet.rotation;
        }
        // The other hand moves a driven prop. Both reach forward, so that is how the driver holds it for this choice.
        if let Some(driver) = self.driver {
            // Its own hand keeps the authored turn.
            if self.places[k].hand == driver {
                return Quat::IDENTITY;
            }
            return (forward(driver, &hands.hands[driver]) * self.local(hands).rotation).normalize();
        }
        let meeting = self.timing.as_ref().and_then(|t| t.carry.as_ref()?.meeting(t.holds[k].hand, t.holds[k].start));
        meeting.map_or(self.pose.rotation, |pose| scene.inverse() * pose.turn)
    }
    /// A part that this hand can wrap. It grips it palm first.
    fn bar(&self, k: usize, hands: &HandRig, scene: Quat) -> Option<Bar> {
        let i = self.places[k].hand;
        // An authored turn stays, whatever the prop is.
        if self.driver == Some(i) && self.turned {
            return None;
        }
        let (part, shape) = self.seen(k);
        let size = part.solid.half();
        let long = (0..3).max_by(|a, b| size[*a].total_cmp(&size[*b]))?;
        let [a, b] = [(long + 1) % 3, (long + 2) % 3];
        let thick = size[a].max(size[b]);
        if size[long] <= thick || !hands.hands[i].measured || thick > HANDLE * hands.hands[i].size() {
            return None;
        }
        // Where the thumb and the palm look, in the frame of the part.
        let (thumb, palm, other) = if let Some(driver) = self.driver {
            let (hand, turn) = (hands.hands[driver], (self.pose.rotation * part.turn).inverse());
            (turn * -hand.across, turn * hand.normal, driver != i)
        } else {
            let turn = wrist(i, size, self.facing(k, hands, scene) * part.turn);
            (turn * Vec3::Z, turn * Vec3::NEG_Y, false)
        };
        // The thumbs of two hands point at each other.
        let head = if (thumb[long] < -0.01) == other { 1. } else { -1. };
        let face = if palm[a].abs() > palm[b].abs() { a } else { b };
        let z = Vec3::AXES[long] * head;
        let y = Vec3::AXES[face] * if palm[face] < 0. { -1. } else { 1. };
        let turn = (part.turn * Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z))).normalize();
        let axis = turn * Vec3::Z;
        // The grip point may be on the surface, or past the end.
        let at = part.at + axis * (-part.at.dot(axis)).clamp(-size[long], size[long]);
        Some(Bar { turn, at, half: Vec3::new(size[a + b - face], size[face], size[long]), shape: shape.seen_from(at, turn), wide: None })
    }
    /// A prop that this hand cannot wrap. Its turn in the hand never changes.
    fn wide(&self, k: usize, hands: &HandRig, scene: Quat) -> Option<Bar> {
        let i = self.places[k].hand;
        if !hands.hands[i].measured {
            return None;
        }
        let (part, shape) = self.seen(k);
        let turn = self.turn_in_hand(k, &part, hands, self.facing(k, hands, scene));
        let at = hands.hands[i].contact(turn, &part);
        Some(Bar { turn: Quat::IDENTITY, at: Vec3::ZERO, half: Vec3::ZERO, shape, wide: Some((turn, at)) })
    }
    fn wanted(&self, k: usize, hands: &HandRig, scene: Quat) -> Option<Bar> {
        self.bar(k, hands, scene).or_else(|| self.wide(k, hands, scene))
    }
    /// What the solver has to fit, for each hold.
    pub fn bars(&self, hands: &HandRig, scene: Quat) -> Vec<Option<Bar>> {
        (0..self.places.len()).map(|k| self.wanted(k, hands, scene)).collect()
    }
    pub fn hand_of(&self, k: usize) -> usize {
        self.places[k].hand
    }
    /// How the prop is turned in the hand if the solver does not decide it.
    fn turn_in_hand(&self, k: usize, part: &Part, hands: &HandRig, facing: Quat) -> Quat {
        let i = self.places[k].hand;
        if self.driver == Some(i) {
            return self.pose.rotation;
        }
        let hand = &hands.hands[i];
        // From the measured palm to the one that `wrist` assumes.
        let side = if i == 0 { 1. } else { -1. };
        let level = Quat::from_mat3(&Mat3::from_cols(hand.along * side, -hand.normal, -hand.across)).inverse();
        (part.turn * wrist(i, part.solid.half(), facing * part.turn) * level).inverse().normalize()
    }
    /// The prop in the frame of the hand that holds it, and the digits if the solver has them.
    fn in_hand(&self, k: usize, hands: &HandRig, scene: Quat, facing: Quat) -> (Transform, Option<[[Quat; 3]; 5]>) {
        let Place { hand: i, point, .. } = self.places[k];
        if let Some(solved) = &hands.solved
            && let Some(Some(grasp)) = solved.grasps.get(k)
            && let Some(Some(bar)) = solved.bars.get(k)
            && self.wanted(k, hands, scene).as_ref() == Some(bar)
        {
            let turn = (grasp.handle * bar.turn.inverse()).normalize();
            return (Transform::from_translation(grasp.middle - turn * (point + bar.at)).with_rotation(turn), Some(grasp.turns));
        }
        let (part, _) = self.seen(k);
        let turn = self.turn_in_hand(k, &part, hands, facing);
        (Transform::from_translation(hands.hands[i].contact(turn, &part) - turn * point).with_rotation(turn), None)
    }
    /// The same, and close the digits for it.
    fn fit(&self, k: usize, hands: &mut HandRig, scene: Quat, facing: Quat) -> Transform {
        let (prop, turns) = self.in_hand(k, hands, scene, facing);
        let i = self.places[k].hand;
        if let Some(turns) = turns {
            // No prop has this shape, so another grip is fitted again.
            hands.held[i] = Fit(prop.rotation, None, turns);
        } else {
            hands.close(i, prop.rotation, prop.transform_point(self.places[k].point), self.seen(k).1);
        }
        prop
    }
    pub fn parent(&self, root: Entity, r: &RigBindings) -> Entity {
        self.driver.and_then(|i| r.bones.get(["hand.L", "hand.R"][i]).copied()).unwrap_or(root)
    }
    /// The prop under its parent. Props with holds are placed every frame instead.
    pub fn local(&self, hands: &HandRig) -> Transform {
        let driven = self.driver.and_then(|i| self.place(i, 0.));
        driven.map_or(self.pose, |k| self.in_hand(k, hands, Quat::IDENTITY, Quat::IDENTITY).0)
    }
    /// Where the arm that carries the prop brings it for the other hand, and how far it is on the way. After a handoff, it stays
    /// there until the hand that gave the prop is off it.
    fn lifted(&self, carrier: usize, frame: f32) -> Option<(Transform, f32)> {
        let Timing { holds, carry } = self.timing.as_ref()?;
        let own = self.place(carrier, frame).and_then(|k| Some((self.places[k].meet?, carry.as_ref()?.since(frame))));
        let other = |(p, h): (&Place, &Hold)| {
            // Only the hand that gave the prop away. One that comes back later asks for itself.
            let given = own.filter(|(_, taken)| h.start < *taken).map(|(to, _)| to);
            Some((p.meet.or(given).filter(|_| p.hand != carrier)?, h.lift(frame)))
        };
        // Of two holds shortly after each other, the first fades out while the second comes. A place that is reached counts alone.
        let odds = |w: f32| w / (1. - w).max(1e-6);
        let mut sum = 0.;
        self.places.iter().zip(holds).filter_map(other).filter(|(_, w)| *w > 0.).reduce(|(a, wa), (b, wb)| {
            sum += if sum == 0. { odds(wa) } else { 0. };
            let share = odds(wb) / (sum + odds(wb));
            sum += odds(wb);
            (Transform::from_translation(a.translation.lerp(b.translation, share)).with_rotation(a.rotation.slerp(b.rotation, share)), wa.max(wb))
        })
    }
    /// Fit the hands to the prop at a frame. `scene` is the actor's place in the scene at this frame, `authored` its
    /// turn outside of any cut, and `wrists` are the hands without the grip, in the actor's frame.
    pub fn plan(&self, hands: &mut HandRig, phases: [Phase; 2], frame: f32, scene: Transform, authored: Quat, wrists: [Option<Transform>; 2]) -> Plan {
        let mut plan = Plan::default();
        let blend = |base: Transform, to: Transform, reach: f32, orient: f32| {
            Transform::from_translation(base.translation.lerp(to.translation, reach)).with_rotation(base.rotation.slerp(to.rotation, orient))
        };
        let inside = |p: Pose| {
            let turn = scene.rotation.inverse();
            Transform::from_translation(turn * (p.at - scene.translation) / scene.scale).with_rotation((turn * p.turn).normalize())
        };
        let mut carrier = self.driver;
        let prop = if let Some(i) = self.driver {
            if phases[i].reach.max(phases[i].close) > 0. {
                self.fit(self.place(i, frame).unwrap(), hands, authored, Quat::IDENTITY);
            }
            wrists[i].map(|w| w.mul_transform(self.local(hands)))
        } else {
            match self.timing.as_ref().and_then(|t| t.carry.as_ref()).map(|c| c.at(frame)) {
                None => Some(self.pose),
                Some(Carried::Still(pose)) => Some(inside(pose)),
                Some(Carried::By { hand, towards }) => {
                    carrier = Some(hand);
                    // Every carry has a hold.
                    self.place(hand, frame).zip(wrists[hand]).map(|(k, base)| {
                        let held = self.fit(k, hands, authored, self.facing(k, hands, authored));
                        let mut wrist = base;
                        if let Some((to, weight)) = self.lifted(hand, frame) {
                            wrist = blend(base, to.mul_transform(inverse(held)), weight, weight);
                            plan.wrists[hand] = Some((wrist, weight));
                        }
                        if let Some((pose, weight)) = towards {
                            wrist = blend(wrist, inside(pose).mul_transform(inverse(held)), weight, weight);
                            let up = plan.wrists[hand].map_or(0., |(_, up)| up);
                            plan.wrists[hand] = Some((wrist, up.max(weight)));
                        }
                        plan.prop = Some((wrist.mul_transform(held), Some(Carrier { hand, held, free: 1. - towards.map_or(0., |(_, weight)| weight) })));
                        wrist.mul_transform(held)
                    })
                }
            }
        };
        let Some(prop) = prop else { return plan };
        if self.driver.is_none() && plan.prop.is_none() {
            plan.prop = Some((prop, None));
        }
        let mut held_by = [None; 2];
        for i in 0..2 {
            let phase = phases[i];
            let Some(k) = self.place(i, frame).filter(|_| phase.reach > 0. || phase.orient > 0.) else { continue };
            if carrier != Some(i) {
                let facing = if self.timing.is_some() || self.driver.is_some() { self.facing(k, hands, authored) } else { prop.rotation };
                let held = self.fit(k, hands, authored, facing);
                let mut to = prop.mul_transform(inverse(held));
                let hand = &hands.hands[i];
                to.translation -= to.rotation * hand.normal * phase.away * STANDOFF * hand.size();
                if let Some(base) = wrists[i] {
                    plan.wrists[i] = Some((blend(base, to, phase.reach, phase.orient), phase.reach));
                }
            }
            if phase.reach >= 1. && phase.away <= 0. {
                // Where the hand is, seen from the prop.
                held_by[i] = Some(inverse(self.in_hand(k, hands, authored, self.facing(k, hands, authored)).0));
            }
        }
        if let [Some(left), Some(right)] = held_by
            && hands.hands.iter().all(|h| h.measured)
        {
            let deep = hands.overlap([left, right]);
            if deep > OVERLAP {
                plan.problem = Some(format!("the hands overlap by about {:.0} mm. Move their grip points apart", deep * 1000.));
            }
        }
        plan
    }
}

/// The turn of a wrist that reaches forward and a little inward with the palm down, in the actor's frame.
pub fn forward(i: usize, hand: &HandProfile) -> Quat {
    let ahead = Vec3::new(if i == 0 { -0.5 } else { 0.5 }, 0., 1.).normalize();
    let held = Quat::from_mat3(&Mat3::from_cols(hand.along, hand.normal, hand.along.cross(hand.normal)));
    let reach = Quat::from_mat3(&Mat3::from_cols(ahead, Vec3::NEG_Y, ahead.cross(Vec3::NEG_Y)));
    reach * held.inverse()
}
fn inverse(t: Transform) -> Transform {
    let turn = t.rotation.inverse();
    Transform::from_translation(turn * -t.translation).with_rotation(turn)
}

/// Turn a hand in a box's frame so that its palm crosses the longest side. At rest the fingers point along X, away from the
/// body, the palm faces down and the thumb is on the +Z side.
fn wrist(i: usize, half: Vec3, prop: Quat) -> Quat {
    let side = if i == 0 { 1. } else { -1. };
    let quarter = |n: f32| Quat::from_rotation_y(n * FRAC_PI_2);
    // Along X, and for props without a longest side, the palm comes from above.
    let (base, turns): (_, &[f32]) = if half.z > half.x.max(half.y) {
        (Quat::IDENTITY, &[0., 2.])
    } else if half.y > half.x.max(half.z) {
        // Upright, with the thumb at the top and the palm on any of the four sides.
        (Quat::from_mat3(&Mat3::from_cols(Vec3::Z * side, Vec3::X * side, Vec3::Y)), &[0., 1., 2., 3.])
    } else {
        return quarter(-side);
    };
    // Fingers point forward and a little inward, as the arms reach. Fixed to the actor, so a grip never flips while it moves.
    let ahead = |q: Quat| (prop * q * (Vec3::X * side)).dot(Vec3::new(-0.5 * side, 0., 1.));
    turns.iter().map(|n| quarter(*n) * base).max_by(|a, b| ahead(*a).total_cmp(&ahead(*b))).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grip(more: Value) -> Grip {
        let mut g = json!({"path":"props/test.glb","L":[0,0,0],"R":[0,0,0.2],"position":[0,1,0]});
        g.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        parse(&g).unwrap()
    }
    fn measured() -> HandRig {
        let mut hands = plain_hands();
        for hand in &mut hands.hands {
            hand.measured = true;
        }
        hands
    }
    /// Both wrists with a full grip.
    fn targets(g: &Grip, hands: &mut HandRig) -> [Option<(Vec3, Quat)>; 2] {
        let plan = g.plan(hands, [Phase::even(1., 1.); 2], 0., Transform::IDENTITY, Quat::IDENTITY, [Some(Transform::IDENTITY); 2]);
        plan.wrists.map(|w| w.map(|(t, _)| (t.translation, t.rotation)))
    }
    fn close(a: Vec3, b: Vec3) {
        assert!(a.distance(b) < 1e-5, "{a} instead of {b}");
    }

    #[test]
    fn grip_alignment() {
        let g = grip(json!({"half":[0.015,0.015,0.18]}));
        let mut hands = plain_hands();
        for (i, target) in targets(&g, &mut hands).into_iter().enumerate() {
            let (p, q) = target.unwrap();
            // The palm lies on the surface, above the grip point.
            close(p + q * hands.hands[i].palm, Vec3::new(0., 1.015, [0., 0.2][i]));
        }
    }

    #[test]
    fn palms_cross_the_longest_side() {
        let at = |half: [f32; 3], turn: f32| targets(&grip(json!({"R":[0,0,0],"half":half,"rotation":[0,turn,0]})), &mut plain_hands()).map(|t| t.unwrap().1);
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

    /// Any solved grip: the palm looks at the bar from its -Y side and the thumb is at its head.
    fn solve(g: &Grip, hands: &mut HandRig) {
        let bars = g.bars(hands, Quat::IDENTITY);
        let grasps = (0..bars.len()).map(|k| {
            let side = if g.hand_of(k) == 0 { 1. } else { -1. };
            // Z to the thumb and Y out of the palm, in a hand with its palm down.
            let handle = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_X, Vec3::NEG_Y, Vec3::Z));
            // Other props keep their turn.
            bars[k].as_ref().map(|bar| Grasp {
                handle: bar.wide.map_or(handle, |w| w.0),
                middle: Vec3::new(0.05 * side, -0.04, 0.),
                turns: [[Quat::from_rotation_z(0.5); 3]; 5],
            })
        });
        hands.solved = Some(Solved { grasps: grasps.collect(), bars, skin: vec![] });
    }

    #[test]
    fn thin_bars_are_held_palm_first() {
        let bar = json!({"half":[0.015,0.015,0.2]});
        assert!(grip(bar.clone()).bars(&plain_hands(), Quat::IDENTITY).iter().all(Option::is_none), "the size of the hand is unknown");
        let has = |more: Value| grip(more).bars(&measured(), Quat::IDENTITY).iter().map(|b| b.as_ref().unwrap().wide.is_none()).collect::<Vec<_>>();
        assert_eq!(has(bar), [true, true]);
        assert_eq!(has(json!({"half":[0.036,0.006,0.073]})), [false, false]);
        assert_eq!(has(json!({"half":[0.015,0.015,0.2],"driver":"L"})), [true, true]);
        // A prop with an authored turn in the hand keeps it.
        assert_eq!(has(json!({"half":[0.015,0.015,0.2],"driver":"L","rotation":[0,0,0]})), [false, true]);
        assert_eq!(has(json!({"shapes":[{"type":"sphere","radius":0.03}]})), [false, false]);
        // Along any axis, also as a shape with its own turn, and for one hand.
        let round = json!([{"type":"cylinder","radius":0.015,"length":0.4,"rotation":[90,0,0]}]);
        for shape in [json!({"half":[0.2,0.015,0.015]}), json!({"half":[0.015,0.2,0.015]}), json!({"shapes":round}), json!({"half":[0.015,0.015,0.2]})] {
            let mut g = json!({"path":"props/test.glb","L":[0,0,0],"position":[0,1,0.3]});
            g.as_object_mut().unwrap().extend(shape.as_object().unwrap().clone());
            let g = parse(&g).unwrap();
            let mut hands = measured();
            // The hand comes from the same side as without the solver.
            let before = targets(&g, &mut hands)[0].unwrap().1;
            solve(&g, &mut hands);
            let (p, q) = targets(&g, &mut hands)[0].unwrap();
            close(p + q * Vec3::new(0.05, -0.04, 0.), Vec3::new(0., 1., 0.3));
            close(q * Vec3::Z, before * Vec3::Z);
            close(q * Vec3::NEG_Y, before * Vec3::NEG_Y);
            assert_eq!(hands.hold(0, 0, 0), Quat::from_rotation_z(0.5));
        }
    }

    #[test]
    fn another_grip_does_not_keep_the_digits() {
        let mut hands = measured();
        let bar = grip(json!({"half":[0.015,0.015,0.2]}));
        solve(&bar, &mut hands);
        targets(&bar, &mut hands);
        let turn = hands.hold(0, 0, 0);
        targets(&grip(json!({"half":[0.036,0.006,0.073]})), &mut hands);
        assert_ne!(hands.hold(0, 0, 0), turn);
    }

    #[test]
    fn a_hand_holds_the_part_at_its_grip_point() {
        // A hammer with its handle beside the origin.
        let shapes =
            json!([{"type":"capsule","radius":0.012,"length":0.3,"position":[0.1,0,0]}, {"type":"box","half":[0.05,0.03,0.03],"position":[0.1,0,0.17]}]);
        let g = grip(json!({"shapes":shapes,"L":[0.1,0,-0.05],"R":[0.1,0,0.17]}));
        let bars = g.bars(&measured(), Quat::IDENTITY);
        let bar = bars[0].as_ref().unwrap();
        assert!(bar.half.distance(Vec3::new(0.012, 0.012, 0.15)) < 1e-6 && bars[1].as_ref().unwrap().wide.is_some());
        // The bar starts at the grip point, and the digits also see the head.
        assert!((bar.shape.gap(Vec3::X * 0.02) - 0.008).abs() < 1e-6);
        assert!(bar.shape.gap(bar.turn.inverse() * Vec3::new(0.04, 0., 0.22)) < 0.);
        // The palm on the head lies on its top.
        let mut hands = measured();
        let (p, q) = targets(&g, &mut hands)[1].unwrap();
        assert!(((p + q * hands.hands[1].palm).y - 1.03).abs() < 1e-5);
    }

    #[test]
    fn the_driver_and_the_other_hand_share_a_bar() {
        for half in [[0.015, 0.015, 0.2], [0.2, 0.015, 0.015]] {
            let g = grip(json!({"half":half,"L":[half[0] - 0.015,0,half[2] - 0.015],"R":[0,0,0],"driver":"L"}));
            let mut hands = measured();
            solve(&g, &mut hands);
            let base = [Some(Transform::from_xyz(0.2, 1., 0.3).with_rotation(Quat::from_rotation_y(0.4))), Some(Transform::IDENTITY)];
            let plan = g.plan(&mut hands, [Phase::even(1., 1.); 2], 0., Transform::IDENTITY, Quat::IDENTITY, base);
            // The hand that carries it stays with the clip, and nothing else moves the prop.
            assert!(plan.wrists[0].is_none() && plan.prop.is_none());
            let prop = base[0].unwrap().mul_transform(g.local(&hands));
            let (right, _) = plan.wrists[1].unwrap();
            close(right.transform_point(Vec3::new(-0.05, -0.04, 0.)), prop.translation);
            // The thumbs point at each other along the bar.
            assert!((base[0].unwrap().rotation * Vec3::Z).dot(right.rotation * Vec3::Z) < -0.999);
        }
    }

    #[test]
    fn overlapping_hands_are_reported() {
        let problem = |more: Value| {
            let g = grip(more);
            let plan = g.plan(&mut measured(), [Phase::even(1., 1.); 2], 0., Transform::IDENTITY, Quat::IDENTITY, [Some(Transform::IDENTITY); 2]);
            plan.problem
        };
        assert!(problem(json!({"half":[0.015,0.015,0.2],"R":[0,0,0.02]})).unwrap().contains("the hands overlap by about"));
        assert_eq!(problem(json!({"half":[0.015,0.015,0.2],"R":[0,0,0.2]})), None);
        // At the same height of a post, but on opposite sides of it.
        assert_eq!(problem(json!({"half":[0.06,0.3,0.06],"R":[0,0,0]})), None);
    }

    #[test]
    fn the_other_hand_on_a_driven_box_keeps_its_side() {
        let g = grip(json!({"half":[0.1,0.03,0.15],"L":[0.1,0,0],"R":[-0.1,0,0],"driver":"L","rotation":[0,20,0]}));
        let bars = g.bars(&measured(), Quat::IDENTITY);
        assert!(bars.iter().all(|b| b.as_ref().unwrap().wide.is_some()));
        // However the arm that drives the box moves, the solved grip stays valid.
        let turn = |arm: Quat| {
            let mut hands = measured();
            solve(&g, &mut hands);
            let base = Transform::from_xyz(0.2, 1., 0.3).with_rotation(arm);
            let plan = g.plan(&mut hands, [Phase::even(1., 1.); 2], 0., Transform::IDENTITY, Quat::IDENTITY, [Some(base); 2]);
            let prop = base.mul_transform(g.local(&hands));
            (inverse(prop).mul_transform(plan.wrists[1].unwrap().0), hands.hold(1, 0, 0))
        };
        let (still, digits) = turn(Quat::IDENTITY);
        assert_eq!(digits, Quat::from_rotation_z(0.5));
        for step in 1..12 {
            let (now, digits) = turn(Quat::from_euler(EulerRot::XYZ, step as f32 * 0.3, step as f32 * 0.5, 0.));
            assert!(
                now.rotation.angle_between(still.rotation) < 1e-2 && now.translation.distance(still.translation) < 1e-4 && digits == Quat::from_rotation_z(0.5)
            );
        }
    }

    #[test]
    fn mistakes_have_a_reason() {
        let bad = |more: Value, reason: &str| {
            let mut g = json!({"path":"props/test.glb","L":[0,0,0],"half":[0.1,0.1,0.1],"position":[0,1,0]});
            g.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            let found = parse(&g).err().unwrap();
            assert!(found.contains(reason), "{found}");
        };
        bad(json!({"path":"../test.glb"}), "path");
        bad(json!({"shapes":[{"type":"sphere","radius":0.1}]}), "either half or shapes");
        bad(json!({"half":[0.1,0,0.1]}), "half");
        bad(json!({"driver":"R"}), "drives");
        bad(json!({"driver":"L","holds":[{"hand":"L"}]}), "driver");
        bad(json!({"holds":[]}), "holds");
        bad(json!({"holds":[{"hand":"R"}]}), "no grip point");
        bad(json!({"holds":[{"hand":"L","strength":2}]}), "strength");
        bad(json!({"holds":[{"hand":"L","end":20},{"hand":"L","start":30}]}), "overlap");
        bad(json!({"holds":[{"hand":"L"}],"carry":[{"frame":0,"by":"left"}]}), "by must be");
        bad(json!({"position":null}), "position");
        bad(json!({"rotation":[3e38,0,0]}), "rotation");
        let mut g = json!({"path":"props/test.glb","L":[0,0,0],"position":[0,1,0]});
        for shape in [json!({"type":"cone"}), json!({"type":"cylinder","radius":0.1}), json!({"type":"capsule","radius":0.1,"length":0.1})] {
            g["shapes"] = json!([shape]);
            assert!(parse(&g).is_err(), "{shape}");
        }
    }
}
