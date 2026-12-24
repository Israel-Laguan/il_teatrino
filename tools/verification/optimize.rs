//! Shrink original and converted models with every profile and check what is left.
#[allow(dead_code, reason = "each test file uses a part of it")]
mod support;

use glam::{DQuat, DVec3};
use image::{DynamicImage, ImageFormat, Rgb, RgbImage};
use model_tools::array::Array;
use model_tools::canonicalize::canonicalize;
use model_tools::document::{Image, Model, index, list, list_mut};
use model_tools::optimize::{Outcome, PROFILES, Profile, compare, optimize};
use model_tools::scene::{Clip, Tree, local};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;
use std::process::{Command, Output};
use support::*;

/// Three seconds of recorded motion, 30 keys each second for every joint, most of them still.
fn record(model: &mut Model, moving: &[&str]) {
    let joints: Vec<_> = list(&model.doc["skins"][0], "joints").iter().filter_map(index).collect();
    let input = model.push("SCALAR", Array::floats(1, (0..=90).map(|k| k as f32 / 30.).collect()));
    model.doc["accessors"][input]["min"] = json!([0.]);
    let (mut channels, mut samplers) = (Vec::new(), Vec::new());
    for (n, joint) in joints.into_iter().enumerate() {
        let node = &model.doc["nodes"][joint];
        let rest = local(node).to_scale_rotation_translation().1;
        let moves = moving.iter().any(|m| node["name"] == *m);
        let angle = |k: i32| if moves { 0.4 * (f64::from(k) / 14. + n as f64).sin() } else { 0. };
        let values = (0..=90).flat_map(|k| (rest * DQuat::from_rotation_x(angle(k))).as_quat().to_array()).collect();
        let output = model.push("VEC4", Array::floats(4, values));
        channels.push(json!({"sampler": n, "target": {"node": joint, "path": "rotation"}}));
        samplers.push(json!({"input": input, "output": output}));
    }
    list_mut(&mut model.doc, "animations").push(json!({"name": "recorded", "channels": channels, "samplers": samplers}));
}

/// The model as a reader of its file sees it.
fn stored(model: &Model) -> Model {
    let dir = tempfile::tempdir().unwrap();
    Model::read(&model.export("stored.glb").unwrap().0.write(dir.path()).unwrap()).unwrap()
}

/// Both characters before and after conversion, with a recorded clip.
fn models() -> Vec<(&'static str, Model)> {
    let mut avatar = native_rocketbox();
    record(&mut avatar, &["Bip01 Spine1", "Bip01 R UpperArm", "Bip01 R Forearm", "Bip01 Head"]);
    let mut mannequin = mixamo_mannequin(Storage::Armature);
    record(&mut mannequin, &["mixamorig:Spine2", "mixamorig:LeftArm", "mixamorig:LeftLeg"]);
    let converted = [&avatar, &mannequin].map(|m| {
        let mut m = m.clone();
        canonicalize(&mut m, &[]).unwrap();
        m
    });
    let [avatar2, mannequin2] = converted;
    let models = [("avatar", avatar), ("mannequin", mannequin), ("converted avatar", avatar2), ("converted mannequin", mannequin2)];
    models.map(|(name, m)| (name, stored(&m))).to_vec()
}

/// The result as a reader of the file sees it.
fn shrink(source: &Model, profile: &Profile, simplify: bool) -> Result<(Model, Outcome), String> {
    let dir = tempfile::tempdir().unwrap();
    let (export, outcome) = optimize(source, "small.glb", profile, simplify)?;
    assert_eq!(outcome.after.passed, outcome.before.passed);
    Ok((Model::read(&export.write(dir.path())?)?, outcome))
}

fn primitives(model: &Model) -> impl Iterator<Item = &Value> {
    list(&model.doc, "meshes").iter().flat_map(|m| list(m, "primitives"))
}

/// Largest movement of a vertex in the source's units, found by skinning both models.
fn drift(a: &Model, b: &Model) -> f64 {
    let clips = [a, b].map(|m| Clip::new(m, &m.doc["animations"][0]).unwrap());
    let trees = [a, b].map(|m| Tree::new(&m.doc).unwrap());
    let at = |i: usize, t: f64| skinned([a, b][i], &trees[i].worlds(clips[i].locals(t)));
    [0., 0.31, 0.77, 1.234, 2.05, 2.9, 3.].into_iter().map(|t| distance(&at(0, t), &at(1, t))).fold(0., f64::max)
}

#[test]
fn every_profile_keeps_its_clip_promise() {
    for (name, source) in models() {
        let (mut smallest, mut lossless_keys) = (usize::MAX, usize::MAX);
        for profile in &PROFILES {
            let (out, outcome) = shrink(&source, profile, false).unwrap_or_else(|e| panic!("{name} {}: {e}", profile.name));
            let (clip, moved) = (&outcome.clips[0], drift(&source, &out));
            assert!(clip.error <= profile.clip_error, "{name}");
            // Skin further than 10 cm from its joint may move a little more than the joint.
            assert!(moved <= profile.clip_error * 3. + 1e-6, "{name} {}: {moved}", profile.name);
            // Stored models are already compact, so only a lossy profile has to save something.
            assert!(outcome.bytes.1 + usize::from(profile.clip_error > 0.) <= outcome.bytes.0, "{name} {}: {:?}", profile.name, outcome.bytes);
            // A stronger profile never makes a larger file, and the strongest one drops half of the recorded keys.
            assert!(outcome.bytes.1 <= smallest, "{name} {}", profile.name);
            smallest = outcome.bytes.1;
            assert!(profile.name != "background" || clip.keys.1 * 100 < lossless_keys * 55, "{name}: {:?}", clip.keys);
            lossless_keys = lossless_keys.min(clip.keys.1);
            let end = |m: &Model| Clip::new(m, &m.doc["animations"][0]).unwrap().times().into_iter().fold(0., f64::max);
            assert_eq!(end(&source), end(&out));

            // Without --simplify the mesh decodes to the same numbers.
            assert_eq!(primitives(&source).count(), primitives(&out).count());
            for (a, b) in primitives(&source).zip(primitives(&out)) {
                let same = |a: &Value, b: &Value| source.array(a).unwrap() == out.array(b).unwrap();
                assert!(same(&a["indices"], &b["indices"]));
                let sets = |p: &Value| [vec![p["attributes"].clone()], list(p, "targets").to_vec()].concat();
                for (a, b) in sets(a).iter().zip(sets(b)) {
                    assert_eq!(a.as_object().unwrap().len(), b.as_object().unwrap().len());
                    assert!(a.as_object().unwrap().iter().all(|(k, v)| same(v, &b[k])));
                }
            }
            if profile.name == "lossless" {
                assert!(outcome.lossy.is_empty() && source.images.iter().zip(&out.images).all(|(a, b)| a.bytes == b.bytes));
                assert!(moved < 1e-9, "{name}: {moved}");
            }
        }
    }
}

/// Everything stored for each vertex of a primitive.
fn vertices(model: &Model, p: &Value) -> Vec<Vec<u64>> {
    let sets = std::iter::once(&p["attributes"]).chain(list(p, "targets"));
    let arrays: Vec<_> = sets.flat_map(|s| s.as_object().unwrap().values()).map(|v| model.array(v).unwrap()).collect();
    (0..arrays[0].len()).map(|v| arrays.iter().flat_map(|a| (0..a.width).map(|c| a.get(v, c).to_bits())).collect()).collect()
}

/// Edges that only one triangle uses. A crack adds some.
fn open_edges(model: &Model, p: &Value) -> BTreeSet<[[u64; 3]; 2]> {
    let (position, indices) = (model.array(&p["attributes"]["POSITION"]).unwrap(), model.array(&p["indices"]).unwrap().indices());
    let mut count = BTreeMap::new();
    for t in indices.as_chunks::<3>().0 {
        for (a, b) in [(0, 1), (1, 2), (2, 0)] {
            let mut edge = [t[a], t[b]].map(|v| std::array::from_fn(|c| position.get(v as usize, c).to_bits()));
            edge.sort_unstable();
            *count.entry(edge).or_insert(0) += 1;
        }
    }
    count.into_iter().filter(|(_, n)| *n == 1).map(|(e, _)| e).collect()
}

#[test]
fn simplify_spares_head_and_hands_and_leaves_no_cracks() {
    for (name, source) in models() {
        assert!(shrink(&source, &PROFILES[0], true).is_err_and(|e| e.contains("lossless")));
        for profile in &PROFILES[1..] {
            let result = shrink(&source, profile, true);
            if name.ends_with("avatar") && profile.name == "cinematic" {
                // Its few triangles cannot lose a quarter within 3 mm, and the export says so.
                assert!(result.is_err_and(|e| e.contains("more than the")));
                continue;
            }
            let (out, outcome) = result.unwrap_or_else(|e| panic!("{name} {}: {e}", profile.name));
            let mesh = outcome.mesh.unwrap();
            let share = |r: (usize, usize, usize)| r.1 as f64 / r.0 as f64;
            assert!(mesh.regions && mesh.body.1 <= mesh.body.2 && mesh.detail.1 <= mesh.detail.2);
            assert!(share(mesh.body) + 0.1 < share(mesh.detail), "{name} {}: {mesh}", profile.name);
            assert_eq!(outcome.after.inventory.triangles as usize, mesh.body.1 + mesh.detail.1);
            for (a, b) in primitives(&source).zip(primitives(&out)) {
                let known: BTreeSet<_> = vertices(&source, a).into_iter().collect();
                assert!(vertices(&out, b).iter().all(|v| known.contains(v)), "{name}: a vertex lost its weights, morphs or coordinates");
                let (before, after) = (open_edges(&source, a), open_edges(&out, b));
                assert!(after.is_subset(&before), "{name} {}: {} cracks", profile.name, after.difference(&before).count());
            }
        }
    }
}

fn picture(w: u32, h: u32, pixel: impl Fn(u32, u32) -> [u8; 3], format: ImageFormat) -> Image {
    let mut bytes = Vec::new();
    DynamicImage::from(RgbImage::from_fn(w, h, |x, y| Rgb(pixel(x, y)))).write_to(&mut Cursor::new(&mut bytes), format).unwrap();
    Image { bytes, uri: None }
}

/// The mannequin with one large texture for each role, and one nobody uses.
fn textured() -> Model {
    let mut source = Model::read(&model(MANNEQUIN)).unwrap();
    let stripes = |x: u32, _| if x.is_multiple_of(2) { [0; 3] } else { [255; 3] };
    let tilted = |x: u32, _| if x.is_multiple_of(2) { [218, 128, 218] } else { [37, 128, 218] };
    source.images = vec![
        picture(1200, 600, stripes, ImageFormat::Jpeg),
        picture(1200, 600, tilted, ImageFormat::Png),
        picture(1200, 600, stripes, ImageFormat::Png),
        picture(1200, 600, stripes, ImageFormat::Png),
    ];
    source.doc["images"] = json!([{"name": "color"}, {"name": "normal"}, {"name": "rough"}, {"name": "unused"}]);
    source.doc["textures"] = json!([{"source": 2}, {"source": 0}, {"source": 1}]);
    source.doc["materials"].as_array_mut().unwrap().iter_mut().for_each(|m| *m = json!({}));
    source.doc["materials"][0] = json!({
        "normalTexture": {"index": 2},
        "pbrMetallicRoughness": {"baseColorTexture": {"index": 1}, "metallicRoughnessTexture": {"index": 0}},
    });
    source
}

#[test]
fn textures_shrink_by_role() {
    let (out, outcome) = shrink(&textured(), &PROFILES[3], false).unwrap();
    assert_eq!(outcome.lossy.iter().filter(|l| l.contains("1200x600 to 512x256")).count(), 3);
    assert_eq!(out.images.len(), 3);
    let middle = |slot: &Value| {
        let image = index(&out.doc["textures"][index(&slot["index"]).unwrap()]["source"]).unwrap();
        image::load_from_memory(&out.images[image].bytes).unwrap().to_rgb8()
    };
    let average = |i: &RgbImage| i.pixels().map(|p| f64::from(p.0[0])).sum::<f64>() / f64::from(i.width() * i.height());
    let material = &out.doc["materials"][0];
    // Half black and half white is light at 50%, which sRGB stores as 188. Data stays at the plain average.
    let color = average(&middle(&material["pbrMetallicRoughness"]["baseColorTexture"]));
    let data = average(&middle(&material["pbrMetallicRoughness"]["metallicRoughnessTexture"]));
    assert!((color - 187.).abs() < 4. && (data - 127.5).abs() < 2., "{color} {data}");
    for p in middle(&material["normalTexture"]).pixels() {
        let n = DVec3::from_array(p.0.map(|v| f64::from(v) / 127.5 - 1.));
        assert!((n.length() - 1.).abs() < 0.02, "{n}");
    }

    // KTX2: the levels that stay are copied.
    let source = Model::read(&model(AVATAR)).unwrap();
    let profile = Profile { name: "tiny", texture: Some(128), clip_error: 0., mesh: None };
    let (out, _) = shrink(&source, &profile, false).unwrap();
    for (old, new) in source.images.iter().zip(&out.images) {
        let [old, new] = [old, new].map(|i| ktx2::Reader::new(&i.bytes).unwrap());
        assert_eq!((new.header().pixel_width, new.header().level_count), (128, 8));
        assert_eq!((new.header().format, new.transfer_function()), (old.header().format, old.transfer_function()));
        assert!(old.levels().skip(2).map(|l| l.data).eq(new.levels().map(|l| l.data)));
    }
}

#[test]
fn a_worse_model_is_refused() {
    let mut source = textured();
    record(&mut source, &["upper_arm.L"]);
    let profile = &PROFILES[2];
    let (good, outcome) = shrink(&source, profile, false).unwrap();
    let tree = Tree::new(&source.doc).unwrap();
    let check = |change: &dyn Fn(&mut Model)| {
        let mut bad = good.clone();
        change(&mut bad);
        let after = bad.export("bad.glb").unwrap().1;
        let outcome = Outcome { after, profile: outcome.profile, before: outcome.before.clone(), bytes: (0, 0), lossy: vec![], clips: vec![], mesh: None };
        compare::check(&source, &bad, &tree, profile, &outcome, 1.)
    };
    assert_eq!(check(&|_| {}), Ok(()));
    type Case<'a> = (&'a str, &'a dyn Fn(&mut Model));
    let cases: [Case; 6] = [
        ("a clip would be lost", &|m| list_mut(&mut m.doc, "animations").clear()),
        ("would move a joint", &|m| m.doc["animations"][0]["channels"].as_array_mut().unwrap().clear()),
        ("lose a texture", &|m| drop(m.doc["materials"][0].as_object_mut().unwrap().remove("normalTexture"))),
        ("color space or format", &|m| m.images.swap(0, 1)),
        ("larger than 1024", &|m| m.images = source.images[..3].to_vec()),
        ("would be lost", &|m| {
            // The mannequin repeats its tag on a node.
            let untag = |v: &mut Value| drop(v.as_object_mut().unwrap().remove("extras"));
            untag(&mut m.doc["scenes"][0]);
            list_mut(&mut m.doc, "nodes").iter_mut().for_each(untag);
        }),
    ];
    for (expected, change) in cases {
        let error = check(change).unwrap_err();
        assert!(error.contains(expected), "{expected}: {error}");
    }
}

#[test]
fn the_command_lists_losses_and_never_overwrites() {
    let run = |args: &[&str]| -> Output { Command::new(env!("CARGO_BIN_EXE_optimize")).args(args).output().unwrap() };
    let (dir, file) = (tempfile::tempdir().unwrap(), model(MANNEQUIN));
    let (out, file) = (dir.path().join("out"), file.to_str().unwrap());
    let args = ["--profile", "midground", "--simplify", "--out", out.to_str().unwrap(), file];
    let dry = run(&[&args[..], &["--dry-run"]].concat());
    assert!(dry.status.success() && !out.exists());
    assert!(String::from_utf8_lossy(&dry.stdout).contains("lossy: mesh: body 16376 to"));

    let made = run(&[&args[..], &["--json"]].concat());
    let json: Value = serde_json::from_slice(&made.stdout).unwrap();
    let written = std::fs::read(json[0]["written"].as_str().unwrap()).unwrap();
    assert_eq!(json[0]["report"]["bytes"]["after"], written.len());
    let report = il_teatrino_model::inspect(&written, &|_| None).unwrap();
    assert_eq!(json[0]["report"]["after"], serde_json::to_value(report).unwrap());

    assert!(!run(&args).status.success(), "the file exists");
    assert_eq!(run(&["--profile", "huge", "--dry-run", file]).status.code(), Some(2));
    assert_eq!(run(&["--dry-run", file]).status.code(), Some(2));
}
