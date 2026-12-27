//! Publish a capture batch so an interruption never leaves a manifest beside images it does not describe.
//!
//! `<out>.sample.json` is the completion marker. It is absent while images are being replaced.
//! `<out>.publish.json` journals the swap. A later capture of the same path uses it to restore
//! the previous set, or to finish cleaning up when the new manifest had already landed.
use super::*;
use std::{
    fs,
    io::{Error, ErrorKind, Write},
    path::Path,
};

#[derive(serde::Serialize, serde::Deserialize)]
struct Swap {
    path: String,
    part: String,
    backup: String,
    existed: bool,
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Journal {
    /// Hash of the new manifest, to tell a finished swap from an interrupted one.
    manifest: String,
    files: Vec<Swap>,
}

fn journal_path(out: &str) -> String {
    format!("{out}.publish.json")
}

/// An auxiliary PNG can also be a standalone capture name. Check both directions
/// before queuing a request and again before replacing any published files.
/// An interrupted publication on either side is resolved first, since its recovery would delete or restore the shared image.
pub(super) fn check_output_ownership(out: &str, cel: bool) -> std::io::Result<()> {
    for (suffix, key) in [(".depth.png", "depth"), (".semantic.png", "semantic_id"), (".cel.png", "cel")] {
        if cel {
            recover(&format!("{out}{suffix}"))?;
            if Path::new(&format!("{out}{suffix}.sample.json")).try_exists()? {
                return Err(Error::new(ErrorKind::AlreadyExists, format!("{out}{suffix} has its own capture record")));
            }
        }
        if let Some(parent) = out.strip_suffix(suffix).filter(|name| name.ends_with(".png")) {
            recover(parent)?;
            let record = format!("{parent}.sample.json");
            match fs::read(&record) {
                Ok(bytes) => {
                    let sample: serde_json::Value = serde_json::from_slice(&bytes)?;
                    if sample.get(key).is_some() {
                        return Err(Error::new(ErrorKind::AlreadyExists, format!("{out} belongs to {record}")));
                    }
                }
                Err(err) if err.kind() == ErrorKind::NotFound => {}
                Err(err) => return Err(err),
            }
        }
    }
    Ok(())
}

/// A photo never replaces a file. A preview may replace only another preview.
pub(super) fn check_free(out: &str, cel: bool, preview: bool) -> std::io::Result<()> {
    let old = fs::read(format!("{out}.sample.json")).ok().and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    let old = old.filter(|s| preview && s["preview"] == true);
    let who = if preview { "a preview replaces only another preview" } else { "a photo never replaces a file" };
    for (name, end) in [("png", ""), ("png", ".sample.json"), ("depth", ".depth.png"), ("semantic_id", ".semantic.png"), ("cel", ".cel.png")] {
        let mine = old.as_ref().is_some_and(|s| s.get(name).is_some());
        let written = cel || name == "png";
        let path = format!("{out}{end}");
        if mine && !written {
            // It would stay, and belong to nothing.
            return Err(Error::new(
                ErrorKind::AlreadyExists,
                format!("the preview at {out} has depth, ID and CelOutline images. Use cel again, or another path"),
            ));
        }
        if written && !mine && Path::new(&path).try_exists()? {
            return Err(Error::new(ErrorKind::AlreadyExists, format!("{path} exists, and {who}")));
        }
    }
    Ok(())
}
/// A name for a file, whatever the scene or the cut is called.
pub fn clean(name: &str) -> String {
    name.chars().map(|c| if c.is_alphanumeric() || "-_".contains(c) { c } else { '_' }).collect()
}
/// `KIND/SCENE` in the project of the scene.
pub fn project_folder(scene: &str, kind: &str) -> Option<std::path::PathBuf> {
    let scene = Path::new(scene);
    let project = scene.ancestors().find(|a| a.file_name().is_some_and(|n| n == "assets")).and_then(Path::parent).or(scene.parent())?;
    Some(project.join(kind).join(clean(&scene.file_stem()?.to_string_lossy())))
}
/// The names that a folder of a scene has in the trash of the project. A take that comes back with undo still means those files.
pub(crate) struct Trashed(std::collections::BTreeSet<String>);
impl Trashed {
    /// Large and small letters are the same, as on macOS and Windows. Elsewhere, that only leaves out a few names.
    pub(crate) fn has(&self, name: &str) -> bool {
        self.0.contains(&name.to_lowercase())
    }
}
pub(crate) fn trashed_names(folder: &Path) -> Result<Trashed, String> {
    let Some((kind, scene)) = folder.parent().zip(folder.file_name()) else { return Ok(Trashed(default())) };
    // Links lead somewhere else, so what is behind them is not in the trash. None if there is no such folder.
    let inside = |folder: &Path| -> Result<Vec<String>, String> {
        let bad = |e: Error| format!("the trash cannot be read, so a new name could be one that is in it. {}: {e}", folder.display());
        match fs::symlink_metadata(folder) {
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(vec![]),
            Err(e) => return Err(bad(e)),
            Ok(about) if !about.is_dir() => return Ok(vec![]),
            Ok(_) => {}
        }
        fs::read_dir(folder).map_err(bad)?.map(|f| Ok(f.map_err(bad)?.file_name().to_string_lossy().into_owned())).collect()
    };
    let trash = kind.join(crate::cuts::files::TRASH);
    let mut names = inside(&trash.join(scene))?;
    // A name that was there already is in a folder with a number.
    for number in inside(&trash)?.into_iter().filter(|n| n.bytes().all(|b| b.is_ascii_digit())) {
        let more = trash.join(number);
        if fs::symlink_metadata(&more).is_ok_and(|about| about.is_dir()) {
            names.extend(inside(&more.join(scene))?);
        }
    }
    Ok(Trashed(names.iter().map(|n| n.to_lowercase()).collect()))
}
/// A name for the next photo: `photos/SCENE/CUT-fFRAME-NUMBER.png` in the project of the scene.
pub(super) fn free_path(scene: &str, cut: &str, frame: u32) -> Result<String, String> {
    let folder = project_folder(scene, "photos").ok_or("save the scene first, or give a path")?;
    fs::create_dir_all(&folder).map_err(|e| format!("{} cannot be made: {e}", folder.display()))?;
    let trashed = trashed_names(&folder)?;
    // Free for all images, so that it does not matter which ones the photo has.
    let free = |p: &String| check_free(p, true, false).is_ok() && check_output_ownership(p, true).is_ok() && !Path::new(&journal_path(p)).exists();
    let names = (1..10_000).map(|i| format!("{}-f{frame:03}-{i}.png", clean(cut))).filter(|name| !trashed.has(name));
    names.map(|name| folder.join(name).to_string_lossy().into_owned()).find(free).ok_or_else(|| "there is no free name left".into())
}

fn write_synced(path: &str, bytes: &[u8]) -> std::io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Make earlier renames in the output directory durable.
pub(super) fn sync_directory(out: &str) {
    #[cfg(unix)]
    {
        let dir = Path::new(out).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        // The files are already in place, so a filesystem that cannot sync folders fails nothing.
        let _ = fs::File::open(dir).and_then(|d| d.sync_all());
    }
    #[cfg(not(unix))]
    let _ = out;
}

fn remove_if_present(path: &str) -> std::io::Result<()> {
    match fs::remove_file(path) {
        Err(err) if err.kind() != ErrorKind::NotFound => Err(err),
        _ => Ok(()),
    }
}

/// Resolve a publication that was interrupted by a crash or a failed rename.
/// shortcut: two editors writing one path at the same moment are not locked apart, add a lock file if that becomes a workflow.
pub(super) fn recover(out: &str) -> std::io::Result<()> {
    let record = journal_path(out);
    let bytes = match fs::read(&record) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(err),
    };
    let journal: Journal = serde_json::from_slice(&bytes)?;
    let done = fs::read(format!("{out}.sample.json")).is_ok_and(|bytes| blake3::hash(&bytes).to_hex().as_str() == journal.manifest);
    if !done {
        // The manifest is last in the list, so the old marker returns only after its images.
        for file in &journal.files {
            if !file.existed {
                remove_if_present(&file.path)?;
            } else if Path::new(&file.backup).try_exists()? {
                fs::rename(&file.backup, &file.path)?;
            }
        }
        sync_directory(out);
    }
    for file in &journal.files {
        remove_if_present(&file.part)?;
        if done {
            remove_if_present(&file.backup)?;
        }
    }
    remove_if_present(&record)?;
    sync_directory(out);
    Ok(())
}

/// Stage and sync the full batch, journal the swap, then replace images and publish the manifest last.
pub(super) fn publish(out: &str, mut sample: serde_json::Value, images: Vec<image::DynamicImage>) -> std::io::Result<String> {
    use image::DynamicImage;
    recover(out)?;
    // Before staging, which records the files that exist.
    check_output_ownership(out, images.len() > 1)?;
    let mut inputs = images.into_iter();
    let rgb = inputs.next().ok_or_else(|| Error::other("empty capture batch"))?.into_rgb8();
    let mut outputs = vec![("png", out.to_owned(), DynamicImage::ImageRgb8(rgb))];
    if let (Some(depth), Some(ids)) = (inputs.next(), inputs.next()) {
        let depth = depth_pass::quantize(depth.as_rgba32f().ok_or_else(|| Error::other("expected float depth"))?);
        let ids = ids.into_rgb8();
        let pbr = outputs[0].2.as_rgb8().unwrap();
        let cel = cel::compose(pbr, &depth, &ids)?;
        outputs.extend([
            ("depth", format!("{out}.depth.png"), DynamicImage::ImageLuma16(depth)),
            ("semantic_id", format!("{out}.semantic.png"), DynamicImage::ImageRgb8(ids)),
            ("cel", format!("{out}.cel.png"), DynamicImage::ImageRgb8(cel)),
        ]);
    }
    let pid = std::process::id();
    let mut files: Vec<Swap> = Vec::new();
    let mut stage = |path: String, bytes: &[u8]| -> std::io::Result<()> {
        if Path::new(&path).is_dir() {
            return Err(Error::new(ErrorKind::IsADirectory, format!("{path} is a folder")));
        }
        let existed = Path::new(&path).try_exists()?;
        files.push(Swap { part: format!("{path}.{pid}.partial"), backup: format!("{path}.{pid}.backup"), path, existed });
        write_synced(&files.last().unwrap().part, bytes)
    };
    let mut id = String::new();
    let staged = (|| {
        for (name, path, image) in outputs {
            let mut bytes = std::io::Cursor::new(Vec::new());
            image.write_to(&mut bytes, image::ImageFormat::Png).map_err(Error::other)?;
            let png = bytes.into_inner();
            sample[name] = json!({"blake3": blake3::hash(&png).to_hex().to_string(), "bytes": png.len(), "width": image.width(), "height": image.height()});
            stage(path, &png)?;
        }
        id = blake3::hash(sample.to_string().as_bytes()).to_hex().to_string();
        sample["sample_id"] = json!(id);
        let manifest = sample.to_string();
        stage(format!("{out}.sample.json"), manifest.as_bytes())?;
        Ok(blake3::hash(manifest.as_bytes()).to_hex().to_string())
    })();
    let journal = match staged {
        Ok(manifest) => Journal { manifest, files },
        Err(err) => {
            for file in files {
                let _ = fs::remove_file(file.part);
            }
            return Err(err);
        }
    };
    let record = journal_path(out);
    let part = format!("{record}.{pid}.partial");
    if let Err(err) = write_synced(&part, &serde_json::to_vec(&journal)?).and_then(|()| fs::rename(&part, &record)) {
        for path in journal.files.iter().map(|f| &f.part).chain([&part]) {
            let _ = fs::remove_file(path);
        }
        return Err(err);
    }
    sync_directory(out);
    let swapped = swap(&journal.files);
    sync_directory(out);
    // Recovery restores the old set after a failed swap and only cleans up after a finished one.
    match (swapped, recover(out)) {
        (Err(err), Err(recovery)) => Err(Error::new(err.kind(), format!("{err}. Previous files stay in {record}: {recovery}"))),
        (Err(err), Ok(())) => Err(err),
        (Ok(()), Err(err)) => {
            warn!("Published {out} but could not clean up: {err}");
            Ok(id)
        }
        (Ok(()), Ok(())) => Ok(id),
    }
}

fn swap(files: &[Swap]) -> std::io::Result<()> {
    // Withdraw the old completion marker before touching the images it describes.
    for file in files.iter().rev().filter(|f| f.existed) {
        fs::rename(&file.path, &file.backup)?;
    }
    for file in files {
        fs::rename(&file.part, &file.path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::DynamicImage;

    fn folder(name: &str) -> (std::path::PathBuf, String) {
        let dir = std::env::temp_dir().join(format!("teatrino-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let out = dir.join("shot.png").to_string_lossy().into_owned();
        (dir, out)
    }

    fn batch(width: u32) -> Vec<DynamicImage> {
        vec![DynamicImage::new_rgb8(width, 1), DynamicImage::new_rgba32f(width, 1), DynamicImage::new_rgb8(width, 1)]
    }

    fn contents(dir: &Path) -> BTreeMap<String, Vec<u8>> {
        fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap())
            .filter(|e| e.path().is_file())
            .map(|e| (e.file_name().to_string_lossy().into_owned(), fs::read(e.path()).unwrap()))
            .collect()
    }

    #[test]
    fn a_photo_replaces_nothing_and_a_preview_only_previews() {
        let (dir, out) = folder("free");
        assert!(check_free(&out, true, false).is_ok() && check_free(&out, true, true).is_ok());
        publish(&out, json!({"preview": true}), batch(1)).unwrap();
        assert!(check_free(&out, true, true).is_ok());
        assert_eq!(check_free(&out, true, false).unwrap_err().kind(), ErrorKind::AlreadyExists);
        // The other images of a preview would be left over.
        assert!(check_free(&out, false, true).unwrap_err().to_string().contains("Use cel again"));
        // This preview has only one image, so the others are of someone else.
        fs::write(format!("{out}.sample.json"), r#"{"preview": true, "png": {}}"#).unwrap();
        assert!(check_free(&out, false, true).is_ok() && check_free(&out, true, true).is_err());
        fs::remove_file(format!("{out}.sample.json")).unwrap();
        publish(&out, json!({"preview": false}), batch(1)).unwrap();
        assert!(check_free(&out, true, true).unwrap_err().to_string().contains("only another preview"));
        // A file of someone else, an old capture without the mark, and the other images of a set.
        let other = dir.join("other.png").to_string_lossy().into_owned();
        fs::write(&other, "x").unwrap();
        assert!(check_free(&other, false, true).is_err());
        let set = dir.join("set.png").to_string_lossy().into_owned();
        fs::write(format!("{set}.cel.png"), "x").unwrap();
        assert!(check_free(&set, true, false).is_err() && check_free(&set, false, false).is_ok());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn photos_get_new_names_in_the_project() {
        let (dir, _) = folder("names");
        let scene = dir.join("assets/scenes/my scene.bsn").to_string_lossy().into_owned();
        let first = free_path(&scene, "shot/1", 7).unwrap();
        assert_eq!(first, dir.join("photos/my_scene/shot_1-f007-1.png").to_string_lossy());
        fs::write(format!("{first}.sample.json"), "{}").unwrap();
        let second = free_path(&scene, "shot/1", 7).unwrap();
        assert!(second.ends_with("shot_1-f007-2.png"));
        fs::write(format!("{second}.depth.png"), "x").unwrap();
        let third = free_path(&scene, "shot/1", 7).unwrap();
        assert!(third.ends_with("shot_1-f007-3.png"));
        // The record of another capture, whose image is gone.
        fs::write(format!("{third}.depth.png.sample.json"), "{}").unwrap();
        assert!(free_path(&scene, "shot/1", 7).unwrap().ends_with("shot_1-f007-4.png"));
        fs::remove_dir_all(dir).unwrap();
    }

    /// Stop the swap after every possible rename, then check that the next capture of the path recovers one whole set.
    #[test]
    fn interrupted_publication_recovers_a_whole_set() {
        for existed in [false, true] {
            for stop in 0..=10 {
                let (dir, out) = folder(&format!("interrupted-{existed}-{stop}"));
                if existed {
                    publish(&out, json!({"set": "old"}), batch(1)).unwrap();
                }
                let old = contents(&dir);
                let (new_dir, new_out) = folder(&format!("replacement-{existed}-{stop}"));
                publish(&new_out, json!({"set": "new"}), batch(2)).unwrap();
                let new = contents(&new_dir);
                let mut names: Vec<_> = new.keys().cloned().collect();
                names.sort_by_key(|n| n.ends_with(".sample.json"));
                let files: Vec<_> = names
                    .iter()
                    .map(|name| {
                        let path = dir.join(name).to_string_lossy().into_owned();
                        fs::write(format!("{path}.part"), &new[name]).unwrap();
                        Swap { part: format!("{path}.part"), backup: format!("{path}.back"), path, existed }
                    })
                    .collect();
                let steps: Vec<_> =
                    files.iter().rev().filter(|f| f.existed).map(|f| (&f.path, &f.backup)).chain(files.iter().map(|f| (&f.part, &f.path))).collect();
                for (from, to) in steps.iter().take(stop) {
                    fs::rename(from, to).unwrap();
                }
                let finished = stop >= steps.len();
                // A reader never sees a marker during a partial swap, apart from the untouched old set.
                assert_eq!(dir.join("shot.png.sample.json").exists(), finished || (existed && stop == 0));
                let manifest = blake3::hash(&new["shot.png.sample.json"]).to_hex().to_string();
                fs::write(journal_path(&out), serde_json::to_vec(&Journal { manifest, files }).unwrap()).unwrap();
                recover(&out).unwrap();
                assert_eq!(contents(&dir), if finished { new } else { old }, "existed {existed}, stopped after {stop}");
                fs::remove_dir_all(dir).unwrap();
                fs::remove_dir_all(new_dir).unwrap();
            }
        }
    }

    #[test]
    fn failed_replacement_restores_the_previous_set() {
        let (dir, out) = folder("failed");
        publish(&out, json!({}), batch(1)).unwrap();
        let old = contents(&dir);
        // A folder at the backup name makes that rename fail part way through the swap.
        let block = format!("{out}.depth.png.{}.backup", std::process::id());
        fs::create_dir_all(Path::new(&block).join("x")).unwrap();
        assert!(publish(&out, json!({}), batch(2)).is_err());
        fs::remove_dir_all(&block).unwrap();
        recover(&out).unwrap();
        assert_eq!(contents(&dir), old);
        publish(&out, json!({}), batch(2)).unwrap();
        assert_eq!(contents(&dir).len(), 5);
        let sample: serde_json::Value = serde_json::from_slice(&fs::read(format!("{out}.sample.json")).unwrap()).unwrap();
        for (key, suffix) in [("png", ""), ("depth", ".depth.png"), ("semantic_id", ".semantic.png"), ("cel", ".cel.png")] {
            assert_eq!(sample[key]["blake3"], blake3::hash(&fs::read(format!("{out}{suffix}")).unwrap()).to_hex().as_str());
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn an_interrupted_capture_cannot_delete_a_later_independent_one() {
        for (interrupted, later) in [("", ".depth.png"), (".depth.png", "")] {
            let (dir, out) = folder(&format!("pending{interrupted}"));
            let (first, second) = (format!("{out}{interrupted}"), format!("{out}{later}"));
            // Stopped after the images were swapped in and before the manifest.
            let shared = format!("{out}.depth.png");
            fs::write(&shared, "interrupted").unwrap();
            let files = vec![Swap { part: format!("{shared}.part"), backup: format!("{shared}.back"), path: shared.clone(), existed: false }];
            fs::write(journal_path(&first), serde_json::to_vec(&Journal { manifest: String::new(), files }).unwrap()).unwrap();
            publish(&second, json!({}), if later.is_empty() { batch(1) } else { vec![DynamicImage::new_rgb8(1, 1)] }).unwrap();
            let published = contents(&dir);
            recover(&first).unwrap();
            assert_eq!(contents(&dir), published);
            assert!(published.contains_key("shot.png.depth.png") && !Path::new(&journal_path(&first)).exists());
            fs::remove_dir_all(dir).unwrap();
        }
    }

    #[test]
    fn a_folder_at_an_output_path_is_refused_and_kept() {
        let (dir, out) = folder("directory");
        fs::create_dir_all(format!("{out}.depth.png/kept")).unwrap();
        assert_eq!(publish(&out, json!({}), batch(1)).unwrap_err().kind(), ErrorKind::IsADirectory);
        assert!(Path::new(&format!("{out}.depth.png/kept")).is_dir() && contents(&dir).is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn independent_captures_cannot_replace_each_others_images() {
        let dir = std::env::temp_dir().join(format!("teatrino-ownership-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let out = dir.join("shot.png").to_string_lossy().into_owned();
        let still = || vec![DynamicImage::new_rgb8(1, 1)];
        let batch = || vec![DynamicImage::new_rgb8(2, 1), DynamicImage::new_rgba32f(2, 1), DynamicImage::new_rgb8(2, 1)];
        for suffix in [".depth.png", ".semantic.png", ".cel.png"] {
            let aux = format!("{out}{suffix}");
            publish(&aux, json!({}), still()).unwrap();
            let bytes = fs::read(&aux).unwrap();
            assert_eq!(publish(&out, json!({}), batch()).unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
            assert_eq!(fs::read(&aux).unwrap(), bytes);
            assert!(!std::path::Path::new(&out).exists());
            fs::remove_file(&aux).unwrap();
            fs::remove_file(format!("{aux}.sample.json")).unwrap();
        }
        publish(&out, json!({}), batch()).unwrap();
        publish(&out, json!({}), batch()).unwrap();
        for suffix in [".depth.png", ".semantic.png", ".cel.png"] {
            let aux = format!("{out}{suffix}");
            let bytes = fs::read(&aux).unwrap();
            assert_eq!(publish(&aux, json!({}), still()).unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
            assert_eq!(fs::read(&aux).unwrap(), bytes);
            fs::remove_file(aux).unwrap();
        }
        fs::remove_file(format!("{out}.sample.json")).unwrap();
        fs::remove_file(out).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
