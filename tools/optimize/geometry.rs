//! Reduce triangles, mostly on the body. Every vertex that stays keeps its skin weights, morph targets and texture coordinates.
use super::Reduction;
use crate::Result;
use crate::array::{Array, Data};
use crate::canonicalize::detect;
use crate::document::{Model, index, list};
use crate::scene::Tree;
use il_teatrino_core::CanonicalBone as Bone;
use meshopt::{SimplifyOptions, VertexDataAdapter, simplify_with_attributes_and_locks};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// How far above its share a region may end, because seams and outlines cannot move.
const SLACK: f64 = 1.1;

#[derive(Default)]
pub struct Change {
    /// Triangles before and after, and the most the profile accepts.
    pub body: (usize, usize, usize),
    pub detail: (usize, usize, usize),
    /// False when the head and hands were not recognized, so everything used the gentler share.
    pub regions: bool,
    /// Largest change of the surface that the reduction estimates, in metres.
    pub error: f64,
}

impl Change {
    pub fn to_json(&self) -> Value {
        let region = |r: (usize, usize, usize)| json!({"before": r.0, "after": r.1, "budget": r.2});
        json!({"body": region(self.body), "head_and_hands": region(self.detail), "regions_found": self.regions, "max_error_m": self.error})
    }
}

impl fmt::Display for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ((b0, b1, _), (d0, d1, _)) = (self.body, self.detail);
        if self.regions {
            write!(f, "mesh: body {b0} to {b1} triangles, head and hands {d0} to {d1}")?;
        } else {
            write!(f, "mesh: {d0} to {d1} triangles, head and hands not recognized")?;
        }
        write!(f, ", about {:.1} mm", self.error * 1000.)
    }
}

/// Joints of the head and hands.
fn detail_joints(model: &Model, tree: &Tree) -> Option<BTreeSet<usize>> {
    let rig = detect::detect(&model.doc, tree, &[]).ok()?;
    let tops = [Bone::Head, Bone::LeftHand, Bone::RightHand].map(|b| rig.bones[&b]);
    Some(tree.order.iter().copied().filter(|&i| tops.contains(&i) || tree.ancestors(i).any(|a| tops.contains(&a))).collect())
}

/// For each vertex, whether it mostly follows the head or a hand.
fn detail_vertices(model: &Model, primitive: &Value, skin: Option<&Value>, joints: Option<&BTreeSet<usize>>, count: usize) -> Result<Vec<bool>> {
    let Some(joints) = joints else { return Ok(vec![true; count]) };
    let mut share = vec![(0f64, 0f64); count];
    let names: Vec<_> = skin.map(|s| list(s, "joints").iter().filter_map(index).collect()).unwrap_or_default();
    for set in 0..4 {
        let [j, w] = [format!("JOINTS_{set}"), format!("WEIGHTS_{set}")].map(|k| &primitive["attributes"][k]);
        if j.is_null() || w.is_null() {
            break;
        }
        let (j, w) = (model.array(j)?, model.array(w)?);
        for (v, share) in share.iter_mut().enumerate() {
            for c in 0..j.width.min(w.width) {
                let weight = w.get(v, c);
                share.1 += weight;
                if names.get(j.get(v, c) as usize).is_some_and(|n| joints.contains(n)) {
                    share.0 += weight;
                }
            }
        }
    }
    Ok(share.into_iter().map(|(detail, all)| detail > all / 2.).collect())
}

/// `metres` converts the skeleton's units. The vertices of a skin may use others, so the first bind matrix supplies the rest.
pub fn simplify(model: &mut Model, tree: &Tree, limits: &Reduction, metres: f64) -> Result<Change> {
    let joints = detail_joints(model, tree);
    let rest = tree.rest(&model.doc);
    let mut change = Change { regions: joints.is_some(), ..Change::default() };
    let mut users: BTreeMap<usize, (Option<Value>, f64)> = BTreeMap::new();
    for &i in &tree.order {
        let node = &model.doc["nodes"][i];
        let Some(mesh) = index(&node["mesh"]) else { continue };
        let skin = index(&node["skin"]).map(|s| model.doc["skins"][s].clone());
        let mut place = rest[i];
        if let Some(skin) = &skin
            && let (Some(joint), Ok(a)) = (list(skin, "joints").first().and_then(index), model.array(&skin["inverseBindMatrices"]))
        {
            place = rest[joint] * glam::DMat4::from_cols_array(&std::array::from_fn(|c| a.get(0, c)));
        }
        users.entry(mesh).or_insert((skin, place.determinant().abs().cbrt() * metres));
    }
    for (mesh, (skin, unit)) in users {
        for p in 0..list(&model.doc["meshes"][mesh], "primitives").len() {
            let primitive = model.doc["meshes"][mesh]["primitives"][p].clone();
            if primitive["mode"].as_u64().unwrap_or(4) != 4 {
                continue;
            }
            let positions = model.array(&primitive["attributes"]["POSITION"])?;
            let (count, points) = (positions.len(), positions.to_floats());
            let indices = if primitive["indices"].is_null() { (0..count as u32).collect() } else { model.array(&primitive["indices"])?.indices() };
            let detail = detail_vertices(model, &primitive, skin.as_ref(), joints.as_ref(), count)?;
            let (fine, coarse): (Vec<_>, Vec<_>) = indices.as_chunks::<3>().0.iter().partition(|t| t.iter().all(|v| detail[*v as usize]));
            // Both regions touch at these vertices, so neither may move them. The other copies on a seam count as well.
            let key = |v: u32| points[v as usize * 3..][..3].iter().map(|x: &f32| x.to_bits()).collect::<Vec<_>>();
            let of = |set: &[&[u32; 3]]| set.iter().flat_map(|t| t.iter().map(|v| key(*v))).collect::<BTreeSet<_>>();
            let (a, b) = (of(&fine), of(&coarse));
            let locks: Vec<_> = (0..count as u32).map(|v| a.contains(&key(v)) && b.contains(&key(v))).collect();
            let shape = shape(model, &primitive, count)?;
            let mut kept: Vec<u32> = Vec::new();
            for (triangles, share, total) in [(coarse, limits.body, &mut change.body), (fine, limits.detail, &mut change.detail)] {
                let source: Vec<u32> = triangles.into_iter().flatten().copied().collect();
                let target = (source.len() as f64 / 3. * share).round() as usize;
                let (made, error) =
                    if share >= 1. || source.is_empty() { (source.clone(), 0.) } else { reduce(&source, &points, &shape, &locks, target, limits.error / unit) };
                *total = (total.0 + source.len() / 3, total.1 + made.len() / 3, total.2 + target);
                change.error = change.error.max(error * unit);
                kept.extend(made);
            }
            if kept.len() == indices.len() {
                continue;
            }
            if kept.is_empty() {
                return Err("a mesh part would vanish. Use a gentler profile".into());
            }
            rebuild(model, mesh, p, &primitive, &kept);
        }
    }
    for total in [&mut change.body, &mut change.detail] {
        total.2 = (total.2 as f64 * SLACK).ceil() as usize;
    }
    Ok(change)
}

/// Normals and texture coordinates, five numbers per vertex.
/// shortcut: morph targets do not steer the reduction, add their offsets here if faces deform badly.
fn shape(model: &Model, primitive: &Value, count: usize) -> Result<Vec<f32>> {
    let mut out = vec![0.; count * 5];
    for (name, start, width) in [("NORMAL", 0, 3), ("TEXCOORD_0", 3, 2)] {
        if primitive["attributes"][name].is_null() {
            continue;
        }
        let a = model.array(&primitive["attributes"][name])?;
        for v in 0..count {
            for c in 0..width.min(a.width) {
                out[v * 5 + start + c] = a.get(v, c) as f32;
            }
        }
    }
    Ok(out)
}

fn reduce(source: &[u32], points: &[f32], shape: &[f32], locks: &[bool], target: usize, limit: f64) -> (Vec<u32>, f64) {
    let bytes: Vec<u8> = points.iter().flat_map(|v| v.to_ne_bytes()).collect();
    let Ok(vertices) = VertexDataAdapter::new(&bytes, 12, 0) else { return (source.to_vec(), 0.) };
    let options = SimplifyOptions::LockBorder | SimplifyOptions::ErrorAbsolute | SimplifyOptions::Sparse;
    let mut error = 0.;
    let weights = [0.01, 0.01, 0.01, 0.02, 0.02];
    let made = simplify_with_attributes_and_locks(source, &vertices, shape, &weights, 20, locks, target * 3, limit as f32, options, Some(&mut error));
    (made, error.into())
}

/// Give a primitive its own copy of the vertices it still uses.
fn rebuild(model: &mut Model, mesh: usize, p: usize, primitive: &Value, kept: &[u32]) {
    let used: Vec<u32> = kept.iter().copied().collect::<BTreeSet<_>>().into_iter().collect();
    let place: BTreeMap<_, _> = used.iter().enumerate().map(|(new, old)| (*old, new as u32)).collect();
    let indices: Vec<u32> = kept.iter().map(|v| place[v]).collect();
    let data = if used.len() <= 65535 { Data::U16(indices.iter().map(|i| *i as u16).collect()) } else { Data::U32(indices) };
    let mut out = primitive.clone();
    out["indices"] = json!(model.push("SCALAR", Array { data, width: 1, normalized: false }));
    let mut copied = BTreeMap::new();
    let mut copy = |slot: &mut Value| {
        let Some(old) = index(slot) else { return };
        let new = *copied.entry(old).or_insert_with(|| {
            let array = model.arrays[old].select(&used);
            let kind = model.doc["accessors"][old]["type"].as_str().unwrap_or("VEC3").to_owned();
            model.push(&kind, array)
        });
        *slot = json!(new);
    };
    out["attributes"].as_object_mut().into_iter().flat_map(|a| a.values_mut()).for_each(&mut copy);
    let targets = out.get_mut("targets").and_then(Value::as_array_mut);
    targets.into_iter().flatten().filter_map(Value::as_object_mut).flat_map(|t| t.values_mut()).for_each(&mut copy);
    model.doc["meshes"][mesh]["primitives"][p] = out;
}
