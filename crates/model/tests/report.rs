//! Inspection of the shipped models and of small broken ones.
use il_teatrino_core::CanonicalBone;
use il_teatrino_model::tag::{IlTeatrinoTag, parse_actor_tag};
use il_teatrino_model::{ModelReport, Status, inspect};
use serde_json::{Value, json};
use std::path::Path;

const TAG: &str = "il_teatrino_humanoid_v1";

fn shipped(file: &str) -> ModelReport {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/assets/models").join(file);
    inspect(&std::fs::read(&path).unwrap(), &|uri| std::fs::read(path.with_file_name(uri)).ok()).unwrap()
}

fn report(doc: &Value) -> ModelReport {
    inspect(doc.to_string().as_bytes(), &|_| None).unwrap()
}

fn codes(report: &ModelReport) -> Vec<&str> {
    report.problems.iter().map(|p| p.code).collect()
}

#[test]
fn mannequin() {
    let r = shipped("canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb");
    assert!(r.passed, "{r}");
    assert_eq!((r.inventory.skins.len(), r.inventory.skins[0].joints.len(), r.inventory.meshes.len()), (1, 17, 8));
    assert_eq!(r.inventory.morph_targets.len(), 10);
    assert!(r.inventory.images[0].size.is_some() && r.inventory.images[0].uri.is_none());
    assert_eq!(r.capabilities["posing"].status, Status::Verified);
    assert_eq!(r.capabilities["sockets"].evidence, "hand_l, hand_r, head_top");
    assert_eq!(r.capabilities["garments"].status, Status::Claimed);
    for absent in ["fingers", "face", "visemes", "gaze", "animation"] {
        assert_eq!(r.capabilities[absent].status, Status::Missing, "{absent}");
    }
}

#[test]
fn rocketbox_avatar() {
    let r = shipped("rocketbox/v2/Female_Adult_01.low.glb");
    assert!(r.passed, "{r}");
    assert_eq!(r.inventory.skins.iter().map(|s| s.joints.len()).collect::<Vec<_>>(), [80, 80]);
    assert_eq!(r.inventory.meshes.iter().map(|m| m.primitives.len()).sum::<usize>(), 3);
    assert_eq!(r.inventory.images.len(), 7);
    assert!(r.inventory.images.iter().all(|i| i.bytes.is_some() && i.size.is_some() && i.uri.is_some()));
    for present in ["posing", "fingers", "face", "visemes", "gaze", "animation"] {
        assert_eq!(r.capabilities[present].status, Status::Verified, "{present}");
        assert!(r.capabilities[present].missing.is_empty(), "{present}: {:?}", r.capabilities[present].missing);
    }
    assert_eq!(r.capabilities["sockets"].status, Status::Missing);
}

#[test]
fn scene_actor_takes_precedence_over_nested_humanoid() {
    let humanoid = json!({"schema":1,"kind":"canonical_humanoid","skeleton":TAG});
    let billboard = json!({"schema":1,"kind":"billboard","skeleton":TAG,"lod":2});
    let prop = json!({"schema":1,"kind":"prop","socket":"hand_r"});
    for (scene, kind, source) in [
        (billboard, "billboard", "scene_extras"),
        (prop, "canonical_humanoid", "node_extras"),
        (humanoid.clone(), "canonical_humanoid", "scene_extras"),
        (json!(humanoid.to_string()), "canonical_humanoid", "scene_extras"),
    ] {
        let r = report(&json!({
            "asset":{"version":"2.0"},
            "scenes":[{"nodes":[0],"extras":{"il_teatrino":scene}}],
            "nodes":[{"children":[1]},{"extras":{"il_teatrino":humanoid}}]
        }));
        assert_eq!((r.claim.kind.as_deref(), r.claim.source), (Some(kind), Some(source)));
    }
}

#[test]
fn invalid_tags_say_why() {
    for (tag, reason) in [
        (json!({"schema":2,"kind":"canonical_humanoid","skeleton":TAG}), "schema 2"),
        (json!({"schema":1,"kind":"canonical_humanoid","skeleton":"other"}), "skeleton \"other\""),
        (json!({"schema":1,"kind":"billboard","skeleton":TAG,"lod":1}), "lod 2"),
        (json!({"schema":1,"kind":"canonical_humanoid","skeleton":TAG,"lod":2}), "lod 0 or 1"),
        (json!({"schema":1,"kind":"robot"}), "kind \"robot\""),
        (json!("{"), "not a JSON object"),
    ] {
        let r = report(&json!({"asset":{"version":"2.0"},"scenes":[{"nodes":[],"extras":{"il_teatrino":tag}}]}));
        assert!(!r.passed && r.claim.kind.is_none());
        assert_eq!(codes(&r), ["invalid_tag"]);
        assert!(r.problems[0].message.contains(reason), "{}", r.problems[0].message);
    }
}

#[test]
fn untagged_unrigged_and_unreachable() {
    // The tag sits on a node outside scene 0.
    let tag = json!({"il_teatrino":{"schema":1,"kind":"canonical_humanoid","skeleton":TAG}});
    let r = report(&json!({"asset":{"version":"2.0"},"scenes":[{"nodes":[0]}],"nodes":[{},{"extras":tag}]}));
    assert!(r.claim.kind.is_none() && r.problems.is_empty() && !r.passed);
    assert_eq!(r.capabilities["posing"].status, Status::Missing);

    let r = report(&json!({"asset":{"version":"2.0"},"scenes":[{"nodes":[],"extras":tag}]}));
    assert_eq!(codes(&r), ["unrigged"]);

    let nodes = json!([{"name":"Hips"}, {"mesh":0,"skin":0}]);
    let rigged = json!({"asset":{"version":"2.0"},"scenes":[{"nodes":[0,1]}],"nodes":nodes,"meshes":[{"primitives":[]}],"skins":[{"joints":[0]}]});
    let posing = &report(&rigged).capabilities["posing"];
    assert_eq!((posing.status, posing.missing.len()), (Status::Unsupported, 17));
    assert!(posing.fix.contains("canonicalize"));

    let mut claimed = rigged;
    claimed["scenes"][0]["extras"] = tag;
    let r = report(&claimed);
    assert_eq!(codes(&r), ["invalid_controls"]);
    assert_eq!(r.capabilities["posing"].status, Status::Claimed);
}

#[test]
fn missing_files_unsupported_extensions_and_broken_input() {
    let r = report(&json!({
        "asset":{"version":"2.0"},"scenes":[{}],"extensionsUsed":["EXT_texture_webp"],
        "buffers":[{"uri":"model.bin","byteLength":4},{"uri":"data:,","byteLength":0}],
        "images":[{"uri":"skin%20tone.png"}]
    }));
    assert_eq!(codes(&r), ["unsupported_extension", "missing_resource", "missing_resource"]);
    assert!(r.problems[1].message.contains("model.bin") && r.problems[2].message.contains("skin%20tone.png"));

    let asked = std::cell::RefCell::new(Vec::new());
    let doc = json!({"asset":{"version":"2.0"},"scenes":[{}],"images":[{"uri":"skin%20tone.png"}]}).to_string();
    let _ = inspect(doc.as_bytes(), &|uri| {
        asked.borrow_mut().push(uri.to_owned());
        None
    });
    assert_eq!(asked.into_inner(), ["skin tone.png"]);

    for bad in [b"".as_slice(), b"glTF", b"{}", b"[1]", br#"{"asset":{"version":"2.0"}}"#] {
        assert!(inspect(bad, &|_| None).is_err());
    }
    // Indices that point nowhere, and a node that is its own parent.
    let r = report(&json!({"asset":{"version":"2.0"},"scenes":[{"nodes":[0,7]}],"nodes":[{"children":[0,9]}],"skins":[{"joints":[5]}]}));
    assert!(codes(&r).contains(&"invalid_gltf"));
}

/// The 17 controls in one skin, with a tag and the given morph targets on a mesh of the scene.
fn humanoid(morphs: &[&str]) -> Value {
    let bones = CanonicalBone::CORE_BONES;
    let children = |b| bones.iter().enumerate().filter(|(_, c)| c.parent() == Some(b)).map(|(i, _)| i).collect::<Vec<_>>();
    let mut nodes: Vec<_> = bones.iter().map(|b| json!({"name": b.crosswalk_name(), "children": children(*b)})).collect();
    nodes.push(json!({"mesh": 0, "skin": 0}));
    let targets: Vec<_> = morphs.iter().map(|_| json!({})).collect();
    let mesh =
        |names: &[&str]| json!({"primitives":[{"attributes":{"POSITION":0,"JOINTS_0":1,"WEIGHTS_0":2}, "targets":targets}], "extras":{"targetNames":names}});
    json!({
        "asset":{"version":"2.0"}, "nodes":nodes, "skins":[{"joints":(0..17).collect::<Vec<_>>()}],
        "scenes":[{"nodes":[0,17], "extras":{"il_teatrino":{"schema":1,"kind":"canonical_humanoid","skeleton":TAG}}}],
        // Nothing in the scene uses the second mesh.
        "buffers":[{"byteLength":60,"uri":format!("data:,{}{}", "%00".repeat(48), "%FF%00%00%00".repeat(3))}],
        "bufferViews":[{"buffer":0,"byteLength":48}, {"buffer":0,"byteOffset":48,"byteLength":12}],
        "accessors":[
            {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[0,0,0]},
            {"bufferView":0,"byteOffset":36,"componentType":5121,"count":3,"type":"VEC4"},
            {"bufferView":1,"componentType":5121,"normalized":true,"count":3,"type":"VEC4"}
        ],
        "meshes":[mesh(morphs), mesh(&["EyeBlinkLeft"; 15][..morphs.len()])],
    })
}

#[test]
fn capabilities_need_the_scene_to_use_the_data() {
    let mut doc = humanoid(&["PP", "aaLeft", "JawOpen"]);
    // The same turn as [0, 0, 0, 1].
    doc["nodes"][3]["rotation"] = json!([0., 0., 0., -1.]);
    let r = report(&doc);
    assert_eq!(r.capabilities["posing"].status, Status::Verified, "{r}");
    assert_eq!((r.capabilities["visemes"].status, r.capabilities["visemes"].missing.len()), (Status::Claimed, 14));
    assert_eq!(r.capabilities["face"].status, Status::Claimed);
    assert!(r.capabilities["face"].missing.contains(&"EyeBlink".to_owned()) && r.inventory.morph_targets.contains("EyeBlinkLeft"));

    // Neither does a skin that no mesh uses.
    let mut loose = doc.clone();
    loose["nodes"][17].as_object_mut().unwrap().remove("skin");
    let r = report(&loose);
    assert!(r.capabilities["posing"].status == Status::Missing && codes(&r).contains(&"unrigged"), "{r}");

    // Controls that no skin joint hangs from move nothing.
    doc["skins"][0]["joints"] = json!([0]);
    let r = report(&doc);
    assert_eq!(r.capabilities["posing"].status, Status::Claimed);
    assert!(r.problems.iter().any(|p| p.message.starts_with("no skin follows spine")), "{r}");

    let mut doc = humanoid(&il_teatrino_model::channels::GAZE);
    assert_eq!(report(&doc).capabilities["gaze"].status, Status::Claimed);
    let tag = &mut doc["scenes"][0]["extras"]["il_teatrino"];
    tag["rig"] = json!({"eyes": ["neck", "head"]});
    tag["sockets"] = json!({"hand_r": {"joint": "hand.L"}, "belt": {"joint": "pelvis"}});
    let r = report(&doc);
    assert_eq!(r.capabilities["gaze"].status, Status::Verified);
    assert_eq!(r.capabilities["sockets"].missing, ["hand_r (attached to hand.R, not hand.L)"]);
    doc["scenes"][0]["extras"]["il_teatrino"]["rig"]["mouth_bones"] = json!(["head"]);
    let r = report(&doc);
    assert!(!r.passed && codes(&r) == ["invalid_rig"] && r.problems[0].message.contains("use head for more than one part"), "{r}");
}

#[test]
fn numbers_that_do_not_fit_fall_back() {
    let tag = json!({"il_teatrino":{"schema":1,"kind":"canonical_humanoid","skeleton":TAG,"head_scale":[1e300,2,3],"prop_scale":-1e300}});
    let Some(IlTeatrinoTag::CanonicalHumanoid { head_scale, prop_scale, .. }) = parse_actor_tag(&tag.to_string()) else { panic!() };
    assert_eq!((head_scale, prop_scale), ([1., 2., 3.], 1.));
}

#[test]
fn damaged_resources_and_required_extensions() {
    let mut doc = humanoid(&[]);
    doc["images"] = json!([{"uri":"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAAD"}, {"bufferView":0}, {"uri":"noise.png"}]);
    // The second buffer holds the header of a 2 by 3 image.
    doc["buffers"] = json!([
        {"byteLength":4}, {"byteLength":24,"uri":"image.bin"}, {"byteLength":9,"uri":"data:,short"},
        {"byteLength":9,"extensions":{"EXT_meshopt_compression":{"fallback":true}}},
        {"byteLength":9,"extensions":{"EXT_meshopt_compression":{"fallback":false}}},
        // Not marked, but its only view is compressed.
        {"byteLength":9},
        // The compressed data of its view is nowhere.
        {"byteLength":9},
        // Marked, but an ordinary view reads it.
        {"byteLength":9,"extensions":{"EXT_meshopt_compression":{"fallback":true}}}
    ]);
    doc["bufferViews"] = json!([{"buffer":1,"byteLength":24}, {"buffer":2,"byteLength":10}, {"buffer":5,"byteLength":9,"extensions":{"EXT_meshopt_compression":{"buffer":1,"byteLength":1}}},
        {"buffer":6,"byteLength":9,"extensions":{"EXT_meshopt_compression":{}}}, {"buffer":7,"byteLength":9},
        {"byteLength":9,"extensions":{"EXT_meshopt_compression":{"buffer":2,"byteLength":10}}}]);
    let png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x02\0\0\0\x03".to_vec();
    let r = inspect(doc.to_string().as_bytes(), &|uri| Some(if uri == "image.bin" { png.clone() } else { b"noise".to_vec() })).unwrap();
    assert_eq!(r.inventory.images.iter().map(|i| i.size).collect::<Vec<_>>(), [Some((2, 3)), Some((2, 3)), None]);
    let messages: Vec<_> = r.problems.iter().filter(|p| p.code == "damaged_resource").map(|p| p.message.as_str()).collect();
    assert_eq!(
        messages,
        [
            "buffer 0 has 0 of its 4 bytes",
            "buffer 2 has 5 of its 9 bytes",
            "buffer 4 has 0 of its 9 bytes",
            "buffer 6 has 0 of its 9 bytes",
            "buffer 7 has 0 of its 9 bytes",
            "buffer view 1 reaches past the end of its buffer",
            "buffer view 5 reaches past the end of its buffer",
            "noise.png is not a PNG, JPEG or KTX2 image"
        ]
    );

    for (extension, passed) in [("KHR_texture_transform", true), ("KHR_materials_unlit", true), ("VENDOR_magic", false)] {
        let mut doc = humanoid(&[]);
        (doc["extensionsUsed"], doc["extensionsRequired"]) = (json!([extension]), json!([extension]));
        let r = report(&doc);
        assert_eq!(r.passed, passed, "{extension}: {r}");
        assert!(passed || r.problems[0].message.contains("extensionsRequired"), "{r}");
    }
}
