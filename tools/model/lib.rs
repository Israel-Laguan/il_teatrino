//! What the model commands share: a decoded glTF document and its skeleton math.
pub mod array;
#[path = "../canonicalize/mod.rs"]
pub mod canonicalize;
pub mod document;
pub mod files;
pub mod meshopt_view;
pub mod motion;
#[path = "../optimize/mod.rs"]
pub mod optimize;
pub mod scene;

pub type Result<T> = std::result::Result<T, String>;

/// A path for people and JSON. Bytes that are not Unicode are escaped, so two files never look the same.
pub fn shown(path: &std::path::Path) -> String {
    path.to_str().map_or_else(|| format!("{path:?}"), str::to_owned)
}

/// The name of the GLB made from `file`.
pub fn glb_name(file: &std::path::Path) -> Result<String> {
    let name = file.with_extension("glb");
    Ok(name.file_name().and_then(|n| n.to_str()).ok_or("the file name is not Unicode. Rename the file")?.to_owned())
}
