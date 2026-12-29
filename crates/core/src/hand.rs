//! Palm and finger measurements of one hand, from its joints at rest. Positions are metres in the hand's frame.
use crate::{Part, Shape};
use glam::{Mat4, Quat, Vec3};

/// The middle of the palm, from the wrist to the knuckles.
const GRIP: f32 = 0.65;
// shortcut: the skin is not read and no joint marks a fingertip. Both follow the distance from the wrist to the knuckles, within
// 1 mm on the four Rocketbox avatars. Read the mesh if a body with other proportions needs it.
const DEPTH: f32 = 0.335;
/// Last segments, thumb to little finger.
const TIPS: [f32; 5] = [0.3, 0.25, 0.258, 0.236, 0.2];
/// Flesh between the bone and a held prop, for the segments of the thumb and of the fingers.
const FLESH: [[f32; 3]; 2] = [[0.1, 0.14, 0.11], [0.12, 0.08, 0.055]];

/// Degrees: flexion towards the palm, deviation towards the thumb, and twist that turns a lowered palm up.
pub const WRIST_LIMITS: [[f32; 2]; 3] = [[-70., 80.], [-30., 20.], [-80., 80.]];

/// Degrees that a digit turns: base, middle, tip, spread and opposition.
pub type Bends = [f32; 5];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandProfile {
    /// False if the knuckles are unknown and the palm is that of the shipped mannequin.
    pub measured: bool,
    /// Where a straight handle rests, level with the ball of the thumb. The middle of the palm is up to 1 cm less deep.
    pub palm: Vec3,
    /// Out of the palm.
    pub normal: Vec3,
    /// From the wrist to the knuckles.
    pub along: Vec3,
    /// From the index finger to the little finger.
    pub across: Vec3,
    /// Between the knuckles of the outermost fingers.
    pub width: f32,
    /// Thumb to little finger.
    pub digits: [Option<Digit>; 5],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Digit {
    pub knuckle: Vec3,
    /// Of the first joint.
    pub rotation: Quat,
    pub lengths: [f32; 3],
    /// Bend at rest in radians, positive when curling. The first is from `along`: a finger towards the palm, the thumb
    /// towards the little finger.
    pub bend: [f32; 3],
}

impl HandProfile {
    /// `digits` has the joints of the thumb to the little finger at rest, with X along the bone and curl around Z.
    pub fn measure(left: bool, digits: [Option<[Mat4; 3]>; 5]) -> Self {
        let side = if left { 1. } else { -1. };
        let at = |m: &Mat4| m.w_axis.truncate();
        // The T pose has the palms down. The numbers are from the mannequin's hand.
        // shortcut: this hand is adult-sized. Scale it once a child without finger joints exists.
        let mut hand = Self {
            measured: false,
            palm: Vec3::new(0.05 * side, -0.043, 0.),
            normal: Vec3::NEG_Y,
            along: Vec3::X * side,
            across: Vec3::NEG_Z,
            width: 0.036,
            digits: [None; 5],
        };
        let mut size = 0.05 / GRIP;
        let mut fingers = digits[1..].iter().flatten().map(|joints| at(&joints[0]));
        if let (Some(first), Some(last)) = (fingers.next(), fingers.next_back()) {
            let row = (first + last) / 2.;
            if let (Some(along), Some(normal)) = (row.try_normalize(), ((last - first).cross(row) * side).try_normalize()) {
                size = row.length();
                hand = Self {
                    measured: true,
                    palm: row * GRIP + normal * size * DEPTH,
                    normal,
                    along,
                    across: along.cross(normal) * side,
                    width: first.distance(last),
                    ..hand
                };
            }
        }
        hand.digits = std::array::from_fn(|d| {
            let joints = digits[d]?;
            let [x, y] = [0, 1].map(|axis| joints.map(|j| j.col(axis).truncate().normalize()));
            let [a, b, c] = joints.map(|j| at(&j));
            let bend = |to: Vec3, along: Vec3, curl: Vec3| to.dot(curl).atan2(to.dot(along));
            Some(Digit {
                knuckle: a,
                rotation: Quat::from_mat4(&joints[0]).normalize(),
                lengths: [a.distance(b), b.distance(c), size * TIPS[d]],
                bend: [bend(x[0], hand.along, if d == 0 { hand.across } else { hand.normal }), bend(x[1], x[0], y[0]), bend(x[2], x[1], y[1])],
            })
        });
        hand
    }

    /// A hand without finger joints, whose model says how deep its palm is.
    pub fn with_palm(mut self, depth: Option<f32>) -> Self {
        if let Some(depth) = depth.filter(|d| !self.measured && (0.002..=0.1).contains(d)) {
            self.palm.y = -depth;
        }
        self
    }

    fn side(&self) -> f32 {
        self.along.cross(self.normal).dot(self.across).signum()
    }

    /// Degrees that base, middle, tip, spread and opposition may add to a digit's rest. The bends count from a straight finger.
    pub fn finger_limits(&self, digit: usize) -> [[f32; 2]; 5] {
        let rest = self.digits[digit].map_or([0.; 3], |d| d.bend.map(f32::to_degrees));
        // The rest itself is always allowed.
        let bend = |i: usize, low: f32, high: f32| [(low - rest[i]).min(0.), (high - rest[i]).max(0.)];
        let thumb = digit == 0;
        // A thumb rests beside the palm, so its base counts from there.
        let base = if thumb { [-20., 50.] } else { bend(0, -20., 90.) };
        [base, bend(1, 0., if thumb { 60. } else { 100. }), bend(2, 0., 80.), [-30., 30.], [0., if thumb { 45. } else { 0. }]]
    }

    /// Swing the thumb in front of the palm. The result turns its first joint from rest.
    pub fn oppose(&self, angle: f32) -> Quat {
        let Some(thumb) = self.digits[0] else { return Quat::IDENTITY };
        // A thumb points nearly along the palm, so a turn around that axis alone would mostly roll it and fold its skin.
        let axis = Quat::from_axis_angle(self.normal, -30f32.to_radians() * self.side()) * self.along;
        Quat::from_axis_angle(thumb.rotation.inverse() * axis, angle * self.side())
    }

    /// At rest the curl axes lean, so bent fingers would run into each other. This turn makes one curl beside the others.
    pub(crate) fn level(&self, digit: usize) -> Quat {
        let Some(digit) = self.digits[digit] else { return Quat::IDENTITY };
        let across = digit.rotation.inverse() * self.across;
        Quat::from_rotation_arc(Vec3::Z, across * across.z.signum())
    }

    /// The bends from rest that make a digit straight. A thumb's base has no bend, only a direction beside the palm.
    pub fn straight(&self, digit: usize) -> Bends {
        let [a, b, c] = self.digits[digit].map_or([0.; 3], |digit| digit.bend.map(|v| -v.to_degrees()));
        [if digit == 0 { 0. } else { a }, b, c, 0., 0.]
    }

    /// Turns from rest, as `il_teatrino.hand.finger` makes them. Fingers also curl side by side.
    pub fn turns(&self, digit: usize, [base, middle, tip, spread, oppose]: Bends) -> [Quat; 3] {
        let curl = |v: f32| Quat::from_rotation_z(v.to_radians());
        let swing = if digit == 0 { self.oppose(oppose.to_radians()) } else { self.level(digit) };
        [swing * Quat::from_rotation_y(spread.to_radians()) * curl(base), curl(middle), curl(tip)]
    }

    /// The sign of a spread that moves a finger towards the thumb. Mirrored joints curl the same way, so they spread opposite ways.
    pub(crate) fn toward_thumb(&self, digit: usize) -> f32 {
        self.digits[digit].map_or(1., |digit| (digit.rotation * Vec3::Z).dot(self.across).signum())
    }

    /// Bend the wrist without any twist around the forearm.
    pub fn bend_wrist(&self, forearm: Vec3, flexion: f32, deviation: f32) -> Quat {
        let normal = self.normal.reject_from_normalized(forearm).normalize_or(self.normal);
        Quat::from_scaled_axis(forearm.cross(normal) * flexion + normal * deviation * self.side())
    }

    /// Turn around the forearm. Positive turns a lowered palm forward and up.
    pub fn twist(&self, forearm: Vec3, angle: f32) -> Quat {
        Quat::from_axis_angle(forearm, -angle * self.side())
    }
}

impl HandProfile {
    /// Where the grip point of a held part goes in the hand's frame. `part` is seen from that point, and `prop` is the turn of
    /// the prop in the frame of the hand.
    pub fn contact(&self, prop: Quat, part: &Part) -> Vec3 {
        let reach = |axis: Vec3| part.reach(prop.inverse() * axis);
        let palm = self.palm + self.normal * reach(-self.normal);
        if !self.measured {
            return palm;
        }
        // Handles lie below the knuckles. Wide props move on until the thumb fits around the near edge.
        let size = self.size();
        palm + self.along * ((0.5 * size + reach(-self.along)).clamp(0.8 * size, 1.1 * size) - GRIP * size)
    }

    /// From the wrist to the knuckles.
    pub fn size(&self) -> f32 {
        self.palm.dot(self.along) / GRIP
    }

    /// Close every digit around a held prop until it touches. The results turn the joints from rest. The grip point is at
    /// `middle` in the hand's frame, and `shape` is seen from it. This only knows the bones. `Skin::wrap` is more exact.
    pub fn close(&self, prop: Quat, middle: Vec3, shape: &Shape) -> [[Quat; 3]; 5] {
        let (into, size) = (prop.inverse(), self.size());
        // Distance to the prop at five points of every segment. Inside is negative.
        let distances = |digit: &Digit, swing: Quat, bends: [f32; 3]| {
            let (mut at, mut turn) = (digit.knuckle, digit.rotation * swing);
            std::array::from_fn::<[f32; 5], 3, _>(|i| {
                turn *= Quat::from_rotation_z(bends[i].to_radians() + if i == 0 { 0. } else { digit.bend[i] });
                let (start, bone) = (at, turn * Vec3::X * digit.lengths[i]);
                at += bone;
                std::array::from_fn(|k| shape.gap(into * (start + bone * (k + 1) as f32 / 5. - middle)))
            })
        };
        std::array::from_fn(|d| {
            let Some(digit) = &self.digits[d] else { return [Quat::IDENTITY; 3] };
            let limits = self.finger_limits(d);
            let gap = |swing, bends, from: usize| {
                let gaps = distances(digit, swing, bends);
                (from..3).flat_map(|i| gaps[i].map(|v| v - FLESH[d.min(1)][i] * size)).fold(f32::MAX, f32::min)
            };
            let bend = |swing, mut bends: [f32; 3], first: usize| {
                for i in first..3 {
                    while bends[i] < limits[i][1] {
                        let mut next = bends;
                        next[i] = (bends[i] + 3.).min(limits[i][1]);
                        if gap(swing, next, i) < 0. {
                            break;
                        }
                        bends = next;
                    }
                }
                bends
            };
            let straight = [limits[0][0].max(-digit.bend[0].to_degrees()), limits[1][0], limits[2][0]];
            let turns = |swing: Quat, bends: [f32; 3]| {
                let [a, b, c] = bends.map(|v| Quat::from_rotation_z(v.to_radians()));
                [swing * a, b, c]
            };
            if d > 0 {
                let level = self.level(d);
                return turns(level, bend(level, straight, 0));
            }
            // Many thumb poses touch the prop. Take the one that lies flattest on it without sinking in.
            let mut best = (f32::MAX, [Quat::IDENTITY; 3]);
            for angle in (0..=45).step_by(5) {
                let swing = self.oppose((angle as f32).to_radians());
                for base in (-20..=50).step_by(10) {
                    let bends = bend(swing, [base as f32, straight[1], straight[2]], 1);
                    let away: f32 = distances(digit, swing, bends)[1..].as_flattened().iter().map(|v| v.max(0.)).sum::<f32>() / 5.;
                    let cost = away - gap(swing, bends, 0).min(0.) * 20.;
                    if cost < best.0 {
                        best = (cost, turns(swing, bends));
                    }
                }
            }
            best.1
        })
    }

    /// The hand as balls, for its digits turned from rest. Enough to tell whether two hands are in the same place.
    pub fn volume(&self, turns: &[[Quat; 3]; 5]) -> Vec<(Vec3, f32)> {
        let size = self.size();
        let mut out = vec![];
        for (d, digit) in self.digits.iter().enumerate() {
            let Some(digit) = digit else { continue };
            let (mut at, mut turn) = (digit.knuckle, digit.rotation);
            for s in 0..3 {
                turn *= if s == 0 { Quat::IDENTITY } else { Quat::from_rotation_z(digit.bend[s]) } * turns[d][s];
                let (bone, radius) = (turn * Vec3::X * digit.lengths[s], FLESH[d.min(1)][s] * size);
                // The flesh of a fingertip ends where its bone does.
                let end = if s == 2 { 1. - (radius / digit.lengths[s]).min(1.) } else { 1. };
                out.extend([0., 0.5, 1.].map(|t| (at + bone * t * end, radius)));
                at += bone;
            }
        }
        // The palm is about twice as deep as a finger, from the wrist to the knuckles.
        let radius = size * 0.15;
        let across = self.across * (self.width / 2.);
        for t in [0.2, 0.5, 0.8] {
            out.extend([-1., 0., 1.].map(|side| (self.along * size * t + across * side, radius)));
        }
        out
    }

    /// Flexion, deviation and twist of a turn from rest in radians, as `bend_wrist` and `twist` take them.
    pub fn wrist_angles(&self, forearm: Vec3, turn: Quat) -> [f32; 3] {
        let twist = twist_of(turn, forearm);
        let normal = self.normal.reject_from_normalized(forearm).normalize_or(self.normal);
        let bend = short(twist.inverse() * turn).to_scaled_axis();
        [bend.dot(forearm.cross(normal)), bend.dot(normal) * self.side(), -short(twist).to_scaled_axis().dot(forearm) * self.side()]
    }
}

/// The same rotation, by at most half a turn.
fn short(q: Quat) -> Quat {
    if q.w < 0. { -q } else { q }
}

/// The part of a rotation that turns around an axis.
pub fn twist_of(q: Quat, axis: Vec3) -> Quat {
    (axis * q.xyz().dot(axis)).extend(q.w).try_normalize().map_or(Quat::IDENTITY, Quat::from_vec4)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Joints bent by the given degrees, on a hand with its knuckles 8 cm from the wrist.
    fn finger(side: f32, z: f32, bends: [f32; 3]) -> [Mat4; 3] {
        let mut world = Mat4::from_translation(Vec3::new(0.08 * side, 0., z));
        // X along the bone and curl around +Z towards the palm, on both hands.
        world *= Mat4::from_mat3(glam::Mat3::from_cols(Vec3::X * side, Vec3::NEG_Y, Vec3::NEG_Z * side));
        let mut step = 0.;
        bends.map(|b| {
            world = world * Mat4::from_translation(Vec3::X * step) * Mat4::from_rotation_z(b.to_radians());
            step = if step == 0. { 0.04 } else { 0.03 };
            world
        })
    }

    #[test]
    fn a_model_can_say_how_deep_its_palm_is() {
        for left in [true, false] {
            let hand = HandProfile::measure(left, [None; 5]);
            // Older mannequins do not say it, and keep their grips.
            assert_eq!(hand.with_palm(None), hand);
            assert_eq!(hand.palm.y, -0.043);
            let thin = hand.with_palm(Some(0.0175));
            assert_eq!((thin.palm.y, thin.palm.x), (-0.0175, hand.palm.x));
            for wrong in [f32::NAN, -0.02, 0., 3.] {
                assert_eq!(hand.with_palm(Some(wrong)), hand);
            }
            // Finger joints are measured, which is more exact.
            let side = if left { 1. } else { -1. };
            let measured = HandProfile::measure(left, [0.02, 0.03, 0.01, -0.01, -0.03].map(|z| Some(finger(side, z, [0.; 3]))));
            assert!(measured.measured);
            assert_eq!(measured.with_palm(Some(0.0175)), measured);
        }
    }

    #[test]
    fn both_hands_measure_the_same() {
        for (left, side) in [(true, 1.), (false, -1.)] {
            let digits = [None, Some(finger(side, 0.03, [10., 20., 30.])), None, None, Some(finger(side, -0.03, [0.; 3]))];
            let hand = HandProfile::measure(left, digits);
            assert!(hand.measured);
            for (found, expected) in [
                (hand.palm, Vec3::new(0.052 * side, -0.0268, 0.)),
                (hand.normal, Vec3::NEG_Y),
                (hand.along, Vec3::X * side),
                (hand.across, Vec3::NEG_Z),
                (Vec3::from(hand.digits[1].unwrap().bend.map(f32::to_degrees)), Vec3::new(10., 20., 30.)),
                (hand.digits[1].unwrap().lengths.into(), Vec3::new(0.04, 0.03, 0.02)),
            ] {
                assert!(found.distance(expected) < 1e-4, "{found} instead of {expected}, left {left}");
            }
            assert!((hand.width - 0.06).abs() < 1e-6);
            assert!(hand.digits[0].is_none());
        }
    }

    #[test]
    fn both_wrists_turn_the_same_way() {
        let near = |a: Vec3, b: Vec3| assert!(a.distance(b) < 1e-5, "{a} instead of {b}");
        for (left, side) in [(true, 1.), (false, -1.)] {
            let hand = HandProfile::measure(left, [None; 5]);
            let (arm, quarter) = (Vec3::X * side, 90f32.to_radians());
            // The fingers go to the palm or the thumb, and the palm turns to the front.
            near(hand.bend_wrist(arm, quarter, 0.) * arm, Vec3::NEG_Y);
            near(hand.bend_wrist(arm, 0., quarter) * arm, Vec3::Z);
            near(hand.twist(arm, quarter) * Vec3::NEG_Y, Vec3::Z);
            // Splitting a turn loses nothing, and the parts can be told apart again.
            let bend = hand.bend_wrist(arm, 1., -0.4);
            let half = hand.twist(arm, 0.6);
            assert!((half * half * bend).abs_diff_eq(hand.twist(arm, 1.2) * bend, 1e-6));
            assert!(twist_of(half * bend, arm).abs_diff_eq(half, 1e-5));
            assert!(twist_of(bend, arm).abs_diff_eq(Quat::IDENTITY, 1e-5));
            for sign in [1., -1.] {
                near(hand.wrist_angles(arm, hand.twist(arm, 1.2) * bend * sign).into(), Vec3::new(1., -0.4, 1.2));
            }
        }
    }

    #[test]
    fn limits_count_from_a_straight_finger() {
        for side in [1., -1.] {
            // The thumb points forward, beside the palm.
            let thumb = finger(side, 0.03, [0.; 3]).map(|m| Mat4::from_rotation_y(-side) * m);
            let digits = [Some(thumb), Some(finger(side, 0.03, [30., 10., -5.])), None, None, Some(finger(side, -0.03, [0.; 3]))];
            let hand = HandProfile::measure(side > 0., digits);
            let expected = [[-50., 60.], [-10., 90.], [0., 85.], [-30., 30.], [0., 0.]];
            for (found, expected) in hand.finger_limits(1).as_flattened().iter().zip(expected.as_flattened()) {
                assert!((found - expected).abs() < 1e-3, "{found} instead of {expected}");
            }
            assert_eq!((hand.finger_limits(0)[0], hand.finger_limits(0)[4]), ([-20., 50.], [0., 45.]));
            let rotation = hand.digits[0].unwrap().rotation;
            let swung = rotation * hand.oppose(1.) * Vec3::X;
            assert!(swung.dot(hand.normal) > 0.5, "the thumb is not in front of the palm: {swung}");
            // It also moves towards the other fingers.
            assert!((swung - rotation * Vec3::X).dot(hand.across) > 0.2, "the thumb stays beside the palm: {swung}");
        }
    }

    #[test]
    fn digits_close_around_a_prop() {
        for side in [1., -1.] {
            // A thumb beside the palm, and two fingers.
            let thumb = finger(side, 0.02, [0.; 3]).map(|m| Mat4::from_translation(Vec3::new(-0.05 * side, 0., 0.01)) * m);
            let digits = [Some(thumb), Some(finger(side, 0.03, [10.; 3])), None, None, Some(finger(side, -0.03, [10.; 3]))];
            let hand = HandProfile::measure(side > 0., digits);
            let angle = |turns: [Quat; 3]| turns.map(|q| q.angle_between(Quat::IDENTITY).to_degrees());
            let bar = |r: f32| Vec3::new(r, r, 0.2);
            let part = |half: Vec3| Part { solid: crate::Solid::Box { half }, at: Vec3::ZERO, turn: Quat::IDENTITY };
            let close = |hand: &HandProfile, half: Vec3| hand.close(Quat::IDENTITY, hand.contact(Quat::IDENTITY, &part(half)), &Shape::cuboid(half).unwrap());
            let (thin, thick) = (close(&hand, bar(0.01)), close(&hand, bar(0.03)));
            for d in [1, 4] {
                assert!(angle(thin[d]).iter().sum::<f32>() > angle(thick[d]).iter().sum::<f32>() + 20.);
            }
            assert_eq!(thin[2], [Quat::IDENTITY; 3]);
            // A finger with a leaning curl axis still curls beside the others.
            let lean = finger(side, 0.03, [10.; 3])
                .map(|m| Mat4::from_translation(Vec3::Z * 0.03) * Mat4::from_rotation_x(0.2) * Mat4::from_translation(Vec3::Z * -0.03) * m);
            let hand = HandProfile::measure(side > 0., [None, Some(lean), None, None, digits[4]]);
            let axis = hand.digits[1].unwrap().rotation * close(&hand, bar(0.01))[1][0] * Vec3::Z;
            assert!(axis.dot(hand.across).abs() > 0.9999, "{axis}");
            // The palm touches the prop, however the prop is turned.
            for (prop, half) in [(Quat::IDENTITY, bar(0.01)), (Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), Vec3::new(0.01, 0.2, 0.01))] {
                let away = hand.contact(prop, &part(half)) - hand.palm;
                assert!((away.dot(hand.normal) - 0.01).abs() < 1e-5 && away.dot(hand.across).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn one_finger_gives_no_palm() {
        let hand = HandProfile::measure(false, [None, Some(finger(-1., 0.03, [5., 0., 0.])), None, None, None]);
        assert!(!hand.measured && hand.palm.x < 0.);
        assert!((hand.digits[1].unwrap().bend[0].to_degrees() - 5.).abs() < 1e-3);
        // Knuckles on the wrist have no direction.
        assert!(!HandProfile::measure(true, [Some([Mat4::IDENTITY; 3]); 5]).measured);
    }
}
