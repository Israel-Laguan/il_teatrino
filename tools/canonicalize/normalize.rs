//! Bake orientation, units and node scale into the vertices, so that every joint ends up rigid and in metres.
use super::detect::Rig;
use crate::Result;
use crate::array::Array;
use crate::document::{Model, index, list, remove};
use crate::scene::{Tree, difference, uniform_scale};
use glam::{DMat3, DMat4, DVec3, DVec4};
use il_teatrino_core::CanonicalBone as Bone;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// How far a joint may be from its bind pose, in metres.
const BIND_TOLERANCE: f64 = 1e-4;

pub struct Space {
    /// From the source's world to metres, Y up and facing +Z.
    pub world: DMat4,
    pub scale: f64,
    pub up: &'static str,
    pub facing: &'static str,
}

fn axis(v: DVec3) -> Option<(DVec3, &'static str)> {
    let axes = [(DVec3::X, "+X"), (DVec3::NEG_X, "-X"), (DVec3::Y, "+Y"), (DVec3::NEG_Y, "-Y"), (DVec3::Z, "+Z"), (DVec3::NEG_Z, "-Z")];
    // Within 25 degrees. A standing rest pose leans much less.
    axes.into_iter().find(|(a, _)| v.normalize_or_zero().dot(*a) > 0.9)
}

/// Find the axes and the unit from the skeleton itself, because files often declare them wrongly.
pub fn measure(rest: &[DMat4], rig: &Rig) -> Result<Space> {
    let at = |b: Bone| rest[rig.bones[&b]].w_axis.truncate();
    let across = at(Bone::LeftUpperArm) - at(Bone::RightUpperArm);
    let legs = at(Bone::LeftThigh) - at(Bone::RightThigh);
    if across.dot(legs) <= 0. {
        return Err("the arms and legs disagree about which side is left. Check the left and right joints".into());
    }
    let feet = (at(Bone::LeftFoot) + at(Bone::RightFoot)) / 2.;
    let (up, left) = (axis(at(Bone::Head) - feet), axis(across));
    let (Some((up, up_name)), Some((left, _))) = (up, left) else {
        return Err("the rest pose does not stand straight along the file's axes. Export the model standing in a T or A pose".into());
    };
    let forward = left.cross(up);
    let (_, facing) = axis(forward).ok_or("the skeleton is flat")?;
    let height = (at(Bone::Head) - feet).dot(up);
    let scale = [1., 0.01, 0.001].into_iter().find(|s| (0.4..=2.6).contains(&(height * s)));
    let scale = scale.ok_or_else(|| format!("the head is {height:.3} units above the feet, which fits neither metres, centimetres nor millimetres"))?;
    // The rows send left, up and forward to X, Y and Z.
    let turn = DMat3::from_cols(left, up, forward).transpose();
    Ok(Space { world: DMat4::from_mat3(turn * scale), scale, up: up_name, facing })
}

/// Per node, the constant that turns the source's world transform into the new one: `new = world * source * frame`.
pub struct Frames(pub Vec<DMat4>);

impl Frames {
    pub fn apply(&self, space: &Space, worlds: &[DMat4]) -> Vec<DMat4> {
        worlds.iter().zip(&self.0).map(|(w, frame)| space.world * *w * *frame).collect()
    }
}

fn name(model: &Model, node: usize) -> String {
    model.doc["nodes"][node]["name"].as_str().map_or_else(|| format!("#{node}"), str::to_owned)
}

/// Make joints rigid, and put the actor's root and its skinned meshes at the origin.
fn frames(model: &Model, tree: &Tree, rest: &[DMat4], rig: &Rig, space: &Space) -> Result<Frames> {
    let nodes = list(&model.doc, "nodes");
    let mut rigid: BTreeSet<usize> = list(&model.doc, "skins").iter().flat_map(|s| list(s, "joints")).filter_map(index).collect();
    rigid.extend(rig.bones.values());
    rigid.extend(rigid.clone().into_iter().flat_map(|j| tree.ancestors(j).collect::<Vec<_>>()));
    let above: BTreeSet<_> = tree.ancestors(rig.bones[&Bone::Pelvis]).collect();
    let mut out = vec![DMat4::IDENTITY; nodes.len()];
    for &i in &tree.order {
        let world = space.world * rest[i];
        let skinned = !nodes[i]["skin"].is_null();
        if !nodes[i]["mesh"].is_null() && !skinned && above.contains(&i) {
            return Err(format!("{} holds a mesh and is above the pelvis. Move the mesh out of the skeleton", name(model, i)));
        }
        if above.contains(&i) || skinned {
            out[i] = world.inverse();
        } else if rigid.contains(&i) && nodes[i]["mesh"].is_null() {
            let scale = uniform_scale(&world).ok_or_else(|| format!("{} is mirrored or scaled unevenly. Apply its scale before exporting", name(model, i)))?;
            out[i] = DMat4::from_scale(DVec3::splat(1. / scale));
        }
        if !out[i].is_finite() {
            return Err(format!("{} has no size", name(model, i)));
        }
    }
    Ok(Frames(out))
}

/// Move the vertices of every skin to its bind pose in the new space and give each joint a matching inverse bind matrix.
pub fn bake(model: &mut Model, tree: &Tree, rest: &[DMat4], rig: &Rig, space: &Space) -> Result<(Frames, Vec<DMat4>)> {
    for (s, skin) in list(&model.doc, "skins").iter().enumerate() {
        let joints = list(skin, "joints");
        if joints.is_empty() || !joints.iter().all(|j| index(j).is_some_and(|j| tree.order.contains(&j))) {
            return Err(format!("skin {s} uses joints outside the scene"));
        }
    }
    let frames = frames(model, tree, rest, rig, space)?;
    let worlds = frames.apply(space, rest);
    let mut moved = Vec::new();
    for s in 0..list(&model.doc, "skins").len() {
        let skin = &model.doc["skins"][s];
        let joints: Vec<_> = list(skin, "joints").iter().filter_map(index).collect();
        let inverse: Vec<DMat4> = if skin["inverseBindMatrices"].is_null() {
            vec![DMat4::IDENTITY; joints.len()]
        } else {
            let a = model.array(&skin["inverseBindMatrices"])?;
            if a.width != 16 || a.len() < joints.len() {
                return Err(format!("skin {s} has too few inverse bind matrices"));
            }
            (0..joints.len()).map(|e| DMat4::from_cols_array(&std::array::from_fn(|c| a.get(e, c)))).collect()
        };
        // In the bind pose every joint moves the vertices by the same matrix.
        let binds: Vec<_> = joints.iter().zip(&inverse).map(|(j, ibm)| space.world * rest[*j] * *ibm).collect();
        let bind = binds[0];
        if uniform_scale(&bind).is_none() {
            return Err(format!("skin {s} is mirrored or scaled unevenly. Apply the scale before exporting"));
        }
        let undo = bind.inverse();
        let posed: Vec<_> =
            joints.iter().zip(&binds).filter(|(_, b)| difference(&(**b * undo), &DMat4::IDENTITY) > BIND_TOLERANCE).map(|(j, _)| name(model, *j)).collect();
        if !posed.is_empty() {
            return Err(format!("the rest pose differs from the bind pose at {}. Export the model in its bind pose", posed.join(", ")));
        }
        moved.push(bind);
        let values = joints.iter().flat_map(|j| worlds[*j].inverse().to_cols_array().map(|v| v as f32)).collect();
        let accessor = model.push("MAT4", Array::floats(16, values));
        model.doc["skins"][s]["inverseBindMatrices"] = json!(accessor);
        remove(&mut model.doc["skins"][s], "skeleton");
    }
    vertices(model, &moved)?;
    Ok((frames, worlds))
}

fn vertices(model: &mut Model, binds: &[DMat4]) -> Result<()> {
    let mut done: BTreeMap<usize, DMat4> = BTreeMap::new();
    let mut meshes: BTreeMap<usize, DMat4> = BTreeMap::new();
    // Other scenes may use the same meshes, so this looks at every node.
    let nodes = list(&model.doc, "nodes");
    for node in nodes {
        let (Some(mesh), Some(skin)) = (index(&node["mesh"]), index(&node["skin"])) else { continue };
        let bind = *binds.get(skin).ok_or("a node names a missing skin")?;
        if meshes.insert(mesh, bind).is_some_and(|old| difference(&old, &bind) > BIND_TOLERANCE) {
            return Err("two skins place the same mesh differently. Export a separate mesh for each".into());
        }
    }
    // Meshes without a skin move with their node instead, so their vertices have to stay.
    let plain = nodes.iter().filter(|n| n["skin"].is_null()).filter_map(|n| index(&n["mesh"]));
    let primitives = plain.flat_map(|m| list(&model.doc["meshes"][m], "primitives"));
    let sets = primitives.flat_map(|p| std::iter::once(&p["attributes"]).chain(list(p, "targets"))).filter_map(Value::as_object);
    let plain: BTreeSet<_> = sets.flat_map(|s| s.values()).filter_map(index).collect();
    for (mesh, bind) in meshes {
        // Leave vertices that are already in place bit for bit as they were.
        let still = difference(&bind, &DMat4::IDENTITY) < 1e-6;
        let turn = DMat3::from_mat4(bind) / DMat3::from_mat4(bind).determinant().cbrt();
        let primitives = list(&model.doc["meshes"][mesh], "primitives").to_vec();
        for (set, morph) in primitives.iter().flat_map(|p| std::iter::once((&p["attributes"], false)).chain(list(p, "targets").iter().map(|t| (t, true)))) {
            for name in ["POSITION", "NORMAL", "TANGENT"] {
                let Some(a) = index(&set[name]) else { continue };
                if let Some(old) = done.insert(a, bind) {
                    if difference(&old, &bind) > BIND_TOLERANCE {
                        return Err("two skins place the same vertices differently. Export a separate mesh for each".into());
                    }
                    continue;
                }
                if still {
                    continue;
                }
                if plain.contains(&a) {
                    return Err("a mesh with a skin shares its vertices with one without. Export a separate mesh for each".into());
                }
                let array = model.arrays.get_mut(a).filter(|a| a.width >= 3).ok_or("a mesh names a missing accessor")?;
                let mut values = array.to_floats();
                for v in values.chunks_exact_mut(array.width) {
                    let p = DVec3::new(v[0].into(), v[1].into(), v[2].into());
                    let p = match name {
                        "POSITION" => (bind * DVec4::from((p, f64::from(!morph)))).truncate(),
                        _ => turn * p,
                    };
                    v[..3].copy_from_slice(&p.as_vec3().to_array());
                }
                *array = Array::floats(array.width, values);
            }
        }
    }
    Ok(())
}

/// Lowest and highest point of the skinned meshes in the scene, after baking.
pub fn extent(model: &Model, tree: &Tree) -> (f64, f64) {
    let mut out = (f64::INFINITY, f64::NEG_INFINITY);
    for node in tree.order.iter().map(|&i| &model.doc["nodes"][i]).filter(|n| !n["skin"].is_null()) {
        let Some(mesh) = index(&node["mesh"]) else { continue };
        for a in list(&model.doc["meshes"][mesh], "primitives").iter().filter_map(|p| model.array(&p["attributes"]["POSITION"]).ok()) {
            let (min, max) = a.bounds();
            out = (out.0.min(min[1]), out.1.max(max[1]));
        }
    }
    out
}
