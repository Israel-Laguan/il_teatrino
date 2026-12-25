//! Contact shapes: what hands touch when they hold a prop. Metres, in the frame of the prop.
use glam::{Quat, Vec3};

/// Cylinders and capsules are long along Z. `half` is half of the whole length, with the round ends of a capsule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Solid {
    Box { half: Vec3 },
    Cylinder { radius: f32, half: f32 },
    Capsule { radius: f32, half: f32 },
    Sphere { radius: f32 },
}

impl Solid {
    /// Half of the size along each axis.
    pub fn half(&self) -> Vec3 {
        match *self {
            Self::Box { half } => half,
            Self::Cylinder { radius, half } | Self::Capsule { radius, half } => Vec3::new(radius, radius, half),
            Self::Sphere { radius } => Vec3::splat(radius),
        }
    }

    /// Whether every size is a positive number, and a capsule is long enough for its ends.
    pub fn is_valid(&self) -> bool {
        let half = self.half();
        half.is_finite() && half.min_element() > 0. && !matches!(self, Self::Capsule { radius, half } if half < radius)
    }

    fn gap(&self, p: Vec3) -> f32 {
        let outside = |q: Vec3| q.max(Vec3::ZERO).length() + q.max_element().min(0.);
        match *self {
            Self::Box { half } => outside(p.abs() - half),
            Self::Cylinder { radius, half } => {
                let q = Vec3::new(p.truncate().length() - radius, p.z.abs() - half, f32::MIN);
                outside(q)
            }
            Self::Capsule { radius, half } => (p - Vec3::Z * p.z.clamp(radius - half, half - radius)).length() - radius,
            Self::Sphere { radius } => p.length() - radius,
        }
    }

    fn reach(&self, axis: Vec3) -> f32 {
        match *self {
            Self::Box { half } => axis.abs().dot(half),
            Self::Cylinder { radius, half } => axis.z.abs() * half + axis.truncate().length() * radius,
            Self::Capsule { radius, half } => axis.z.abs() * (half - radius) + radius,
            Self::Sphere { radius } => radius,
        }
    }
}

/// A solid and its place in the prop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub solid: Solid,
    pub at: Vec3,
    pub turn: Quat,
}

impl Part {
    /// Distance to the surface. Negative is inside.
    pub fn gap(&self, p: Vec3) -> f32 {
        self.solid.gap(self.turn.inverse() * (p - self.at))
    }

    /// How far the part goes from the origin along a direction of length 1.
    pub fn reach(&self, axis: Vec3) -> f32 {
        self.at.dot(axis) + self.solid.reach(self.turn.inverse() * axis)
    }

    /// The same part, for an origin at `origin` with the axes of `turn`.
    pub fn seen_from(&self, origin: Vec3, turn: Quat) -> Self {
        Self { solid: self.solid, at: turn.inverse() * (self.at - origin), turn: turn.inverse() * self.turn }
    }
}

/// One or more parts that belong together.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape(Vec<Part>);

impl Shape {
    /// None without parts, or if one of them has no size.
    pub fn new(parts: Vec<Part>) -> Option<Self> {
        let valid = |p: &Part| p.solid.is_valid() && p.at.is_finite() && p.turn.is_normalized();
        (!parts.is_empty() && parts.iter().all(valid)).then_some(Self(parts))
    }

    /// A box around the origin. None if it has no size.
    pub fn cuboid(half: Vec3) -> Option<Self> {
        Self::new(vec![Part { solid: Solid::Box { half }, at: Vec3::ZERO, turn: Quat::IDENTITY }])
    }

    pub fn gap(&self, p: Vec3) -> f32 {
        self.0.iter().map(|part| part.gap(p)).fold(f32::MAX, f32::min)
    }

    /// The part that a hand at this point holds.
    pub fn nearest(&self, p: Vec3) -> &Part {
        self.0.iter().min_by(|a, b| a.gap(p).total_cmp(&b.gap(p))).expect("a shape has parts")
    }

    /// The middle between the outermost points along each axis.
    pub fn middle(&self) -> Vec3 {
        let most = |axis: Vec3| self.0.iter().map(|part| part.reach(axis)).fold(f32::MIN, f32::max);
        Vec3::from_array(Vec3::AXES.map(|axis| (most(axis) - most(-axis)) / 2.))
    }

    pub fn seen_from(&self, origin: Vec3, turn: Quat) -> Self {
        Self(self.0.iter().map(|p| p.seen_from(origin, turn)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROUND: [Solid; 3] = [Solid::Cylinder { radius: 0.1, half: 0.3 }, Solid::Capsule { radius: 0.1, half: 0.3 }, Solid::Sphere { radius: 0.1 }];

    #[test]
    fn distances_to_every_solid() {
        let near = |solid: Solid, p: [f32; 3], expected: f32| {
            let found = solid.gap(p.into());
            assert!((found - expected).abs() < 1e-6, "{solid:?} at {p:?}: {found} instead of {expected}");
        };
        let half = Vec3::new(0.1, 0.2, 0.3);
        near(Solid::Box { half }, [0.; 3], -0.1);
        near(Solid::Box { half }, [0.4, 0.6, 0.], 0.5);
        for solid in ROUND {
            // The diagonal is as far as the sides, unlike on a box.
            near(solid, [0.3, 0.4, 0.], 0.4);
            near(solid, [0.; 3], -0.1);
        }
        near(ROUND[0], [0.1, 0., 0.35], 0.05);
        near(ROUND[0], [0.4, 0., 0.7], 0.5);
        near(ROUND[1], [0., 0., 0.35], 0.05);
        near(ROUND[1], [0.1, 0., 0.2], 0.);
        assert!(ROUND[1].gap(Vec3::new(0.1, 0., 0.3)) > 0.04, "the ends of a capsule are round");
    }

    #[test]
    fn a_reach_ends_on_the_surface() {
        for solid in [Solid::Box { half: Vec3::new(0.1, 0.2, 0.3) }].into_iter().chain(ROUND) {
            let part = Part { solid, at: Vec3::new(0.5, 0., -0.2), turn: Quat::from_rotation_x(0.7) };
            for axis in [Vec3::X, Vec3::Y, Vec3::NEG_Z, Vec3::new(1., -2., 0.5).normalize()] {
                // Far away, the distance to the plane in front of the part is the distance to the part.
                let far = axis * 1000.;
                assert!((part.gap(far) + part.reach(axis) - 1000.).abs() < 0.002, "{solid:?} {axis}");
            }
        }
    }

    #[test]
    fn parts_join_and_move_together() {
        let handle = Part { solid: ROUND[0], at: Vec3::ZERO, turn: Quat::IDENTITY };
        let head = Part { solid: Solid::Box { half: Vec3::splat(0.2) }, at: Vec3::Z * 0.5, turn: Quat::IDENTITY };
        let hammer = Shape::new(vec![handle, head]).unwrap();
        assert_eq!((hammer.nearest(Vec3::NEG_Z * 0.2), hammer.nearest(Vec3::Z * 0.6)), (&handle, &head));
        // From -0.3 to 0.7 along Z.
        assert!(hammer.middle().distance(Vec3::Z * 0.2) < 1e-6);
        let (origin, turn) = (Vec3::new(0.1, 0.2, 0.3), Quat::from_rotation_y(1.));
        let moved = hammer.seen_from(origin, turn);
        for p in [Vec3::ZERO, Vec3::ONE, Vec3::new(0.2, 0., 0.5)] {
            assert!((moved.gap(turn.inverse() * (p - origin)) - hammer.gap(p)).abs() < 1e-6);
        }
        assert!(Shape::new(vec![]).is_none() && Shape::cuboid(Vec3::new(0.1, 0., 0.1)).is_none());
        for solid in [Solid::Sphere { radius: 0. }, Solid::Capsule { radius: 0.2, half: 0.1 }, Solid::Cylinder { radius: f32::NAN, half: 1. }] {
            assert!(Shape::new(vec![Part { solid, ..handle }]).is_none(), "{solid:?}");
        }
    }
}
