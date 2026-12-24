//! Checks of the model commands, using the repository's two models.
use il_teatrino_model::inspect;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const MANNEQUIN: &str = "canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb";
const AVATAR: &str = "rocketbox/v2/Female_Adult_01.low.glb";

fn shipped(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/assets/models").join(file)
}

fn run(tool: &str, args: &[&str]) -> Output {
    Command::new(tool).args(args).output().unwrap()
}

#[test]
fn inspect_prints_text_and_the_shared_json() {
    let tool = env!("CARGO_BIN_EXE_inspect");
    let files = [shipped(MANNEQUIN), shipped(AVATAR)];
    let names = files.each_ref().map(|f| f.to_str().unwrap());
    let text = String::from_utf8(run(tool, &names).stdout).unwrap();
    for name in names {
        assert!(text.contains(&format!("{name} — canonical humanoid v1\n")), "{text}");
    }

    let output = run(tool, &["--json", names[0], names[1]]);
    assert!(output.status.success());
    let json: Value = serde_json::from_slice(&output.stdout).unwrap();
    for (i, file) in files.iter().enumerate() {
        let report = inspect(&fs::read(file).unwrap(), &|uri| fs::read(file.with_file_name(uri)).ok()).unwrap();
        assert_eq!(json[i]["report"], serde_json::to_value(report).unwrap());
    }

    assert!(!run(tool, &["missing.glb"]).status.success());
    assert!(!run(tool, &["--unknown", names[0]]).status.success());
}
