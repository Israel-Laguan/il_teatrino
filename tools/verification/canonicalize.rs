//! Convert rigs that differ from the shipped models only in how they are stored, and expect the shipped models back.
mod compressed;
#[allow(dead_code, reason = "each test file uses a part of it")]
mod support;

use glam::{DMat4, DVec3};
use gltf::Gltf;
use model_tools::array::Array;
use model_tools::canonicalize::{Summary, canonicalize};
use model_tools::document::{Model, index, list, remove};
use model_tools::scene::{Clip, Tree, difference};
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
    for t in [0., 0.13, 0.4, 0.77, 1.] {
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
        for key in ["POSITION", "NORMAL", "JOINTS_0", "WEIGHTS_0"] {
            assert_eq!(shipped.array(&a["attributes"][key]), out.array(&b["attributes"][key]), "{key}");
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

    // Damaged data is an error, not a crash.
    let mut broken = packed.clone();
    let middle = broken.len() / 3;
    broken[middle..middle + 4000].fill(0xff);
    let _ = Model::parse(&broken, Path::new(""));
    assert!(Model::parse(&packed[..packed.len() / 2], Path::new("")).is_err());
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
