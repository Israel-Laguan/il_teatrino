//! Hand poses without a prop, and how they follow each other. Everything is a function of the frame.
use crate::{Bends, HandProfile};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Gesture {
    Relaxed,
    Open,
    Fist,
    Point,
    Pinch,
    ThumbUp,
    Victory,
    Talk,
    Present,
    Cylinder,
    Precision,
    Phone,
    Write,
}

/// What a hand does with its own skin once that is known.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Contact {
    /// Only the angles count.
    Free,
    /// These fingers fold into the palm, and the thumb lies over those.
    Fold(&'static [usize], &'static [usize]),
    /// The thumb meets these fingertips around something this thick, in distances from wrist to knuckles.
    Meet(&'static [usize], f32),
    /// The digits close around a round bar with this radius, in distances from wrist to knuckles.
    Bar(f32),
}

/// Fingers in a fist, before they stop at the palm.
const FOLD: Bends = [85., 100., 65., 0., 0.];
/// A thumb over the folded fingers.
const OVER: Bends = [25., 35., 30., 0., 42.];

impl Gesture {
    pub const ALL: [Self; 13] = [
        Self::Relaxed,
        Self::Open,
        Self::Fist,
        Self::Point,
        Self::Pinch,
        Self::ThumbUp,
        Self::Victory,
        Self::Talk,
        Self::Present,
        Self::Cylinder,
        Self::Precision,
        Self::Phone,
        Self::Write,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Relaxed => "relaxed",
            Self::Open => "open",
            Self::Fist => "fist",
            Self::Point => "point",
            Self::Pinch => "pinch",
            Self::ThumbUp => "thumbUp",
            Self::Victory => "victory",
            Self::Talk => "talk",
            Self::Present => "present",
            Self::Cylinder => "cylinder",
            Self::Precision => "precision",
            Self::Phone => "phone",
            Self::Write => "write",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|g| g.name() == name)
    }

    /// Degrees from a straight digit, thumb to little finger. The skin refines them, see `contact`.
    pub fn bends(self) -> [Bends; 5] {
        match self {
            Self::Relaxed => [[5., 10., 10., 0., 10.], [12., 20., 10., 2., 0.], [16., 26., 12., 0., 0.], [20., 30., 14., -1., 0.], [22., 32., 16., -3., 0.]],
            Self::Open => [[-15., 0., 0., 0., 0.], [0., 0., 0., 8., 0.], [0., 0., 0., 1., 0.], [0., 0., 0., -6., 0.], [0., 0., 0., -14., 0.]],
            Self::Fist => [OVER, FOLD, FOLD, FOLD, FOLD],
            Self::Point => [OVER, [0.; 5], FOLD, FOLD, FOLD],
            Self::Pinch => [[10., 25., 20., 0., 40.], [48., 45., 25., 0., 0.], [30., 35., 15., 0., 0.], [24., 30., 14., -2., 0.], [18., 26., 12., -6., 0.]],
            Self::ThumbUp => [[-20., 0., 0., 0., 0.], FOLD, FOLD, FOLD, FOLD],
            Self::Victory => [OVER, [0., 0., 0., 10., 0.], [0., 0., 0., -8., 0.], FOLD, FOLD],
            Self::Talk => [[0., 10., 5., 0., 10.], [5., 10., 5., 4., 0.], [12., 18., 8., 0., 0.], [18., 24., 10., -2., 0.], [14., 20., 10., -6., 0.]],
            Self::Present => [[-10., 5., 0., 0., 0.], [0., 5., 3., 3., 0.], [4., 8., 4., 0., 0.], [8., 12., 6., -2., 0.], [10., 14., 8., -6., 0.]],
            Self::Cylinder => [[10., 25., 20., 0., 45.], [55., 60., 30., 0., 0.], [58., 62., 32., 0., 0.], [60., 62., 32., 0., 0.], [60., 60., 30., 0., 0.]],
            Self::Precision => [[10., 25., 20., 0., 42.], [45., 40., 20., 0., 0.], [48., 42., 20., 0., 0.], [30., 34., 16., -2., 0.], [24., 30., 14., -6., 0.]],
            Self::Phone => [[0., 15., 10., 0., 25.], [25., 45., 25., 0., 0.], [28., 48., 25., 0., 0.], [30., 48., 25., 0., 0.], [32., 45., 22., 0., 0.]],
            Self::Write => [[10., 30., 15., 0., 40.], [50., 38., 12., 0., 0.], [58., 52., 22., 0., 0.], [62., 70., 30., 0., 0.], [62., 72., 32., 0., 0.]],
        }
    }

    pub fn contact(self) -> Contact {
        match self {
            Self::Relaxed | Self::Open | Self::Talk | Self::Present | Self::Phone => Contact::Free,
            Self::Fist => Contact::Fold(&[1, 2, 3, 4], &[1, 2]),
            Self::Point => Contact::Fold(&[2, 3, 4], &[2]),
            Self::ThumbUp => Contact::Fold(&[1, 2, 3, 4], &[]),
            Self::Victory => Contact::Fold(&[3, 4], &[3]),
            Self::Pinch => Contact::Meet(&[1], 0.),
            Self::Precision => Contact::Meet(&[1, 2], 0.2),
            Self::Write => Contact::Meet(&[1], 0.1),
            Self::Cylinder => Contact::Bar(0.24),
        }
    }
}

/// A pose of one hand and the frame at which it is reached.
#[derive(Clone, Debug, PartialEq)]
pub struct Beat {
    pub frame: f32,
    /// Frames to get there. Less if the beat before is closer.
    pub ease: f32,
    /// Several gestures blend by their weights.
    pub mix: Vec<(Gesture, f32)>,
    /// From the clip (0) to the gesture (1).
    pub weight: f32,
    /// Degrees on top, for each digit.
    pub extra: [Bends; 5],
}

/// How far each digit is in a gesture, and its degrees from a straight digit.
pub type Shown = [(f32, Bends); 5];

fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl Beat {
    fn shown(&self, pose: &impl Fn(Gesture) -> [Bends; 5]) -> Shown {
        // Wide enough for the sum of any weights.
        let total: f64 = self.mix.iter().map(|m| f64::from(m.1)).sum();
        let mut out = self.extra;
        for (gesture, share) in self.mix.iter().filter(|_| total > 0.) {
            for (to, from) in out.as_flattened_mut().iter_mut().zip(pose(*gesture).as_flattened()) {
                *to += from * (f64::from(*share) / total) as f32;
            }
        }
        out.map(|bends| (self.weight, bends))
    }

    /// Whether the thumb lies on the fingers or against them, so that they have to move first.
    fn thumb_outside(&self) -> bool {
        let share = |on: &dyn Fn(Contact) -> bool| self.mix.iter().filter(|(g, _)| on(g.contact())).map(|m| m.1).sum::<f32>();
        self.weight > 0.3 && share(&|c| matches!(c, Contact::Fold(_, [_, ..]))) > share(&|c| !matches!(c, Contact::Fold(_, [_, ..])))
    }
}

/// The gesture at a frame. `beats` are in order. None without beats.
pub fn at(beats: &[Beat], frame: f32, pose: impl Fn(Gesture) -> [Bends; 5]) -> Option<Shown> {
    let next = beats.partition_point(|b| b.frame <= frame);
    let last = next.checked_sub(1).map(|i| &beats[i]);
    let (Some(from), Some(to)) = (last, beats.get(next)) else { return Some(last.or(beats.first())?.shown(&pose)) };
    let ease = to.ease.min(to.frame - from.frame);
    let p = if ease > 0. { ((frame - to.frame) / ease + 1.).max(0.) } else { 0. };
    // A fist closes the fingers before the thumb, and opens the other way around.
    let (thumb, fingers) = match (from.thumb_outside(), to.thumb_outside()) {
        (false, true) => ([0.4, 1.], [0., 0.75]),
        (true, false) => ([0., 0.6], [0.25, 1.]),
        _ => ([0., 1.], [0., 1.]),
    };
    let (a, b) = (from.shown(&pose), to.shown(&pose));
    Some(std::array::from_fn(|d| {
        let [start, end] = if d == 0 { thumb } else { fingers };
        let t = smooth((p - start) / (end - start));
        let (x, y) = (a[d].0 * (1. - t), b[d].0 * t);
        let weight = x + y;
        // A beat without weight has no say in the angles.
        let share = if weight > 0. { y / weight } else { t };
        (weight, std::array::from_fn(|i| a[d].1[i] + (b[d].1[i] - a[d].1[i]) * share))
    }))
}

impl HandProfile {
    /// Turns of a digit from rest for degrees from a straight digit, within what it can do.
    pub fn digit(&self, d: usize, bends: Bends) -> [glam::Quat; 3] {
        let (straight, limits) = (self.straight(d), self.finger_limits(d));
        let toward = self.toward_thumb(d);
        self.turns(d, std::array::from_fn(|i| (straight[i] + bends[i] * if i == 3 { toward } else { 1. }).clamp(limits[i][0], limits[i][1])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn beat(frame: f32, gesture: Gesture, weight: f32) -> Beat {
        Beat { frame, ease: 10., mix: vec![(gesture, 1.)], weight, extra: [[0.; 5]; 5] }
    }

    #[test]
    fn beats_ease_in_and_then_hold() {
        let beats = [beat(10., Gesture::Open, 1.), beat(40., Gesture::Fist, 0.8), beat(45., Gesture::Point, 0.)];
        let show = |frame: f32| at(&beats, frame, Gesture::bends).unwrap();
        assert!(at(&[], 0., Gesture::bends).is_none());
        for frame in [0., 10., 25., 30.] {
            assert_eq!(show(frame), Gesture::Open.bends().map(|b| (1., b)), "{frame}");
        }
        assert_eq!(show(40.), Gesture::Fist.bends().map(|b| (0.8, b)));
        // Fading out keeps the pose.
        assert_eq!(show(43.)[1].1, FOLD);
        assert!(show(100.).iter().all(|d| d.0 == 0.));
        // The fingers close before the thumb lies over them.
        let done = |frame: f32, d: usize| (show(frame)[d].1[1] - Gesture::Open.bends()[d][1]) / Gesture::Fist.bends()[d][1];
        assert!(done(35., 1) > 0.6 && done(35., 0) < 0.15);
        let mut last = show(0.);
        for step in 0..=600 {
            let now = show(step as f32 / 10.);
            for (a, b) in last.iter().zip(&now) {
                // Angles without weight do not show.
                let turned = a.1.iter().zip(b.1).map(|(x, y)| (x * a.0 - y * b.0).abs()).fold(0., f32::max);
                assert!((a.0 - b.0).abs() < 0.05 && turned < 6., "{turned} degrees at frame {}", step as f32 / 10.);
            }
            last = now;
        }
    }

    #[test]
    fn gestures_blend_with_corrections() {
        let mut half = beat(0., Gesture::Fist, 0.5);
        half.mix.push((Gesture::Open, 3.));
        half.extra[1][0] = 7.;
        let shown = at(&[half], 0., Gesture::bends).unwrap();
        assert_eq!((shown[1].0, shown[1].1[0], shown[2].1[1]), (0.5, 85. / 4. + 7., 25.));
        // Weights of any size, or none.
        for (mix, bend) in [
            (vec![(Gesture::Fist, 1e38)], 85.),
            (vec![(Gesture::Fist, f32::MAX), (Gesture::Open, f32::MAX)], 42.5),
            (vec![], 0.),
            (vec![(Gesture::Fist, 0.)], 0.),
        ] {
            let beats = [0., 20.].map(|frame| Beat { mix: mix.clone(), ..beat(frame, Gesture::Fist, 1.) });
            assert_eq!(at(&beats, 15., Gesture::bends).unwrap()[1].1[0], bend);
        }
    }

    #[test]
    fn presets_are_within_reach() {
        let hand = HandProfile::measure(true, [None; 5]);
        for gesture in Gesture::ALL {
            assert_eq!(Gesture::parse(gesture.name()), Some(gesture));
            for (d, bends) in gesture.bends().into_iter().enumerate() {
                for (bend, [low, high]) in bends.into_iter().zip(hand.finger_limits(d)) {
                    assert!((low..=high).contains(&bend), "{gesture:?}, digit {d}: {bend}");
                }
            }
        }
        assert_eq!(Gesture::parse("wave"), None);
    }
}
