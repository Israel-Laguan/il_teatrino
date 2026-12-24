//! Drop animation keys that change no joint by more than the profile allows.
use crate::Result;
use crate::array::{Array, Data};
use crate::document::{Model, list, list_mut};
use crate::scene::{Clip, Tree};
use glam::{DMat4, DQuat, DVec3, DVec4};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fmt;

pub struct Change {
    pub name: String,
    /// Stored values before and after.
    pub keys: (usize, usize),
    /// Largest change of a joint, in metres.
    pub error: f64,
}

impl fmt::Display for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "clip {}: {} to {} keys, within {:.3} mm", self.name, self.keys.0, self.keys.1, self.error * 1000.)
    }
}

fn keys(model: &Model, animation: &Value) -> usize {
    list(animation, "samplers").iter().filter_map(|s| model.array(&s["output"]).ok()).map(Array::len).sum()
}

/// Largest distance in metres between the poses of two versions of a clip. A joint that turns or grows also moves the skin around it, so each
/// joint is compared at its pivot and 10 cm away from it.
pub fn error(a: (&Model, &Value), b: (&Model, &Value), tree: &Tree, metres: f64) -> Result<f64> {
    let (a, b) = (Clip::new(a.0, a.1)?, Clip::new(b.0, b.1)?);
    let mut times = a.times();
    times.extend(b.times());
    times.sort_by(f64::total_cmp);
    let between: Vec<_> = times.windows(2).filter(|w| w[1] - w[0] > 1e-3).map(|w| (w[0] + w[1]) / 2.).collect();
    times.extend(between);
    let mut worst = 0f64;
    for t in times {
        let (a, b) = (tree.worlds(a.locals(t)), tree.worlds(b.locals(t)));
        worst = tree.order.iter().map(|&i| joint_error(&a[i], &b[i], metres)).fold(worst, f64::max);
    }
    Ok(worst)
}

pub fn joint_error(a: &DMat4, b: &DMat4, metres: f64) -> f64 {
    let pivot = ((a.w_axis - b.w_axis).truncate() * metres).length();
    let turned = [(a.x_axis, b.x_axis), (a.y_axis, b.y_axis), (a.z_axis, b.z_axis)];
    // Relative to the longer axis, so a change of size counts whatever the units are.
    let change = |a: DVec4, b: DVec4| (a - b).length() / a.length().max(b.length()).max(f64::MIN_POSITIVE);
    turned.into_iter().map(|(a, b)| pivot + 0.1 * change(a, b)).fold(pivot, f64::max)
}

/// Keys that straight interpolation cannot replace within `tolerance`.
fn needed(times: &Array, values: &Array, rotation: bool, tolerance: f64) -> Vec<u32> {
    let row = |i: usize| -> [f64; 4] { std::array::from_fn(|c| if c < values.width { values.get(i, c) } else { 0. }) };
    let fits = |a: usize, b: usize, i: usize| {
        let u = (times.get(i, 0) - times.get(a, 0)) / (times.get(b, 0) - times.get(a, 0));
        let (from, to, at) = (row(a), row(b), row(i));
        if rotation {
            let [from, to, at] = [from, to, at].map(|q| DQuat::from_array(q).normalize());
            return from.slerp(to, u).angle_between(at) <= tolerance;
        }
        let [from, to, at] = [from, to, at].map(|v| DVec3::new(v[0], v[1], v[2]));
        from.lerp(to, u).distance(at) <= tolerance
    };
    let last = times.len() - 1;
    let (mut out, mut start) = (vec![0], 0);
    while start < last {
        // shortcut: at most 64 keys per step keeps long clips quick, raise it for clips that hold still for seconds.
        let mut end = start + 1;
        while end < last && end - start < 64 && (start + 1..=end).all(|i| fits(start, end + 1, i)) {
            end += 1;
        }
        out.push(end as u32);
        start = end;
    }
    out
}

fn constant(values: &Array) -> bool {
    values.len() > 1 && (1..values.len()).all(|i| (0..values.width).all(|c| values.get(i, c) == values.get(0, c)))
}

/// One attempt. Without a tolerance only repeated values go, which changes nothing.
fn thin(model: &mut Model, animation: &Value, tolerance: Option<(f64, bool)>, metres: f64) -> Result<Value> {
    let mut out = animation.clone();
    let length = |s: &Value| model.array(&s["input"]).map_or(0., |a| a.bounds().1[0]);
    // One sampler with its last key keeps the clip's length.
    let longest = list(animation, "samplers").iter().map(length).fold(0., f64::max);
    let mut keeper = list(animation, "samplers").iter().position(|s| length(s) == longest && !model.array(&s["output"]).is_ok_and(constant));
    keeper = keeper.or_else(|| list(animation, "samplers").iter().position(|s| length(s) == longest));
    for (s, sampler) in list(animation, "samplers").iter().enumerate() {
        let paths: BTreeSet<_> = list(animation, "channels").iter().filter(|c| c["sampler"] == s).filter_map(|c| c["target"]["path"].as_str()).collect();
        let (times, values) = (model.array(&sampler["input"])?.clone(), model.array(&sampler["output"])?.clone());
        if sampler["interpolation"] == "CUBICSPLINE" || times.len() != values.len() || paths.len() != 1 {
            continue;
        }
        let path = paths.first().copied().unwrap_or("");
        let rotation = path == "rotation";
        let mut keep: Vec<u32> = (0..times.len() as u32).collect();
        if constant(&values) {
            keep = if keeper == Some(s) { vec![0, times.len() as u32 - 1] } else { vec![0] };
        } else if let Some((error, _)) = tolerance
            && sampler["interpolation"] != "STEP"
            && path != "weights"
        {
            // The turn of one joint moves everything below it, so start from an angle for a short limb.
            let limit = if rotation {
                error * 4.
            } else if path == "scale" {
                error
            } else {
                error / metres
            };
            let fewer = needed(&times, &values, rotation, limit);
            // Fewer keys need their own times and about 150 bytes of JSON, so a small cut would lose quality for nothing.
            if (times.len() - fewer.len()) * values.width * 2 > fewer.len() * 4 + 150 {
                keep = fewer;
            }
        }
        let mut new = values.select(&keep);
        if rotation && tolerance.is_some_and(|t| t.1) && new.component() == 5126 {
            let short = new.to_floats().iter().map(|v| (v.clamp(-1., 1.) * 32767.).round() as i16).collect();
            new = Array { data: Data::I16(short), width: 4, normalized: true };
        }
        if keep.len() < times.len() {
            let input = model.push("SCALAR", times.select(&keep));
            model.doc["accessors"][input]["min"] = json!([0.]);
            out["samplers"][s]["input"] = json!(input);
        }
        if new != values {
            let output = model.push(["", "SCALAR", "VEC2", "VEC3", "VEC4"][new.width], new);
            out["samplers"][s]["output"] = json!(output);
        }
    }
    Ok(out)
}

pub fn reduce(model: &mut Model, tree: &Tree, budget: f64, metres: f64) -> Result<Vec<Change>> {
    let mut changes = Vec::new();
    for a in 0..list(&model.doc, "animations").len() {
        let original = model.doc["animations"][a].clone();
        let before = keys(model, &original);
        // Short values for rotations first, then full precision when those are too coarse.
        let attempts = [(1., true), (0.5, true), (0.2, true), (0.05, true), (0.5, false), (0.2, false), (0.05, false)];
        let attempts = attempts.map(|(share, short)| Some((share * budget, short))).into_iter().filter(|_| budget > 0.).chain([None]);
        for attempt in attempts {
            let start = model.arrays.len();
            let new = thin(model, &original, attempt, metres)?;
            let error = if attempt.is_none() { 0. } else { error((model, &original), (model, &new), tree, metres)? };
            if error <= budget {
                let name = original["name"].as_str().map_or_else(|| format!("{a}"), str::to_owned);
                changes.push(Change { name, keys: (before, keys(model, &new)), error });
                model.doc["animations"][a] = new;
                break;
            }
            model.arrays.truncate(start);
            list_mut(&mut model.doc, "accessors").truncate(start);
        }
    }
    Ok(changes)
}
