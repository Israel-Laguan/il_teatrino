//! Shared by the portable tests: the shipped models, the editor's poses and rigs to convert.
#[path = "../../src/canonical/poses.rs"]
pub mod poses;

use glam::{DMat4, DQuat, DVec3, EulerRot, Mat4, Quat};
use gltf::{Gltf, Node};
use il_teatrino_core::CanonicalBone;
use model_tools::array::{Array, Data};
use model_tools::document::{Model, index, list, list_mut, remove};
use model_tools::scene::{Tree, local, set_local};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const MANNEQUIN: &str = "canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb";
pub const AVATAR: &str = "rocketbox/v2/Female_Adult_01.low.glb";
/// Editor poses that move every limb.
pub const POSES: [&str; 5] = ["stand_idle", "stand_talk", "seated", "aim_pistol", "write_pad_knee"];

pub fn model(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/assets/models").join(file)
}

/// Named world transforms with a pose applied as the editor applies it.
pub fn world_matrices<'a>(model: &'a Gltf, spec: &str) -> HashMap<&'a str, Mat4> {
    fn visit<'a>(node: Node<'a>, parent: Mat4, rotations: &mut HashMap<&str, Quat>, world: &mut HashMap<&'a str, Mat4>) {
        let mut local = Mat4::from_cols_array_2d(&node.transform().matrix());
        if let Some(rotation) = node.name().and_then(|name| rotations.remove(name)) {
            local *= Mat4::from_quat(rotation);
        }
        let transform = parent * local;
        if let Some(name) = node.name() {
            world.insert(name, transform);
        }
        for child in node.children() {
            visit(child, transform, rotations, world);
        }
    }

    let mut rotations: HashMap<_, _> = poses::parse_bone_overrides(spec)
        .into_iter()
        .map(|(name, [x, y, z])| (name, Quat::from_euler(EulerRot::XYZ, x.to_radians(), y.to_radians(), z.to_radians())))
        .collect();
    assert_eq!(rotations.len(), spec.split_terminator(';').count(), "invalid pose {spec}");
    let mut world = HashMap::new();
    for root in model.scenes().next().unwrap().nodes() {
        visit(root, Mat4::IDENTITY, &mut rotations, &mut world);
    }
    assert!(rotations.is_empty(), "unknown controls {rotations:?}");
    world
}

pub fn node(doc: &Value, name: &str) -> usize {
    list(doc, "nodes").iter().position(|n| n["name"] == name).unwrap_or_else(|| panic!("no node {name}"))
}

/// The matrix each joint of a skin had when its vertices were authored.
pub fn bind_worlds(model: &Model, skin: &Value) -> Vec<DMat4> {
    let a = model.array(&skin["inverseBindMatrices"]).unwrap();
    (0..a.len()).map(|e| DMat4::from_cols_array(&std::array::from_fn(|c| a.get(e, c))).inverse()).collect()
}

fn keys(model: &mut Model, times: &[f32], width: usize, values: Vec<f32>) -> (usize, usize) {
    let input = model.push("SCALAR", Array::floats(1, times.to_vec()));
    model.doc["accessors"][input]["min"] = json!([0.]);
    let kind = ["SCALAR", "", "VEC3", "VEC4"][width - 1];
    (input, model.push(kind, Array::floats(width, values)))
}

/// A clip that turns the listed joints by up to `degrees`, each with its own keys, and carries the pelvis along.
pub fn add_clip(model: &mut Model, pelvis: &str, joints: &[&str], degrees: f64) {
    let (mut channels, mut samplers) = (Vec::new(), Vec::new());
    for (j, name) in joints.iter().enumerate() {
        let target = node(&model.doc, name);
        let rest = local(&model.doc["nodes"][target]).to_scale_rotation_translation().1;
        let times: Vec<f32> = (0..4 + j % 3).map(|k| k as f32 / (3 + j % 3) as f32).collect();
        let turn = |k: usize| {
            let angle = (k as f64 * 1.7 + j as f64).sin() * degrees;
            (rest * DQuat::from_euler(EulerRot::XYZ, angle.to_radians(), 0., angle.to_radians() / 2.)).as_quat().to_array()
        };
        let cubic = j == 1;
        let values = (0..times.len()).flat_map(|k| if cubic { [[0.; 4], turn(k), [0.; 4]].concat() } else { turn(k).to_vec() }).collect();
        let (input, output) = keys(model, &times, 4, values);
        channels.push(json!({"sampler": samplers.len(), "target": {"node": target, "path": "rotation"}}));
        samplers.push(json!({"input": input, "output": output, "interpolation": if cubic { "CUBICSPLINE" } else { "LINEAR" }}));
    }
    let target = node(&model.doc, pelvis);
    let place = local(&model.doc["nodes"][target]).w_axis.truncate();
    let values = (0..3).flat_map(|k| (place * (1. + 0.05 * f64::from(k))).as_vec3().to_array()).collect();
    let (input, output) = keys(model, &[0., 0.4, 1.], 3, values);
    channels.push(json!({"sampler": samplers.len(), "target": {"node": target, "path": "translation"}}));
    samplers.push(json!({"input": input, "output": output}));
    // Morph targets keep their own track.
    let face =
        list(&model.doc, "nodes").iter().position(|n| index(&n["mesh"]).is_some_and(|m| !list(&model.doc["meshes"][m]["primitives"][0], "targets").is_empty()));
    if let Some(face) = face {
        let mesh = index(&model.doc["nodes"][face]["mesh"]).unwrap();
        let count = list(&model.doc["meshes"][mesh]["primitives"][0], "targets").len();
        let (input, output) = keys(model, &[0., 1.], 1, (0..count * 2).map(|i| if i == count { 1. } else { 0. }).collect());
        channels.push(json!({"sampler": samplers.len(), "target": {"node": face, "path": "weights"}}));
        samplers.push(json!({"input": input, "output": output}));
    }
    list_mut(&mut model.doc, "animations").push(json!({"name": "test", "channels": channels, "samplers": samplers}));
}

/// The shipped avatar as it was before conversion: no controls, no tag, and every joint where its inverse bind matrix puts it.
pub fn native_rocketbox() -> Model {
    let mut source = Model::read(&model(AVATAR)).unwrap();
    remove(&mut source.doc, "animations");
    remove(&mut source.doc["scenes"][0], "extras");
    let first = CanonicalBone::CORE_BONES.iter().map(|b| node(&source.doc, b.crosswalk_name())).min().unwrap();
    assert_eq!(first + 17, list(&source.doc, "nodes").len(), "the controls come last");
    let mut chains = [
        ["Bip01", "Bip01 Pelvis"],
        ["Bip01 Spine", "Bip01 Spine1"],
        ["Bip01 Spine1", "Bip01 Spine2"],
        ["Bip01 Spine2", "Bip01 Neck"],
        ["Bip01 Neck", "Bip01 Head"],
    ]
    .map(|pair| pair.map(str::to_owned))
    .to_vec();
    for side in ["L", "R"] {
        let named = |part: &str| if ["Neck", "Pelvis"].contains(&part) { format!("Bip01 {part}") } else { format!("Bip01 {side} {part}") };
        for pair in [
            ["Neck", "Clavicle"],
            ["Clavicle", "UpperArm"],
            ["UpperArm", "Forearm"],
            ["Forearm", "Hand"],
            ["Pelvis", "Thigh"],
            ["Thigh", "Calf"],
            ["Calf", "Foot"],
        ] {
            chains.push(pair.map(named));
        }
    }
    list_mut(&mut source.doc, "nodes").truncate(first);
    let root = node(&source.doc, "Bip01");
    list_mut(&mut source.doc["nodes"][root], "children").retain(|c| index(c).unwrap() < first);
    let mut worlds = HashMap::from([(root, DMat4::IDENTITY)]);
    let skin = source.doc["skins"][0].clone();
    worlds.extend(list(&skin, "joints").iter().filter_map(index).zip(bind_worlds(&source, &skin)));
    for [parent, child] in chains {
        let (p, c) = (node(&source.doc, &parent), node(&source.doc, &child));
        set_local(&mut source.doc["nodes"][c], &(worlds[&p].inverse() * worlds[&c]));
        list_mut(&mut source.doc["nodes"][p], "children").push(json!(c));
    }
    source.prune();
    source
}

/// How a file stores the mannequin.
#[derive(Clone, Copy, PartialEq)]
pub enum Storage {
    /// Z up and centimetres everywhere, facing -Y as Blender does.
    ZUpCentimetres,
    /// The same data below an armature node that turns and scales it to glTF space.
    Armature,
    /// Metres and Y up, facing backwards.
    Backwards,
}

const MIXAMO: [(&str, &str); 17] = [
    ("pelvis", "Hips"),
    ("spine", "Spine"),
    ("chest", "Spine2"),
    ("neck", "Neck"),
    ("head", "Head"),
    ("upper_arm.L", "LeftArm"),
    ("forearm.L", "LeftForeArm"),
    ("hand.L", "LeftHand"),
    ("upper_arm.R", "RightArm"),
    ("forearm.R", "RightForeArm"),
    ("hand.R", "RightHand"),
    ("thigh.L", "LeftUpLeg"),
    ("shin.L", "LeftLeg"),
    ("foot.L", "LeftFoot"),
    ("thigh.R", "RightUpLeg"),
    ("shin.R", "RightLeg"),
    ("foot.R", "RightFoot"),
];

pub fn mixamo_name(control: &str) -> String {
    format!("mixamorig:{}", MIXAMO.iter().find(|m| m.0 == control).unwrap().1)
}

/// The shipped mannequin with Mixamo names, turned joints, one index finger per hand and other axes and units.
pub fn mixamo_mannequin(storage: Storage) -> Model {
    let mut source = Model::read(&model(MANNEQUIN)).unwrap();
    remove(&mut source.doc["scenes"][0], "extras");
    source.doc["nodes"].as_array_mut().unwrap().iter_mut().for_each(|n| drop(remove(n, "extras")));
    let tree = Tree::new(&source.doc).unwrap();
    let rest = tree.rest(&source.doc);
    // Blender space: X right, Y back, Z up, in centimetres.
    let blender = DMat4::from_scale(DVec3::splat(100.)) * DMat4::from_rotation_x(90f64.to_radians());
    let half_turn = DMat4::from_rotation_y(std::f64::consts::PI);
    // From the mannequin's metres to the source's world, and to its vertices.
    let (world, vertex) = match storage {
        Storage::ZUpCentimetres => (blender, blender),
        Storage::Armature => (DMat4::IDENTITY, blender),
        Storage::Backwards => (half_turn, half_turn),
    };
    let joints: Vec<_> = list(&source.doc["skins"][0], "joints").iter().filter_map(index).collect();
    let mut worlds = HashMap::new();
    for (n, &j) in joints.iter().enumerate() {
        let turned = DMat4::from_rotation_x(n as f64) * DMat4::from_rotation_z(n as f64 * 0.7);
        let place = world.transform_point3(rest[j].w_axis.truncate());
        let scale = if storage == Storage::Armature { 0.01 } else { 1. };
        worlds.insert(j, DMat4::from_translation(place) * turned * DMat4::from_scale(DVec3::splat(scale)));
    }
    let bind = world * vertex.inverse();
    let inverse = joints.iter().flat_map(|j| (worlds[j].inverse() * bind).as_mat4().to_cols_array()).collect();
    let inverse = source.push("MAT4", Array::floats(16, inverse));
    source.doc["skins"][0]["inverseBindMatrices"] = json!(inverse);
    let turn = glam::DMat3::from_quat(vertex.to_scale_rotation_translation().1);
    let mut done = std::collections::BTreeSet::new();
    for (name, a, morph) in model_tools::document::attributes(&source.doc) {
        if !["POSITION", "NORMAL"].contains(&name.as_str()) || !done.insert(a) {
            continue;
        }
        let Data::F32(values) = &mut source.arrays[a].data else { panic!("expected floats") };
        for v in values.as_chunks_mut::<3>().0 {
            let p = DVec3::new(v[0].into(), v[1].into(), v[2].into());
            let p = match (name.as_str(), morph) {
                ("NORMAL", _) => turn * p,
                (_, true) => vertex.transform_vector3(p),
                _ => vertex.transform_point3(p),
            };
            v.copy_from_slice(&p.as_vec3().to_array());
        }
    }
    let root = tree.order.iter().copied().find(|&i| tree.parents[i].is_none()).unwrap();
    let armature = if storage == Storage::Armature { bind } else { DMat4::IDENTITY };
    set_local(&mut source.doc["nodes"][root], &armature);
    source.doc["nodes"][root]["name"] = json!("Armature");
    for &j in &joints {
        let parent = tree.parents[j].and_then(|p| worlds.get(&p)).copied().unwrap_or(armature);
        set_local(&mut source.doc["nodes"][j], &(parent.inverse() * worlds[&j]));
        let name = source.doc["nodes"][j]["name"].as_str().unwrap().to_owned();
        source.doc["nodes"][j]["name"] = json!(mixamo_name(&name));
    }
    // Mixamo fingers run along local Y, so they need aligned controls.
    for (side, control, outwards) in [("Left", "hand.L", 1.), ("Right", "hand.R", -1.)] {
        let mut above = node(&source.doc, &mixamo_name(control));
        let mut above_world = worlds[&above];
        let hand = rest[node(&Model::read(&model(MANNEQUIN)).unwrap().doc, control)].w_axis.truncate();
        for segment in 1..=4 {
            let place = hand + DVec3::new(outwards * (0.06 + 0.03 * f64::from(segment)), 0., 0.02);
            let frame = DMat4::from_rotation_z(-outwards * 90f64.to_radians());
            let scale = if storage == Storage::Armature { 0.01 } else { 1. };
            let (_, turn, _) = (world * frame).to_scale_rotation_translation();
            let finger = DMat4::from_scale_rotation_translation(DVec3::splat(scale), turn, world.transform_point3(place));
            let mut new = json!({"name": format!("mixamorig:{side}HandIndex{segment}")});
            set_local(&mut new, &(above_world.inverse() * finger));
            list_mut(&mut source.doc, "nodes").push(new);
            let i = list(&source.doc, "nodes").len() - 1;
            list_mut(&mut source.doc["nodes"][above], "children").push(json!(i));
            (above, above_world) = (i, finger);
        }
    }
    source.prune();
    source
}

/// Every skinned vertex in world space.
pub fn skinned(model: &Model, worlds: &[DMat4]) -> Vec<DVec3> {
    let mut out = Vec::new();
    for node in list(&model.doc, "nodes").iter().filter(|n| !n["skin"].is_null()) {
        let skin = &model.doc["skins"][index(&node["skin"]).unwrap()];
        let binds = bind_worlds(model, skin);
        let moves: Vec<_> = list(skin, "joints").iter().filter_map(index).zip(binds).map(|(j, bind)| worlds[j] * bind.inverse()).collect();
        for p in list(&model.doc["meshes"][index(&node["mesh"]).unwrap()], "primitives") {
            let [position, joints, weights] = ["POSITION", "JOINTS_0", "WEIGHTS_0"].map(|k| model.array(&p["attributes"][k]).unwrap());
            out.extend((0..position.len()).map(|v| {
                let at = DVec3::from_array(std::array::from_fn(|c| position.get(v, c)));
                let total: f64 = (0..4).map(|c| weights.get(v, c)).sum();
                (0..4).map(|c| moves[joints.get(v, c) as usize].transform_point3(at) * weights.get(v, c) / total).sum::<DVec3>()
            }));
        }
    }
    out
}

/// The corners of every triangle, as indices into `skinned`.
pub fn triangles(model: &Model) -> Vec<[usize; 3]> {
    let (mut out, mut first) = (Vec::new(), 0);
    for node in list(&model.doc, "nodes").iter().filter(|n| !n["skin"].is_null()) {
        for p in list(&model.doc["meshes"][index(&node["mesh"]).unwrap()], "primitives") {
            assert!(p["mode"].as_u64().unwrap_or(4) == 4 && !p["indices"].is_null(), "only indexed triangle lists are supported");
            let corners = model.array(&p["indices"]).unwrap();
            out.extend((0..corners.len() / 3).map(|t| std::array::from_fn(|c| first + corners.get(t * 3 + c, 0) as usize)));
            first += model.array(&p["attributes"]["POSITION"]).unwrap().len();
        }
    }
    out
}

/// Largest distance between matching points.
pub fn distance(a: &[DVec3], b: &[DVec3]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(a, b)| a.distance(*b)).fold(0., f64::max)
}
