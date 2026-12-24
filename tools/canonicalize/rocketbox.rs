//! Rig bindings for the Rocketbox avatars, from their native joint and morph names.
use crate::Result;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub fn profile(doc: &Value, family: &str) -> Result<Value> {
    let names: BTreeSet<_> = doc["nodes"].as_array().ok_or("missing nodes")?.iter().filter_map(|n| n["name"].as_str()).collect();
    let mut fingers = BTreeMap::new();
    for side in ["L", "R"] {
        for (i, digit) in ["thumb", "index", "middle", "ring", "little"].iter().enumerate() {
            let chain = ["", "1", "2"].map(|suffix| format!("Bip01 {side} Finger{i}{suffix}"));
            if chain.iter().all(|n| names.contains(n.as_str())) {
                fingers.insert(format!("{digit}.{side}"), chain);
            }
        }
    }
    let mut aliases = BTreeMap::new();
    for mesh in doc["meshes"].as_array().ok_or("missing meshes")? {
        let Some(targets) = mesh["extras"]["targetNames"].as_array() else { continue };
        for name in targets.iter().filter_map(Value::as_str) {
            if let Some(rest) = name.strip_prefix("AK_").or_else(|| name.strip_prefix("AA_VI_"))
                && let Some((_, alias)) = rest.split_once('_')
                && !alias.is_empty()
            {
                aliases.insert(name, alias);
            }
        }
    }
    let eyes = ["Bip01 LEye", "Bip01 REye"];
    let native = names.iter().copied().filter(|n| n.starts_with("Bip01 "));
    let eye_bones: Vec<_> = native.clone().filter(|n| n.contains("Eye") && !n.contains("brow") && !eyes.contains(n)).collect();
    let mouth_bones: Vec<_> = native.filter(|n| ["Jaw", "Tongue", "lip", "Lip", "Mouth"].iter().any(|s| n.contains(s))).collect();

    let mut rig: Value = serde_json::from_str(include_str!("rocketbox.json")).map_err(|e| e.to_string())?;
    rig["fingers"] = json!(fingers);
    rig["eyes"] = json!(eyes.iter().all(|n| names.contains(n)).then_some(eyes));
    rig["eye_bones"] = json!(eye_bones);
    rig["mouth_bones"] = json!(mouth_bones);
    rig["aliases"] = json!(aliases);
    if family.is_empty() {
        rig["in_place_clips"] = json!([]);
    }
    rig["height_m"] = json!(if family.ends_with("_child") { 1.4 } else { 1.75 });
    Ok(rig)
}
