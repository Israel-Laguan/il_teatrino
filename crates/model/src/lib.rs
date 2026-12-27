//! What a glTF file claims, contains and can do in Il Teatrino.
//!
//! The editor and the command line tools call the same functions, so their reports agree. Callers supply the bytes of the
//! file and of anything it refers to.

mod capabilities;
pub mod channels;
pub mod face;
pub mod image;
mod inventory;
pub mod limits;
pub mod report;
pub mod rig;
pub mod shelf;
pub mod tag;
mod uri;

pub use capabilities::{Capability, Status};
pub use face::FaceProfile;
pub use inventory::{Inventory, texture_image, texture_slots};
pub use report::{ModelReport, inspect};
pub use uri::{decode_data, decode_uri};
