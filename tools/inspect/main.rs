//! Report what GLB and glTF files contain and what Il Teatrino can do with them.
use il_teatrino_model::inspect;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let (options, files): (Vec<_>, Vec<_>) = std::env::args_os().skip(1).partition(|a| a.to_string_lossy().starts_with("--"));
    let json = options.iter().any(|o| o == "--json");
    if files.is_empty() || options.iter().any(|o| o != "--json") {
        eprintln!("usage: inspect [--json] MODEL.glb|MODEL.gltf ...");
        return ExitCode::from(2);
    }
    let mut failed = false;
    let mut reports = Vec::new();
    for file in files {
        let path = PathBuf::from(file);
        let file = path.display().to_string();
        let report = std::fs::read(&path).map_err(|e| e.to_string()).and_then(|bytes| inspect(&bytes, &|uri| std::fs::read(path.parent()?.join(uri)).ok()));
        match report {
            Ok(report) if json => reports.push(serde_json::json!({"file": file, "report": report})),
            Ok(report) => print!("{file} — {report}"),
            Err(error) => {
                eprintln!("{file} — {error}");
                failed = true;
            }
        }
    }
    if json {
        println!("{:#}", serde_json::Value::from(reports));
    }
    ExitCode::from(u8::from(failed))
}
