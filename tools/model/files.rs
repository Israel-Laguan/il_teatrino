//! Files beside a model.
use crate::Result;
use il_teatrino_model::{decode_data, decode_uri};
use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

/// Whether Windows opens a hidden stream or a device instead of a file with this name.
fn reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let port = stem.strip_prefix("COM").or(stem.strip_prefix("LPT")).and_then(|n| n.parse::<char>().ok());
    name.contains(':') || matches!(&*stem, "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || port.is_some_and(|n| "0123456789¹²³".contains(n))
}

/// The plain name of a file that a model names, so that `./skin.png` and `skin.png` are one file.
pub(crate) fn relative(uri: &str) -> Result<String> {
    let name = decode_uri(uri);
    // The output embeds or copies what it reads, so a model must not be able to name any file on this computer.
    if cfg!(windows) && name.split('/').any(reserved) {
        return Err(format!("Windows cannot store a file called {uri}. Rename the file"));
    }
    if name.contains('\\') || !Path::new(&name).components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err(format!("{uri} is outside the model's directory. Move the file next to the model"));
    }
    Ok(plain(&name))
}

/// A decoded name without `./` and doubled slashes.
pub fn plain(name: &str) -> String {
    name.split('/').filter(|part| !matches!(*part, "" | ".")).collect::<Vec<_>>().join("/")
}

/// Reads a file that a model names. It gets the plain relative name, never a path outside the model's directory.
pub type Resolve<'a> = dyn Fn(&str) -> Result<Vec<u8>> + 'a;

/// Reads the files in the model's own directory.
pub fn beside(dir: &Path) -> impl Fn(&str) -> Result<Vec<u8>> {
    move |name| {
        let file = dir.join(name);
        fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))
    }
}

pub(crate) fn resource(resolve: &Resolve, uri: &str) -> Result<Vec<u8>> {
    if uri.starts_with("data:") {
        return decode_data(uri).ok_or_else(|| "a data URI is damaged".into());
    }
    resolve(&relative(uri)?)
}

pub(crate) fn encode_uri(path: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.~/".contains(&b);
    path.bytes().map(|b| if plain(b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

/// A finished export: file names relative to the output directory. The model comes last.
pub struct Export(pub(crate) Vec<(String, Vec<u8>)>);

impl Export {
    pub fn files(&self) -> &[(String, Vec<u8>)] {
        &self.0
    }

    pub fn size(&self) -> usize {
        self.0.iter().map(|(_, bytes)| bytes.len()).sum()
    }

    /// Write everything into `out`. Existing files are never replaced, but an identical image is reused.
    pub fn write(&self, out: &Path) -> Result<PathBuf> {
        let (model, images) = self.0.split_last().ok_or("nothing to write")?;
        let target = out.join(&model.0);
        if target.exists() {
            return Err(format!("{} already exists", target.display()));
        }
        let mut missing = Vec::new();
        for (name, bytes) in images {
            let file = out.join(name);
            match fs::read(&file) {
                Ok(old) if old == *bytes => {}
                Ok(_) => return Err(format!("{} already exists with other contents", file.display())),
                Err(_) => missing.push((file, bytes)),
            }
        }
        missing.push((target.clone(), &model.1));
        let mut made = Vec::new();
        for (file, bytes) in &missing {
            let written = fs::create_dir_all(file.parent().unwrap_or(out)).and_then(|()| File::create_new(file)).and_then(|mut open| {
                made.push(file);
                open.write_all(bytes)
            });
            if let Err(e) = written {
                // Leave nothing behind that would stop the next attempt.
                for file in made {
                    let _ = fs::remove_file(file);
                }
                return Err(format!("{}: {e}", file.display()));
            }
        }
        Ok(target)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn windows_devices_and_streams_are_not_files() {
        assert!(["NUL", "con.png", "Com1.tar.gz", "lpt³", "aux .png", "skin:rough.png"].into_iter().all(super::reserved));
        assert!(!["skin.png", "console.png", "com.png", "com10.png", "null", ".."].into_iter().any(super::reserved));
    }
}
