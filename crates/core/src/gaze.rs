//! Where eyes and head point. Directions and angles are seen from the head, which looks along +Z. An angle is a pair in radians:
//! towards the actor's left, and up.
use glam::{Mat3, Vec2, Vec3};
use std::f32::consts::PI;

/// Up to this angle the eyes move alone.
const EASY: f32 = 8. * PI / 180.;
/// How far a head turns to a side, up or down for a target.
const HEAD: [f32; 3] = [60. * PI / 180., 35. * PI / 180., 35. * PI / 180.];
/// The part of its range that an eye uses if the head can turn instead.
const COMFORT: f32 = 0.8;
/// The part of a head turn that the neck takes.
pub const NECK: f32 = 0.4;

pub fn angles(dir: Vec3) -> Vec2 {
    Vec2::new(dir.x.atan2(dir.z), dir.y.atan2(dir.x.hypot(dir.z)))
}
pub fn direction(angles: Vec2) -> Vec3 {
    let (yaw, up) = (angles.x.sin_cos(), angles.y.sin_cos());
    Vec3::new(yaw.0 * up.1, up.0, yaw.1 * up.1)
}
/// Fades out behind the head, where left and right change sides.
fn ahead(yaw: f32) -> f32 {
    smooth((PI - yaw.abs()) / (PI / 3.))
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// How far each eye turns, in radians.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EyeLimits {
    /// Towards the nose.
    pub inward: f32,
    pub outward: f32,
    pub up: f32,
    pub down: f32,
    /// How far the eyes turn towards each other for a near target. 0 keeps them parallel, 1 aims both at it.
    pub converge: f32,
}
impl Default for EyeLimits {
    fn default() -> Self {
        let [inward, outward, up, down] = [35f32, 35., 20., 20.].map(f32::to_radians);
        Self { inward, outward, up, down, converge: 1. }
    }
}
impl EyeLimits {
    /// The range of the left (0) or right (1) eye: most to the right and down, most to the left and up.
    pub fn range(&self, eye: usize) -> [Vec2; 2] {
        let (left, right) = if eye == 0 { (self.outward, self.inward) } else { (self.inward, self.outward) };
        [Vec2::new(-right, -self.down), Vec2::new(left, self.up)]
    }
    pub fn clamp(&self, eye: usize, angles: Vec2) -> Vec2 {
        let [low, high] = self.range(eye);
        angles.clamp(low, high)
    }
    /// A part of the range from -1 to 1 as an angle.
    pub fn part(&self, eye: usize, part: Vec2) -> Vec2 {
        let [low, high] = self.range(eye);
        Vec2::select(part.cmpge(Vec2::ZERO), part * high, part * -low)
    }
    /// Turn both eyes to a target that each of them sees in its own direction.
    pub fn aim(&self, seen: [Vec3; 2]) -> [Vec2; 2] {
        let own = seen.map(angles);
        let mean = (own[0] + own[1]) / 2.;
        let fade = own.map(|a| ahead(a.x)).into_iter().fold(1., f32::min);
        [0, 1].map(|i| {
            let to = self.clamp(i, mean + (own[i] - mean) * self.converge);
            Vec2::new(to.x * fade, to.y)
        })
    }
    /// How far the head turns for a target in the direction `to`, at a `share` from 0 to 1. The eyes do the rest.
    pub fn head(&self, to: Vec3, share: f32) -> Vec2 {
        let to = angles(to);
        let turn = |angle: f32, eye: f32, most: f32| {
            let far = angle.abs();
            let shared = share * (far - EASY).max(0.);
            // Even a head that turns little helps with what the eyes cannot reach.
            let needed = (far - COMFORT * eye).max(0.) * (share * 10.).min(1.);
            shared.max(needed).min(most) * angle.signum()
        };
        let [side, up, down] = HEAD;
        let tilt = if to.y > 0. { (self.up, up) } else { (self.down, down) };
        Vec2::new(turn(to.x, self.inward.min(self.outward), side) * ahead(to.x), turn(to.y, tilt.0, tilt.1))
    }
}

/// When a look starts and how the head comes along.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moment {
    /// The eyes are there at this frame.
    pub frame: f32,
    /// Frames that the eyes take, before `frame`.
    pub ease: f32,
    /// The part of the way that the head turns.
    pub head: f32,
    /// Frames after `frame` until the head is there. It starts with the eyes, but slowly.
    pub follow: f32,
}
impl Moment {
    /// How far the eyes and the head are on their way, from 0 to 1. A look at frame 0 starts there.
    pub fn progress(&self, frame: f32) -> [f32; 2] {
        if self.frame <= 0. {
            return [1.; 2];
        }
        let since = frame - self.frame + self.ease;
        [self.ease, self.ease + self.follow].map(|time| if time > 0. { smooth(since / time) } else { f32::from(since >= 0.) })
    }
}

/// Go through all looks up to now, each with its progress and its angles. One without angles goes back to the start. A look that
/// is not finished continues from there, so nothing jumps.
pub fn blend(looks: impl IntoIterator<Item = (f32, Option<Vec2>)>) -> Vec2 {
    let (mut at, mut weight) = (Vec2::ZERO, 0f32);
    for (progress, to) in looks.into_iter().filter(|l| l.0 > 0.) {
        if let Some(to) = to {
            at = if weight > 0. { at.lerp(to, progress) } else { to };
        }
        weight += (f32::from(to.is_some()) - weight) * progress;
    }
    at * weight
}

/// Weights from 0 to 1 for a sideways and a vertical shape that turn an eye to `goal`. Each `turn` is how the shape at its full
/// weight changes the direction +Z. A shape moves its vertices on straight lines, so directions add up and angles do not.
pub fn weights(turns: [Option<Vec3>; 2], goal: Vec3) -> [f32; 2] {
    let free = [Vec3::X * goal.x.signum(), Vec3::Y * goal.y.signum()];
    let [side, up] = [0, 1].map(|i| turns[i].unwrap_or(free[i]));
    // +Z + side * a + up * b = goal * s
    let all = Mat3::from_cols(side, up, -goal);
    if goal.z <= 0. || all.determinant().abs() < 1e-6 {
        return [0.; 2];
    }
    let found = all.inverse() * Vec3::NEG_Z;
    [(turns[0], found.x), (turns[1], found.y)].map(|(turn, w)| if turn.is_some() { w.clamp(0., 1.) } else { 0. })
}
/// Where an eye looks with these weights.
pub fn turned(turns: [Option<Vec3>; 2], weights: [f32; 2]) -> Vec3 {
    (Vec3::Z + turns[0].unwrap_or_default() * weights[0] + turns[1].unwrap_or_default() * weights[1]).normalize_or(Vec3::Z)
}

/// How a shape changes the direction `ahead` of the eyeball that these vertices with their movements belong to. None if they are
/// not a ball or the shape does not turn it.
pub fn turn_of(vertices: &[[Vec3; 2]], ahead: Vec3) -> Option<Vec3> {
    let change = change_of(vertices)? * ahead;
    let angle = (ahead + change).angle_between(ahead);
    (0.03..1.4).contains(&angle).then_some(change)
}
/// The linear map that fits how vertices move, apart from a shift of all of them. None if they are flat or too few.
pub fn change_of(vertices: &[[Vec3; 2]]) -> Option<Mat3> {
    let n = vertices.len() as f32;
    if vertices.len() < 8 {
        return None;
    }
    let mean = vertices.iter().fold([Vec3::ZERO; 2], |sum, v| [sum[0] + v[0] / n, sum[1] + v[1] / n]);
    let outer = |a: Vec3, b: Vec3| Mat3::from_cols(a * b.x, a * b.y, a * b.z);
    let (mut spread, mut moved) = (Mat3::ZERO, Mat3::ZERO);
    for [at, to] in vertices {
        // In centimetres, so that the determinant is not tiny.
        let (at, to) = ((*at - mean[0]) * 100., (*to - mean[1]) * 100.);
        spread += outer(at, at) * (1. / n);
        moved += outer(to, at) * (1. / n);
    }
    (spread.determinant() > 1e-6).then(|| moved * spread.inverse())
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;

    fn degrees(a: Vec2) -> [f32; 2] {
        a.to_array().map(f32::to_degrees)
    }
    fn near(a: [f32; 2], b: [f32; 2]) {
        assert!((a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01, "{a:?} instead of {b:?}");
    }

    #[test]
    fn eyes_converge_and_stop_at_their_limits() {
        let eyes = EyeLimits::default();
        let seen = |at: Vec3| [0.03, -0.03].map(|x| at - Vec3::X * x);
        let [left, right] = eyes.aim(seen(Vec3::new(0., 0., 0.3))).map(degrees);
        near(left, [-5.7106, 0.]);
        near(right, [5.7106, 0.]);
        let parallel = EyeLimits { converge: 0., ..eyes }.aim(seen(Vec3::new(0., 0., 0.3))).map(degrees);
        near(parallel[0], [0., 0.]);
        let tight = EyeLimits { inward: 0.1, outward: 0.2, ..eyes };
        assert_eq!(tight.aim(seen(Vec3::new(5., 0., 1.))).map(|a| a.x), [0.2, 0.1]);
        near(degrees(eyes.part(1, Vec2::new(-1., 0.5))), [-35., 10.]);
        for angle in [Vec2::new(0.4, -0.3), Vec2::new(-1.2, 0.8)] {
            assert!(angles(direction(angle)).distance(angle) < 1e-5);
        }
    }

    #[test]
    fn nothing_jumps_when_a_target_circles_the_head() {
        let eyes = EyeLimits::default();
        let mut last: Option<[Vec2; 3]> = None;
        for step in 0..=3600 {
            let turn = step as f32 / 3600. * 2. * PI;
            let to = Vec3::new(turn.sin(), 0.3, turn.cos());
            let [left, right] = eyes.aim([to - Vec3::X * 0.03, to + Vec3::X * 0.03]);
            let now = [left, right, eyes.head(to, 0.6)];
            let before = last.replace(now).unwrap_or(now);
            assert!(now.iter().zip(before).all(|(a, b)| a.distance(b) < 0.01), "{before:?} to {now:?}");
        }
    }

    #[test]
    fn the_head_does_what_the_eyes_do_not() {
        let eyes = EyeLimits::default();
        let head = |yaw: f32, share: f32| degrees(eyes.head(direction(Vec2::new(yaw.to_radians(), 0.)), share))[0];
        assert_eq!((head(6., 1.), head(50., 0.)), (0., 0.));
        assert!((head(38., 0.5) - 15.).abs() < 0.01 && (head(-38., 0.5) + 15.).abs() < 0.01);
        // 28 degrees are easy for the eyes.
        assert!((head(70., 0.2) - 42.).abs() < 0.01 && (head(110., 1.) - 60.).abs() < 0.01);
    }

    #[test]
    fn the_eyes_arrive_before_the_head() {
        let look = Moment { frame: 20., ease: 4., head: 0.5, follow: 10. };
        assert_eq!((look.progress(16.), look.progress(34.)), ([0.; 2], [1.; 2]));
        let [eyes, head] = look.progress(20.);
        assert!(eyes == 1. && head < 0.25);
        assert_eq!(Moment { frame: 0., ..look }.progress(0.), [1.; 2]);
        assert_eq!(Moment { ease: 0., follow: 0., ..look }.progress(20.), [1.; 2]);
        let (a, b) = (Vec2::X, Vec2::Y);
        assert_eq!(blend([(1., Some(a)), (0.5, Some(b)), (0., None)]), Vec2::splat(0.5));
        assert_eq!((blend([(1., Some(a)), (0.25, None)]), blend([(0.25, Some(a))]), blend([])), (a * 0.75, a * 0.25, Vec2::ZERO));
        // From nothing, an eye goes straight to the target.
        assert_eq!(blend([(1., Some(a)), (1., None), (0.5, Some(b))]), b * 0.5);
    }

    #[test]
    fn shapes_reach_the_goal_exactly() {
        // Shapes that turn the eye by 20 degrees to the left and by 8 degrees up.
        let turn = |q: Quat| Some(q * Vec3::Z - Vec3::Z);
        let turns = [turn(Quat::from_rotation_y(20f32.to_radians())), turn(Quat::from_rotation_x(-8f32.to_radians()))];
        for goal in [Vec2::new(0.2, 0.1), Vec2::new(0.05, 0.), Vec2::new(0.3, 0.02)] {
            let goal = direction(goal);
            assert!(turned(turns, weights(turns, goal)).distance(goal) < 1e-5);
        }
        // Beyond their reach they stop, and a missing shape does nothing.
        assert_eq!(weights(turns, direction(Vec2::new(0.6, 0.4))), [1., 1.]);
        let [side, up] = weights([turns[0], None], direction(Vec2::new(0.2, 0.3)));
        assert!(up == 0. && (angles(turned([turns[0], None], [side, 0.])).x - 0.2).abs() < 1e-3);
        // Also straight up, where the missing shape has nothing to do.
        assert!(weights([None, turns[1]], direction(Vec2::new(0., 0.1)))[1] > 0.5);
        assert_eq!(weights([None, None], Vec3::Z), [0.; 2]);
    }

    #[test]
    fn a_turn_is_measured_on_the_eyeball() {
        let turn = Quat::from_rotation_y(0.35);
        let ball: Vec<_> =
            (0..40).map(|i| Vec3::new((i as f32 * 2.4).cos(), i as f32 / 20. - 1., (i as f32 * 2.4).sin()) * 0.012 + Vec3::new(0.03, 1.6, 0.05)).collect();
        // The shape may shift the ball too.
        let moved: Vec<_> = ball.iter().map(|p| [*p, turn * *p - *p + Vec3::splat(0.001)]).collect();
        assert!(turn_of(&moved, Vec3::Z).unwrap().distance(turn * Vec3::Z - Vec3::Z) < 1e-4);
        assert!(turn_of(&ball.iter().map(|p| [*p, Vec3::ZERO]).collect::<Vec<_>>(), Vec3::Z).is_none() && turn_of(&moved[..5], Vec3::Z).is_none());
    }
}
