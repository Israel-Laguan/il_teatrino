//! Generate rig bindings from a source document, or upgrade previously converted GLBs.
use gltf::binary::Glb;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fs::{self, File};
use std::io;
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn profile(doc: &Value, family: &str) -> Result<Value> {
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

    let mut rig: Value = serde_json::from_str(include_str!("rocketbox.json"))?;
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

fn upgrade(source: &Path, out: &Path) -> Result<()> {
    if !source.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("glb")) {
        return Err("expected a converted GLB".into());
    }
    let target = out.join(source.file_name().ok_or("missing filename")?);
    let mut glb = Glb::from_reader(File::open(source)?)?;
    let mut doc: Value = serde_json::from_slice(&glb.json)?;
    let tag = &doc["scenes"][0]["extras"]["il_teatrino"];
    if tag["schema"] != 1 || tag["kind"] != "canonical_humanoid" || tag["skeleton"] != "il_teatrino_humanoid_v1" || tag["archetype"] != "rocketbox" {
        return Err(format!("{} is not a converted Rocketbox humanoid", source.display()).into());
    }
    let rig = profile(&doc, tag["family"].as_str().unwrap_or_default())?;
    doc["scenes"][0]["extras"]["il_teatrino"]["rig"] = rig;
    glb.json = serde_json::to_vec(&doc)?.into();
    fs::create_dir_all(out)?;
    glb.to_writer(File::create_new(&target)?)?;
    println!("{}", target.display());
    Ok(())
}

fn main() -> Result<()> {
    let mut args = std::env::args_os().skip(1);
    match args.next().as_deref().and_then(|a| a.to_str()) {
        Some("--profile") => {
            let doc: Value = serde_json::from_reader(io::stdin().lock())?;
            let family = args.next().unwrap_or_default();
            println!("{}", profile(&doc, family.to_str().ok_or("invalid family")?)?);
        }
        Some("--out") if args.len() >= 2 => {
            let out = args.next().unwrap();
            for model in args {
                upgrade(Path::new(&model), Path::new(&out))?;
            }
        }
        _ => return Err("usage: rocketbox-profile --out DIRECTORY MODEL.glb ... | --profile [FAMILY] < document.json".into()),
    }
    Ok(())
}
