//! Reduce triangles, mostly on the body. Every vertex that stays keeps its skin weights, morph targets and texture coordinates.
use super::Reduction;
use crate::Result;
use crate::array::{Array, Data};
use crate::canonicalize::detect;
use crate::document::{Model, index, list};
use crate::scene::Tree;
use glam::{DMat3, DMat4};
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

/// How one node uses a mesh.
struct User {
    /// Joints of its skin, if it has one.
    joints: Option<Vec<usize>>,
    /// Without a skin, whether it hangs from the head or a hand.
    attached: bool,
}

/// The most that a transform stretches a distance, or slightly more when it shears.
fn stretch(m: &DMat4) -> f64 {
    let m = DMat3::from_mat4(*m);
    let square = m.transpose() * m;
    [square.x_axis, square.y_axis, square.z_axis].map(|c| c.abs().element_sum()).into_iter().fold(0., f64::max).sqrt()
}

/// For each vertex, whether it mostly follows the head or a hand.
fn detail_vertices(model: &Model, primitive: &Value, user: &User, joints: Option<&BTreeSet<usize>>, count: usize) -> Result<Vec<bool>> {
    let Some(joints) = joints else { return Ok(vec![true; count]) };
    let Some(names) = &user.joints else { return Ok(vec![user.attached; count]) };
    let mut share = vec![(0f64, 0f64); count];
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

/// `metres` converts the skeleton's units. The vertices of a skin may use others, so the bind matrices supply the rest.
pub fn simplify(model: &mut Model, tree: &Tree, limits: &Reduction, metres: f64) -> Result<Change> {
    let joints = detail_joints(model, tree);
    let rest = tree.rest(&model.doc);
    let mut change = Change { regions: joints.is_some(), ..Change::default() };
    // The strictest user decides about a shared mesh: the largest one for the error, and any head or hand for the detail.
    let mut meshes: BTreeMap<usize, (Vec<User>, f64)> = BTreeMap::new();
    for &i in &tree.order {
        let node = &model.doc["nodes"][i];
        let Some(mesh) = index(&node["mesh"]) else { continue };
        let skin = index(&node["skin"]).map(|s| &model.doc["skins"][s]);
        let bones = skin.map(|s| list(s, "joints").iter().filter_map(index).collect::<Vec<_>>());
        let mut size = stretch(&rest[i]);
        if let (Some(skin), Some(bones)) = (skin, &bones) {
            let binds = model.array(&skin["inverseBindMatrices"]).ok().filter(|a| a.width == 16 && a.len() >= bones.len());
            let bind = |n: usize| binds.map_or(DMat4::IDENTITY, |a| DMat4::from_cols_array(&std::array::from_fn(|c| a.get(n, c))));
            size = bones.iter().enumerate().filter(|(_, j)| **j < rest.len()).map(|(n, j)| stretch(&(rest[*j] * bind(n)))).fold(0., f64::max);
        }
        let attached = joints.as_ref().is_some_and(|j| j.contains(&i));
        let (users, unit) = meshes.entry(mesh).or_default();
        users.push(User { joints: bones, attached });
        *unit = unit.max(size * metres);
    }
    for (mesh, (users, unit)) in meshes {
        for p in 0..list(&model.doc["meshes"][mesh], "primitives").len() {
            let primitive = model.doc["meshes"][mesh]["primitives"][p].clone();
            if primitive["mode"].as_u64().unwrap_or(4) != 4 {
                continue;
            }
            let positions = model.array(&primitive["attributes"]["POSITION"])?;
            let (count, points) = (positions.len(), positions.to_floats());
            let indices = if primitive["indices"].is_null() { (0..count as u32).collect() } else { model.array(&primitive["indices"])?.indices() };
            let mut detail = vec![false; count];
            for user in &users {
                let more = detail_vertices(model, &primitive, user, joints.as_ref(), count)?;
                detail.iter_mut().zip(more).for_each(|(all, one)| *all |= one);
            }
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

/// Numbers per vertex that steer the reduction: a normal, a texture coordinate and the mixed morph offsets.
const SHAPE: usize = 5 + MIXED;
/// The library accepts 32 numbers, fewer than the offsets of a face. Adding them up with fixed random signs keeps the distance
/// between the offsets of two vertices close to what it was over all targets together.
const MIXED: usize = 24;

fn sign(column: usize, k: usize) -> f64 {
    let mut x = ((column * MIXED + k) as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    if (x ^ (x >> 27)) >> 63 == 0 { 1. } else { -1. }
}

fn shape(model: &Model, primitive: &Value, count: usize) -> Result<Vec<f32>> {
    let mut out = vec![0.; count * SHAPE];
    for (name, start, width) in [("NORMAL", 0, 3), ("TEXCOORD_0", 3, 2)] {
        if primitive["attributes"][name].is_null() {
            continue;
        }
        let a = model.array(&primitive["attributes"][name])?;
        for v in 0..count {
            for c in 0..width.min(a.width) {
                out[v * SHAPE + start + c] = a.get(v, c) as f32;
            }
        }
    }
    let targets = list(primitive, "targets");
    for (t, target) in targets.iter().enumerate().filter(|(_, t)| !t["POSITION"].is_null()) {
        let a = model.array(&target["POSITION"])?;
        for v in 0..count {
            for c in 0..3 {
                let (column, offset) = (t * 3 + c, a.get(v, c));
                if offset == 0. {
                    continue;
                }
                let mixed = &mut out[v * SHAPE + 5..][..MIXED];
                if targets.len() * 3 <= MIXED {
                    mixed[column] = offset as f32;
                } else {
                    mixed.iter_mut().enumerate().for_each(|(k, m)| *m += (offset * sign(column, k) / (MIXED as f64).sqrt()) as f32);
                }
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
    // The library measures positions as shares of the largest side, and the offsets have to count like positions.
    let side = |c: usize| {
        let values = source.iter().map(|v| points[*v as usize * 3 + c]);
        values.clone().fold(f32::NEG_INFINITY, f32::max) - values.fold(f32::INFINITY, f32::min)
    };
    let mut weights = [1. / side(0).max(side(1)).max(side(2)).max(f32::MIN_POSITIVE); SHAPE];
    weights[..5].copy_from_slice(&[0.01, 0.01, 0.01, 0.02, 0.02]);
    let stride = SHAPE * size_of::<f32>();
    let made = simplify_with_attributes_and_locks(source, &vertices, shape, &weights, stride, locks, target * 3, limit as f32, options, Some(&mut error));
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
