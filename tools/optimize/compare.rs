//! Refuse an export that no longer does what the source did.
use super::{Outcome, Profile, clips, textures};
use crate::Result;
use crate::document::{Model, list};
use crate::scene::Tree;
use il_teatrino_model::{Status, texture_image, texture_slots};

/// A texture slot of a material and the image in it.
struct Slot {
    name: String,
    layout: Option<String>,
    size: Option<(u32, u32)>,
}

fn slots(model: &Model) -> Vec<Slot> {
    let textures = list(&model.doc, "textures");
    let materials = list(&model.doc, "materials").iter().enumerate();
    let named = materials.flat_map(|(m, material)| texture_slots(material).into_iter().map(move |(slot, t)| (format!("material {m} {slot}"), t)));
    named
        .map(|(name, t)| {
            let image = textures.get(t).and_then(texture_image).and_then(|i| model.images.get(i));
            let (layout, size) = (image.and_then(|i| textures::signature(&i.bytes)), image.and_then(|i| il_teatrino_model::image::size(&i.bytes)));
            Slot { name, layout, size }
        })
        .collect()
}

fn rank(status: Status) -> u8 {
    match status {
        Status::Verified => 3,
        Status::Claimed => 2,
        Status::Unsupported | Status::Unknown => 1,
        Status::Missing => 0,
    }
}

pub fn check(before: &Model, after: &Model, tree: &Tree, profile: &Profile, outcome: &Outcome, metres: f64) -> Result<()> {
    let mut problems = Vec::new();
    for (name, old) in &outcome.before.capabilities {
        let new = &outcome.after.capabilities[name];
        if rank(new.status) < rank(old.status) || new.missing.iter().any(|m| !old.missing.contains(m)) {
            problems.push(format!("{name} would be lost"));
        }
    }
    // Problems of the source stay, new ones may not appear.
    let known: Vec<_> = outcome.before.problems.iter().map(|p| &p.message).collect();
    problems.extend(outcome.after.problems.iter().filter(|p| !known.contains(&&p.message)).map(|p| p.message.clone()));
    if outcome.before.inventory.morph_targets != outcome.after.inventory.morph_targets {
        problems.push("morph targets would be lost".into());
    }

    let (old, new) = (slots(before), slots(after));
    if old.len() != new.len() {
        problems.push("a material would lose a texture".into());
    }
    for (old, new) in old.iter().zip(&new) {
        if old.name != new.name || old.layout != new.layout {
            problems.push(format!("{} would change its color space or format", old.name));
        }
        let limit = profile.texture.unwrap_or(u32::MAX);
        if new.size.is_none_or(|(w, h)| w.max(h) > limit) {
            problems.push(format!("{} would be larger than {limit} pixels", new.name));
        }
    }

    // Measured on the finished model, not taken from the reduction.
    let animations = [before, after].map(|m| list(&m.doc, "animations"));
    if animations[0].len() != animations[1].len() {
        problems.push("a clip would be lost".into());
    }
    for (a, b) in animations[0].iter().zip(animations[1]) {
        let error = clips::error((before, a), (after, b), tree, metres)?;
        // A nanometre covers rounding in the comparison itself.
        if error > profile.clip_error + 1e-9 {
            problems.push(format!("clip {} would move a joint by {:.3} mm", a["name"], error * 1000.));
        }
    }

    match &outcome.mesh {
        Some(mesh) => {
            for (region, (from, to, budget)) in [("the body", mesh.body), ("the head and hands", mesh.detail)] {
                if to > budget {
                    problems.push(format!("{region} would keep {to} of {from} triangles, more than the {budget} of this profile. Use a gentler one"));
                }
            }
        }
        None if outcome.before.inventory.triangles != outcome.after.inventory.triangles => problems.push("the mesh would change".into()),
        None => {}
    }
    if problems.is_empty() { Ok(()) } else { Err(problems.join("; ")) }
}
