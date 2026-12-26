//! When hands hold a prop and what carries it. Everything is a function of the frame, so any frame can be shown first.
use glam::{Quat, Vec3};

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

/// One hand on the prop. It touches from `start` to `end`, and moves there and away in the frames before and after.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hold {
    /// 0 is the left hand.
    pub hand: usize,
    pub start: f32,
    pub end: f32,
    pub approach: f32,
    pub release: f32,
    /// How far the digits close, up to 1 for touching.
    pub strength: f32,
}

/// How far a hand is in each part of a grip, from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Phase {
    /// The wrist, from the clip to the prop.
    pub reach: f32,
    /// The palm, from the clip to the prop.
    pub orient: f32,
    /// How far the palm still stays off the prop.
    pub away: f32,
    /// The digits, from the clip to an open hand.
    pub open: f32,
    /// The base of the thumb, to its place on the prop.
    pub oppose: f32,
    /// The other joints, to their place on the prop.
    pub close: f32,
}

impl Phase {
    /// Everything at once, as the `gripL` and `gripR` tracks do it.
    pub fn even(grip: f32, close: f32) -> Self {
        Self { reach: grip, orient: grip, away: 0., open: grip, oppose: close, close }
    }
}

impl Hold {
    /// The frames in which this hand is not free.
    pub fn span(&self) -> (f32, f32) {
        (self.start - self.approach, self.end + self.release)
    }

    /// How far the arm that carries the prop has moved to where the hands meet. It is there before this hand is, and goes back
    /// slowly once this hand is off the prop.
    pub fn lift(&self, frame: f32) -> f32 {
        if frame < self.start {
            return if self.approach > 0. { smooth((frame - self.start + self.approach) / (self.approach * 0.5)) } else { 0. };
        }
        let off = self.end + self.release * 0.55;
        if frame <= off { 1. } else { 1. - smooth((frame - off) / (self.release.max(10.) * 1.5)) }
    }

    /// The first frame of the approach and the last of the release have no effect yet.
    pub fn phase(&self, frame: f32) -> Phase {
        let done = |from: f32, frames: f32| if frames > 0. { ((frame - from) / frames).clamp(0., 1.) } else { f32::from(frame > from) };
        let mut phase = if frame < self.start {
            if self.approach <= 0. {
                return Phase::default();
            }
            let p = done(self.start - self.approach, self.approach);
            let part = |from: f32, to: f32| smooth((p - from) / (to - from));
            Phase {
                orient: part(0., 0.5),
                open: part(0.1, 0.4),
                reach: part(0., 0.6),
                away: 1. - part(0.45, 0.75),
                oppose: part(0.55, 0.8),
                // The last frames are still, so that the grip settles.
                close: part(0.7, 0.95),
            }
        } else {
            let p = done(self.end, self.release);
            let part = |from: f32, to: f32| smooth((p - from) / (to - from));
            Phase {
                close: 1. - part(0., 0.3),
                oppose: 1. - part(0.1, 0.4),
                away: part(0.25, 0.55),
                reach: 1. - part(0.4, 1.),
                orient: 1. - part(0.4, 1.),
                open: 1. - part(0.5, 1.),
            }
        };
        phase.oppose *= self.strength;
        phase.close *= self.strength;
        phase
    }
}

/// A place in the scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub at: Vec3,
    pub turn: Quat,
}

/// From this frame on, the prop belongs to a hand or stays where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Key {
    pub frame: f32,
    /// None if no hand carries it.
    pub hand: Option<usize>,
    /// Needed without a hand, and where one hand gives the prop to the other. A hand that takes a prop from the scene can have
    /// it too, and the prop moves there first.
    pub pose: Option<Pose>,
    /// Frames for a hand to move between its clip and the place where it takes or leaves the prop.
    pub settle: f32,
}

/// Where the prop is at one frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Carried {
    Still(Pose),
    /// `towards` is where the hand takes or leaves the prop, and how close it still or already is.
    By {
        hand: usize,
        towards: Option<(Pose, f32)>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Carry(Vec<Key>);

impl Carry {
    /// Check the keys against the holds that they need.
    pub fn new(keys: Vec<Key>, holds: &[Hold]) -> Result<Self, String> {
        let Some(first) = keys.first() else { return Err("carry has no keys".into()) };
        if first.frame != 0. {
            return Err("the first carry key must be at frame 0".into());
        }
        for (k, key) in keys.iter().enumerate() {
            let next = keys.get(k + 1);
            if !key.frame.is_finite() || !(0. ..f32::INFINITY).contains(&key.settle) {
                return Err(format!("carry key {k} needs a frame and a settle time"));
            }
            if next.is_some_and(|n| n.frame <= key.frame) {
                return Err("carry frames must increase".into());
            }
            let Some(hand) = key.hand else {
                if key.pose.is_none() {
                    return Err(format!("frame {}: a prop that no hand carries needs a position", key.frame));
                }
                continue;
            };
            if next.is_some_and(|n| n.hand == key.hand) {
                return Err(format!("frame {}: this hand already carries the prop", next.map_or(0., |n| n.frame)));
            }
            if k > 0 && keys[k - 1].hand.is_some() && key.pose.is_none() {
                return Err(format!("frame {}: a handoff needs a position", key.frame));
            }
            let Some(name) = ["left", "right"].get(hand) else { return Err(format!("frame {}: there is no hand {hand}", key.frame)) };
            let end = next.map_or(f32::INFINITY, |n| n.frame);
            if !holds.iter().any(|h| h.hand == hand && h.start <= key.frame && h.end >= end) {
                return Err(format!("frame {}: the {name} hand carries the prop but does not hold it the whole time", key.frame));
            }
        }
        Ok(Self(keys))
    }

    /// Where the prop is when a key takes effect. None if a hand has it from the start.
    fn place(&self, k: usize) -> Option<Pose> {
        let key = self.0.get(k)?;
        // Without a place of its own, a hand takes it from where it is.
        key.pose.or_else(|| k.checked_sub(1).map(|k| self.0[k]).filter(|k| k.hand.is_none())?.pose)
    }

    fn index(&self, frame: f32) -> usize {
        self.0.partition_point(|k| k.frame <= frame).saturating_sub(1)
    }

    /// Since when the prop is with the hand or in the place that has it at a frame.
    pub fn since(&self, frame: f32) -> f32 {
        self.0[self.index(frame)].frame
    }

    pub fn at(&self, frame: f32) -> Carried {
        let k = self.index(frame);
        let (key, next) = (&self.0[k], self.0.get(k + 1));
        let Some(hand) = key.hand else {
            let from = key.pose.expect("checked in new");
            // Without a hand, the prop moves to the next place, also if a hand takes it there.
            let to = next.and_then(|n| n.pose.map(|p| (p, n.frame)));
            return Carried::Still(to.map_or(from, |(to, end)| {
                let t = smooth((frame - key.frame) / (end - key.frame));
                Pose { at: from.at.lerp(to.at, t), turn: from.turn.slerp(to.turn, t) }
            }));
        };
        // A short carry has less time to settle, so the two ends never overlap.
        let most = next.map_or(f32::MAX, |n| (n.frame - key.frame) / 2.);
        let near = |settle: f32, away: f32| if away <= 0. { 1. } else { 1. - smooth(away / settle.min(most).max(1e-6)) };
        let taken = self.place(k).map(|p| (p, near(key.settle, frame - key.frame)));
        let left = next.and_then(|n| self.place(k + 1).map(|p| (p, near(n.settle, n.frame - frame))));
        let towards = [taken, left].into_iter().flatten().filter(|(_, w)| *w > 0.).max_by(|a, b| a.1.total_cmp(&b.1));
        Carried::By { hand, towards }
    }

    /// Where a hand meets the prop if it holds it from this frame on. Only for choosing a side, which must not change later.
    pub fn meeting(&self, hand: usize, frame: f32) -> Option<Pose> {
        let k = self.index(frame);
        match self.at(frame) {
            Carried::Still(pose) => Some(pose),
            // The hand that gets it next meets it there.
            Carried::By { .. } if self.0.get(k + 1).is_some_and(|n| n.hand == Some(hand)) => self.place(k + 1),
            Carried::By { .. } => self.place(k),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hold(hand: usize, start: f32, end: f32) -> Hold {
        Hold { hand, start, end, approach: 20., release: 10., strength: 1. }
    }
    fn pose(x: f32) -> Option<Pose> {
        Some(Pose { at: Vec3::X * x, turn: Quat::from_rotation_y(x) })
    }
    fn key(frame: f32, hand: Option<usize>, pose: Option<Pose>) -> Key {
        Key { frame, hand, pose, settle: 10. }
    }

    #[test]
    fn a_grip_goes_through_its_steps_in_order() {
        let h = hold(0, 30., 60.);
        assert_eq!((h.phase(10.), h.phase(70.).reach, h.phase(70.).close), (Phase { away: 1., ..default() }, 0., 0.));
        let full = Phase { away: 0., ..Phase::even(1., 1.) };
        for frame in [29.5, 30., 45., 60.] {
            assert_eq!(h.phase(frame), full, "{frame}");
        }
        // Frames in which each part is half done.
        let half = |of: &dyn Fn(Phase) -> f32, from: i32| (from * 10..(from + 20) * 10).find(|f| of(h.phase(*f as f32 / 10.)) >= 0.5).unwrap();
        let order = [half(&|p| p.open, 10), half(&|p| p.reach, 10), half(&|p| 1. - p.away, 10), half(&|p| p.oppose, 10), half(&|p| p.close, 10)];
        assert!(order.is_sorted(), "{order:?}");
        let order = [half(&|p| 1. - p.close, 60), half(&|p| 1. - p.oppose, 60), half(&|p| p.away, 60), half(&|p| 1. - p.reach, 60)];
        assert!(order.is_sorted(), "{order:?}");
        assert_eq!(Hold { strength: 0.4, ..h }.phase(40.), Phase { oppose: 0.4, close: 0.4, ..full });
        // Without an approach, the hand is there at once.
        let h = Hold { approach: 0., release: 0., ..h };
        assert_eq!([29.9, 30., 60., 60.1].map(|f| h.phase(f).reach), [0., 1., 1., 0.]);
    }

    #[test]
    fn a_carried_prop_is_up_before_the_other_hand_comes_and_until_it_is_off() {
        let h = hold(0, 30., 60.);
        for f in 0..1000 {
            let (f, lift) = (f as f32 / 10., h.lift(f as f32 / 10.));
            let phase = h.phase(f);
            assert!((10. ..80.5).contains(&f) || lift == 0., "{f}");
            // The palm only touches a prop that is there.
            assert!(phase.away > 0. || (f < 10. || f > 70.) || lift == 1., "{f}: {lift}");
            assert!((h.lift(f + 0.1) - lift).abs() < 0.02, "a jump at {f}");
        }
        assert_eq!([29.9, 30.].map(|f| Hold { approach: 0., ..h }.lift(f)), [0., 1.]);
    }

    fn default() -> Phase {
        Phase::default()
    }

    #[test]
    fn a_prop_is_taken_given_and_left() {
        let holds = [hold(1, 20., 60.), hold(0, 50., 100.)];
        let keys = vec![key(0., None, pose(0.)), key(20., Some(1), None), key(50., Some(0), pose(1.)), key(90., None, pose(2.)), key(110., None, pose(3.))];
        let carry = Carry::new(keys, &holds).unwrap();
        assert_eq!(carry.at(10.), Carried::Still(pose(0.).unwrap()));
        let by = |hand: usize, x: f32, w: f32| Carried::By { hand, towards: Some((pose(x).unwrap(), w)) };
        assert_eq!((carry.at(20.), carry.at(25.), carry.at(45.)), (by(1, 0., 1.), by(1, 0., 0.5), by(1, 1., 0.5)));
        assert_eq!(carry.at(35.), Carried::By { hand: 1, towards: None });
        assert_eq!((carry.at(50.), carry.at(85.), carry.at(90.)), (by(0, 1., 1.), by(0, 2., 0.5), Carried::Still(pose(2.).unwrap())));
        let Carried::Still(between) = carry.at(100.) else { panic!() };
        assert!((between.at.x - 2.5).abs() < 1e-6);
        assert_eq!(carry.at(200.), Carried::Still(pose(3.).unwrap()));
        assert_eq!((carry.meeting(1, 20.), carry.meeting(0, 30.), carry.meeting(0, 50.)), (pose(0.), pose(1.), pose(1.)));
    }

    #[test]
    fn a_moving_prop_is_taken_where_it_is() {
        let holds = [hold(1, 20., f32::INFINITY)];
        let carry = Carry::new(vec![key(0., None, pose(0.)), key(20., Some(1), pose(1.))], &holds).unwrap();
        assert_eq!(carry.at(20.), Carried::By { hand: 1, towards: Some((pose(1.).unwrap(), 1.)) });
        let Carried::Still(before) = carry.at(19.99) else { panic!() };
        assert!((before.at.x - 1.).abs() < 1e-3, "{before:?}");
        // A hand that has the prop from the start does not know a place, and later ones do not count.
        let carry = Carry::new(vec![key(0., Some(1), None), key(50., None, pose(2.))], &[hold(1, 0., 60.)]).unwrap();
        assert_eq!(carry.meeting(1, 0.), None);
    }

    #[test]
    fn carrying_needs_a_hold_and_places() {
        let holds = [hold(1, 20., 60.), hold(0, 50., f32::INFINITY)];
        let bad = |keys: Vec<Key>, reason: &str| {
            let found = Carry::new(keys, &holds).unwrap_err();
            assert!(found.contains(reason), "{found}");
        };
        bad(vec![], "no keys");
        bad(vec![key(0., Some(2), None)], "no hand 2");
        bad(vec![key(5., None, pose(0.))], "frame 0");
        bad(vec![key(0., None, None)], "needs a position");
        bad(vec![key(0., None, pose(0.)), key(10., Some(1), None), key(40., None, pose(0.))], "the right hand");
        bad(vec![key(0., None, pose(0.)), key(30., Some(1), None), key(70., None, pose(0.))], "the whole time");
        bad(vec![key(0., None, pose(0.)), key(30., Some(1), None), key(55., Some(0), None)], "a handoff");
        bad(vec![key(0., None, pose(0.)), key(0., None, pose(0.))], "increase");
        bad(vec![key(0., None, pose(0.)), key(50., Some(0), None), key(60., Some(0), pose(0.))], "already");
        assert!(Carry::new(vec![key(0., None, pose(0.)), key(50., Some(0), None)], &holds).is_ok());
    }
}
