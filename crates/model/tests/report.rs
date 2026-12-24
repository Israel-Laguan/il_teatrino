//! Inspection of the shipped models and of small broken ones.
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

    let rigged = json!({"asset":{"version":"2.0"},"scenes":[{"nodes":[0]}],"nodes":[{"name":"Hips"}],"skins":[{"joints":[0]}]});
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
