//! What a glTF file claims, contains and can do in Il Teatrino.
//!
//! The editor and the command line tools call the same functions, so their reports agree. Callers supply the bytes of the
//! file and of anything it refers to.

mod capabilities;
pub mod channels;
pub mod image;
mod inventory;
pub mod report;
pub mod rig;
pub mod tag;

pub use capabilities::{Capability, Status};
pub use inventory::{Inventory, decode_uri, texture_image, texture_slots};
pub use report::{ModelReport, inspect};
