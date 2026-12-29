use serde_json::json;
use std::{fs, process::Command};

#[test]
fn assembles_release_and_rejects_tampering() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    fs::create_dir(root.join("dist")).unwrap();
    fs::write(root.join("Cargo.toml"), "[package]\nname='il-teatrino'\nversion='1.0.0'\nrepository='https://example.org/teatrino'\n").unwrap();
    fs::write(root.join("jackdaw.toml"), "[jackdaw]\nversion='0.20.2'\nbevy='0.20'\n").unwrap();
    fs::write(root.join("CHANGELOG.md"), "## [v1.0.0] - 2026-12-21\n\n### Added\n- [Changelog](docs/NOTES.md#top)-backed release notes.\n").unwrap();
    let run = |command: &str, argument: &str| {
        Command::new(env!("CARGO_BIN_EXE_release")).current_dir(root).env("GITHUB_SHA", "test-commit").args([command, argument]).output().unwrap()
    };
    assert!(!run("check-tag", "v0.5.0").status.success());
    let notes = String::from_utf8(run("release-notes", "v1.0.0").stdout).unwrap();
    assert!(notes.contains("[Changelog](https://example.org/teatrino/blob/v1.0.0/docs/NOTES.md#top)"), "{notes}");
    for (platform, target) in [("linux", "x86_64-unknown-linux-gnu"), ("macos", "aarch64-apple-darwin"), ("windows", "x86_64-pc-windows-msvc")] {
        let bundle = json!({"manifest": {"id": "il-teatrino", "version": "1.0.0", "target": target, "sdk_abi": "test-abi"}, "publisher_key": "key"});
        fs::write(root.join(format!("dist/il-teatrino-1.0.0-{target}.jdext")), bundle.to_string()).unwrap();
        assert!(run("checksum", platform).status.success());
    }
    assert!(run("assemble", "v1.0.0").status.success());
    let metadata: serde_json::Value = serde_json::from_slice(&fs::read(root.join("dist/release-metadata.json")).unwrap()).unwrap();
    assert_eq!(metadata["commit"], "test-commit");
    fs::write(root.join("dist/checksums-linux.txt"), "incorrect\n").unwrap();
    assert!(!run("assemble", "v1.0.0").status.success());
}
