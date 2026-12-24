//! Make models smaller for a chosen use. The sources are never changed.
use model_tools::Result;
use model_tools::document::Model;
use model_tools::optimize::{PROFILES, Profile, optimize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str =
    "usage: optimize --profile lossless|cinematic|midground|background [--simplify] [--dry-run] [--json] --out DIRECTORY MODEL.glb|MODEL.gltf ...
  --simplify  also reduce triangles, mostly on the body
  --dry-run   check everything, list the changes and write nothing
  --json      print the reports of both versions as JSON";

struct Options {
    profile: &'static Profile,
    out: PathBuf,
    simplify: bool,
    dry_run: bool,
    json: bool,
    files: Vec<String>,
}

fn options() -> Option<Options> {
    let mut args = std::env::args().skip(1);
    let (mut profile, mut out, mut files) = (None, None, Vec::new());
    let (mut simplify, mut dry_run, mut json) = (false, false, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--profile" => {
                let name = args.next()?;
                profile = Some(PROFILES.iter().find(|p| p.name == name)?);
            }
            "--out" => out = Some(args.next()?.into()),
            "--simplify" => simplify = true,
            "--dry-run" => dry_run = true,
            "--json" => json = true,
            _ if arg.starts_with("--") => return None,
            _ => files.push(arg),
        }
    }
    let out = out.or_else(|| dry_run.then(PathBuf::new))?;
    (!files.is_empty()).then_some(Options { profile: profile?, out, simplify, dry_run, json, files })
}

fn convert(file: &Path, options: &Options) -> Result<Value> {
    let name = file.with_extension("glb");
    let name = name.file_name().ok_or("missing filename")?.to_string_lossy();
    let (export, outcome) = optimize(&Model::read(file)?, &name, options.profile, options.simplify)?;
    // The losses come before the file.
    if !options.json {
        print!("{} — {}\n{outcome}", file.display(), options.profile.name);
    }
    let written = if options.dry_run { None } else { Some(export.write(&options.out)?) };
    if let Some(path) = written.as_ref().filter(|_| !options.json) {
        println!("  wrote {}", path.display());
    }
    Ok(json!({"file": file, "written": written, "report": outcome.to_json()}))
}

fn main() -> ExitCode {
    let Some(options) = options() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let (mut failed, mut reports) = (false, Vec::new());
    for file in &options.files {
        match convert(Path::new(file), &options) {
            Ok(report) => reports.push(report),
            Err(e) => {
                eprintln!("{file} — {e}");
                failed = true;
            }
        }
    }
    if options.json {
        println!("{:#}", Value::from(reports));
    }
    ExitCode::from(u8::from(failed))
}
