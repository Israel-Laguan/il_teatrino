//! Recognize which node plays which canonical joint, from the names of known rigs.
use crate::Result;
use crate::document::{index, list};
use crate::scene::Tree;
use il_teatrino_core::CanonicalBone;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub struct Rig {
    pub convention: &'static str,
    /// The 17 controls, and any eyes and fingers that were found.
    pub bones: BTreeMap<CanonicalBone, usize>,
}

const FINGERS: [&str; 5] = ["thumb", "index", "middle", "ring", "little"];
pub const SEGMENTS: [&str; 3] = ["proximal", "intermediate", "distal"];

/// A joint and how well the name fits. The best fit wins, equal ones are ambiguous.
type Guess = Option<(CanonicalBone, u8)>;

fn sided(part: &str, side: &str) -> Guess {
    CanonicalBone::from_str_any(&format!("{part}.{side}")).map(|b| (b, 1))
}

fn finger(digit: usize, segment: usize, side: &str) -> Guess {
    sided(&format!("{}_{}", FINGERS.get(digit)?, SEGMENTS.get(segment)?), side)
}

/// Canonical and VRM 1.0 names. The upper chest carries the arms, so it is the canonical chest.
fn vrm(name: &str) -> Guess {
    CanonicalBone::from_str_any(name).map(|b| (b, 1 + u8::from(name == "upperChest")))
}

/// 3ds Max Biped, such as `Bip01 L UpperArm` or `Bip001_L_UpperArm`.
fn biped(name: &str) -> Guess {
    let rest = name.strip_prefix("Bip")?.trim_start_matches(|c: char| c.is_ascii_digit()).strip_prefix([' ', '_'])?.replace('_', " ");
    let bone = match rest.as_str() {
        "Pelvis" => CanonicalBone::Pelvis,
        "Spine1" => CanonicalBone::Spine,
        "Spine2" => CanonicalBone::Chest,
        "Neck" => CanonicalBone::Neck,
        "Head" => CanonicalBone::Head,
        "LEye" => CanonicalBone::LeftEye,
        "REye" => CanonicalBone::RightEye,
        _ => {
            let (side, part) = rest.split_once(' ').filter(|(side, _)| matches!(*side, "L" | "R"))?;
            let part = match part {
                "UpperArm" => "upper_arm",
                "Forearm" => "forearm",
                "Hand" => "hand",
                "Thigh" => "thigh",
                "Calf" => "shin",
                "Foot" => "foot",
                _ => {
                    let mut digits = part.strip_prefix("Finger")?.chars().map(|c| c.to_digit(10));
                    let (digit, segment) = (digits.next()??, digits.next().unwrap_or(Some(0))?);
                    return finger(digit as usize, segment as usize, side).filter(|_| digits.next().is_none());
                }
            };
            return sided(part, side);
        }
    };
    Some((bone, 1))
}

/// Mixamo names, with or without the `mixamorig:` prefix.
fn mixamo(name: &str) -> Guess {
    let name = name.rsplit(':').next()?;
    let name = name.strip_prefix("mixamorig").map_or(name, |n| n.trim_start_matches(|c: char| c.is_ascii_digit() || c == '_'));
    let bone = match name {
        "Hips" => CanonicalBone::Pelvis,
        "Spine" => CanonicalBone::Spine,
        "Spine1" => CanonicalBone::Chest,
        "Spine2" => return Some((CanonicalBone::Chest, 2)),
        "Neck" => CanonicalBone::Neck,
        "Head" => CanonicalBone::Head,
        "LeftEye" => CanonicalBone::LeftEye,
        "RightEye" => CanonicalBone::RightEye,
        _ => {
            let (side, part) = name.strip_prefix("Left").map(|p| ("L", p)).or_else(|| Some(("R", name.strip_prefix("Right")?)))?;
            let part = match part {
                "Arm" => "upper_arm",
                "ForeArm" => "forearm",
                "Hand" => "hand",
                "UpLeg" => "thigh",
                "Leg" => "shin",
                "Foot" => "foot",
                _ => {
                    let part = part.strip_prefix("Hand")?;
                    let digit = ["Thumb", "Index", "Middle", "Ring", "Pinky"].iter().position(|d| part.starts_with(d))?;
                    let segment: usize = part.trim_start_matches(|c: char| c.is_ascii_alphabetic()).parse().ok()?;
                    return finger(digit, segment.checked_sub(1)?, side);
                }
            };
            return sided(part, side);
        }
    };
    Some((bone, 1))
}

/// The six characters of the RPG pack by Quaternius. The legs hang on the body and the feet on the root.
fn quaternius(name: &str) -> Guess {
    let bone = match name {
        "Body" => CanonicalBone::Pelvis,
        "Abdomen" => CanonicalBone::Spine,
        "Torso" => CanonicalBone::Chest,
        "Neck" => CanonicalBone::Neck,
        "Head" => CanonicalBone::Head,
        _ => {
            let (part, side) = name.rsplit_once('.').filter(|(_, side)| matches!(*side, "L" | "R"))?;
            let part = match part {
                "UpperArm" => "upper_arm",
                "LowerArm" => "forearm",
                "Fist" => "hand",
                "UpperLeg" => "thigh",
                "LowerLeg" => "shin",
                "Foot" => "foot",
                _ => return None,
            };
            return sided(part, side);
        }
    };
    Some((bone, 1))
}

/// Deform joints of a Blender rig, as the Universal Animation Library by Quaternius names them.
fn deform(name: &str) -> Guess {
    let name = name.strip_prefix("DEF-")?;
    let bone = match name {
        "hips" => CanonicalBone::Pelvis,
        "spine.001" => CanonicalBone::Spine,
        "spine.002" => CanonicalBone::Chest,
        "spine.003" => return Some((CanonicalBone::Chest, 2)),
        "neck" => CanonicalBone::Neck,
        "head" => CanonicalBone::Head,
        _ => {
            let (part, side) = name.rsplit_once('.').filter(|(_, side)| matches!(*side, "L" | "R"))?;
            let Some((digit, segment)) = part.split_once('.') else {
                return sided(part, side).filter(|(b, _)| b.is_core());
            };
            let digit = ["thumb", "f_index", "f_middle", "f_ring", "f_pinky"].iter().position(|d| *d == digit)?;
            let segment: usize = segment.parse().ok()?;
            return finger(digit, segment.checked_sub(1)?, side);
        }
    };
    Some((bone, 1))
}

/// VRM files say which node is which, whatever the names are.
fn vrm_extension(doc: &Value, tree: &Tree) -> Result<BTreeMap<CanonicalBone, Vec<usize>>> {
    let mut out: BTreeMap<_, Vec<_>> = BTreeMap::new();
    let bones = &doc["extensions"]["VRMC_vrm"]["humanoid"]["humanBones"];
    let one = bones.as_object().into_iter().flatten().map(|(name, b)| (name.clone(), index(&b["node"])));
    // VRM 0 calls the first thumb joint proximal, VRM 1.0 calls it metacarpal.
    let zero = list(&doc["extensions"]["VRM"]["humanoid"], "humanBones").iter().map(|b| {
        let name = b["bone"].as_str().unwrap_or("").replace("ThumbProximal", "ThumbMetacarpal").replace("ThumbIntermediate", "ThumbProximal");
        (name, index(&b["node"]))
    });
    let mut best = BTreeMap::new();
    for (name, node) in one.chain(zero) {
        if let (Some((bone, fit)), Some(node)) = (vrm(&name), node)
            && best.get(&bone).is_none_or(|b| *b < fit)
        {
            if !tree.order.contains(&node) {
                return Err(format!("the VRM extension uses node {node} for {}, which is not in the scene", bone.crosswalk_name()));
            }
            best.insert(bone, fit);
            out.insert(bone, vec![node]);
        }
    }
    Ok(out)
}

pub fn label(doc: &Value, tree: &Tree, node: usize) -> String {
    let name = |i: usize| doc["nodes"][i]["name"].as_str().unwrap_or("unnamed").to_owned();
    let parent = tree.parents[node].map_or_else(|| "at the top".into(), |p| format!("under {:?}", name(p)));
    format!("#{node} {:?} {parent}", name(node))
}

/// `NAME` or `#INDEX`.
fn find_node(doc: &Value, tree: &Tree, wanted: &str) -> Result<usize> {
    if let Some(i) = wanted.strip_prefix('#').and_then(|n| n.parse().ok()) {
        return if tree.order.contains(&i) { Ok(i) } else { Err(format!("node {wanted} is not in the scene")) };
    }
    let mut found: Vec<_> = tree.order.iter().copied().filter(|&i| doc["nodes"][i]["name"] == wanted).collect();
    found.sort_unstable();
    match found.as_slice() {
        [node] => Ok(*node),
        [] => Err(format!("no node is called {wanted:?}")),
        _ => Err(format!("several nodes are called {wanted:?}, use the number: {}", labels(doc, tree, &found))),
    }
}

fn labels(doc: &Value, tree: &Tree, nodes: &[usize]) -> String {
    nodes.iter().map(|&n| label(doc, tree, n)).collect::<Vec<_>>().join(", ")
}

pub fn detect(doc: &Value, tree: &Tree, overrides: &[(CanonicalBone, String)]) -> Result<Rig> {
    let joints: BTreeSet<_> = list(doc, "skins").iter().flat_map(|s| list(s, "joints")).filter_map(index).collect();
    if joints.is_empty() {
        return Err("the model has no skin, so there is nothing to pose. Export it with its armature".into());
    }
    let mut conventions = vec![("VRM humanoid", vrm_extension(doc, tree)?)];
    for (name, guess) in [
        ("canonical or VRM names", vrm as fn(&str) -> Guess),
        ("3ds Max Biped", biped),
        ("Mixamo", mixamo),
        ("Quaternius RPG", quaternius),
        ("Blender deform joints", deform),
    ] {
        let mut found: BTreeMap<_, (u8, Vec<usize>)> = BTreeMap::new();
        for &i in &tree.order {
            let node = &doc["nodes"][i];
            let Some((bone, fit)) = node["name"].as_str().filter(|_| node["mesh"].is_null()).and_then(guess) else { continue };
            // A skin joint beats a helper node of the same name.
            let fit = fit * 2 + u8::from(joints.contains(&i));
            let entry = found.entry(bone).or_default();
            if fit > entry.0 {
                *entry = (fit, vec![i]);
            } else if fit == entry.0 {
                entry.1.push(i);
            }
        }
        conventions.push((name, found.into_iter().map(|(bone, (_, nodes))| (bone, nodes)).collect()));
    }
    let core = |found: &BTreeMap<CanonicalBone, Vec<usize>>| found.keys().filter(|b| b.is_core()).count();
    // The first of equal conventions wins.
    let best = (0..conventions.len()).rev().max_by_key(|&i| core(&conventions[i].1)).unwrap();
    let (convention, mut found) = conventions.remove(best);

    for (bone, wanted) in overrides {
        found.insert(*bone, vec![find_node(doc, tree, wanted)?]);
    }
    // The VRM extension may leave out fingers and eyes that have clear names.
    let mut named: BTreeMap<_, BTreeSet<usize>> = BTreeMap::new();
    for (bone, nodes) in conventions.into_iter().flat_map(|(_, others)| others).filter(|(bone, _)| !bone.is_core() && !found.contains_key(bone)) {
        named.entry(bone).or_default().extend(nodes);
    }
    for (bone, mut nodes) in named {
        let above = std::iter::successors(bone.parent(), |b| b.parent()).find_map(|b| found.get(&b));
        let Some(&[above]) = above.map(Vec::as_slice) else { continue };
        nodes.retain(|&n| !found.values().flatten().any(|used| *used == n) && tree.ancestors(n).any(|a| a == above));
        if nodes.iter().any(|n| joints.contains(n)) {
            nodes.retain(|n| joints.contains(n));
        }
        if !nodes.is_empty() {
            found.insert(bone, nodes.into_iter().collect());
        }
    }
    let mut problems = Vec::new();
    let mut bones = BTreeMap::new();
    for (bone, mut nodes) in found {
        let name = bone.crosswalk_name();
        nodes.sort_unstable();
        if let [node] = nodes.as_slice() {
            if let Some((other, _)) = bones.iter().find(|(_, n)| *n == node) {
                problems.push(format!("{} and {name} both use {}", CanonicalBone::crosswalk_name(*other), label(doc, tree, *node)));
            }
            bones.insert(bone, *node);
        } else {
            let choice = nodes[0];
            problems.push(format!("{name} could be {}. Choose one, for example --map '{name}=#{choice}'", labels(doc, tree, &nodes)));
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let missing: Vec<_> = CanonicalBone::CORE_BONES.iter().filter(|b| !bones.contains_key(b)).map(|b| b.crosswalk_name()).collect();
    if !missing.is_empty() {
        let mapped: BTreeSet<_> = bones.values().collect();
        let mut others: Vec<_> = joints.iter().filter(|j| !mapped.contains(j)).filter_map(|j| doc["nodes"][*j]["name"].as_str()).collect();
        others.sort_unstable();
        return Err(format!("no joint found for {}. Map each with --map CONTROL=NODE. Unused joints: {}", missing.join(", "), others.join(", ")));
    }
    // Rigs made for inverse kinematics keep the feet beside the body. The controls go under the shins, and each clip is baked onto them.
    let loose_foot = |bone: &CanonicalBone, node: usize| {
        matches!(bone, CanonicalBone::LeftFoot | CanonicalBone::RightFoot)
            && joints.contains(&node)
            && tree.parents[node].is_some_and(|p| tree.ancestors(bones[&CanonicalBone::Pelvis]).any(|a| a == p))
            && !tree.ancestors(bones[&CanonicalBone::Pelvis]).any(|a| a == node)
    };
    for (bone, &node) in &bones {
        let mut parent = bone.parent();
        while parent.is_some_and(|p| !bones.contains_key(&p)) {
            parent = parent.and_then(CanonicalBone::parent);
        }
        if let Some(parent) = parent
            && !tree.ancestors(node).any(|a| a == bones[&parent])
            && !loose_foot(bone, node)
        {
            problems.push(format!("{} uses {}, which is not below {}", bone.crosswalk_name(), label(doc, tree, node), parent.crosswalk_name()));
        }
    }
    if problems.is_empty() { Ok(Rig { convention, bones }) } else { Err(problems.join("\n")) }
}
