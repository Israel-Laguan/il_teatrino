//! What the model commands share: a decoded glTF document and its skeleton math.
pub mod array;
#[path = "../canonicalize/mod.rs"]
pub mod canonicalize;
pub mod document;
pub mod meshopt_view;
#[path = "../optimize/mod.rs"]
pub mod optimize;
pub mod scene;

pub type Result<T> = std::result::Result<T, String>;
