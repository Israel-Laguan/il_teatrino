//! Put the 17 controls above the native joints. Controls rest without rotation in a T pose at the joints' own proportions.
use super::detect::{Rig, SEGMENTS};
use crate::Result;
use crate::document::{Model, index, list, list_mut, remove};
use crate::scene::{Tree, difference, local, set_local, uniform_scale};
use glam::{DMat3, DMat4, DQuat, DVec3};
use il_teatrino_core::CanonicalBone as Bone;
use il_teatrino_model::rig::DIGITS;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub struct Controls {
    /// The scene root of the actor.
    pub root: usize,
    /// Each added node with the native joint that rides on it.
    pub drivers: Vec<(usize, usize)>,
    /// Joint names per finger, as `rig.fingers` wants them.
    pub fingers: BTreeMap<String, [String; 3]>,
}

/// The next joint and the direction the T pose gives it.
fn aim(bone: Bone) -> Option<(Bone, DVec3)> {
    Some(match bone {
        Bone::LeftUpperArm => (Bone::LeftForearm, DVec3::X),
        Bone::LeftForearm => (Bone::LeftHand, DVec3::X),
        Bone::RightUpperArm => (Bone::RightForearm, DVec3::NEG_X),
        Bone::RightForearm => (Bone::RightHand, DVec3::NEG_X),
        Bone::LeftThigh => (Bone::LeftShin, DVec3::NEG_Y),
        Bone::LeftShin => (Bone::LeftFoot, DVec3::NEG_Y),
        Bone::RightThigh => (Bone::RightShin, DVec3::NEG_Y),
        Bone::RightShin => (Bone::RightFoot, DVec3::NEG_Y),
        _ => return None,
    })
}

fn node_name(doc: &Value, i: usize) -> &str {
    doc["nodes"][i]["name"].as_str().unwrap_or("")
}

/// Append a node under `parent`. A native node that already has the name gives it up.
fn add_node(doc: &mut Value, parent: usize, name: &str, transform: &DMat4) -> usize {
    let taken: Vec<_> = (0..list(doc, "nodes").len()).filter(|&i| node_name(doc, i) == name).collect();
    for i in taken {
        let free = (0..).map(|n| if n == 0 { format!("{name}_source") } else { format!("{name}_source{n}") });
        let free = free.into_iter().find(|f| !list(doc, "nodes").iter().any(|n| n["name"] == f.as_str())).unwrap();
        doc["nodes"][i]["name"] = json!(free);
    }
    let mut node = json!({"name": name});
    set_local(&mut node, transform);
    list_mut(doc, "nodes").push(node);
    let i = list(doc, "nodes").len() - 1;
    list_mut(&mut doc["nodes"][parent], "children").push(json!(i));
    i
}

fn detach(doc: &mut Value, child: usize) {
    let without = |v: &mut Value, key: &str| {
        if v[key].is_array() {
            list_mut(v, key).retain(|c| index(c) != Some(child));
            if list(v, key).is_empty() {
                remove(v, key);
            }
        }
    };
    doc["nodes"].as_array_mut().into_iter().flatten().filter(|n| n.get("children").is_some()).for_each(|n| without(n, "children"));
    if list(&doc["scenes"][0], "nodes").contains(&json!(child)) {
        without(&mut doc["scenes"][0], "nodes");
    }
}

fn attach(doc: &mut Value, child: usize, parent: usize, transform: &DMat4) {
    detach(doc, child);
    set_local(&mut doc["nodes"][child], transform);
    list_mut(&mut doc["nodes"][parent], "children").push(json!(child));
}

/// Unmapped joints that hang from another mapped joint than their control does, such as a clavicle below the neck.
fn strays(tree: &Tree, rig: &Rig) -> Vec<(usize, Bone)> {
    let mapped: BTreeMap<_, _> = rig.bones.iter().filter(|(b, _)| b.is_core()).map(|(b, n)| (*n, *b)).collect();
    let mut out = Vec::new();
    for bone in Bone::CORE_BONES {
        let Some(parent) = bone.parent() else { continue };
        let mut top = None;
        let above = tree.ancestors(rig.bones[&bone]).find(|a| {
            let stop = mapped.contains_key(a);
            if !stop {
                top = Some(*a);
            }
            stop
        });
        if let Some(top) = top
            && above.is_some_and(|a| mapped[&a] != parent)
            && !out.contains(&(top, parent))
        {
            out.push((top, parent));
        }
    }
    out
}

/// `worlds` are the rigid world transforms after normalization.
pub fn add(model: &mut Model, tree: &Tree, worlds: &[DMat4], rig: &Rig) -> Result<Controls> {
    let doc = &mut model.doc;
    let at = |i: usize| worlds[i].w_axis.truncate();
    let joint = |b: Bone| rig.bones[&b];
    // Normalization changed the frames, so every local transform follows from the new world transforms.
    for &i in &tree.order {
        let new = tree.parents[i].map_or(worlds[i], |p| worlds[p].inverse() * worlds[i]);
        if difference(&local(&doc["nodes"][i]), &new) > 1e-9 {
            set_local(&mut doc["nodes"][i], &new);
        }
    }

    let mut corrections: BTreeMap<Bone, DQuat> = BTreeMap::new();
    let mut nodes: BTreeMap<Bone, usize> = BTreeMap::new();
    let strays = strays(tree, rig);
    let parent = tree.parents[joint(Bone::Pelvis)];
    let root = tree.ancestors(joint(Bone::Pelvis)).last();
    let holder = parent.unwrap_or_else(|| {
        list_mut(doc, "nodes").push(json!({"name": "actor"}));
        list(doc, "nodes").len() - 1
    });
    if parent.is_none() {
        list_mut(&mut doc["scenes"][0], "nodes").push(json!(holder));
    }
    for bone in Bone::CORE_BONES {
        let pivot = at(joint(bone));
        let offset = bone.parent().map_or(pivot, |p| corrections[&p] * (pivot - at(joint(p))));
        let correction = match aim(bone) {
            Some((tip, axis)) => {
                let segment = at(joint(tip)) - pivot;
                if segment.length() < 0.01 {
                    return Err(format!("{} and {} are in the same place", bone.crosswalk_name(), tip.crosswalk_name()));
                }
                DQuat::from_rotation_arc(segment.normalize(), axis)
            }
            None if matches!(bone, Bone::LeftHand | Bone::RightHand) => corrections[&bone.parent().unwrap()],
            None => DQuat::IDENTITY,
        };
        corrections.insert(bone, correction);
        let above = bone.parent().map_or(holder, |p| nodes[&p]);
        nodes.insert(bone, add_node(doc, above, bone.crosswalk_name(), &DMat4::from_translation(offset)));
    }
    let mapped = Bone::CORE_BONES.map(|b| (joint(b), b));
    for (native, bone) in mapped.into_iter().chain(strays) {
        let mut under = worlds[native];
        under.w_axis -= at(joint(bone)).extend(0.);
        attach(doc, native, nodes[&bone], &(DMat4::from_quat(corrections[&bone]) * under));
    }
    let mut drivers: Vec<_> = Bone::CORE_BONES.iter().map(|b| (nodes[b], joint(*b))).collect();
    let fingers = fingers(doc, rig, &mut drivers)?;
    Ok(Controls { root: root.unwrap_or(holder), drivers, fingers })
}

/// Use native finger joints where they already bend around local Z with X along the bone. Put an aligned control above the others.
fn fingers(doc: &mut Value, rig: &Rig, drivers: &mut Vec<(usize, usize)>) -> Result<BTreeMap<String, [String; 3]>> {
    let mut out = BTreeMap::new();
    for (side, hand) in [("L", Bone::LeftHand), ("R", Bone::RightHand)] {
        let tree = Tree::new(doc)?;
        let worlds = tree.rest(doc);
        let at = |i: usize| worlds[i].w_axis.truncate();
        let chain = |digit: &str| -> Option<[usize; 3]> {
            let nodes = SEGMENTS.map(|s| rig.bones.get(&Bone::from_str_any(&format!("{digit}_{s}.{side}"))?).copied());
            let [a, b, c] = [nodes[0]?, nodes[1]?, nodes[2]?];
            (tree.parents[b] == Some(a) && tree.parents[c] == Some(b)).then_some([a, b, c])
        };
        let palm: Vec<_> = DIGITS[1..].iter().filter_map(|d| chain(d)).map(|c| at(c[0])).collect();
        // From the index finger to the little finger, and out of the palm. The T pose has the palms down.
        let (mut across, mut down) = (DVec3::NEG_Z, DVec3::NEG_Y);
        if let [first, .., last] = palm.as_slice() {
            across = (last - first).normalize_or(across);
            let along = (first + last) / 2. - at(rig.bones[&hand]);
            down = across.cross(along).normalize_or(down) * if side == "L" { 1. } else { -1. };
        }
        for digit in DIGITS {
            let Some(joints) = chain(digit) else { continue };
            // The thumb sweeps across the palm.
            let curl = if digit == "thumb" { across } else { down };
            let tip = list(&doc["nodes"][joints[2]], "children").iter().filter_map(index).map(at).find(|p| p.distance(at(joints[2])) > 1e-4);
            let steps = [at(joints[1]) - at(joints[0]), at(joints[2]) - at(joints[1]), tip.unwrap_or(at(joints[2]) * 2. - at(joints[1])) - at(joints[2])];
            let frames = steps.map(|step| {
                let x = step.try_normalize()?;
                let z = x.cross(curl).try_normalize().filter(|_| x.cross(curl).length() > 0.2)?;
                Some(DMat3::from_cols(x, z.cross(x), z))
            });
            let [Some(a), Some(b), Some(c)] = frames else { continue };
            let frames = [a, b, c];
            let names = joints.map(|j| node_name(doc, j).to_owned());
            let usable = names.iter().all(|n| {
                !n.is_empty() && n.trim() == n && !n.contains([';', '=']) && list(doc, "nodes").iter().filter(|o| o["name"] == n.as_str()).count() == 1
            });
            let aligned = joints.iter().zip(&frames).all(|(j, f)| {
                let m = DMat3::from_mat4(worlds[*j]);
                uniform_scale(&worlds[*j]).is_some_and(|s| (s - 1.).abs() < 1e-3) && m.x_axis.dot(f.x_axis) > 0.9 && m.z_axis.dot(f.z_axis) > 0.7
            });
            if usable && aligned {
                out.insert(format!("{digit}.{side}"), names);
                continue;
            }
            let mut above = tree.parents[joints[0]].ok_or("a finger is not below a hand")?;
            let mut above_world = worlds[above];
            let mut added = Vec::new();
            for ((j, f), segment) in joints.into_iter().zip(frames).zip(SEGMENTS) {
                let world = DMat4::from_mat3_translation(f, at(j));
                let name = format!("{digit}_{segment}.{side}");
                above = add_node(doc, above, &name, &(above_world.inverse() * world));
                attach(doc, j, above, &(world.inverse() * worlds[j]));
                above_world = world;
                drivers.push((above, j));
                added.push(name);
            }
            out.insert(format!("{digit}.{side}"), added.try_into().unwrap());
        }
    }
    Ok(out)
}
