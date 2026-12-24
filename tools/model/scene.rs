//! Node transforms and animation sampling in double precision.
use crate::Result;
use crate::document::{Model, index, list, remove};
use glam::{DMat3, DMat4, DQuat, DVec3};
use serde_json::{Value, json};

fn numbers<const N: usize>(value: &Value) -> Option<[f64; N]> {
    let values: Vec<f64> = value.as_array()?.iter().filter_map(Value::as_f64).collect();
    values.try_into().ok()
}

fn trs(node: &Value) -> (DVec3, DQuat, DVec3) {
    if let Some(m) = numbers(&node["matrix"]) {
        let (s, r, t) = DMat4::from_cols_array(&m).to_scale_rotation_translation();
        return (t, r, s);
    }
    let t = numbers(&node["translation"]).map_or(DVec3::ZERO, DVec3::from_array);
    let r = numbers(&node["rotation"]).map_or(DQuat::IDENTITY, |q| DQuat::from_array(q).normalize());
    let s = numbers(&node["scale"]).map_or(DVec3::ONE, DVec3::from_array);
    (t, r, s)
}

pub fn local(node: &Value) -> DMat4 {
    let (t, r, s) = trs(node);
    numbers(&node["matrix"]).map_or_else(|| DMat4::from_scale_rotation_translation(s, r, t), |m| DMat4::from_cols_array(&m))
}

/// The uniform scale of a matrix, or none when it is mirrored, sheared or stretched.
pub fn uniform_scale(m: &DMat4) -> Option<f64> {
    let m = DMat3::from_mat4(*m);
    let scale = m.determinant().cbrt();
    let square = m.transpose() * m;
    (scale > 0. && square.abs_diff_eq(DMat3::from_diagonal(DVec3::splat(scale * scale)), 2e-3 * scale * scale)).then_some(scale)
}

/// Store a transform as translation, rotation and scale, which animation needs. Only a sheared one stays a matrix.
pub fn set_local(node: &mut Value, m: &DMat4) {
    remove(node, "matrix");
    let (s, r, t) = m.to_scale_rotation_translation();
    node["translation"] = json!(t.to_array());
    node["rotation"] = json!(r.normalize().to_array());
    remove(node, "scale");
    if !s.abs_diff_eq(DVec3::ONE, 1e-6) {
        node["scale"] = json!(s.to_array());
    }
    if difference(&DMat4::from_scale_rotation_translation(s, r, t), m) > 1e-4 * s.abs().max_element().max(1.) {
        for key in ["translation", "rotation", "scale"] {
            remove(node, key);
        }
        node["matrix"] = json!(m.to_cols_array());
    }
}

/// The nodes of scene 0.
pub struct Tree {
    pub parents: Vec<Option<usize>>,
    /// Parents come before their children.
    pub order: Vec<usize>,
}

impl Tree {
    pub fn new(doc: &Value) -> Result<Self> {
        let nodes = list(doc, "nodes");
        let (mut parents, mut seen) = (vec![None; nodes.len()], vec![false; nodes.len()]);
        let mut stack: Vec<_> = list(&doc["scenes"][0], "nodes").iter().map(|i| (index(i), None)).collect();
        let mut order = Vec::new();
        while let Some((i, parent)) = stack.pop() {
            let i = i.filter(|i| *i < nodes.len()).ok_or("the scene names a missing node")?;
            if std::mem::replace(&mut seen[i], true) {
                return Err(format!("node {i} has two parents"));
            }
            parents[i] = parent;
            order.push(i);
            stack.extend(list(&nodes[i], "children").iter().map(|c| (index(c), Some(i))));
        }
        Ok(Self { parents, order })
    }

    pub fn ancestors(&self, node: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(self.parents[node], |i| self.parents[*i])
    }

    /// World matrices from local ones. Nodes outside the scene keep their local matrix.
    pub fn worlds(&self, mut locals: Vec<DMat4>) -> Vec<DMat4> {
        for &i in &self.order {
            if let Some(p) = self.parents[i] {
                locals[i] = locals[p] * locals[i];
            }
        }
        locals
    }

    pub fn rest(&self, doc: &Value) -> Vec<DMat4> {
        self.worlds(list(doc, "nodes").iter().map(local).collect())
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Path {
    Translation,
    Rotation,
    Scale,
}

struct Track {
    node: usize,
    path: Path,
    times: Vec<f64>,
    /// Four numbers per value. Cubic tracks have three values per key.
    values: Vec<[f64; 4]>,
    interpolation: String,
}

/// The transform tracks of one animation.
pub struct Clip {
    tracks: Vec<Track>,
    rest: Vec<(DVec3, DQuat, DVec3)>,
    locals: Vec<DMat4>,
}

impl Clip {
    pub fn new(model: &Model, animation: &Value) -> Result<Self> {
        let nodes = list(&model.doc, "nodes");
        let mut tracks = Vec::new();
        for channel in list(animation, "channels") {
            let path = match channel["target"]["path"].as_str() {
                Some("translation") => Path::Translation,
                Some("rotation") => Path::Rotation,
                Some("scale") => Path::Scale,
                _ => continue,
            };
            let Some(node) = index(&channel["target"]["node"]).filter(|n| *n < nodes.len()) else { continue };
            let sampler = index(&channel["sampler"]).and_then(|i| list(animation, "samplers").get(i)).ok_or("an animation channel has no sampler")?;
            let interpolation = sampler["interpolation"].as_str().unwrap_or("LINEAR").to_owned();
            let (input, output) = (model.array(&sampler["input"])?, model.array(&sampler["output"])?);
            let per_key = if interpolation == "CUBICSPLINE" { 3 } else { 1 };
            if input.is_empty() || output.len() != input.len() * per_key || output.width != if path == Path::Rotation { 4 } else { 3 } {
                return Err("an animation sampler has mismatched keys and values".into());
            }
            let values = (0..output.len()).map(|e| std::array::from_fn(|c| if c < output.width { output.get(e, c) } else { 0. })).collect();
            tracks.push(Track { node, path, times: (0..input.len()).map(|i| input.get(i, 0)).collect(), values, interpolation });
        }
        Ok(Self { tracks, rest: nodes.iter().map(trs).collect(), locals: nodes.iter().map(local).collect() })
    }

    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    /// Nodes this clip moves.
    pub fn targets(&self) -> std::collections::BTreeSet<usize> {
        self.tracks.iter().map(|t| t.node).collect()
    }

    /// Every key time, with the last moment before each jump of a stepped track. Files store times as `f32`, so no other
    /// time lies between that moment and the jump, and straight interpolation plays the same step.
    pub fn times(&self) -> Vec<f64> {
        let mut times: Vec<f64> = self.tracks.iter().flat_map(|t| &t.times).copied().collect();
        let jumps = self.tracks.iter().filter(|t| t.interpolation == "STEP").flat_map(|t| t.times.iter().skip(1));
        times.extend(jumps.map(|t| f64::from((*t as f32).next_down().max(0.))));
        times.sort_by(f64::total_cmp);
        times.dedup();
        times
    }

    /// Moments between the given keys at which this clip may leave a straight line.
    pub fn between(&self, times: &[f64]) -> Vec<f64> {
        // A cubic track can cross the line anywhere, so it gets more samples.
        let steps = if self.tracks.iter().any(|t| t.interpolation == "CUBICSPLINE") { 8 } else { 4 };
        let inside = |w: &[f64]| {
            let (a, b) = (w[0], w[1]);
            (1..steps).map(move |i| f64::from((a + (b - a) * f64::from(i) / f64::from(steps)) as f32)).filter(move |t| a < *t && *t < b)
        };
        let mut out: Vec<_> = times.windows(2).flat_map(inside).collect();
        out.dedup();
        out
    }

    pub fn locals(&self, time: f64) -> Vec<DMat4> {
        let mut pose = self.rest.clone();
        let mut out = self.locals.clone();
        for track in &self.tracks {
            let v = track.sample(time);
            let (t, r, s) = &mut pose[track.node];
            match track.path {
                Path::Translation => *t = DVec3::new(v[0], v[1], v[2]),
                Path::Rotation => *r = DQuat::from_array(v),
                Path::Scale => *s = DVec3::new(v[0], v[1], v[2]),
            }
        }
        for track in &self.tracks {
            let (t, r, s) = pose[track.node];
            out[track.node] = DMat4::from_scale_rotation_translation(s, r, t);
        }
        out
    }
}

impl Track {
    fn sample(&self, time: f64) -> [f64; 4] {
        let next = self.times.partition_point(|t| *t <= time);
        let cubic = self.interpolation == "CUBICSPLINE";
        let value = |key: usize| self.values[if cubic { key * 3 + 1 } else { key }];
        let fix = |v: [f64; 4]| if self.path == Path::Rotation { DQuat::from_array(v).normalize().to_array() } else { v };
        if next == 0 || next == self.times.len() || self.interpolation == "STEP" {
            return fix(value(next.saturating_sub(1)));
        }
        let (a, b) = (value(next - 1), value(next));
        let span = self.times[next] - self.times[next - 1];
        let u = (time - self.times[next - 1]) / span;
        if cubic {
            let (out, into) = (self.values[next * 3 - 1], self.values[next * 3]);
            let (u2, u3) = (u * u, u * u * u);
            let (p, m, q, n) = (2. * u3 - 3. * u2 + 1., (u3 - 2. * u2 + u) * span, -2. * u3 + 3. * u2, (u3 - u2) * span);
            return fix(std::array::from_fn(|c| p * a[c] + m * out[c] + q * b[c] + n * into[c]));
        }
        if self.path == Path::Rotation {
            return DQuat::from_array(fix(a)).slerp(DQuat::from_array(fix(b)), u).to_array();
        }
        std::array::from_fn(|c| a[c] + (b[c] - a[c]) * u)
    }
}

/// Largest difference between two matrices, in metres for positions.
pub fn difference(a: &DMat4, b: &DMat4) -> f64 {
    a.to_cols_array().iter().zip(b.to_cols_array()).map(|(a, b)| (a - b).abs()).fold(0., f64::max)
}
