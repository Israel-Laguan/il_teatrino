//! Write converted models for the extension's tests, which load them with Bevy: `exports DIRECTORY`.
#[allow(dead_code, reason = "each program uses a part of it")]
mod support;

use model_tools::canonicalize::canonicalize;
use model_tools::document::Model;
use model_tools::optimize::{PROFILES, optimize};
use std::path::Path;
use support::{Storage, add_clip, mixamo_mannequin, native_rocketbox};

fn main() {
    let out = std::env::args().nth(1).expect("usage: exports DIRECTORY");
    let write = |mut source: Model, name: &str| {
        canonicalize(&mut source, &[]).unwrap();
        source.export(name).unwrap().0.write(Path::new(&out)).unwrap();
        let small = Path::new(&out).join("small");
        optimize(&source, name, &PROFILES[3], true).unwrap().0.write(&small).unwrap();
    };
    let mut avatar = native_rocketbox();
    add_clip(&mut avatar, "Bip01 Pelvis", &["Bip01 R UpperArm", "Bip01 Head"], 30.);
    write(avatar, "rocketbox.glb");
    let mut mannequin = mixamo_mannequin(Storage::Armature);
    add_clip(&mut mannequin, "mixamorig:Hips", &["mixamorig:RightArm", "mixamorig:Head"], 30.);
    write(mannequin, "mixamo.glb");
    write(mixamo_mannequin(Storage::ZUpCentimetres), "still.glb");
}
