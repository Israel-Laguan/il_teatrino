//! Convert skinned humanoids into Il Teatrino actors. The sources are never changed.
use il_teatrino_core::CanonicalBone;
use model_tools::Result;
use model_tools::canonicalize::canonicalize;
use model_tools::document::Model;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "usage: canonicalize [--map CONTROL=NODE]... [--dry-run | --out DIRECTORY] MODEL.glb|MODEL.gltf ...
  --map      choose the joint of a control by name or by number, such as --map 'chest=Spine2' or --map 'head=#12'
  --dry-run  check everything and write nothing";

struct Options {
    out: PathBuf,
    dry_run: bool,
    map: Vec<(CanonicalBone, String)>,
    files: Vec<PathBuf>,
}

fn options() -> Option<Options> {
    let mut args = std::env::args_os().skip(1);
    let (mut out, mut dry_run, mut map, mut files) = (None, false, Vec::new(), Vec::new());
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--out") => out = Some(args.next()?.into()),
            Some("--dry-run") => dry_run = true,
            Some("--map") => {
                let pair = args.next()?.into_string().ok()?;
                let (control, node) = pair.split_once('=')?;
                map.push((CanonicalBone::from_str_any(control)?, node.to_owned()));
            }
            _ if arg.to_string_lossy().starts_with("--") => return None,
            _ => files.push(arg.into()),
        }
    }
    let out = out.or_else(|| dry_run.then(PathBuf::new))?;
    (!files.is_empty()).then_some(Options { out, dry_run, map, files })
}

fn convert(file: &Path, options: &Options) -> Result<()> {
    let mut model = Model::read(file)?;
    let summary = canonicalize(&mut model, &options.map)?;
    let name = file.with_extension("glb");
    let (export, report) = model.export(&name.file_name().ok_or("missing filename")?.to_string_lossy())?;
    if !report.passed {
        let problems: Vec<_> = report.problems.iter().map(|p| p.message.as_str()).collect();
        return Err(format!("the result would not be a valid actor: {}", problems.join("; ")));
    }
    if options.dry_run {
        print!("{} — can be converted\n{summary}", file.display());
    } else {
        let written = export.write(&options.out)?;
        println!("{} — converted\n{summary}  wrote {}", file.display(), written.display());
    }
    Ok(())
}

fn main() -> ExitCode {
    let Some(options) = options() else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let mut failed = false;
    for file in &options.files {
        if let Err(e) = convert(file, &options) {
            eprintln!("{} — {e}", file.display());
            failed = true;
        }
    }
    ExitCode::from(u8::from(failed))
}
