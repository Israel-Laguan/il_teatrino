//! Generate rig bindings from a source document, or upgrade previously converted GLBs.
use gltf::binary::Glb;
use model_tools::canonicalize::rocketbox::profile;
use serde_json::Value;
use std::error::Error;
use std::fs::{self, File};
use std::io;
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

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
