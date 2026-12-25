//! Keep the channels of a face from working against each other.
//!
//! Each shape is made for a neutral face, and their movements add up. The numbers come from the lips, lids and tongues of the
//! four reference heads, see the verification guide. All rules are continuous, so nothing jumps.
use crate::channels::VISEMES;

/// How far each viseme opens the lips, as a part of `JawOpen`.
const VISEME_GAP: [f32; 15] = [0., 0., 0.2, 0.5, 0.75, 0.4, 0.65, 0.25, 0.5, 0.1, 1.2, 0.35, 0.4, 0.55, 0.];
/// Shapes that open the lips and by how much. Both sides count.
const OPEN: [(&str, f32); 5] = [("JawOpen", 1.), ("MouthShrugUpper", 0.27), ("MouthUpperUp", 0.14), ("MouthLowerDown", 0.12), ("MouthFunnel", 0.2)];
/// Shapes that push the lips together.
const SHUT: [(&str, f32); 2] = [("MouthClose", 1.4), ("MouthShrugLower", 0.8)];
/// Lips may press on each other this far, about half a millimetre.
const PRESS: f32 = 0.03;
/// How far the jaw opens for a tongue that is all the way out.
const TONGUE: f32 = 0.65;
/// `MouthPress` pushes the corner of the lower lip through the upper one. This much `MouthFrown` takes about half of that back and
/// leaves the lips closed.
const CORNER: f32 = 0.5;
/// How far a face may push its lips through each other at the worst place, as a part of what `JawOpen` opens. About 1.3 mm.
const UNEVEN: f32 = 0.08;

/// The places of the channels in one mesh. Several morphs can play the same channel.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limits {
    open: Vec<(usize, f32)>,
    shut: Vec<(usize, f32)>,
    jaw: Vec<usize>,
    tongue: Vec<usize>,
    close: Vec<usize>,
    lower: Vec<usize>,
    upper: Vec<usize>,
    corners: Vec<Corner>,
    /// The `PP` viseme, and how much `JawOpen` keeps its lips from going through each other.
    pops: Vec<usize>,
    room: f32,
    /// Shapes that move a lid, with the blinks of the same eye.
    lids: Vec<(usize, Vec<usize>)>,
    groups: Vec<Vec<Vec<usize>>>,
}

/// The press and the frown of one side, and the same frown under other names.
#[derive(Clone, Debug, Default, PartialEq)]
struct Corner {
    press: Vec<usize>,
    frown: Vec<usize>,
    others: Vec<Vec<usize>>,
}

fn most(x: &[f32], list: &[usize]) -> f32 {
    list.iter().map(|i| x[*i]).fold(0., f32::max)
}

impl Limits {
    /// `names` are the channels of a mesh in the order of its weights.
    pub fn new(names: &[String], exclusive: &[Vec<String>]) -> Self {
        let at = |name: &str| names.iter().enumerate().filter(|(_, n)| *n == name).map(|(i, _)| i).collect::<Vec<_>>();
        let sides = |(name, share): &(&str, f32)| {
            let both = if matches!(*name, "MouthUpperUp" | "MouthLowerDown") { 2. } else { 1. };
            [("", both), ("Left", 1.), ("Right", 1.)]
                .into_iter()
                .flat_map(|(side, n)| at(&format!("{name}{side}")).into_iter().map(move |i| (i, share * n)))
                .collect::<Vec<_>>()
        };
        let mut open: Vec<_> = OPEN.iter().flat_map(sides).collect();
        open.extend(VISEMES.iter().zip(VISEME_GAP).filter(|(_, gap)| *gap > 0.).flat_map(|(v, gap)| at(v).into_iter().map(move |i| (i, gap))));
        let lids = ["EyeSquint", "EyeWide"].iter().flat_map(|k| {
            // A shape without a side moves both eyes.
            [("", vec!["", "Left", "Right"]), ("Left", vec!["", "Left"]), ("Right", vec!["", "Right"])].into_iter().flat_map(move |(side, eyes)| {
                let blinks: Vec<_> = eyes.iter().flat_map(|eye| at(&format!("EyeBlink{eye}"))).collect();
                at(&format!("{k}{side}")).into_iter().map(move |i| (i, blinks.clone()))
            })
        });
        // Only for shapes of one side, as in ARKit. The press and the frown of FACS have none, and there it would cross the lips more.
        let corners = ["Left", "Right"].map(|side| {
            let frown = format!("MouthFrown{side}");
            let others = exclusive.iter().filter(|g| g.contains(&frown)).flatten().filter(|k| **k != frown).map(|k| at(k));
            Corner { press: at(&format!("MouthPress{side}")), frown: at(&frown), others: others.collect() }
        });
        Self {
            open,
            shut: SHUT.iter().flat_map(sides).collect(),
            jaw: at("JawOpen"),
            tongue: at("TongueOut"),
            close: at("MouthClose"),
            lower: at("MouthShrugLower"),
            upper: at("MouthShrugUpper"),
            corners: corners.into(),
            pops: at("PP"),
            room: 0.,
            lids: lids.filter(|(_, blinks)| !blinks.is_empty()).collect(),
            groups: exclusive.iter().map(|g| g.iter().map(|k| at(k)).filter(|k| !k.is_empty()).collect::<Vec<_>>()).filter(|g| g.len() > 1).collect(),
        }
    }

    /// Use how far `MouthClose` of this face closes the lips, as a part of what `JawOpen` opens. See [`closing`].
    pub fn with_closing(mut self, share: f32) -> Self {
        for (i, to) in &mut self.shut {
            if self.close.contains(i) {
                *to = share;
            }
        }
        self
    }

    /// Let the jaw make room for the lips of `PP`. See [`Lips::room`].
    pub fn with_room(mut self, room: f32) -> Self {
        self.room = room;
        self
    }

    /// Weights from 0 to 1. Returns how far the jaw is open.
    pub fn apply(&self, x: &mut [f32]) -> f32 {
        // The same movement under several names.
        for group in &self.groups {
            let mut used = 0f32;
            for same in group {
                for &i in same {
                    x[i] *= 1. - used;
                }
                used += most(x, same);
            }
        }
        let tongue = most(x, &self.tongue);
        let jaw = (TONGUE * tongue * tongue).max(self.room * most(x, &self.pops));
        // An open mouth has nothing to press on.
        let shut = 1. - (most(x, &self.jaw).max(jaw) * 4.).min(1.);
        for Corner { press, frown, others } in &self.corners {
            let more = CORNER * shut * most(x, press);
            let room = 1. - others.iter().map(|same| most(x, same)).sum::<f32>();
            for &i in frown {
                x[i] = x[i].max((x[i] + more).min(room));
            }
        }
        for (i, blinks) in &self.lids {
            x[*i] *= 1. - most(x, blinks);
        }
        for &i in &self.jaw {
            x[i] = x[i].max(jaw);
        }
        let sum = |x: &[f32], list: &[(usize, f32)]| list.iter().map(|(i, share)| x[*i] * share).sum::<f32>();
        // A chin that pushes the lower lip up takes the upper lip along, as far as there is no room.
        let short = (sum(x, &self.shut) - sum(x, &self.open)).max(0.);
        let lift = (most(x, &self.lower) * 0.5).min(short / 0.27);
        for &i in &self.upper {
            x[i] = x[i].max(lift);
        }
        let (gap, shut) = (sum(x, &self.open) + PRESS, sum(x, &self.shut));
        if shut > gap {
            for (i, _) in &self.shut {
                x[*i] *= gap / shut;
            }
        }
        most(x, &self.jaw)
    }
}

/// How far `MouthClose` closes the lips, as a part of what `JawOpen` opens. `lips` has the upward movement of every vertex in
/// both shapes, in that order. None if this is no such pair of shapes.
pub fn closing(lips: &[[f32; 2]]) -> Option<f32> {
    let most = lips.iter().map(|v| v[0]).fold(0., f32::max);
    // The lower lip goes up, and on some heads the upper lip comes down.
    let down = lips.iter().map(|v| v[0]).fold(0., f32::min);
    let lower: Vec<_> = lips.iter().filter(|v| v[0] > most / 2.).collect();
    let mean = |k: usize| lower.iter().map(|v| v[k]).sum::<f32>() / lower.len() as f32;
    // A little less than all the way, because the lips do not close evenly.
    let share = 1.06 * (mean(0) - down) / -mean(1);
    (0.7..=1.7).contains(&share).then_some(share)
}

/// Places where the lips of a face touch at rest, and what its shapes do there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Lips {
    /// The upper and the lower vertex.
    pairs: Vec<[usize; 2]>,
    /// How far the jaw parts them at most.
    open: f32,
}

impl Lips {
    /// `jaw` and `pucker` are the movements of `JawOpen` and `MouthPucker`. Both move the lower lip, but only lips pucker.
    pub fn find(rest: &[[f32; 3]], jaw: &[[f32; 3]], pucker: &[[f32; 3]]) -> Option<Self> {
        if rest.len() != jaw.len() || rest.len() != pucker.len() {
            return None;
        }
        let open = jaw.iter().map(|m| -m[1]).fold(0., f32::max);
        let square = |a: &[f32; 3], b: &[f32; 3]| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>();
        // The jaw of the reference heads opens by about 17 mm, so this is half a millimetre, and the pairs are within 2.5.
        let lips = || (0..rest.len()).filter(|v| square(&pucker[*v], &[0.; 3]) > (open * 0.03).powi(2));
        let upper: Vec<_> = lips().filter(|v| -jaw[*v][1] < open * 0.2).collect();
        let lower = lips().filter(|v| -jaw[*v][1] > open * 0.4);
        let near = |low: usize| {
            let to = |v: &usize| square(&rest[*v], &rest[low]);
            let up = upper.iter().copied().min_by(|a, b| to(a).total_cmp(&to(b)))?;
            (to(&up) < (open * 0.15).powi(2)).then_some([up, low])
        };
        let pairs: Vec<_> = lower.filter_map(near).collect();
        (pairs.len() >= 6).then_some(Self { pairs, open })
    }

    /// The largest value of every pair: how far a movement pushes the lower vertex up against the upper one.
    fn worst(&self, by: impl Fn([usize; 2]) -> f32) -> f32 {
        self.pairs.iter().map(|p| by(*p)).fold(0., f32::max)
    }

    /// The part for [`Limits::with_closing`], raised if this face closes so unevenly that its lips would cross too far.
    pub fn closing(&self, share: f32, rest: &[[f32; 3]], jaw: &[[f32; 3]], close: &[[f32; 3]]) -> f32 {
        // With the jaw open, `MouthClose` plays at this weight.
        let needed = self.pairs.iter().filter_map(|[u, l]| {
            let meets = close[*l][1] - close[*u][1];
            let apart = rest[*u][1] - rest[*l][1] + jaw[*u][1] - jaw[*l][1];
            (meets > 0.).then(|| (1. + PRESS) * meets / (apart + self.open * UNEVEN).max(self.open * 0.1))
        });
        // Up to there, `MouthClose` plays in full with an open jaw.
        needed.filter(|n| *n > 1. + PRESS).fold(share, f32::max)
    }

    /// How much `JawOpen` the `PP` viseme needs, so that the lips press on each other but do not cross.
    pub fn room(&self, rest: &[[f32; 3]], jaw: &[[f32; 3]], pp: &[[f32; 3]]) -> f32 {
        let room = self.worst(|[u, l]| {
            let cross = rest[l][1] - rest[u][1] + pp[l][1] - pp[u][1] - self.open * PRESS;
            cross / (jaw[u][1] - jaw[l][1]).max(self.open * 0.1)
        });
        room.min(0.25)
    }
}

/// Factors for the left and the right shape of a pair that moves one side further than the other. They keep the mean strength.
pub fn balance(left: f32, right: f32) -> [f32; 2] {
    if !(left > 0. && right > 0.) || !(left / right).is_finite() {
        return [1.; 2];
    }
    // Beyond this the two are different shapes, not a slip.
    let ratio = (left / right).clamp(1. / 3., 3.).sqrt();
    [1. / ratio, ratio]
}

/// A weight times its balance factor, limited so that the other side can still match it.
pub fn balanced(weight: f32, factor: f32) -> f32 {
    (weight * factor).min(factor / factor.max(1. / factor))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(set: &[(&str, f32)]) -> impl Fn(&str) -> f32 {
        let names = "JawOpen MouthClose TongueOut MouthShrugLower MouthShrugUpper EyeBlinkLeft EyeSquintLeft EyeWideLeft EyeBlinkRight EyeSquintRight aa AU_26";
        let names: Vec<_> = names.split_whitespace().map(str::to_owned).collect();
        let mut x: Vec<_> = names.iter().map(|n| set.iter().find(|s| s.0 == n).map_or(0., |s| s.1)).collect();
        Limits::new(&names, &[vec!["JawOpen".into(), "AU_26".into()]]).apply(&mut x);
        move |name| x[names.iter().position(|n| n == name).unwrap()]
    }

    #[test]
    fn channels_do_not_work_against_each_other() {
        assert!(run(&[("MouthClose", 1.)])("MouthClose") < 0.03);
        // ARKit made it to close the lips of an open jaw.
        let x = run(&[("MouthClose", 1.), ("JawOpen", 1.)]);
        assert!(x("MouthClose") > 0.7 && x("MouthClose") < 0.75 && x("JawOpen") == 1.);
        assert!(run(&[("MouthClose", 1.), ("aa", 1.)])("MouthClose") > 0.8);
        assert_eq!(run(&[("TongueOut", 1.)])("JawOpen"), 0.65);
        assert_eq!(run(&[("TongueOut", 1.), ("JawOpen", 0.8)])("JawOpen"), 0.8);
        let x = run(&[("EyeBlinkLeft", 1.), ("EyeSquintLeft", 0.8), ("EyeWideLeft", 0.5), ("EyeSquintRight", 0.8)]);
        assert_eq!((x("EyeSquintLeft"), x("EyeWideLeft"), x("EyeSquintRight")), (0., 0., 0.8));
        let x = run(&[("JawOpen", 0.6), ("AU_26", 1.)]);
        assert!(x("JawOpen") == 0.6 && (x("AU_26") - 0.4).abs() < 1e-6);
        // Three names share one movement, and a tongue that another name replaces does not open the jaw.
        let group = ["JawOpen", "AU_26", "AU_27", "TongueOut"].map(str::to_owned);
        let mut x = [0.5, 0.6, 1., 0.];
        Limits::new(&group, &[group[..3].to_vec()]).apply(&mut x);
        assert!(x[0] == 0.5 && (x[1] - 0.3).abs() < 1e-6 && (x[2] - 0.2).abs() < 1e-6, "{x:?}");
        let names = ["AU_19", "TongueOut", "JawOpen"].map(str::to_owned);
        let mut x = [1., 1., 0.];
        Limits::new(&names, &[names[..2].to_vec()]).apply(&mut x);
        assert_eq!(x, [1., 0., 0.]);
        // Whatever does not conflict stays.
        let x = run(&[("JawOpen", 0.5), ("EyeSquintLeft", 1.), ("MouthShrugLower", 0.4)]);
        assert_eq!((x("JawOpen"), x("EyeSquintLeft"), x("MouthShrugLower"), x("MouthShrugUpper")), (0.5, 1., 0.4, 0.));
    }

    #[test]
    fn pressed_lips_keep_their_corners() {
        let names = ["JawOpen", "MouthPressLeft", "MouthPressRight", "MouthFrownLeft", "MouthFrownRight"].map(str::to_owned);
        let run = |mut x: [f32; 5]| {
            Limits::new(&names, &[]).apply(&mut x);
            x
        };
        assert_eq!(run([0., 0.6, 0., 0., 0.2]), [0., 0.6, 0., 0.3, 0.2]);
        assert_eq!(run([0.25, 0.6, 0.6, 0., 0.]), [0.25, 0.6, 0.6, 0., 0.]);
        // The same frown under two names: together as much as under one, and never more than all of it.
        let group = vec!["MouthFrownLeft".to_owned(), "AU_15".to_owned()];
        for (set, expected) in [([0.6, 0., 1.], [0.6, 0., 1.]), ([0.6, 0., 0.5], [0.6, 0.3, 0.5]), ([0.6, 0.9, 0.], [0.6, 1., 0.])] {
            let mut x = set;
            Limits::new(&["MouthPressLeft", "MouthFrownLeft", "AU_15"].map(str::to_owned), std::slice::from_ref(&group)).apply(&mut x);
            assert!(x.iter().zip(expected).all(|(x, y)| (x - y).abs() < 1e-6), "{x:?} is not {expected:?}");
        }
    }

    #[test]
    fn a_face_closes_as_far_as_its_own_shapes_do() {
        // The lower lip rises by 18, the upper one falls by 3, and the jaw opens by 17. The chin hardly closes.
        let lips = [[18., -17.], [18., -17.], [-3., 0.], [4., -15.], [0., 0.]];
        let share = closing(&lips).unwrap();
        assert!((share - 1.06 * 21. / 17.).abs() < 1e-5);
        let limits = Limits::new(&["JawOpen", "MouthClose"].map(str::to_owned), &[]).with_closing(share);
        let mut x = [1.; 2];
        limits.apply(&mut x);
        assert!((x[1] - 1.03 / share).abs() < 1e-5);
        assert_eq!((closing(&[[0., 0.]]), closing(&[[1., 1.]]), closing(&[])), (None, None, None));
    }

    /// Lips of eight pairs, 10 units apart from the next, that a jaw opens by 17. The last three are not lips.
    fn mouth(rise: [f32; 8]) -> [Vec<[f32; 3]>; 4] {
        let each = |upper: &dyn Fn(usize) -> [f32; 3], lower: &dyn Fn(usize) -> [f32; 3], rest: [[f32; 3]; 3]| {
            (0..8).flat_map(|i| [upper(i), lower(i)]).chain(rest).collect::<Vec<_>>()
        };
        let x = |i: usize| i as f32 * 10.;
        [
            each(&|i| [x(i), 0.5, 0.], &|i| [x(i), 0., 0.], [[0., 1., 0.], [0., 0., 0.], [30., 40., 0.]]),
            each(&|_| [0.; 3], &|_| [0., -17., 0.], [[0.; 3], [0., -17., 0.], [0.; 3]]),
            // Teeth do not pucker.
            each(&|_| [0., 0., 3.], &|_| [0., 0., 3.], [[0.; 3], [0.; 3], [0., 0., 3.]]),
            each(&|_| [0.; 3], &|i| [0., rise[i], 0.], [[0.; 3], [0., 99., 0.], [0.; 3]]),
        ]
    }

    #[test]
    fn the_jaw_makes_room_for_pressed_lips() {
        let [rest, jaw, pucker, pp] = mouth([1., 1., 1., 3., 1., 1., 1., 1.]);
        let lips = Lips::find(&rest, &jaw, &pucker).unwrap();
        assert_eq!(lips.pairs, (0..8).map(|i| [i * 2, i * 2 + 1]).collect::<Vec<_>>());
        let room = lips.room(&rest, &jaw, &pp);
        // The worst pair crosses by 3 - 0.5, and may cross by 3% of 17.
        assert!((room - (2.5 - 0.51) / 17.).abs() < 1e-5, "{room}");
        assert_eq!(lips.room(&rest, &jaw, &mouth([0.5; 8])[3]), 0.);
        let limits = Limits::new(&["JawOpen", "PP"].map(str::to_owned), &[]).with_room(room);
        for (set, jaw) in [([0., 1.], room), ([0., 0.5], room / 2.), ([0.6, 1.], 0.6), ([0., 0.], 0.)] {
            let mut x = set;
            limits.apply(&mut x);
            assert_eq!(x, [jaw, set[1]]);
        }
        // Without lips that touch there is nothing to measure.
        assert!(Lips::find(&rest[..6], &jaw[..6], &pucker[..6]).is_none() && Lips::find(&rest, &jaw[..6], &pucker).is_none());
    }

    #[test]
    fn a_face_that_closes_unevenly_closes_less() {
        let [rest, jaw, pucker, even] = mouth([18.; 8]);
        let lips = Lips::find(&rest, &jaw, &pucker).unwrap();
        assert_eq!(lips.closing(1.1, &rest, &jaw, &even), 1.1);
        let uneven = &mouth([18., 18., 18., 18., 18., 18., 18., 24.])[3];
        let share = lips.closing(1.1, &rest, &jaw, uneven);
        let weight = (1. + PRESS) / share;
        let cross = 24. * weight - 17. - 0.5;
        assert!(share > 1.1 && (cross - 17. * UNEVEN).abs() < 1e-3, "{share}, {cross}");
        // A shape that plays in full with an open jaw stays, if its lips do not cross there.
        assert_eq!(lips.closing(0.8, &rest, &jaw, &mouth([12., 12., 12., 12., 12., 12., 12., 18.5])[3]), 0.8);
    }

    #[test]
    fn shapes_for_both_corners_are_not_corrected() {
        // FACS has one press and one frown, which move the lips in another way.
        let mut x = [0.6, 0.2];
        Limits::new(&["MouthPress", "MouthFrown"].map(str::to_owned), &[]).apply(&mut x);
        assert_eq!(x, [0.6, 0.2]);
    }

    #[test]
    fn every_morph_of_a_channel_counts() {
        let run = |names: &[&str], x: &[f32]| {
            let names: Vec<_> = names.iter().map(|n| (*n).to_owned()).collect();
            let mut x = x.to_vec();
            Limits::new(&names, &[]).apply(&mut x);
            x
        };
        let x = run(&["MouthClose", "MouthClose"], &[1., 1.]);
        assert!(x[0] < 0.03 && x[1] < 0.03);
        assert_eq!(run(&["EyeBlinkLeft", "EyeBlinkLeft", "EyeSquintLeft"], &[0., 1., 1.])[2], 0.);
        // Shapes for both eyes and for one.
        assert_eq!(run(&["EyeBlink", "EyeWideLeft", "EyeWideRight"], &[1.; 3]), [1., 0., 0.]);
        assert_eq!(run(&["EyeBlinkLeft", "EyeWide", "EyeWideRight"], &[1.; 3]), [1., 0., 1.]);
    }

    #[test]
    fn a_smooth_jaw_gives_a_smooth_face() {
        let names = ["JawOpen", "MouthShrugLower", "MouthShrugUpper", "MouthClose"].map(str::to_owned);
        let limits = Limits::new(&names, &[]);
        let mut last: Option<[f32; 4]> = None;
        for step in 0..=1000 {
            let mut x = [step as f32 / 1000., 0.5, 0., 0.];
            limits.apply(&mut x);
            let before = last.replace(x).unwrap_or(x);
            assert!(x.iter().zip(before).all(|(a, b)| (a - b).abs() < 0.01), "{before:?} to {x:?}");
        }
    }

    #[test]
    fn both_sides_move_as_far() {
        let [left, right] = balance(2.3, 1.);
        for weight in [0.1, 0.6, 1.] {
            let (l, r) = (balanced(weight, left) * 2.3, balanced(weight, right));
            assert!((l - r).abs() < 1e-5 && balanced(weight, right) <= 1.);
        }
        assert_eq!((balance(0., 1.), balance(1., 0.), balanced(0.7, 1.)), ([1.; 2], [1.; 2], 0.7));
    }
}
