//! Make a model smaller and prove what the result still does.
pub mod clips;
pub mod compare;
pub mod geometry;
pub mod textures;

use crate::Result;
use crate::canonicalize::{detect, normalize};
use crate::document::Model;
use crate::files::Export;
use crate::scene::Tree;
use il_teatrino_model::ModelReport;
use serde_json::{Value, json};
use std::fmt;

/// Limits of a profile. The numbers are starting values, to tune after looking at the results.
pub struct Profile {
    pub name: &'static str,
    /// Longest side of a texture in pixels.
    pub texture: Option<u32>,
    /// Largest change of a joint, in metres.
    pub clip_error: f64,
    /// Mesh reduction, only on request.
    pub mesh: Option<Reduction>,
}

pub struct Reduction {
    /// Share of the triangles to keep on the body.
    pub body: f64,
    /// Share to keep on the head and hands.
    pub detail: f64,
    /// Largest change of the surface, in metres.
    pub error: f64,
}

pub const PROFILES: [Profile; 4] = [
    Profile { name: "lossless", texture: None, clip_error: 0., mesh: None },
    Profile { name: "cinematic", texture: Some(2048), clip_error: 1e-4, mesh: Some(Reduction { body: 0.75, detail: 1., error: 0.003 }) },
    Profile { name: "midground", texture: Some(1024), clip_error: 5e-4, mesh: Some(Reduction { body: 0.5, detail: 0.85, error: 0.01 }) },
    Profile { name: "background", texture: Some(512), clip_error: 2e-3, mesh: Some(Reduction { body: 0.2, detail: 0.5, error: 0.04 }) },
];

pub struct Outcome {
    pub profile: &'static str,
    pub before: ModelReport,
    pub after: ModelReport,
    /// Size of the source and the export, with the files beside them.
    pub bytes: (usize, usize),
    /// Every change that loses information.
    pub lossy: Vec<String>,
    pub clips: Vec<clips::Change>,
    pub mesh: Option<geometry::Change>,
    /// Metres per unit found from the skeleton. None if one unit was taken as a metre.
    pub metres: Option<f64>,
}

/// Metres per unit of the model's world, measured like in `canonicalize`. None without a humanoid to measure.
fn measured(model: &Model, tree: &Tree) -> Option<f64> {
    let rig = detect::detect(&model.doc, tree, &[]).ok()?;
    Some(normalize::measure(&tree.rest(&model.doc), &rig).ok()?.scale)
}

/// Returns the finished export. Nothing is written, and an export that breaks the profile's promises is an error.
pub fn optimize(source: &Model, name: &str, profile: &Profile, simplify: bool) -> Result<(Export, Outcome)> {
    let (_, before) = source.export(name)?;
    let tree = Tree::new(&source.doc)?;
    let measured = measured(source, &tree);
    // The unit of glTF. A model in smaller units then keeps more than the profile asks for, and the outcome says so.
    let metres = measured.unwrap_or(1.);
    let mut model = source.clone();
    let mut lossy = Vec::new();
    if !source.decoded.is_empty() {
        lossy.push(format!("unpacked {}, which Bevy cannot load", source.decoded.join(", ")));
    }
    let mesh = match (&profile.mesh, simplify) {
        (_, false) => None,
        (None, true) => return Err(format!("--simplify changes the mesh, which the {} profile does not allow", profile.name)),
        (Some(limits), true) => Some(geometry::simplify(&mut model, &tree, limits, metres)?),
    };
    if let Some(mesh) = &mesh {
        lossy.push(mesh.to_string());
    }
    lossy.extend(textures::shrink(&mut model, profile.texture)?);
    let clips = clips::reduce(&mut model, &tree, profile.clip_error, metres)?;
    lossy.extend(clips.iter().filter(|c| c.error > 0.).map(clips::Change::to_string));
    model.drop_unused_images()?;
    model.prune();
    let (export, after) = model.export(name)?;
    let outcome = Outcome { profile: profile.name, before, after, bytes: (source.size, export.size()), lossy, clips, mesh, metres: measured };
    compare::check(source, &model, &tree, profile, &outcome, metres)?;
    Ok((export, outcome))
}

impl Outcome {
    pub fn to_json(&self) -> Value {
        json!({
            "profile": self.profile,
            "bytes": {"before": self.bytes.0, "after": self.bytes.1},
            "lossy": self.lossy,
            "metres_per_unit": self.metres,
            "clips": self.clips.iter().map(|c| json!({"name": c.name, "keys_before": c.keys.0, "keys_after": c.keys.1, "max_error_m": c.error})).collect::<Vec<_>>(),
            "mesh": self.mesh.as_ref().map(geometry::Change::to_json),
            "before": self.before,
            "after": self.after,
        })
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mb = |n: usize| n as f64 / 1e6;
        writeln!(f, "  size: {:.2} MB to {:.2} MB, textures included", mb(self.bytes.0), mb(self.bytes.1))?;
        writeln!(f, "  triangles: {} to {}", self.before.inventory.triangles, self.after.inventory.triangles)?;
        if self.metres.is_none() {
            writeln!(f, "  no humanoid to measure, so the limits count one unit as a metre")?;
        }
        if self.lossy.is_empty() {
            writeln!(f, "  nothing is lost")?;
        }
        for change in &self.lossy {
            writeln!(f, "  lossy: {change}")?;
        }
        Ok(())
    }
}
