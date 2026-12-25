//! Palm-first grip: lay a handle across the palm, move the thumb over it, then close the fingers until the skin touches.
use crate::{Bends, HandProfile, Shape};
use glam::{Affine3A, Mat4, Quat, Vec3, Vec4};

mod pose;

/// Skin this close to the handle touches it, in metres.
const TOUCH: f32 = 0.0003;
/// A handle leaves the palm between thumb and index finger, this many degrees closer to the fingertips than straight across.
const DIAGONAL: f32 = 20.;
/// How far a handle lies from that gap towards the fingers, in distances from wrist to knuckles. They wrap it at their base.
const FORWARD: f32 = 0.23;
/// Points per side of a triangle, because the hand's triangles are up to 1 cm wide.
const GRID: usize = 4;
const THUMB: usize = 0;

/// What moves a part of a skin vertex: a segment of a digit, or the hand itself.
pub type Joint = Option<(usize, usize)>;
/// The place of a vertex in the frame of each joint of this hand that moves it, with its weight.
pub type Vertex = Vec<(Joint, Vec3, f32)>;

/// A skin point in the frames of the hand and of one digit's segments. Each has its weight in W, already multiplied in.
#[derive(Clone, Copy, Default)]
struct Point([Vec4; 4]);

/// The skin of one hand, posed by its digits. Fingers are straight wherever they only pull on something else.
pub struct Skin {
    hand: HandProfile,
    /// The joints at rest, in the frame of the joint above.
    rest: [[Affine3A; 3]; 5],
    /// Points by digit and by the first segment that they belong to.
    digits: [[Vec<Point>; 3]; 5],
    /// These follow the thumb a little.
    palm: Vec<Point>,
    between: Vec<Point>,
    /// The straight fingers.
    fingers: Vec<Vec3>,
}

/// A held handle in the frame of the hand.
#[derive(Clone, Copy, Debug)]
pub struct Grasp {
    /// The turn of a handle along Z with its head on the thumb's side and the palm on its -Y side.
    pub handle: Quat,
    /// The middle of the handle where it crosses the hand.
    pub middle: Vec3,
    /// How far each joint turns from rest.
    pub turns: [[Quat; 3]; 5],
}

/// The part of a prop that a hand wraps, in the frame of the hand.
#[derive(Clone, Copy)]
struct Handle<'a> {
    turn: Quat,
    middle: Vec3,
    /// Of the box around it.
    half: Vec3,
    /// The whole prop, in the frame of the handle.
    shape: &'a Shape,
}

impl Handle<'_> {
    fn local(&self, p: Vec3) -> Vec3 {
        self.turn.inverse() * (p - self.middle)
    }
    /// Distance to the surface. Negative is inside.
    fn gap(&self, p: Vec3) -> f32 {
        self.shape.gap(self.local(p))
    }
    fn nearest(&self, points: impl Iterator<Item = Vec3>) -> f32 {
        points.map(|p| self.gap(p)).fold(f32::MAX, f32::min)
    }
}

impl Point {
    fn at(&self, segments: &[Affine3A; 3]) -> Vec3 {
        let [hand, rest @ ..] = &self.0;
        let moved = rest.iter().zip(segments).filter(|(v, _)| v.w > 0.);
        moved.fold(hand.truncate(), |sum, (v, m)| sum + m.matrix3 * v.truncate() + Vec3::from(m.translation) * v.w)
    }
}

impl Skin {
    /// `joints` are the thumb to the little finger at rest in the frame of the hand, as for `HandProfile::measure`.
    pub fn new(hand: HandProfile, joints: [[Mat4; 3]; 5], vertices: &[Vertex], faces: impl Iterator<Item = [usize; 3]>) -> Self {
        let joints = joints.map(|digit| digit.map(Affine3A::from_mat4));
        let rest = joints.map(|[a, b, c]| [a, a.inverse() * b, b.inverse() * c]);
        let mut skin = Self { hand, rest, digits: Default::default(), palm: vec![], between: vec![], fingers: vec![] };
        let straight: [_; 5] = std::array::from_fn(|d| skin.pose(d, skin.hand.straight(d)));
        // The segment that a vertex belongs to, if one part of the hand has most of its weight.
        let part = |v: &Vertex| {
            let weight = |on: &dyn Fn(Joint) -> bool| v.iter().filter(|(j, ..)| on(*j)).map(|(.., w)| w).sum::<f32>();
            if weight(&|j| j.is_none()) > 0.5 {
                return Some(None);
            }
            (0..5).flat_map(|d| (0..3).rev().map(move |s| (d, s))).find(|(d, s)| weight(&|j| j.is_some_and(|(e, t)| e == *d && t >= *s)) > 0.5).map(Some)
        };
        let on: Vec<_> = vertices.iter().map(|v| v.iter().map(|(.., w)| w).sum::<f32>() > 0.5).collect();
        let parts: Vec<_> = vertices.iter().map(part).collect();
        let mut add = |corners: [usize; 3], shares: &[[f32; 3]]| {
            if corners.iter().any(|c| !on[*c]) {
                return;
            }
            let [a, b, c] = corners.map(|c| parts[c]);
            // A triangle belongs to a digit if all of it does.
            let whole = match (a, b, c) {
                (Some(Some((d, x))), Some(Some((e, y))), Some(Some((f, z)))) if d == e && d == f => Some(Some((d, x.min(y).min(z)))),
                (Some(None), Some(None), Some(None)) => Some(None),
                _ => None,
            };
            if whole.is_none() && [a, b, c].iter().any(|p| matches!(p, Some(Some((THUMB, _))))) {
                return;
            }
            let digit = whole.flatten().map_or(THUMB, |(d, _)| d);
            for share in shares {
                let mut point = Point::default();
                let weight: f32 = corners.iter().zip(share).map(|(c, s)| s * vertices[*c].iter().map(|v| v.2).sum::<f32>()).sum();
                for (corner, share) in corners.iter().zip(share) {
                    for (joint, at, w) in &vertices[*corner] {
                        let w = w * share / weight;
                        match *joint {
                            Some((d, s)) if d == digit => point.0[s + 1] += (*at * w).extend(w),
                            Some((d, s)) => point.0[0] += (straight[d][s].transform_point3(*at) * w).extend(w),
                            None => point.0[0] += (*at * w).extend(w),
                        }
                    }
                }
                match whole {
                    Some(Some((d, s))) => skin.digits[d][s].push(point),
                    Some(None) => skin.palm.push(point),
                    None => skin.between.push(point),
                }
            }
        };
        let step = |i: usize| i as f32 / GRID as f32;
        let inside: Vec<_> = (0..=GRID)
            .flat_map(|i| (0..=GRID - i).map(move |j| [step(i), step(j), step(GRID - i - j)]))
            .filter(|share| share.iter().all(|s| *s < 1.))
            .collect();
        for i in 0..vertices.len() {
            add([i; 3], &[[1., 0., 0.]]);
        }
        for face in faces {
            add(face, &inside);
        }
        skin.fingers = (1..5).flat_map(|d| skin.points(d, 0, straight[d]).collect::<Vec<_>>()).collect();
        skin
    }

    /// The segments of a digit in the frame of the hand.
    fn pose(&self, d: usize, bends: Bends) -> [Affine3A; 3] {
        let turns = self.hand.turns(d, bends).map(Affine3A::from_quat);
        let [a, b, c] = std::array::from_fn(|s| self.rest[d][s] * turns[s]);
        [a, a * b, a * b * c]
    }

    /// Skin of a digit from one of its segments on.
    fn points(&self, d: usize, from: usize, segments: [Affine3A; 3]) -> impl Iterator<Item = Vec3> {
        self.digits[d][from..].iter().flatten().map(move |p| p.at(&segments))
    }

    /// Everything that a handle can lie on.
    fn bed(&self, thumb: [Affine3A; 3]) -> Vec<Vec3> {
        self.palm.iter().chain(&self.between).map(|p| p.at(&thumb)).chain(self.fingers.iter().copied()).collect()
    }

    /// Hold a handle with these half extents, long along Z. `shape` is the whole prop from the point to hold, with the same
    /// axes. None if there is no palm below it.
    pub fn grasp(&self, half: Vec3, shape: &Shape) -> Option<Grasp> {
        self.hold(half, shape).map(|found| self.held(found))
    }

    fn held(&self, (handle, bends): (Handle, [Bends; 5])) -> Grasp {
        Grasp { handle: handle.turn, middle: handle.middle, turns: std::array::from_fn(|d| self.hand.turns(d, bends[d])) }
    }

    fn hold<'a>(&self, half: Vec3, shape: &'a Shape) -> Option<(Handle<'a>, [Bends; 5])> {
        let start = self.hand.straight(THUMB);
        let mut thumb = start;
        let mut handle = self.lay(&self.bed(self.pose(THUMB, thumb)), half, shape)?;
        // The ball of the thumb pushes the handle up, so press and lay in turn.
        for _ in 0..5 {
            thumb = self.press(&handle, start, thumb);
            let bed = self.bed(self.pose(THUMB, thumb));
            if handle.nearest(bed.iter().copied()).abs() < TOUCH {
                break;
            }
            handle = self.lay(&bed, half, shape)?;
        }
        Some((handle, std::array::from_fn(|d| if d == THUMB { thumb } else { self.close(d, &handle) })))
    }

    /// Hold a prop that is too wide or too short to be a handle, without turning it. It starts with its grip point at `middle`
    /// and moves until it touches the hand. None if there is no skin. `shape` is seen from that point, and `turn` is the prop in the frame of the hand.
    pub fn wrap(&self, turn: Quat, middle: Vec3, shape: &Shape) -> Option<Grasp> {
        self.lay_on(turn, middle, shape).map(|found| self.held(found))
    }

    fn lay_on<'a>(&self, turn: Quat, middle: Vec3, shape: &'a Shape) -> Option<(Handle<'a>, [Bends; 5])> {
        let mut handle = Handle { turn, middle, half: Vec3::ZERO, shape };
        let mut thumb = self.hand.straight(THUMB);
        if self.palm.is_empty() {
            return None;
        }
        // The ball of the thumb moves the prop, as for a handle.
        for _ in 0..3 {
            let bed = self.bed(self.pose(THUMB, thumb));
            for _ in 0..50 {
                let gap = handle.nearest(bed.iter().copied());
                handle.middle -= self.hand.normal * gap;
                if gap.abs() < TOUCH {
                    break;
                }
            }
            thumb = self.lean(&handle, thumb);
            if handle.nearest(self.bed(self.pose(THUMB, thumb)).into_iter()).abs() < TOUCH {
                break;
            }
        }
        Some((handle, std::array::from_fn(|d| if d == THUMB { thumb } else { self.close(d, &handle) })))
    }

    /// No skin of the thumb's last segment is further from its joint, give or take what blending adds.
    fn thumb_reach(&self) -> f32 {
        let still = self.pose(THUMB, self.hand.straight(THUMB));
        self.points(THUMB, 2, still).map(|p| p.distance(still[2].translation.into())).fold(0., f32::max) + 0.002
    }

    /// The thumb that touches a wide prop with its last segment and does not sink in, bent as little as possible.
    fn lean(&self, handle: &Handle, last: Bends) -> Bends {
        let (start, reach) = (self.hand.straight(THUMB), self.thumb_reach());
        self.search(start, last, |bends, bound| {
            let segments = self.pose(THUMB, bends);
            let bent: f32 = bends.iter().zip(start).map(|(a, b)| (a - b).abs()).sum::<f32>() * 0.02;
            // The joints alone rule out most poses: too far away, or inside the prop.
            let joint = handle.gap(segments[2].translation.into());
            let least = bent + (joint - reach).max(0.) * 1000. + (-joint).max(0.) * 5000.;
            if least >= bound {
                return least;
            }
            let mut total = bent + handle.nearest(self.points(THUMB, 2, segments)).max(0.) * 1000.;
            if total < bound {
                let all = self.points(THUMB, 0, segments).chain(self.palm.iter().chain(&self.between).map(|p| p.at(&segments)));
                total += (-handle.nearest(all)).max(0.) * 5000.;
            }
            total
        })
    }

    /// The lowest place over the skin, from the heel of the hand to the gap between thumb and index finger.
    fn lay<'a>(&self, bed: &[Vec3], half: Vec3, shape: &'a Shape) -> Option<Handle<'a>> {
        let HandProfile { along, across, normal, .. } = self.hand;
        let (sin, cos) = DIAGONAL.to_radians().sin_cos();
        let (long, aside) = (along * sin - across * cos, along * cos + across * sin);
        let web = (self.rest[THUMB][0] * self.rest[THUMB][1]).translation.midpoint(self.rest[1][0].translation);
        let web = Vec3::from(web).reject_from_normalized(normal) + aside * (half.x - 0.015 + FORWARD * self.hand.size());
        // Slide along the handle to the middle of the palm.
        let ahead = (web - long * web.dot(across) / long.dot(across)).dot(along);
        // Heights above the plane of the hand, for the points below the handle.
        let under: Vec<_> = bed
            .iter()
            .map(|p| Vec3::new(p.dot(along) - ahead, p.dot(across), p.dot(normal)))
            .filter(|p| (p.x * cos + p.y * sin).abs() < half.x && (p.x * sin - p.y * cos).abs() < half.z)
            .collect();
        let height = |p: &Vec3, a: f32, b: f32| p.z - a * p.x - b * p.y;
        let highest = |points: &[Vec3], a: f32, b: f32| points.iter().copied().max_by(|p, q| height(p, a, b).total_cmp(&height(q, a, b)));
        // The height is convex in both slopes.
        let lowest = |f: &dyn Fn(f32) -> f32| {
            let (mut low, mut high) = (-1., 1.);
            for _ in 0..24 {
                let third = (high - low) / 3.;
                if f(low + third) < f(high - third) { high -= third } else { low += third }
            }
            (low + high) / 2.
        };
        // A few points carry the handle. Start with the highest, and add whatever sticks out of the plane that rests on the others.
        let (mut a, mut b) = (0., 0.);
        let mut carry = vec![highest(&under, a, b)?];
        for _ in 0..30 {
            let level = |a: f32, b: f32| carry.iter().map(|p| height(p, a, b)).fold(f32::MIN, f32::max);
            let best = |a: f32| lowest(&|b| level(a, b));
            a = lowest(&|a| level(a, best(a)));
            b = best(a);
            let top = highest(&under, a, b)?;
            if height(&top, a, b) < level(a, b) + 1e-6 {
                break;
            }
            carry.push(top);
        }
        let top = highest(&under, a, b)?;
        let z = (long + normal * (a * sin - b * cos)).normalize();
        let y = (normal - along * a - across * b).reject_from_normalized(z).normalize();
        let turn = Quat::from_mat3(&glam::Mat3::from_cols(y.cross(z), y, z));
        let mut handle = Handle { turn, middle: along * ahead + normal * height(&top, a, b) + y * half.y, half, shape };
        // The footprint of a sloping handle differs a little, so close or open what is left.
        for _ in 0..20 {
            let gap = handle.nearest(bed.iter().copied());
            handle.middle -= y * gap;
            if gap.abs() < 1e-6 {
                break;
            }
        }
        Some(handle)
    }

    /// The thumb whose pad lies on the far side without sinking in, across from as much of the palm as possible.
    fn press(&self, handle: &Handle, start: Bends, last: Bends) -> Bends {
        let up = handle.turn * Vec3::Y;
        let still = self.pose(THUMB, start);
        let under: Vec<_> = self.bed(still).into_iter().filter(|p| handle.local(*p).y < 0.002 - handle.half.y).collect();
        let reach = self.thumb_reach();
        // Every term is positive, so stop once a pose cannot be better than the bound.
        self.search(start, last, |bends, bound| {
            let segments = self.pose(THUMB, bends);
            // The thumb curls around Z, so its pad faces Y.
            let pad = (1. + Vec3::from(segments[2].matrix3.y_axis).normalize().dot(up)) * 8.;
            let away = pad + (handle.gap(segments[2].translation.into()) - reach) * 1000.;
            if away >= bound {
                return away;
            }
            let Some((gap, at)) = self.points(THUMB, 2, segments).map(|p| (handle.gap(p), p)).min_by(|a, b| a.0.total_cmp(&b.0)) else { return f32::MAX };
            let near = handle.local(at);
            // Keep 5 mm away from the edges.
            // The top of a round handle falls off to its sides.
            let top = handle.half.y - handle.shape.gap(Vec3::new(near.x, handle.half.y, near.z)).max(0.);
            let aside = (near.x.abs() - handle.half.x + 0.005).max(0.) + (top - near.y).max(0.);
            let mut total = gap.abs() * 4000. + aside * 2000. + pad;
            if total >= bound {
                return total;
            }
            // The ball of the thumb belongs to the palm, and swells when the thumb turns.
            let sunk = |nearest: f32| (-nearest).max(0.) * 5000.;
            total += sunk(handle.nearest(self.points(THUMB, 0, segments))) + sunk(handle.nearest(self.palm.iter().map(|p| p.at(&segments))));
            if total >= bound {
                return total;
            }
            // The closest skin within 4 mm of the line through the handle, or else whatever is nearest to that line.
            let across = under.iter().map(|p| {
                let below = (at - *p).dot(up);
                let beside = (*p - at + up * below).length();
                ((beside - 0.004).max(0.) * 100. + below, p.distance(at))
            });
            let apart = across.min_by(|a, b| a.0.total_cmp(&b.0)).map_or(0., |found| found.1);
            total + (apart - 2. * handle.half.y).max(0.) * 300.
        })
    }

    /// The cheapest thumb within its limits. `cost` may stop early at anything above its bound.
    fn search(&self, start: Bends, last: Bends, cost: impl Fn(Bends, f32) -> f32) -> Bends {
        let low = [-20., start[1], start[2], -30., 0.];
        let high = [50., start[1] + 60., start[2] + 80., 30., 45.];
        let steps = |i: usize, step: usize| (0..=(high[i] - low[i]) as usize).step_by(step).map(move |v| low[i] + v as f32);
        let mut best = (cost(last, f32::MAX), last);
        for oppose in steps(4, 9) {
            for spread in steps(3, 15) {
                for base in steps(0, 10) {
                    for middle in steps(1, 15) {
                        for tip in steps(2, 20) {
                            let bends = [base, middle, tip, spread, oppose];
                            let found = cost(bends, best.0);
                            if found < best.0 {
                                best = (found, bends);
                            }
                        }
                    }
                }
            }
        }
        for step in [4., 1., 0.25] {
            loop {
                let from = best;
                for i in 0..5 {
                    for sign in [-1., 1.] {
                        let mut bends = from.1;
                        bends[i] = (bends[i] + sign * step).clamp(low[i], high[i]);
                        let found = cost(bends, best.0);
                        if found < best.0 - 1e-5 {
                            best = (found, bends);
                        }
                    }
                }
                if best.0 == from.0 {
                    break;
                }
            }
        }
        best.1
    }

    /// Bend the base, the middle and the last joint of a finger in turn, each until the finger beyond it touches.
    fn close(&self, d: usize, handle: &Handle) -> Bends {
        let start = self.hand.straight(d);
        let bend = |most: usize| {
            let (mut bends, mut base) = (start, 0);
            for (i, limit) in [most, 100, 80].into_iter().enumerate() {
                for step in 1..=limit {
                    let mut next = bends;
                    next[i] = start[i] + step as f32;
                    if self.points(d, i, self.pose(d, next)).any(|p| handle.gap(p) < -TOUCH) {
                        break;
                    }
                    bends = next;
                    if i == 0 {
                        base = step;
                    }
                }
            }
            (handle.nearest(self.points(d, 2, self.pose(d, bends))).max(0.), base, bends)
        };
        let mut best = bend(90);
        // A base that bends as far as it can may leave the tip no room to reach the handle.
        for most in (0..best.1.saturating_sub(4)).rev().step_by(5) {
            if best.0 < 0.001 {
                break;
            }
            let found = bend(most);
            if found.0 < best.0 {
                best = found;
            }
        }
        best.2
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Part, Solid};

    const RADIUS: f32 = 0.008;

    /// A palm, and digits with a round skin. The thumb starts beside the palm and points forward.
    fn skin(side: f32) -> Skin {
        let bone = Mat4::from_mat3(glam::Mat3::from_cols(Vec3::X * side, Vec3::NEG_Y, Vec3::NEG_Z * side));
        let joints = [(0.03, 0.045), (0.085, 0.03), (0.09, 0.01), (0.09, -0.01), (0.08, -0.03)].map(|(x, z)| {
            let turn = if z > 0.04 { Mat4::from_rotation_y(-0.6 * side) } else { Mat4::IDENTITY };
            let knuckle = Mat4::from_translation(Vec3::new(x * side, -0.005, z)) * turn * bone;
            let step = |length: f32| Mat4::from_translation(Vec3::X * length);
            [knuckle, knuckle * step(0.04), knuckle * step(0.065)]
        });
        let hand = HandProfile::measure(side > 0., joints.map(Some));
        let mut vertices: Vec<Vertex> = vec![];
        for (x, z) in (0..=16).flat_map(|x| (-6..=6).map(move |z| (x, z))) {
            vertices.push(vec![(None, Vec3::new(x as f32 * 0.005 * side, -0.02, z as f32 * 0.005), 1.)]);
        }
        for (d, s) in (0..5).flat_map(|d| (0..3).map(move |s| (d, s))) {
            for (along, around) in (0..=8).flat_map(|x| (0..16).map(move |a| (x, a))) {
                let around = Quat::from_rotation_x(around as f32 * std::f32::consts::TAU / 16.) * Vec3::Y * RADIUS;
                vertices.push(vec![(Some((d, s)), Vec3::X * 0.003 * along as f32 + around, 1.)]);
            }
        }
        Skin::new(hand, joints, &vertices, std::iter::empty())
    }

    #[test]
    fn a_handle_lies_in_the_palm_and_every_digit_touches_it() {
        let half = Vec3::new(0.015, 0.015, 0.2);
        let round = |solid| Shape::new(vec![Part { solid, at: Vec3::ZERO, turn: Quat::IDENTITY }]).unwrap();
        for shape in [&Shape::cuboid(half).unwrap(), &round(Solid::Cylinder { radius: 0.015, half: 0.2 }), &round(Solid::Capsule { radius: 0.015, half: 0.2 })]
        {
            wraps(half, shape);
        }
    }

    fn wraps(half: Vec3, shape: &Shape) {
        let [left, right] = [1., -1.].map(|side| {
            let skin = skin(side);
            let found = skin.grasp(half, shape).unwrap();
            let handle = Handle { turn: found.handle, middle: found.middle, half, shape };
            // It leaves between thumb and index finger, closer to the fingertips than it enters.
            let long = found.handle * Vec3::Z;
            assert!(long.dot(skin.hand.across) < -0.8 && long.dot(skin.hand.along) > 0.2, "{long}");
            assert!((found.handle * Vec3::Y).dot(skin.hand.normal) > 0.8);
            let segments = |d: usize| {
                let [a, b, c]: [_; 3] = std::array::from_fn(|s| skin.rest[d][s] * Affine3A::from_quat(found.turns[d][s]));
                [a, a * b, a * b * c]
            };
            let palm = handle.nearest(skin.palm.iter().map(|p| p.at(&segments(THUMB))));
            assert!(palm.abs() < 0.001, "the palm is {palm} away");
            for d in 0..5 {
                let all = handle.nearest(skin.points(d, 0, segments(d)));
                let tip = handle.nearest(skin.points(d, 2, segments(d)));
                assert!(all > -0.001 && tip < 0.002, "digit {d}: {all} and {tip}");
            }
            // The thumb is on the other side of the handle.
            let tip = Vec3::from((segments(THUMB)[2]).translation);
            assert!(handle.local(tip).y > 0., "{tip}");
            (found.middle, found.handle * Vec3::Z)
        });
        let mirrored = |a: Vec3, b: Vec3| assert!((a * Vec3::new(-1., 1., 1.)).distance(b) < 0.002, "{a} and {b}");
        mirrored(left.0, right.0);
        mirrored(left.1, right.1);
    }

    #[test]
    fn wide_props_touch_without_sinking_in() {
        for side in [1., -1.] {
            let skin = skin(side);
            for solid in [Solid::Box { half: Vec3::new(0.04, 0.02, 0.1) }, Solid::Box { half: Vec3::splat(0.03) }, Solid::Sphere { radius: 0.035 }] {
                let shape = Shape::new(vec![Part { solid, at: Vec3::ZERO, turn: Quat::IDENTITY }]).unwrap();
                let found = skin.wrap(Quat::IDENTITY, Vec3::new(0.06 * side, -0.08, 0.), &shape).unwrap();
                let handle = Handle { turn: found.handle, middle: found.middle, half: Vec3::ZERO, shape: &shape };
                for d in 0..5 {
                    let [a, b, c]: [_; 3] = std::array::from_fn(|s| skin.rest[d][s] * Affine3A::from_quat(found.turns[d][s]));
                    let segments = [a, a * b, a * b * c];
                    let gap = handle.nearest(skin.points(d, 0, segments));
                    assert!(gap > -0.001, "{solid:?}, digit {d}: {gap}");
                    if d == THUMB {
                        let palm = handle.nearest(skin.bed(segments).into_iter());
                        assert!(palm.abs() < 0.001 && gap < 0.003, "{solid:?}: palm {palm}, thumb {gap}");
                    }
                }
            }
        }
    }

    #[test]
    fn gestures_fit_the_skin() {
        use crate::Gesture;
        let [left, right] = [1., -1.].map(|side| {
            let skin = skin(side);
            Gesture::ALL.map(|gesture| {
                let bends = skin.gesture(gesture);
                let segments: [_; 5] = std::array::from_fn(|d| {
                    let turns = skin.hand.digit(d, bends[d]);
                    let [a, b, c]: [_; 3] = std::array::from_fn(|s| skin.rest[d][s] * Affine3A::from_quat(turns[s]));
                    [a, a * b, a * b * c]
                });
                let parts = |d: usize| Shape::new(skin.segments(d, bends[d]).to_vec()).unwrap();
                let thumb = |d: usize| skin.points(THUMB, 0, segments[THUMB]).map(|p| parts(d).gap(p)).fold(f32::MAX, f32::min);
                // No finger goes through the palm, which is 2 cm below the joints here.
                for (d, segment) in segments.iter().enumerate().skip(1) {
                    // The palm ends at the knuckles, and its height map has cells of 4 mm.
                    let lowest = skin.points(d, 1, *segment).filter(|p| p.x * side < 0.076 && p.z.abs() < 0.028).map(|p| -p.y).fold(f32::MAX, f32::min);
                    assert!(lowest > 0.019, "{gesture:?}, digit {d}: {lowest}");
                }
                if gesture == Gesture::Fist {
                    // They stop at the palm, not at the angles of the preset.
                    assert!((1..5).all(|d| bends[d][..3] != gesture.bends()[d][..3]), "{bends:?}");
                }
                match gesture {
                    Gesture::Fist => assert!(thumb(1).min(thumb(2)).abs() < 0.001),
                    Gesture::Point => assert!(thumb(2).abs() < 0.001 && bends[1] == [0.; 5]),
                    Gesture::Pinch => assert!(thumb(1).abs() < 0.001),
                    _ => {}
                }
                segments.map(|s| s[2].transform_point3(Vec3::X * 0.02))
            })
        });
        for ((left, right), gesture) in left.iter().zip(right).zip(Gesture::ALL) {
            for (d, (a, b)) in left.iter().zip(right).enumerate() {
                let apart = (*a * Vec3::new(-1., 1., 1.)).distance(b);
                assert!(apart < 0.006, "{gesture:?}, digit {d}: {apart}");
            }
        }
    }

    #[test]
    fn no_skin_gives_no_grasp() {
        let empty = Skin { palm: vec![], fingers: vec![], ..skin(1.) };
        assert!(empty.grasp(Vec3::new(0.015, 0.015, 0.2), &Shape::cuboid(Vec3::new(0.015, 0.015, 0.2)).unwrap()).is_none());
    }
}
