//! Move the source clips onto the controls without changing how any joint moves.
use super::controls::Controls;
use super::normalize::{Frames, Space};
use crate::Result;
use crate::array::Array;
use crate::document::{Model, index, list, list_mut};
use crate::scene::{Clip, Tree, difference, local, set_local};
use glam::{DMat4, DQuat, DVec3};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// Largest allowed change of a joint, in metres.
pub const TOLERANCE: f64 = 1e-4;
const MAX_SAMPLES: usize = 20_000;

/// The clip that gives Bevy a player when the model has none of its own.
pub fn add_bind_clip(model: &mut Model, root: usize) {
    if !list(&model.doc, "animations").is_empty() {
        return;
    }
    let input = model.push("SCALAR", Array::floats(1, vec![0., 1.]));
    model.doc["accessors"][input]["min"] = json!([0.]);
    let output = model.push("VEC4", Array::floats(4, [0., 0., 0., 1.].repeat(2)));
    model.doc["animations"] = json!([{
        "name": "bind",
        "samplers": [{"input": input, "output": output, "interpolation": "LINEAR"}],
        "channels": [{"sampler": 0, "target": {"node": root, "path": "rotation"}}],
    }]);
}

struct Baker<'a> {
    source: &'a Model,
    old: &'a Tree,
    new: Tree,
    space: &'a Space,
    frames: &'a Frames,
    /// For each added node, its native joint and the inverse of that joint's transform on it.
    drivers: BTreeMap<usize, (usize, DMat4)>,
    rest: Vec<DMat4>,
}

impl Baker<'_> {
    /// World transforms of the new nodes that reproduce the source pose.
    fn goal(&self, clip: &Clip, time: f64) -> Vec<DMat4> {
        let mut goal = self.frames.apply(self.space, &self.old.worlds(clip.locals(time)));
        goal.resize(self.rest.len(), DMat4::IDENTITY);
        for (control, (joint, inverse)) in &self.drivers {
            goal[*control] = goal[*joint] * *inverse;
        }
        goal
    }

    fn bake(&self, model: &mut Model, source: &Value, clip: &Clip, times: &[f64]) -> Result<Value> {
        let goals: Vec<_> = times.iter().map(|t| self.goal(clip, *t)).collect();
        let riders: BTreeSet<_> = self.drivers.values().map(|(joint, _)| *joint).collect();
        let targets = clip.targets();
        let keys: Vec<f32> = times.iter().map(|t| *t as f32).collect();
        let mut tracks: Vec<(usize, &str, Vec<Vec<f64>>)> = Vec::new();
        for &i in &self.new.order {
            let above = |goal: &[DMat4]| self.new.parents[i].map_or(goal[i], |p| goal[p].inverse() * goal[i]);
            let locals: Vec<_> = goals.iter().map(|g| above(g)).collect();
            let control = self.drivers.contains_key(&i);
            let moves = locals.iter().any(|m| difference(m, &self.rest[i]) > 1e-6);
            // Tracks at rest still matter, because they undo the pose of the clip that played before.
            if !(control || moves || targets.contains(&i)) || (riders.contains(&i) && !moves) {
                continue;
            }
            let parts: Vec<_> = locals.iter().map(DMat4::to_scale_rotation_translation).collect();
            let (rest_scale, _, rest_position) = self.rest[i].to_scale_rotation_translation();
            let mut last = DQuat::IDENTITY;
            let turns = parts.iter().map(|(_, r, _)| {
                last = if r.dot(last) < 0. { -r.normalize() } else { r.normalize() };
                last.to_array().to_vec()
            });
            tracks.push((i, "rotation", turns.collect()));
            let away = |rest: DVec3, v: DVec3| rest.distance(v) > 1e-7;
            if control || parts.iter().any(|p| away(rest_position, p.2)) {
                tracks.push((i, "translation", parts.iter().map(|p| p.2.to_array().to_vec()).collect()));
            }
            if parts.iter().any(|p| (rest_scale - p.0).abs().max_element() > 1e-5) {
                tracks.push((i, "scale", parts.iter().map(|p| p.0.to_array().to_vec()).collect()));
            }
            if !model.doc["nodes"][i]["matrix"].is_null() {
                set_local(&mut model.doc["nodes"][i], &self.rest[i]);
            }
        }

        let mut out = source.clone();
        let (mut channels, mut samplers) = (Vec::new(), Vec::new());
        // Morph targets and the nodes of other scenes play as before.
        let kept = |c: &&Value| c["target"]["path"] == "weights" || index(&c["target"]["node"]).is_some_and(|n| !self.old.order.contains(&n));
        for channel in list(source, "channels").iter().filter(kept) {
            let sampler = channel["sampler"].as_u64().and_then(|i| list(source, "samplers").get(i as usize)).ok_or("an animation channel has no sampler")?;
            channels.push(json!({"sampler": samplers.len(), "target": channel["target"]}));
            samplers.push(sampler.clone());
        }
        let still = |values: &[Vec<f64>]| values.iter().all(|v| v.iter().zip(&values[0]).all(|(a, b)| (a - b).abs() < 1e-7));
        // One full track keeps the clip's length.
        let full = tracks.iter().position(|t| !still(&t.2)).unwrap_or(0);
        let mut inputs = BTreeMap::new();
        for (n, (node, path, values)) in tracks.into_iter().enumerate() {
            let count = if n != full && still(&values) { 1 } else { values.len() };
            let input = *inputs.entry(count).or_insert_with(|| {
                let i = model.push("SCALAR", Array::floats(1, keys[..count].to_vec()));
                model.doc["accessors"][i]["min"] = json!([0.]);
                i
            });
            let width = values[0].len();
            let output =
                model.push(if width == 4 { "VEC4" } else { "VEC3" }, Array::floats(width, values[..count].iter().flatten().map(|v| *v as f32).collect()));
            channels.push(json!({"sampler": samplers.len(), "target": {"node": node, "path": path}}));
            samplers.push(json!({"input": input, "output": output, "interpolation": "LINEAR"}));
        }
        (out["channels"], out["samplers"]) = (json!(channels), json!(samplers));
        Ok(out)
    }
}

/// Returns the largest joint error of each clip in metres.
pub fn rebake(model: &mut Model, source: &Model, old: &Tree, space: &Space, frames: &Frames, controls: &Controls) -> Result<Vec<(String, f64)>> {
    let nodes = list(&model.doc, "nodes");
    let rest: Vec<_> = nodes.iter().map(local).collect();
    let drivers = controls.drivers.iter().map(|(control, joint)| (*control, (*joint, rest[*joint].inverse()))).collect();
    let baker = Baker { source, old, new: Tree::new(&model.doc)?, space, frames, drivers, rest };
    // Skinned meshes ignore their own node, so only the other nodes are compared.
    let compared: Vec<_> = old.order.iter().copied().filter(|&i| source.doc["nodes"][i]["skin"].is_null()).collect();
    let mut report = Vec::new();
    for (a, animation) in list(&source.doc, "animations").iter().enumerate() {
        let name = animation["name"].as_str().map_or_else(|| format!("clip {a}"), str::to_owned);
        let clip = Clip::new(baker.source, animation).map_err(|e| format!("{name}: {e}"))?;
        if clip.is_empty() {
            continue;
        }
        let mut times = clip.times();
        let start = model.arrays.len();
        let worst = loop {
            let baked = baker.bake(model, animation, &clip, &times)?;
            let result = Clip::new(model, &baked)?;
            let error = |t: f64| {
                let (goal, made) = (baker.goal(&clip, t), baker.new.worlds(result.locals(t)));
                let worst = compared.iter().map(|&i| (difference(&goal[i], &made[i]), i));
                worst.max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0., 0))
            };
            // Keys are exact up to rounding. Between them the shorter chain of joints can take another path.
            let between = clip.between(&times);
            let missed: Vec<_> = between.iter().copied().filter(|t| error(*t).0 > TOLERANCE).collect();
            let worst = times.iter().chain(&between).map(|t| error(*t)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((0., 0));
            if worst.0 <= TOLERANCE {
                model.doc["animations"][a] = baked;
                break worst.0;
            }
            if missed.is_empty() || times.len() + missed.len() > MAX_SAMPLES {
                let joint = source.doc["nodes"][worst.1]["name"].as_str().unwrap_or("a joint");
                return Err(format!(
                    "{name}: {joint} would move {:.2} mm from the original. Bake the clip without scale tracks before exporting",
                    worst.0 * 1000.
                ));
            }
            model.arrays.truncate(start);
            list_mut(&mut model.doc, "accessors").truncate(start);
            times.extend(missed);
            times.sort_by(f64::total_cmp);
        };
        report.push((name, worst));
    }
    Ok(report)
}
