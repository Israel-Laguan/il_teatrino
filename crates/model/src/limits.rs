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
const TONGUE: f32 = 0.5;

/// The places of the channels in one mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Limits {
    open: Vec<(usize, f32)>,
    shut: Vec<(usize, f32)>,
    jaw: Option<usize>,
    tongue: Option<usize>,
    shrug: Option<(usize, usize)>,
    /// Blinks with the shapes that move the same lid.
    lids: Vec<(usize, Vec<usize>)>,
    groups: Vec<Vec<usize>>,
}

impl Limits {
    /// `names` are the channels of a mesh in the order of its weights.
    pub fn new(names: &[String], exclusive: &[Vec<String>]) -> Self {
        let at = |name: &str| names.iter().position(|n| n == name);
        let sides = |(name, share): &(&str, f32)| {
            let whole = at(name).map(|i| (i, *share * if *name == "MouthUpperUp" || *name == "MouthLowerDown" { 2. } else { 1. }));
            let halves = ["Left", "Right"].into_iter().filter_map(|side| at(&format!("{name}{side}"))).map(|i| (i, *share));
            whole.into_iter().chain(halves).collect::<Vec<_>>()
        };
        let mut open: Vec<_> = OPEN.iter().flat_map(sides).collect();
        open.extend(VISEMES.iter().zip(VISEME_GAP).filter(|(_, gap)| *gap > 0.).filter_map(|(v, gap)| Some((at(v)?, gap))));
        let lids = ["", "Left", "Right"].into_iter().filter_map(|side| {
            let blink = at(&format!("EyeBlink{side}"))?;
            Some((blink, ["EyeSquint", "EyeWide"].iter().filter_map(|k| at(&format!("{k}{side}"))).collect()))
        });
        Self {
            open,
            shut: SHUT.iter().flat_map(sides).collect(),
            jaw: at("JawOpen"),
            tongue: at("TongueOut"),
            shrug: at("MouthShrugLower").zip(at("MouthShrugUpper")),
            lids: lids.collect(),
            groups: exclusive.iter().map(|g| g.iter().filter_map(|k| at(k)).collect::<Vec<_>>()).filter(|g| g.len() > 1).collect(),
        }
    }

    /// Weights from 0 to 1. Returns how far the jaw is open.
    pub fn apply(&self, x: &mut [f32]) -> f32 {
        // The same movement under several names.
        for group in &self.groups {
            let mut used = 0f32;
            for &i in group {
                x[i] *= 1. - used;
                used = used.max(x[i]);
            }
        }
        for (blink, others) in &self.lids {
            for &i in others {
                x[i] *= 1. - x[*blink];
            }
        }
        if let (Some(jaw), Some(tongue)) = (self.jaw, self.tongue) {
            x[jaw] = x[jaw].max(TONGUE * x[tongue] * x[tongue]);
        }
        let sum = |x: &[f32], list: &[(usize, f32)]| list.iter().map(|(i, share)| x[*i] * share).sum::<f32>();
        // A chin that pushes the lower lip up takes the upper lip along.
        if let Some((lower, upper)) = self.shrug
            && sum(x, &self.shut) > sum(x, &self.open)
        {
            x[upper] = x[upper].max(x[lower] * 0.5);
        }
        let (gap, shut) = (sum(x, &self.open) + PRESS, sum(x, &self.shut));
        if shut > gap {
            for (i, _) in &self.shut {
                x[*i] *= gap / shut;
            }
        }
        self.jaw.map_or(0., |i| x[i])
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
        assert_eq!(run(&[("TongueOut", 1.)])("JawOpen"), 0.5);
        assert_eq!(run(&[("TongueOut", 1.), ("JawOpen", 0.8)])("JawOpen"), 0.8);
        let x = run(&[("EyeBlinkLeft", 1.), ("EyeSquintLeft", 0.8), ("EyeWideLeft", 0.5), ("EyeSquintRight", 0.8)]);
        assert_eq!((x("EyeSquintLeft"), x("EyeWideLeft"), x("EyeSquintRight")), (0., 0., 0.8));
        let x = run(&[("JawOpen", 0.6), ("AU_26", 1.)]);
        assert!(x("JawOpen") == 0.6 && (x("AU_26") - 0.4).abs() < 1e-6);
        // Whatever does not conflict stays.
        let x = run(&[("JawOpen", 0.5), ("EyeSquintLeft", 1.), ("MouthShrugLower", 0.4)]);
        assert_eq!((x("JawOpen"), x("EyeSquintLeft"), x("MouthShrugLower"), x("MouthShrugUpper")), (0.5, 1., 0.4, 0.));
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
