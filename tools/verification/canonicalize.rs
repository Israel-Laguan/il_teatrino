//! Convert rigs that differ from the shipped models only in how they are stored, and expect the shipped models back.
mod compressed;
#[allow(dead_code, reason = "each test file uses a part of it")]
mod support;

use glam::{DMat4, DVec3};
use gltf::Gltf;
use model_tools::array::Array;
use model_tools::canonicalize::{Summary, canonicalize};
use model_tools::document::{Model, index, list, list_mut, remove};
use model_tools::files::beside;
use model_tools::scene::{Clip, Tree, difference, set_local};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use support::*;

fn convert(source: &Model) -> (Model, Summary) {
    let mut out = source.clone();
    let summary = canonicalize(&mut out, &[]).unwrap();
    let (_, report) = out.export("test.glb").unwrap();
    assert!(report.passed, "{:?}", report.problems);
    (out, summary)
}

/// The model as the editor's tests see it.
fn gltf(model: &Model, name: &str) -> Gltf {
    let dir = tempfile::tempdir().unwrap();
    let file = model.export(name).unwrap().0.write(dir.path()).unwrap();
    Gltf::open(file).unwrap()
}

/// The converted clip moves every vertex as the source did.
fn same_motion(source: &Model, out: &Model, space: DMat4) {
    let clips = [source, out].map(|m| Clip::new(m, &m.doc["animations"][0]).unwrap());
    let trees = [source, out].map(|m| Tree::new(&m.doc).unwrap());
    // The keys include the last moment before each step.
    let mut times = clips[0].times();
    times.extend(clips[0].between(&times));
    times.extend([0., 0.13, 0.4, 0.77, 1.]);
    for t in times {
        let [a, b] = [0, 1].map(|i| skinned([source, out][i], &trees[i].worlds(clips[i].locals(t))));
        let a: Vec<_> = a.into_iter().map(|p| space.transform_point3(p)).collect();
        assert!(distance(&a, &b) < 3e-4, "{t}: {}", distance(&a, &b));
    }
}

/// Bending a finger joint around local Z brings the tip towards the palm, which faces down in a T pose. The thumb sweeps backwards across it.
fn fingers_curl(out: &Model, expected: usize) {
    let fingers = out.doc["scenes"][0]["extras"]["il_teatrino"]["rig"]["fingers"].as_object().unwrap();
    assert_eq!(fingers.len(), expected);
    let tree = Tree::new(&out.doc).unwrap();
    let rest = tree.rest(&out.doc);
    for (name, chain) in fingers {
        let [base, _, tip] = [0, 1, 2].map(|i| node(&out.doc, chain[i].as_str().unwrap()));
        let bent = rest[base] * DMat4::from_rotation_z(0.8) * rest[base].inverse() * rest[tip];
        let moved = (bent.w_axis - rest[tip].w_axis).truncate();
        assert!(if name.starts_with("thumb") { moved.z } else { moved.y } < -0.004, "{name} moves {moved}");
    }
}

#[test]
fn native_rocketbox_matches_the_shipped_conversion() {
    let mut source = native_rocketbox();
    let joints = ["Bip01 Spine1", "Bip01 R UpperArm", "Bip01 L Clavicle", "Bip01 R Forearm", "Bip01 Head", "Bip01 L Thigh", "Bip01 L Calf", "Bip01 R Finger1"];
    add_clip(&mut source, "Bip01 Pelvis", &joints, 35.);
    let (out, summary) = convert(&source);
    assert_eq!((summary.convention, summary.space.scale, summary.fingers, summary.finger_controls), ("3ds Max Biped", 1., 10, 0));
    assert_eq!(summary.clips.len(), 1);
    let shipped = Gltf::open(model(AVATAR)).unwrap();
    let made = gltf(&out, "made.glb");
    for pose in std::iter::once("").chain(POSES) {
        let spec = poses::canonical_pose_spec(pose).unwrap_or("");
        let (expected, actual) = (world_matrices(&shipped, spec), world_matrices(&made, spec));
        assert!(expected.len() >= 98);
        for (name, matrix) in expected {
            assert!(actual[name].abs_diff_eq(matrix, 2e-5), "{pose} {name}: {} instead of {matrix}", actual[name]);
        }
    }
    same_motion(&source, &out, DMat4::IDENTITY);
    fingers_curl(&out, 10);

    // Skins, primitives, vertices and face targets are the shipped ones.
    let shipped = Model::read(&model(AVATAR)).unwrap();
    let tags = [&shipped, &out].map(|m| m.doc["scenes"][0]["extras"]["il_teatrino"].clone());
    for key in ["fingers", "eyes", "eye_bones", "mouth_bones", "aliases", "exclusive_groups"] {
        assert_eq!(tags[0]["rig"][key], tags[1]["rig"][key], "{key}");
    }
    let shape = |m: &Model| list(&m.doc, "meshes").iter().flat_map(|mesh| list(mesh, "primitives").to_vec()).collect::<Vec<_>>();
    let (a, b) = (shape(&shipped), shape(&out));
    assert_eq!(a.len(), 3);
    for (a, b) in a.iter().zip(&b) {
        assert_eq!((list(a, "targets").len(), &a["material"]), (list(b, "targets").len(), &b["material"]));
        assert_eq!(shipped.array(&a["indices"]), out.array(&b["indices"]));
        let names = |p: &Value| p["attributes"].as_object().unwrap().keys().cloned().collect::<Vec<_>>();
        assert_eq!(names(a), names(b));
        for key in names(a) {
            assert_eq!(shipped.array(&a["attributes"][&key]), out.array(&b["attributes"][&key]), "{key}");
        }
        for (a, b) in list(a, "targets").iter().zip(list(b, "targets")) {
            assert_eq!(shipped.array(&a["POSITION"]), out.array(&b["POSITION"]));
        }
    }
}

#[test]
fn mannequin_survives_other_names_axes_units_and_joint_frames() {
    let shipped = Gltf::open(model(MANNEQUIN)).unwrap();
    let original = Model::read(&model(MANNEQUIN)).unwrap();
    let rest = Tree::new(&original.doc).unwrap().rest(&original.doc);
    for (storage, up, facing, scale) in [(Storage::ZUpCentimetres, "+Z", "-Y", 0.01), (Storage::Armature, "+Y", "+Z", 1.), (Storage::Backwards, "+Y", "-Z", 1.)]
    {
        let mut source = mixamo_mannequin(storage);
        add_clip(&mut source, "mixamorig:Hips", &["mixamorig:Spine", "mixamorig:LeftArm", "mixamorig:RightLeg", "mixamorig:LeftHandIndex2"], 40.);
        let (out, summary) = convert(&source);
        assert_eq!((summary.convention, summary.space.up, summary.space.facing, summary.space.scale), ("Mixamo", up, facing, scale));
        assert_eq!((summary.fingers, summary.finger_controls), (2, 6));
        let tree = Tree::new(&out.doc).unwrap();
        assert!(distance(&skinned(&original, &rest), &skinned(&out, &tree.rest(&out.doc))) < 1e-5);
        let made = gltf(&out, "made.glb");
        for pose in POSES {
            let spec = poses::canonical_pose_spec(pose).unwrap();
            let (expected, actual) = (world_matrices(&shipped, spec), world_matrices(&made, spec));
            for bone in il_teatrino_core::CanonicalBone::CORE_BONES.map(|b| b.crosswalk_name()) {
                assert!(actual[bone].abs_diff_eq(expected[bone], 1e-5), "{pose} {bone}");
            }
        }
        same_motion(&source, &out, summary.space.world);
        fingers_curl(&out, 2);
        let tag = &out.doc["scenes"][0]["extras"]["il_teatrino"];
        assert!((tag["hip_height_m"].as_f64().unwrap() - 0.92).abs() < 0.02 && (tag["head_size_m"].as_f64().unwrap() - 0.21).abs() < 0.03, "{tag}");
        // Morph targets are lengths, so they change with the unit as well.
        for (a, b) in list(&original.doc, "meshes").iter().zip(list(&out.doc, "meshes")) {
            let deltas = |m: &Model, mesh: &Value| m.array(&mesh["primitives"][0]["targets"][0]["POSITION"]).unwrap().to_floats();
            assert!(deltas(&original, a).iter().zip(deltas(&out, b)).all(|(a, b)| (a - b).abs() < 1e-5));
        }
    }
}

#[test]
fn clips_with_steps_and_weights_are_kept() {
    let mut source = mixamo_mannequin(Storage::Backwards);
    add_clip(&mut source, "mixamorig:Hips", &["mixamorig:Head", "mixamorig:Neck", "mixamorig:LeftArm"], 30.);
    source.doc["animations"][0]["samplers"][0]["interpolation"] = json!("STEP");
    let (out, summary) = convert(&source);
    assert!(summary.clips[0].1 < 1e-4);
    same_motion(&source, &out, summary.space.world);
    let weights = list(&out.doc["animations"][0], "channels").iter().find(|c| c["target"]["path"] == "weights").unwrap();
    let values = out.array(&out.doc["animations"][0]["samplers"][index(&weights["sampler"]).unwrap()]["output"]).unwrap().to_floats();
    assert_eq!(values.iter().filter(|v| **v == 1.).count(), 1);
    // A growing joint passes its size on through its control.
    let arm = node(&source.doc, "mixamorig:LeftArm");
    let input = source.doc["animations"][0]["samplers"][1]["input"].clone();
    let keys = source.array(&input).unwrap().len();
    let output = source.push("VEC3", Array::floats(3, (0..keys * 3).map(|i| if i < 3 { 1. } else { 1.5 }).collect()));
    let animation = &mut source.doc["animations"][0];
    let sampler = list(animation, "samplers").len();
    animation["samplers"].as_array_mut().unwrap().push(json!({"input": input, "output": output}));
    animation["channels"].as_array_mut().unwrap().push(json!({"sampler": sampler, "target": {"node": arm, "path": "scale"}}));
    let (out, summary) = convert(&source);
    same_motion(&source, &out, summary.space.world);
}

#[test]
fn compressed_input_is_unpacked() {
    let source = mixamo_mannequin(Storage::Backwards);
    let packed = compressed::compress(&source);
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("packed.glb");
    fs::write(&file, &packed).unwrap();
    assert!(packed.len() < source.export("plain.glb").unwrap().0.size());
    let codes = |bytes: &[u8]| il_teatrino_model::inspect(bytes, &|_| None).unwrap().problems.iter().map(|p| p.code).collect::<Vec<_>>();
    assert_eq!(codes(&packed).iter().filter(|c| **c == "unsupported_extension").count(), 3);

    let output = run(&["--out", tmp.path().join("out").to_str().unwrap(), file.to_str().unwrap()]);
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let file = tmp.path().join("out/packed.glb");
    assert!(codes(&fs::read(&file).unwrap()).is_empty());
    let (out, plain) = (Model::read(&file).unwrap(), convert(&source).0);
    assert!(out.doc.get("extensionsUsed").is_none() && out.decoded.is_empty());
    let [a, b] = [&out, &plain].map(|m| skinned(m, &Tree::new(&m.doc).unwrap().rest(&m.doc)));
    assert!(distance(&a, &b) < 1e-4);
    let pixels = |m: &Model| image::load_from_memory(&m.images[0].bytes).unwrap().to_rgba8();
    assert!(pixels(&out) == pixels(&plain));
    for (a, b) in list(&out.doc, "meshes").iter().zip(list(&plain.doc, "meshes")) {
        let [a, b] = [(&out, a), (&plain, b)].map(|(m, mesh)| {
            let p = &mesh["primitives"][0];
            let read = |v: &Value| m.array(v).unwrap();
            // The index codec may start a triangle at another corner.
            let mut triangles = read(&p["indices"]).indices().as_chunks::<3>().0.to_vec();
            triangles.iter_mut().for_each(|t| t.sort_unstable());
            (triangles, read(&p["attributes"]["NORMAL"]).to_floats(), read(&p["attributes"]["TEXCOORD_0"]).to_floats())
        });
        assert!(a.0 == b.0);
        assert!(a.1.iter().zip(&b.1).all(|(a, b)| (a - b).abs() < 0.03) && a.2.iter().zip(&b.2).all(|(a, b)| (a - b).abs() < 1e-5));
    }

    // Damaged data is an error, not a crash. The binary chunk starts with the header byte of a compressed view.
    let mut broken = packed.clone();
    let start = 28 + u32::from_le_bytes(broken[12..16].try_into().unwrap()) as usize;
    broken[start] = 0;
    assert_eq!(Model::parse(&broken, &beside(Path::new(""))).err().unwrap(), "meshopt data is damaged");
    assert!(Model::parse(&packed[..packed.len() / 2], &beside(Path::new(""))).is_err());
}

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_canonicalize")).args(args).output().unwrap()
}

fn fails(args: &[&str], reason: &str) {
    let output = run(args);
    let text = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success() && text.contains(reason), "expected {reason:?} in {text}");
}

fn save(source: &Model, dir: &Path, name: &str) -> String {
    source.export(name).unwrap().0.write(dir).unwrap().to_str().unwrap().to_owned()
}

#[test]
fn unclear_rigs_are_refused_before_anything_is_written() {
    let tmp = tempfile::tempdir().unwrap();
    let out = tmp.path().join("out");
    let to = out.to_str().unwrap();
    let source = mixamo_mannequin(Storage::Backwards);

    // A second joint with the same name needs a choice.
    let mut twin = source.clone();
    let (arm, spine) = (node(&twin.doc, "mixamorig:LeftArm"), node(&twin.doc, "mixamorig:Spine"));
    twin.doc["nodes"][spine]["name"] = json!("mixamorig:Spine2");
    let file = save(&twin, tmp.path(), "twin.glb");
    let chest = node(&source.doc, "mixamorig:Spine2");
    fails(&["--out", to, &file], &format!("#{chest} \"mixamorig:Spine2\""));
    fails(&["--out", to, &file], "--map 'chest=#");
    fails(&["--out", to, "--map", &format!("chest=#{chest}"), &file], "no joint found for spine");
    fails(&["--out", to, "--map", &format!("chest=#{spine}"), "--map", &format!("spine=#{chest}"), &file], "is not below spine");
    fails(&["--out", to, "--map", &format!("chest=#{arm}"), "--map", &format!("spine=#{spine}"), &file], "both use");
    assert!(!out.exists());
    let args = ["--out", to, "--map", &format!("chest=#{chest}"), "--map", &format!("spine=#{spine}"), &file];
    assert!(run(&args).status.success());
    let bytes = fs::read(out.join("twin.glb")).unwrap();
    fails(&args, "already exists");
    assert_eq!(fs::read(out.join("twin.glb")).unwrap(), bytes);

    let mut unrigged = source.clone();
    for n in unrigged.doc["nodes"].as_array_mut().unwrap() {
        remove(n, "skin");
    }
    remove(&mut unrigged.doc, "skins");
    unrigged.prune();
    fails(&["--out", to, &save(&unrigged, tmp.path(), "unrigged.glb")], "no skin");
    let mut posed = source.clone();
    posed.doc["nodes"][arm]["rotation"] = json!([0., 0., 0., 1.]);
    fails(&["--out", to, &save(&posed, tmp.path(), "posed.glb")], "differs from the bind pose at mixamorig:LeftArm");
    let mut stretched = source.clone();
    stretched.doc["nodes"][arm]["scale"] = json!([1., 2., 1.]);
    fails(&["--out", to, &save(&stretched, tmp.path(), "stretched.glb")], "scaled unevenly");
    fails(&["--out", to, model(MANNEQUIN).to_str().unwrap()], "already tagged as canonical_humanoid");
    let dry = run(&["--dry-run", &save(&source, tmp.path(), "fine.glb")]);
    assert!(dry.status.success() && String::from_utf8_lossy(&dry.stdout).contains("can be converted"));
    assert_eq!(fs::read_dir(&out).unwrap().count(), 1);
}

#[test]
fn face_targets_and_colliding_names_are_mapped() {
    let mut source = mixamo_mannequin(Storage::Backwards);
    let names = ["jawOpen", "eyeBlink_L", "viseme_PP", "viseme_aa", "mouthSmileLeft", "a", "b", "c", "d", "e"];
    for mesh in source.doc["meshes"].as_array_mut().unwrap() {
        mesh["extras"]["targetNames"] = json!(names);
    }
    // A native joint may already have the name of a control.
    let head = node(&source.doc, "mixamorig:Head");
    source.doc["nodes"][head]["name"] = json!("head");
    let mut out = source.clone();
    let summary = canonicalize(&mut out, &[(il_teatrino_core::CanonicalBone::Head, "head".into())]).unwrap();
    let aliases = &out.doc["scenes"][0]["extras"]["il_teatrino"]["rig"]["aliases"];
    assert_eq!(summary.aliases, 5);
    assert_eq!((&aliases["jawOpen"], &aliases["eyeBlink_L"], &aliases["viseme_PP"]), (&json!("JawOpen"), &json!("EyeBlinkLeft"), &json!("PP")));
    assert_eq!(out.doc["nodes"][head]["name"], "head_source");
    let rest = Tree::new(&out.doc).unwrap().rest(&out.doc);
    let control = rest[node(&out.doc, "head")];
    assert!(
        difference(&control, &DMat4::from_translation(control.w_axis.truncate())) < 1e-9 && control.w_axis.truncate().distance(DVec3::new(0., 1.54, 0.)) < 0.05
    );
}

#[test]
fn cubic_motion_between_equal_keys_is_kept() {
    let mut source = mixamo_mannequin(Storage::Backwards);
    let hips = node(&source.doc, "mixamorig:Hips");
    let place: Vec<f32> = source.doc["nodes"][hips]["translation"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap() as f32).collect();
    let input = source.push("SCALAR", Array::floats(1, vec![0., 1.]));
    source.doc["accessors"][input]["min"] = json!([0.]);
    // Leaves and arrives at 5 cm/s, so the pelvis is back in place halfway and at the end.
    let tangent = vec![0.05, 0., 0.];
    let output = source.push("VEC3", Array::floats(3, [tangent.clone(), place, tangent].concat().repeat(2)));
    source.doc["animations"] = json!([{
        "samplers": [{"input": input, "output": output, "interpolation": "CUBICSPLINE"}],
        "channels": [{"sampler": 0, "target": {"node": hips, "path": "translation"}}],
    }]);
    let (out, summary) = convert(&source);
    same_motion(&source, &out, summary.space.world);
    let clip = Clip::new(&out, &out.doc["animations"][0]).unwrap();
    let pelvis = |t| clip.locals(t)[node(&out.doc, "pelvis")].w_axis.truncate();
    assert!(pelvis(0.25).distance(pelvis(0.)) > 0.004);
}

#[test]
fn the_selected_scene_and_its_loose_meshes_are_converted() {
    let mut source = mixamo_mannequin(Storage::ZUpCentimetres);
    let scene = source.doc["scenes"][0].clone();
    (source.doc["scenes"], source.doc["scene"]) = (json!([{"nodes": []}, scene]), json!(1));
    // A hat without a skin, slanted by its own matrix.
    let points = source.push("VEC3", Array::floats(3, vec![0., 0., 0., 10., 0., 0., 0., 10., 0.]));
    list_mut(&mut source.doc, "meshes").push(json!({"primitives": [{"attributes": {"POSITION": points}}]}));
    let (hat, mesh) = (list(&source.doc, "nodes").len(), list(&source.doc, "meshes").len() - 1);
    let slant = DMat4::from_cols_array(&[1., 0., 0., 0., 0.5, 1., 0., 0., 0., 0., 1., 0., 0., 3., 0., 1.]);
    list_mut(&mut source.doc, "nodes").push(json!({"name": "hat", "mesh": mesh, "matrix": slant.to_cols_array()}));
    let head = node(&source.doc, "mixamorig:Head");
    list_mut(&mut source.doc["nodes"][head], "children").push(json!(hat));
    // The other scene has a lamp of its own, which swings.
    let lamp = hat + 1;
    list_mut(&mut source.doc, "nodes").push(json!({"name": "lamp"}));
    source.doc["scenes"][0]["nodes"] = json!([lamp]);
    let (input, output) = (source.push("SCALAR", Array::floats(1, vec![0., 1.])), source.push("VEC3", Array::floats(3, vec![0., 0., 0., 0., 7., 0.])));
    source.doc["accessors"][input]["min"] = json!([0.]);
    source.doc["animations"] = json!([{
        "samplers": [{"input": input, "output": output}], "channels": [{"sampler": 0, "target": {"node": lamp, "path": "translation"}}],
    }]);
    let (out, summary) = convert(&source);
    let swung = Clip::new(&out, &out.doc["animations"][0]).unwrap().locals(1.)[lamp];
    assert!((out.doc["scene"] == 0) && swung.w_axis.y == 7.);
    let [before, after] = [(&source, 1), (&out, 0)].map(|(m, scene)| {
        let mut doc = m.doc.clone();
        doc["scenes"] = json!([doc["scenes"][scene]]);
        Tree::new(&doc).unwrap().rest(&doc)[hat]
    });
    assert!(difference(&(summary.space.world * before), &after) < 1e-6);

    // The same vertices cannot be in metres for the hat and in centimetres for the skin.
    let mut shared = source.clone();
    shared.doc["nodes"][hat]["mesh"] = json!(0);
    assert!(canonicalize(&mut shared, &[]).err().unwrap().contains("shares its vertices"));
    let mut elsewhere = source.clone();
    elsewhere.doc["nodes"][lamp]["mesh"] = json!(0);
    assert!(canonicalize(&mut elsewhere, &[]).err().unwrap().contains("shares its vertices"));
    // A giant in the other scene does not make this actor taller.
    let mut giant = source.clone();
    let points = giant.push("VEC3", Array::floats(3, vec![0., 0., 0., 0., 0., 900., 0., 900., 0.]));
    list_mut(&mut giant.doc, "meshes").push(json!({"primitives": [{"attributes": {"POSITION": points}}]}));
    (giant.doc["nodes"][lamp]["mesh"], giant.doc["nodes"][lamp]["skin"]) = (json!(mesh + 1), json!(0));
    canonicalize(&mut giant, &[]).unwrap();
    let height = |m: &Model| m.doc["scenes"][0]["extras"]["il_teatrino"]["rig"]["height_m"].clone();
    assert_eq!(height(&giant), height(&out));
    let mut unclear = source.clone();
    unclear.doc["scene"] = json!("1");
    assert!(canonicalize(&mut unclear, &[]).err().unwrap().contains("not a number"));
    let mut broken = source.clone();
    list_mut(&mut broken.doc["skins"][0], "joints").push(json!(999));
    assert!(canonicalize(&mut broken, &[]).err().unwrap().contains("joints outside the scene"));
}

#[test]
fn vrm_mappings_are_checked_and_completed_from_names() {
    let mut source = mixamo_mannequin(Storage::Backwards);
    let vrm = ["hips", "spine", "chest", "neck", "head", "leftUpperArm", "leftLowerArm", "leftHand", "rightUpperArm", "rightLowerArm", "rightHand"];
    let vrm = vrm.into_iter().chain(["leftUpperLeg", "leftLowerLeg", "leftFoot", "rightUpperLeg", "rightLowerLeg", "rightFoot"]);
    let native = ["Hips", "Spine", "Spine2", "Neck", "Head", "LeftArm", "LeftForeArm", "LeftHand", "RightArm", "RightForeArm", "RightHand"];
    let native = native.into_iter().chain(["LeftUpLeg", "LeftLeg", "LeftFoot", "RightUpLeg", "RightLeg", "RightFoot"]);
    let bones: serde_json::Map<_, _> =
        vrm.zip(native).map(|(bone, name)| (bone.to_owned(), json!({"node": node(&source.doc, &format!("mixamorig:{name}"))}))).collect();
    source.doc["extensions"] = json!({"VRMC_vrm": {"humanoid": {"humanBones": bones}}});
    let summary = canonicalize(&mut source.clone(), &[]).unwrap();
    assert_eq!((summary.convention, summary.fingers), ("VRM humanoid", 2));
    // Two conventions name a left eye.
    let head = node(&source.doc, "mixamorig:Head");
    let mut eyes = source.clone();
    for name in ["eye.L", "mixamorig:LeftEye"] {
        let eye = list(&eyes.doc, "nodes").len();
        list_mut(&mut eyes.doc, "nodes").push(json!({"name": name}));
        list_mut(&mut eyes.doc["nodes"][head], "children").push(json!(eye));
    }
    assert!(canonicalize(&mut eyes, &[]).err().unwrap().contains("eye.L could be"));
    source.doc["extensions"]["VRMC_vrm"]["humanoid"]["humanBones"]["neck"]["node"] = json!(999);
    assert!(canonicalize(&mut source, &[]).err().unwrap().contains("uses node 999 for neck"));
}

#[test]
fn biped_rigs_keep_their_own_and_the_common_face_names() {
    let mut source = native_rocketbox();
    let names = source.doc["meshes"].as_array_mut().unwrap().iter_mut().find_map(|m| m["extras"]["targetNames"].as_array_mut()).unwrap();
    names[0] = json!("jawOpen");
    let (out, _) = convert(&source);
    let rig = &out.doc["scenes"][0]["extras"]["il_teatrino"]["rig"];
    let aliases = rig["aliases"].as_object().unwrap();
    assert!(aliases["jawOpen"] == "JawOpen" && aliases.keys().any(|k| k.starts_with("AK_")));
    // The height is measured in the bind pose, 3 mm below the T pose, and is not the importer's 1.75 m.
    let ys: Vec<f64> = skinned(&out, &Tree::new(&out.doc).unwrap().rest(&out.doc)).iter().map(|p| p.y).collect();
    let height = ys.iter().copied().fold(f64::MIN, f64::max) - ys.iter().copied().fold(f64::MAX, f64::min);
    assert!((rig["height_m"].as_f64().unwrap() - height).abs() < 4e-3 && (height - 1.75).abs() > 4e-3, "{height} {}", rig["height_m"]);
}

/// Give the joints of the Mixamo mannequin the names of another program.
fn renamed(names: &[(&str, &str)], fingers: Option<&str>) -> Model {
    let mut source = mixamo_mannequin(Storage::Backwards);
    for (control, name) in names {
        let i = node(&source.doc, &mixamo_name(control));
        source.doc["nodes"][i]["name"] = json!(name);
    }
    for (side, s) in [("Left", "L"), ("Right", "R")] {
        for segment in 1..=4 {
            let i = node(&source.doc, &format!("mixamorig:{side}HandIndex{segment}"));
            source.doc["nodes"][i]["name"] = json!(fingers.map_or_else(|| format!("Tip{segment}.{s}"), |f| format!("{f}.0{segment}.{s}")));
        }
    }
    source
}

fn reparent(model: &mut Model, child: &str, parent: &str) {
    let tree = Tree::new(&model.doc).unwrap();
    let rest = tree.rest(&model.doc);
    let (c, p) = (node(&model.doc, child), node(&model.doc, parent));
    let old = tree.parents[c].unwrap();
    list_mut(&mut model.doc["nodes"][old], "children").retain(|n| index(n) != Some(c));
    if list(&model.doc["nodes"][old], "children").is_empty() {
        remove(&mut model.doc["nodes"][old], "children");
    }
    list_mut(&mut model.doc["nodes"][p], "children").push(json!(c));
    set_local(&mut model.doc["nodes"][c], &(rest[p].inverse() * rest[c]));
}

/// The converted controls pose like those of the shipped mannequin.
fn poses_like_the_mannequin(out: &Model) {
    let shipped = Gltf::open(model(MANNEQUIN)).unwrap();
    let made = gltf(out, "made.glb");
    for pose in POSES {
        let spec = poses::canonical_pose_spec(pose).unwrap();
        let (expected, actual) = (world_matrices(&shipped, spec), world_matrices(&made, spec));
        for bone in il_teatrino_core::CanonicalBone::CORE_BONES.map(|b| b.crosswalk_name()) {
            assert!(actual[bone].abs_diff_eq(expected[bone], 1e-5), "{pose} {bone}");
        }
    }
}

const RPG: [(&str, &str); 17] = [
    ("pelvis", "Body"),
    ("spine", "Abdomen"),
    ("chest", "Torso"),
    ("neck", "Neck"),
    ("head", "Head"),
    ("upper_arm.L", "UpperArm.L"),
    ("forearm.L", "LowerArm.L"),
    ("hand.L", "Fist.L"),
    ("upper_arm.R", "UpperArm.R"),
    ("forearm.R", "LowerArm.R"),
    ("hand.R", "Fist.R"),
    ("thigh.L", "UpperLeg.L"),
    ("shin.L", "LowerLeg.L"),
    ("foot.L", "Foot.L"),
    ("thigh.R", "UpperLeg.R"),
    ("shin.R", "LowerLeg.R"),
    ("foot.R", "Foot.R"),
];

#[test]
fn feet_beside_the_body_follow_the_shins() {
    let mut source = renamed(&RPG, None);
    for foot in ["Foot.L", "Foot.R"] {
        reparent(&mut source, foot, "Armature");
    }
    // The clip moves the feet on their own, as a rig with inverse kinematics does.
    add_clip(&mut source, "Body", &["Abdomen", "UpperArm.L", "UpperLeg.R", "LowerLeg.R", "Foot.L", "Foot.R"], 40.);
    let (out, summary) = convert(&source);
    assert_eq!(summary.convention, "Quaternius RPG");
    same_motion(&source, &out, summary.space.world);
    poses_like_the_mannequin(&out);
    let tree = Tree::new(&out.doc).unwrap();
    for side in ["L", "R"] {
        let [shin, foot, native] = [format!("shin.{side}"), format!("foot.{side}"), format!("Foot.{side}")].map(|n| node(&out.doc, &n));
        assert_eq!((tree.parents[native], tree.parents[foot]), (Some(foot), Some(shin)));
    }

    // Any other place is still a mistake, and so is a helper that moves no skin.
    let mut wrong = source.clone();
    reparent(&mut wrong, "Foot.L", "Fist.L");
    assert!(canonicalize(&mut wrong, &[]).err().unwrap().contains("not below shin.L"));
    let mut wrong = source.clone();
    reparent(&mut wrong, "Fist.L", "Armature");
    assert!(canonicalize(&mut wrong, &[]).err().unwrap().contains("not below forearm.L"));
    let mut wrong = source.clone();
    reparent(&mut wrong, "Body", "Foot.L");
    let error = canonicalize(&mut wrong, &[]).err().unwrap();
    assert!(error.contains("not below shin.L"), "{error}");
    let mut helper = source.clone();
    let (root, target) = (node(&helper.doc, "Armature"), list(&helper.doc, "nodes").len());
    list_mut(&mut helper.doc, "nodes").push(json!({"name": "FootTarget"}));
    list_mut(&mut helper.doc["nodes"][root], "children").push(json!(target));
    let error = canonicalize(&mut helper, &[(il_teatrino_core::CanonicalBone::LeftFoot, "FootTarget".into())]).err().unwrap();
    assert!(error.contains("not below shin.L"), "{error}");
}

#[test]
fn blender_deform_joints_are_recognized() {
    let names: Vec<_> = RPG
        .iter()
        .map(|(control, _)| match *control {
            "pelvis" => (*control, "DEF-hips".to_owned()),
            "spine" => (*control, "DEF-spine.001".to_owned()),
            "chest" => (*control, "DEF-spine.003".to_owned()),
            other => (other, format!("DEF-{other}")),
        })
        .collect();
    let names: Vec<_> = names.iter().map(|(c, n)| (*c, n.as_str())).collect();
    let mut source = renamed(&names, Some("DEF-f_index"));
    add_clip(&mut source, "DEF-hips", &["DEF-spine.001", "DEF-upper_arm.L", "DEF-shin.R", "DEF-f_index.02.L"], 40.);
    let (out, summary) = convert(&source);
    assert_eq!((summary.convention, summary.fingers, summary.finger_controls), ("Blender deform joints", 2, 6));
    same_motion(&source, &out, summary.space.world);
    poses_like_the_mannequin(&out);
    fingers_curl(&out, 2);
}
