//! Measure how a shared clip looks on a body: sliding feet, the seat, the soles and the hands. Distances are in metres.
use crate::Result;
use crate::canonicalize::detect::{Rig, detect};
use crate::canonicalize::normalize::measure;
use crate::document::{Model, index, list};
use crate::scene::{Clip, Tree, local};
use glam::{DMat4, DVec3, DVec4};
use il_teatrino_core::CanonicalBone as Bone;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A foot this close to its lowest height can be standing on the floor.
const PLANT_HEIGHT: f64 = 0.015;
/// A faster foot is in the air, even when it passes close to the floor. A slide above this speed therefore shows up as time without support.
const PLANT_SPEED: f64 = 0.3;

/// A body in metres, Y up and facing +Z, that follows clips made for another body with the same joint names.
pub struct Body<'a> {
    pub model: &'a Model,
    pub tree: Tree,
    pub rig: Rig,
    space: DMat4,
    names: HashMap<&'a str, usize>,
}

/// One clip on one body.
pub struct Performance<'a> {
    pub body: &'a Body<'a>,
    source: &'a Body<'a>,
    clip: Clip,
    /// Scale of the pelvis travel.
    ratio: f64,
}

impl<'a> Body<'a> {
    pub fn new(model: &'a Model) -> Result<Self> {
        let tree = Tree::new(&model.doc)?;
        let rig = detect(&model.doc, &tree, &[])?;
        Self::with(model, tree, rig)
    }

    /// The skeleton of a clip file, which has no skin to recognize it by. Its joints are named like those of `other`.
    pub fn skeleton(model: &'a Model, other: &Body) -> Result<Self> {
        let nodes = list(&model.doc, "nodes");
        let find = |i: &usize| {
            let name = &other.model.doc["nodes"][*i]["name"];
            nodes.iter().position(|n| n["name"] == *name).ok_or_else(|| format!("the clips have no joint {name}"))
        };
        let core = other.rig.bones.iter().filter(|(b, _)| Bone::CORE_BONES.contains(b));
        let bones = core.map(|(b, i)| Ok((*b, find(i)?))).collect::<Result<_>>()?;
        Self::with(model, Tree::new(&model.doc)?, Rig { convention: other.rig.convention, bones })
    }

    fn with(model: &'a Model, tree: Tree, rig: Rig) -> Result<Self> {
        let space = measure(&tree.rest(&model.doc), &rig)?.world;
        let mut names = HashMap::new();
        for (i, node) in list(&model.doc, "nodes").iter().enumerate() {
            if let Some(name) = node["name"].as_str()
                && names.insert(name, i).is_some()
            {
                return Err(format!("several nodes are called {name:?}, so clips cannot be matched by name"));
            }
        }
        Ok(Self { model, tree, rig, space, names })
    }

    pub fn node(&self, name: &str) -> Option<usize> {
        self.names.get(name).copied()
    }

    fn place(&self, locals: Vec<DMat4>) -> Vec<DMat4> {
        self.tree.worlds(locals).into_iter().map(|m| self.space * m).collect()
    }

    fn rest(&self) -> Vec<DMat4> {
        self.place(list(&self.model.doc, "nodes").iter().map(local).collect())
    }

    /// Height of the hips above the toes, which scales the travel. The feet serve rigs without toes.
    pub fn hip(&self) -> f64 {
        let rest = self.rest();
        let low = self.node("Bip01 L Toe0").unwrap_or(self.rig.bones[&Bone::LeftFoot]);
        rest[self.rig.bones[&Bone::Pelvis]].w_axis.y - rest[low].w_axis.y
    }

    /// Straight distance from the hips to the left ankle, by which the packer recognizes a family.
    pub fn leg(&self) -> f64 {
        let rest = self.rest();
        (rest[self.rig.bones[&Bone::Pelvis]].w_axis - rest[self.rig.bones[&Bone::LeftFoot]].w_axis).length()
    }

    /// The clip with this body's bone lengths, and its pelvis travel scaled by hip height.
    pub fn perform(&'a self, source: &'a Body<'a>, animation: &Value) -> Result<Performance<'a>> {
        Ok(Performance { body: self, source, clip: Clip::new(source.model, animation)?, ratio: self.hip() / source.hip() })
    }

    /// A clip that was made for this body.
    pub fn play(&'a self, animation: &Value) -> Result<Performance<'a>> {
        Ok(Performance { body: self, source: self, clip: Clip::new(self.model, animation)?, ratio: 1. })
    }
}

impl Performance<'_> {
    pub fn duration(&self) -> f64 {
        self.clip.times().last().copied().unwrap_or(0.)
    }

    /// Every key, or the moments halfway between them.
    pub fn times(&self, between: bool) -> Vec<f64> {
        let keys = self.clip.times();
        if between { keys.windows(2).map(|w| (w[0] + w[1]) / 2.).collect() } else { keys }
    }

    /// Even steps over the whole clip.
    pub fn steps(&self, rate: f64) -> Vec<f64> {
        let duration = self.duration();
        let count = (duration * rate).round().max(1.);
        (0..=count as usize).map(|i| duration * i as f64 / count).collect()
    }

    /// World matrices of the body's nodes. Joints that the source lacks keep their rest pose.
    pub fn worlds(&self, time: f64) -> Vec<DMat4> {
        let played = self.clip.locals(time);
        if std::ptr::eq(self.body, self.source) {
            return self.body.place(played);
        }
        let pelvis = self.source.rig.bones[&Bone::Pelvis];
        let mut locals: Vec<_> = list(&self.body.model.doc, "nodes").iter().map(local).collect();
        for (name, &i) in &self.source.names {
            let Some(own) = self.body.node(name) else { continue };
            let place = if i == pelvis { (played[i].w_axis.truncate() * self.ratio).extend(1.) } else { locals[own].w_axis };
            locals[own] = DMat4 { w_axis: place, ..played[i] };
        }
        self.body.place(locals)
    }
}

#[derive(Debug, Default, PartialEq)]
pub struct Sliding {
    /// Number of times a foot was put down.
    pub plants: usize,
    /// Largest distance that a planted foot moved from where it landed.
    pub worst: f64,
    pub mean: f64,
    /// Share of the clip with no foot planted.
    pub unsupported: f64,
}

/// `feet` holds the ball of the left and right foot, sampled `rate` times a second.
pub fn sliding(feet: &[[DVec3; 2]], rate: f64) -> Sliding {
    let floor = feet.iter().flatten().map(|p| p.y).fold(f64::INFINITY, f64::min);
    let flat = |v: DVec3| v.with_y(0.);
    let planted = [0, 1].map(|side| {
        let speed = |i: usize| {
            let (a, b) = (i.saturating_sub(1), (i + 1).min(feet.len() - 1));
            flat(feet[b][side] - feet[a][side]).length() * rate / (b - a).max(1) as f64
        };
        (0..feet.len()).map(|i| feet[i][side].y - floor <= PLANT_HEIGHT && speed(i) <= PLANT_SPEED).collect::<Vec<_>>()
    });
    let mut slides = Vec::new();
    for (side, down) in planted.iter().enumerate() {
        let mut start = None;
        for (i, down) in down.iter().enumerate() {
            match (down, start) {
                (true, None) => {
                    start = Some(i);
                    slides.push(0f64);
                }
                (true, Some(s)) => *slides.last_mut().unwrap() = slides.last().unwrap().max(flat(feet[i][side] - feet[s][side]).length()),
                (false, _) => start = None,
            }
        }
    }
    let count = feet.len();
    let loose = (0..count).filter(|&i| !planted[0][i] && !planted[1][i]).count();
    Sliding {
        plants: slides.len(),
        worst: slides.iter().copied().fold(0., f64::max),
        mean: slides.iter().sum::<f64>() / slides.len().max(1) as f64,
        unsupported: loose as f64 / count.max(1) as f64,
    }
}

/// Skinned vertices that mostly follow chosen joints.
pub struct Patch {
    /// Joint and bind matrix.
    bones: Vec<(usize, DMat4)>,
    /// Position, with the bone and weight of every influence.
    vertices: Vec<(DVec4, Vec<(usize, f64)>)>,
}

impl Patch {
    pub fn new(body: &Body, joints: &BTreeSet<usize>) -> Result<Self> {
        let (model, doc) = (body.model, &body.model.doc);
        let (mut all_bones, mut vertices) = (Vec::new(), Vec::new());
        for &i in &body.tree.order {
            let node = &doc["nodes"][i];
            let (Some(mesh), Some(skin)) = (index(&node["mesh"]), index(&node["skin"])) else { continue };
            let skin = &doc["skins"][skin];
            // A skin without them uses identity.
            let binds = Some(&skin["inverseBindMatrices"]).filter(|b| !b.is_null()).map(|b| model.array(b)).transpose()?;
            let bind = |n: usize| binds.map_or(DMat4::IDENTITY, |b| DMat4::from_cols_array(&std::array::from_fn(|c| b.get(n, c))));
            let bones: Vec<_> = list(skin, "joints").iter().filter_map(index).enumerate().map(|(n, i)| (i, bind(n))).collect();
            let first = all_bones.len();
            for primitive in list(&doc["meshes"][mesh], "primitives") {
                let a = &primitive["attributes"];
                let (p, j, w) = (model.array(&a["POSITION"])?, model.array(&a["JOINTS_0"])?, model.array(&a["WEIGHTS_0"])?);
                for v in 0..p.len() {
                    let influence = (0..4).map(|c| (j.get(v, c) as usize, w.get(v, c)));
                    let all: Vec<_> = influence.filter(|(n, w)| *w > 0. && *n < bones.len()).collect();
                    let total: f64 = all.iter().map(|(_, w)| w).sum();
                    let own: f64 = all.iter().filter(|(n, _)| joints.contains(&bones[*n].0)).map(|(_, w)| w).sum();
                    if own > total / 2. {
                        let all = all.into_iter().map(|(n, w)| (first + n, w)).collect();
                        vertices.push((DVec4::new(p.get(v, 0), p.get(v, 1), p.get(v, 2), 1.), all));
                    }
                }
            }
            all_bones.extend(bones);
        }
        if vertices.is_empty() { Err("no skin follows these joints".into()) } else { Ok(Self { bones: all_bones, vertices }) }
    }

    /// Height of the lowest vertex.
    pub fn lowest(&self, worlds: &[DMat4]) -> f64 {
        // Only the height matters, so one row of each matrix is enough.
        let rows: Vec<_> = self.bones.iter().map(|(joint, bind)| (worlds[*joint] * *bind).row(1)).collect();
        let point = |(p, all): &(DVec4, Vec<(usize, f64)>)| all.iter().map(|(n, w)| rows[*n].dot(*p) * w).sum::<f64>();
        self.vertices.iter().map(point).fold(f64::INFINITY, f64::min)
    }
}

/// Mean movement of the front of an eyeball for each morph target, in metres. The model must already be canonical.
pub fn eye_movement(model: &Model, eye: &str) -> Result<BTreeMap<String, DVec3>> {
    let doc = &model.doc;
    let joint = list(doc, "nodes").iter().position(|n| n["name"] == eye).ok_or_else(|| format!("no joint {eye}"))?;
    let mut sums: BTreeMap<String, (DVec3, usize)> = BTreeMap::new();
    for node in list(doc, "nodes") {
        let (Some(mesh), Some(skin)) = (index(&node["mesh"]), index(&node["skin"])) else { continue };
        let Some(bone) = list(&doc["skins"][skin], "joints").iter().position(|j| index(j) == Some(joint)) else { continue };
        let mesh = &doc["meshes"][mesh];
        for primitive in list(mesh, "primitives") {
            let a = &primitive["attributes"];
            let (p, j, w) = (model.array(&a["POSITION"])?, model.array(&a["JOINTS_0"])?, model.array(&a["WEIGHTS_0"])?);
            let own = |v: usize| (0..4).filter(|&c| j.get(v, c) as usize == bone).map(|c| w.get(v, c)).sum::<f64>() > 0.5;
            let ball: Vec<_> = (0..p.len()).filter(|&v| own(v)).collect();
            let (back, front) = ball.iter().map(|&v| p.get(v, 2)).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), z| (a.min(z), b.max(z)));
            let ball: Vec<_> = ball.into_iter().filter(|&v| p.get(v, 2) > back + 0.8 * (front - back)).collect();
            for (name, target) in list(&mesh["extras"], "targetNames").iter().filter_map(Value::as_str).zip(list(primitive, "targets")) {
                let Ok(delta) = model.array(&target["POSITION"]) else { continue };
                let sum = sums.entry(name.to_owned()).or_default();
                sum.0 += ball.iter().map(|&v| DVec3::new(delta.get(v, 0), delta.get(v, 1), delta.get(v, 2))).sum::<DVec3>();
                sum.1 += ball.len();
            }
        }
    }
    Ok(sums.into_iter().map(|(name, (sum, count))| (name, sum / count.max(1) as f64)).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A walk at one metre a second in steps of half a second, during which each planted foot drifts by `slide`.
    fn walk(slide: f64) -> Vec<[DVec3; 2]> {
        let place = |i: usize, offset: f64| {
            let t = i as f64 / 60. + offset;
            let (step, u) = (t.floor(), t.fract() * 2.);
            let (x, y) = if u < 1. { (slide * u, 0.) } else { (slide + (1. - slide) * (u - 1.), 0.1 * (std::f64::consts::PI * (u - 1.)).sin()) };
            DVec3::new(0., 0.02 + y, step + x)
        };
        (0..=240).map(|i| [place(i, 0.), place(i, 0.5)]).collect()
    }

    #[test]
    fn a_planted_foot_reports_how_far_it_slides() {
        for slide in [0., 0.03] {
            let found = sliding(&walk(slide), 60.);
            // The first and last samples of a step mix with the swing.
            assert!((found.worst - slide).abs() < 0.004, "{slide}: {found:?}");
            assert!(found.plants >= 8 && found.unsupported < 0.1, "{found:?}");
        }
    }

    #[test]
    fn a_skating_foot_is_unsupported_and_not_planted() {
        let skate: Vec<_> = (0..=60).map(|i| [DVec3::Z * f64::from(i) / 60.; 2]).collect();
        assert_eq!(sliding(&skate, 60.), Sliding { unsupported: 1., ..Default::default() });
        assert_eq!(sliding(&[], 60.), Sliding::default());
    }
}
