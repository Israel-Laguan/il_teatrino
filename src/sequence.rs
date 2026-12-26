//! Time on stage: the frame of a cut, the way of an actor, a camera move and the keys of a track.
//!
//! One playhead moves everything. This module knows Bevy and nothing of the editor: `tests/sequence.rs` builds it on its own
//! and fails if it names Jackdaw or another module.
use bevy::prelude::*;

/// Scores, clips and cuts all count this many frames a second.
pub const FPS: f32 = 30.;

/// The last frame of a cut. A cut of one frame has only frame 0.
pub fn last_frame(duration: u32) -> f32 {
    duration.saturating_sub(1) as f32
}
/// The frame at a playhead from 0 to 1, with its fraction.
pub fn frame(t: f32, duration: u32) -> f32 {
    t * last_frame(duration)
}
/// The playhead at a frame.
pub fn at_frame(frame: f32, duration: u32) -> f32 {
    let last = last_frame(duration);
    if last > 0. { frame / last } else { 0. }
}
/// The playhead some seconds later. It stops at the end.
pub fn advance(t: f32, seconds: f32, duration: u32) -> f32 {
    (t + seconds * FPS / last_frame(duration).max(1.)).min(1.)
}

/// A straight way, or one with a bend at `via_t`.
pub fn way(start: Vec3, via: Vec3, via_t: f32, end: Vec3, t: f32) -> Vec3 {
    if via_t <= 0. || via_t >= 1. {
        start.lerp(end, t)
    } else if t <= via_t {
        start.lerp(via, t / via_t)
    } else {
        via.lerp(end, (t - via_t) / (1. - via_t))
    }
}
/// A camera that moves in a straight line: eye, target and field of view in degrees. An angle of up to 1 counts as missing.
pub fn shot(eye: [Vec3; 2], target: [Vec3; 2], fov: [f32; 2], t: f32) -> (Vec3, Vec3, f32) {
    let t = t.clamp(0., 1.);
    let start = if fov[0] > 1. { fov[0] } else { 45. };
    let end = if fov[1] > 1. { fov[1] } else { start };
    (eye[0].lerp(eye[1], t), target[0].lerp(target[1], t), start + (end - start) * t)
}
/// The time in a clip that ends or starts again.
pub fn wrap(seconds: f32, duration: f32, once: bool) -> f32 {
    if once { seconds.clamp(0., duration) } else { seconds.rem_euclid(duration) }
}
/// How far a crossfade is, from 0 to 1.
pub fn fade(seconds: f32, duration: f32) -> f32 {
    if duration <= 0. {
        return if seconds >= 0. { 1. } else { 0. };
    }
    let x = (seconds / duration).clamp(0., 1.);
    x * x * (3. - 2. * x)
}

/// How a track goes from key to key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Between {
    Linear,
    /// Through the keys, with the slope between the neighbours of each key.
    Cubic,
    Step,
}
/// A value that a track can hold. Turns take the short way and stay turns.
pub trait Keyed: Copy {
    fn mix(self, to: Self, t: f32) -> Self;
    /// The sum of these parts of four values: start, its slope, end, its slope.
    fn sum(parts: [(Self, f32); 6]) -> Self;
}
impl Keyed for Vec3 {
    fn mix(self, to: Self, t: f32) -> Self {
        self.lerp(to, t)
    }
    fn sum(parts: [(Self, f32); 6]) -> Self {
        parts.into_iter().map(|(v, k)| v * k).sum()
    }
}
impl Keyed for Quat {
    fn mix(self, to: Self, t: f32) -> Self {
        self.slerp(to, t)
    }
    fn sum(parts: [(Self, f32); 6]) -> Self {
        // As in the timeline of the editor, the signs of the keys count. Opposite ones can meet at zero, which is no turn.
        let sum: Vec4 = parts.into_iter().map(|(q, k)| Vec4::from(q) * k).sum();
        sum.try_normalize().map_or(parts[0].0, Quat::from_vec4)
    }
}
/// The value of sorted keys at a time. The first and last keys hold before and after.
pub fn sample<T: Keyed>(keys: &[(f32, T)], time: f32, how: Between) -> Option<T> {
    let next = keys.partition_point(|k| k.0 <= time);
    let Some(&(b, y)) = keys.get(next) else { return keys.last().map(|k| k.1) };
    let Some(i) = next.checked_sub(1) else { return Some(y) };
    let (a, x) = keys[i];
    let (span, t) = (b - a, (time - a) / (b - a));
    Some(match how {
        Between::Step => x,
        Between::Linear => x.mix(y, t),
        Between::Cubic => {
            // The slope at a key goes from the key before to the one after. At the ends, the key itself stands in.
            let [before, after] = [keys[i.saturating_sub(1)], keys[(next + 1).min(keys.len() - 1)]];
            let slope = |from: f32, to: f32| if to - from > f32::EPSILON { span / (to - from) } else { 0. };
            let (out, into) = (slope(before.0, b), slope(a, after.0));
            let (s, c) = (t * t, t * t * t);
            let (leave, arrive) = ((c - 2. * s + t) * out, (c - s) * into);
            T::sum([(x, 2. * c - 3. * s + 1.), (y, leave), (before.1, -leave), (y, 3. * s - 2. * c), (after.1, arrive), (x, -arrive)])
        }
    })
}

#[test]
fn frames_and_the_playhead_belong_together() {
    assert_eq!((frame(0.5, 121), at_frame(60., 121), last_frame(0)), (60., 0.5, 0.));
    // A cut of one frame has nowhere to go.
    assert_eq!((frame(1., 1), at_frame(5., 1)), (0., 0.));
    assert_eq!((advance(0., 2., 121), advance(0.9, 2., 121)), (0.5, 1.));
}
#[test]
fn ways_bend_where_they_should() {
    let at = |via_t, t| way(Vec3::ZERO, Vec3::X, via_t, Vec3::Y, t);
    assert_eq!((at(0., 0.5), at(0.25, 0.25), at(0.25, 1.)), (Vec3::Y * 0.5, Vec3::X, Vec3::Y));
    assert_eq!(shot([Vec3::ZERO, Vec3::X], [Vec3::ZERO; 2], [0., 0.], 0.5), (Vec3::X * 0.5, Vec3::ZERO, 45.));
}
#[test]
fn keys_hold_step_and_curve() {
    let keys = [(1., Vec3::ZERO), (2., Vec3::X), (4., Vec3::X * 3.)];
    let x = |t, how| sample(&keys, t, how).unwrap().x;
    assert_eq!((x(0., Between::Linear), x(9., Between::Linear), x(3., Between::Linear)), (0., 3., 2.));
    assert_eq!((x(1.9, Between::Step), x(2., Between::Step)), (0., 1.));
    // A straight line stays one, and a curve passes through its keys.
    assert!((x(3., Between::Cubic) - 2.).abs() < 1e-6 && x(2., Between::Cubic) == 1.);
    let bend = [(0., Vec3::ZERO), (1., Vec3::X), (2., Vec3::ZERO)];
    assert!((sample(&bend, 0.5, Between::Cubic).unwrap().x - 0.625).abs() < 1e-6);
    let turns = [(0., Quat::IDENTITY), (1., Quat::from_rotation_y(1.)), (2., Quat::from_rotation_y(1.5))];
    assert!((sample(&turns, 0.4, Between::Cubic).unwrap().length() - 1.).abs() < 1e-6);
    let flip = [(0., Quat::IDENTITY), (1., -Quat::IDENTITY)];
    assert!(sample(&flip, 0.5, Between::Cubic).unwrap().is_normalized());
    assert_eq!(sample::<Vec3>(&[], 0., Between::Linear), None);
}
