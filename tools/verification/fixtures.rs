//! Portable checks using only the repository's two models and the editor's pose definitions.
#[allow(dead_code, reason = "each test file uses a part of it")]
mod support;

use glam::{DMat3, DVec3, Mat4, Vec3};
use gltf::{Gltf, binary::Glb, image::Source};
use il_teatrino_core::HandProfile;
use il_teatrino_model::rig::{DIGITS, RigProfile};
use model_tools::{document::Model, scene::Tree};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::Path;
use std::process::Command;
use support::{AVATAR, MANNEQUIN, POSES, model, poses, world_matrices};

const PROFILE_TOOL: &str = env!("CARGO_BIN_EXE_rocketbox-profile");

#[test]
fn jackdaw_versions() {
    let settings: toml::Table = toml::from_str(include_str!("../../jackdaw.toml")).unwrap();
    let lock: toml::Table = toml::from_str(include_str!("../../Cargo.lock")).unwrap();
    for (package, field) in [("jackdaw_extension", "version"), ("bevy", "bevy")] {
        let mut found = lock["package"].as_array().unwrap().iter().filter(|p| p["name"].as_str() == Some(package));
        let version = found.next().expect("missing SDK package")["version"].as_str().unwrap();
        assert!(found.next().is_none(), "multiple locked versions of {package}");
        let expected = settings["jackdaw"][field].as_str().unwrap();
        let actual = if package == "bevy" { version.rsplit_once('.').unwrap().0 } else { version };
        assert_eq!(actual, expected, "{package} version differs from jackdaw.toml");
    }
}

#[test]
fn mannequin_bind_pose() {
    let model = Gltf::open(model(MANNEQUIN)).unwrap();
    let world = world_matrices(&model, "");
    let mut skins = model.skins();
    let skin = skins.next().unwrap();
    assert!(skins.next().is_none());
    let parents: HashMap<_, _> = model.nodes().flat_map(|n| n.children().map(move |child| (child.index(), n.name()))).collect();
    let expected = [
        ("pelvis", None),
        ("spine", Some("pelvis")),
        ("chest", Some("spine")),
        ("neck", Some("chest")),
        ("head", Some("neck")),
        ("upper_arm.L", Some("chest")),
        ("forearm.L", Some("upper_arm.L")),
        ("hand.L", Some("forearm.L")),
        ("upper_arm.R", Some("chest")),
        ("forearm.R", Some("upper_arm.R")),
        ("hand.R", Some("forearm.R")),
        ("thigh.L", Some("pelvis")),
        ("shin.L", Some("thigh.L")),
        ("foot.L", Some("shin.L")),
        ("thigh.R", Some("pelvis")),
        ("shin.R", Some("thigh.R")),
        ("foot.R", Some("shin.R")),
    ];
    let inverses = skin.reader(|_| model.blob.as_deref()).read_inverse_bind_matrices().unwrap();
    assert_eq!(skin.joints().len(), expected.len());
    assert_eq!(inverses.len(), expected.len());
    for ((joint, inverse), (name, parent)) in skin.joints().zip(inverses).zip(expected) {
        assert_eq!(joint.name(), Some(name));
        if parent.is_some() {
            assert_eq!(parents[&joint.index()], parent, "{name}");
        }
        let bind = world[name] * Mat4::from_cols_array_2d(&inverse);
        assert!(bind.abs_diff_eq(Mat4::IDENTITY, 1e-5), "bad inverse bind matrix for {name}");
    }
}

#[test]
fn neck_and_spine_isolation() {
    let model = Gltf::open(model(AVATAR)).unwrap();
    let rest = world_matrices(&model, "");
    for (pose, parts) in [("neck=10,30,-15", ["Hand", "Clavicle"]), ("spine=10,30,-15", ["Thigh", "Foot"])] {
        let moved = world_matrices(&model, pose);
        assert!(!moved["Bip01 Head"].abs_diff_eq(rest["Bip01 Head"], 1e-6));
        for part in parts {
            for side in ["L", "R"] {
                let name = format!("Bip01 {side} {part}");
                assert!(moved[name.as_str()].abs_diff_eq(rest[name.as_str()], 1e-6), "{pose} moved {name}");
            }
        }
    }
}

#[test]
fn editor_pose_limb_directions() {
    let model = Gltf::open(model(AVATAR)).unwrap();
    for pose in POSES {
        let spec = poses::canonical_pose_spec(pose).unwrap();
        assert!(!spec.is_empty());
        let world = world_matrices(&model, spec);
        for (side, lateral) in [("L", Vec3::X), ("R", Vec3::NEG_X)] {
            let pivot = |part| world[format!("Bip01 {side} {part}").as_str()].w_axis.truncate();
            for (control, start, end, axis) in [
                ("upper_arm", "UpperArm", "Forearm", lateral),
                ("forearm", "Forearm", "Hand", lateral),
                ("thigh", "Thigh", "Calf", Vec3::NEG_Y),
                ("shin", "Calf", "Foot", Vec3::NEG_Y),
            ] {
                let delta = pivot(end) - pivot(start);
                let target = world[format!("{control}.{side}").as_str()].transform_vector3(axis);
                assert!(delta.length() > 0. && delta.abs_diff_eq(target * delta.length(), 1e-5), "{pose} {control}.{side}");
            }
        }
    }
}

#[test]
fn hand_profiles_match_the_skin() {
    for (file, measured) in [(AVATAR, true), (MANNEQUIN, false)] {
        let source = Model::read(&model(file)).unwrap();
        let worlds = Tree::new(&source.doc).unwrap().rest(&source.doc);
        let rig = RigProfile::from_tag(&source.doc["scenes"][0]["extras"]["il_teatrino"]).unwrap_or_default();
        let (points, triangles) = (support::skinned(&source, &worlds), support::triangles(&source));
        for side in ["L", "R"] {
            let frame = worlds[support::node(&source.doc, &format!("hand.{side}"))];
            let joint = |name: &String| (frame.inverse() * worlds[support::node(&source.doc, name)]).as_mat4();
            let hand = HandProfile::measure(side == "L", DIGITS.map(|d| rig.fingers.get(&format!("{d}.{side}")).map(|names| names.each_ref().map(joint))))
                .with_palm(rig.palm_depth_m);
            assert_eq!((hand.measured, hand.digits.iter().all(Option::is_some)), (measured, measured), "{file}");
            // A straight handle touches the highest skin across the palm.
            let depth = hand.palm.dot(hand.normal);
            let up = frame.transform_vector3(hand.normal.as_dvec3());
            let skin = (-5..=5)
                .flat_map(|k| {
                    let start = hand.palm - hand.normal * depth + hand.across * hand.width * k as f32 / 10.;
                    let start = frame.transform_point3(start.as_dvec3());
                    triangles.iter().filter_map(|t| hit(start, up, t.map(|i| points[i]))).filter(|d| *d < 0.1).collect::<Vec<_>>()
                })
                .fold(0., f64::max);
            assert!((skin - f64::from(depth)).abs() < 0.002, "{file} {side}: skin at {skin}, palm at {depth}");
        }
    }
}

/// Distance along a ray to a triangle.
fn hit(start: DVec3, direction: DVec3, [a, b, c]: [DVec3; 3]) -> Option<f64> {
    let [x, y, z] = DMat3::from_cols(b - a, c - a, -direction).inverse().mul_vec3(start - a).to_array();
    (x >= 0. && y >= 0. && x + y <= 1. && z > 0.).then_some(z)
}

#[test]
fn textures_and_credits() {
    let path = model(AVATAR);
    let dir = path.parent().unwrap();
    for filename in ["CREDITS.md", "LICENSE-ROCKETBOX.md"] {
        assert!(!fs::read_to_string(dir.join(filename)).unwrap().trim().is_empty(), "{filename}");
    }
    let model = Gltf::open(&path).unwrap();
    let textures: BTreeSet<_> = model
        .images()
        .map(|image| match image.source() {
            Source::Uri { uri, .. } => dir.join(uri),
            _ => panic!("expected external textures"),
        })
        .collect();
    let files: BTreeSet<_> = fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|ext| ext == "ktx2")).collect();
    assert_eq!(textures.len(), 7);
    assert_eq!(textures, files);
    for path in textures {
        // Reader validates the signature and the byte range of every level.
        let texture = ktx2::Reader::new(fs::read(&path).unwrap()).unwrap();
        assert!(texture.levels().len() > 1 && texture.levels().all(|level| !level.data.is_empty()), "invalid mipmaps in {}", path.display());
    }
}

#[test]
fn rocketbox_profile() {
    let glb = Glb::from_reader(fs::File::open(model(AVATAR)).unwrap()).unwrap();
    let mut doc: Value = serde_json::from_slice(&glb.json).unwrap();
    let tag = &mut doc["scenes"][0]["extras"]["il_teatrino"];
    let family = tag["family"].as_str().unwrap().to_owned();
    let rig = tag["rig"].take();
    let generate = |family: &str| -> Value {
        use std::process::Stdio;
        let mut child = Command::new(PROFILE_TOOL).args(["--profile", family]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        serde_json::to_writer(child.stdin.take().unwrap(), &doc).unwrap();
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success());
        serde_json::from_slice(&output.stdout).unwrap()
    };
    assert_eq!(generate(&family), rig);
    assert_eq!(rig["fingers"].as_object().unwrap().len(), 10);
    assert_eq!(rig["fingers"]["index.R"], json!(["Bip01 R Finger1", "Bip01 R Finger11", "Bip01 R Finger12"]));
    assert_eq!(rig["eyes"], json!(["Bip01 LEye", "Bip01 REye"]));
    let aliases = rig["aliases"].as_object().unwrap();
    assert_eq!(aliases.len(), 67);
    for channel in ["JawOpen", "PP"] {
        assert!(aliases.values().any(|value| value == channel));
    }
    assert!(rig["in_place_clips"].as_array().unwrap().contains(&json!("walk")));
    assert_eq!(generate("")["in_place_clips"], json!([]));
    assert_eq!(generate("example_child")["height_m"], 1.4);
}

#[test]
fn upgrade_only_adds_rig_to_a_copy() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("legacy.glb");
    let out = tmp.path().join("updated");
    let target = out.join("legacy.glb");
    let upgrade = |path: &Path| Command::new(PROFILE_TOOL).arg("--out").arg(&out).arg(path).output().unwrap();

    let mut glb = Glb::from_reader(fs::File::open(model(AVATAR)).unwrap()).unwrap();
    let expected: Value = serde_json::from_slice(&glb.json).unwrap();
    let mut legacy = expected.clone();
    legacy["scenes"][0]["extras"]["il_teatrino"].as_object_mut().unwrap().remove("rig").unwrap();
    glb.json = serde_json::to_vec(&legacy).unwrap().into();
    let original = glb.to_vec().unwrap();
    fs::write(&source, &original).unwrap();
    let result = upgrade(&source);
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    assert_eq!(fs::read(&source).unwrap(), original);
    let updated = Glb::from_reader(fs::File::open(&target).unwrap()).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&updated.json).unwrap(), expected);
    assert_eq!(updated.bin, glb.bin);

    fs::write(&target, b"keep").unwrap();
    assert!(!upgrade(&source).status.success());
    assert_eq!(fs::read(target).unwrap(), b"keep");
    let other = model(MANNEQUIN);
    assert!(!upgrade(&other).status.success());
    assert!(!out.join(other.file_name().unwrap()).exists());
}
