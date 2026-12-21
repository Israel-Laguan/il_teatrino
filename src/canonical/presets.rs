//! File conventions for optional generated packages. The actor's own path
//! supplies the directory. Compatibility comes exclusively from its metadata.
use super::IlTeatrinoWardrobe;
use crate::asset_paths::{directory, project_model};

#[derive(Clone, Copy)]
pub(super) struct Package<'a> {
    root: &'a str,
    stem: &'a str,
    folder: &'static str,
    lod: u8,
}

impl<'a> Package<'a> {
    pub fn from_actor(w: &'a IlTeatrinoWardrobe) -> Option<Self> {
        Self::from_mesh(&w.base_mesh, &w.quality, w.lod)
    }

    fn from_mesh(mesh: &'a str, quality: &str, lod: u8) -> Option<Self> {
        let file = mesh.strip_suffix(".glb")?;
        let (folder, suffix) = match quality {
            "lowpoly" if lod == 0 => ("", ""),
            "lowpoly" => ("", "_lod"),
            "midground" => ("midground/", "_mg_lod"),
            "highpoly" => ("highpoly/", "_hp_lod"),
            _ => return None,
        };
        let path = if suffix.is_empty() {
            file
        } else {
            file.strip_suffix(&format!("{suffix}{lod}"))?
        };
        let parent = directory(path);
        let base = parent.strip_suffix("archetypes/").unwrap_or(parent);
        let root = base.strip_suffix(folder)?;
        let stem = &path[base.len()..];
        Some(Self {
            root,
            stem,
            folder,
            lod,
        })
    }

    pub fn variant(self, quality: &str, lod: u8) -> Option<String> {
        let Self { root, stem, .. } = self;
        Some(match quality {
            "lowpoly" if lod == 0 => format!("{root}{stem}.glb"),
            "lowpoly" => format!("{root}{stem}_lod{lod}.glb"),
            "midground" => format!("{root}midground/{stem}_mg_lod{lod}.glb"),
            "highpoly" => format!("{root}highpoly/{stem}_hp_lod{lod}.glb"),
            _ => return None,
        })
    }

    pub fn garment(self, slot: &str, variant: &str) -> String {
        let Self {
            root, folder, stem, ..
        } = self;
        let subdir = if let Some(body) = stem.strip_prefix("archetypes/body_") {
            format!("archetypes/garments/{body}/")
        } else if folder.is_empty() {
            String::new()
        } else {
            "garments/".into()
        };
        format!("{root}{folder}{subdir}garment_{slot}_{variant}.glb")
    }

    pub fn garment_variant(self, slot: &str, path: &str) -> Option<&'static str> {
        ["tunic", "jacket", "shorts", "trousers"]
            .into_iter()
            .find(|v| path == self.garment(slot, v))
    }

    pub fn baton(self) -> String {
        format!("{}prop_baton.glb", self.root)
    }

    pub fn skin(self, preset: &str) -> Option<String> {
        match preset {
            "default" | "fair" | "tan" | "dark" | "freckles" | "tattoos" | "cyber"
            | "mannequin_matte" | "human_midground" => {
                Some(format!("{}textures/skin_{preset}.png", self.root))
            }
            _ => None,
        }
    }

    pub fn accessory(self, stem: &str) -> String {
        if self.lod >= 2 || stem.is_empty() {
            return String::new();
        }
        let suffix = if !self.folder.is_empty() && self.lod == 1 {
            "_lod1"
        } else {
            ""
        };
        format!("{}{}{stem}{suffix}.glb", self.root, self.folder)
    }
}

/// Follow generated assets across a package move or quality change. Explicit
/// selections outside the generator's conventions stay where the user put them.
pub(super) fn follow_model(w: &mut IlTeatrinoWardrobe, path: String, quality: String, lod: u8) {
    if w.base_mesh != path
        && let Some(old) = Package::from_mesh(&w.base_mesh, &w.quality, w.lod)
        && let Some(new) = Package::from_mesh(&path, &quality, lod)
        && old.stem == new.stem
    {
        for (slot, selection) in [("top", &mut w.top), ("bottom", &mut w.bottom)] {
            if let Some(variant) = old.garment_variant(slot, selection) {
                *selection = new.garment(slot, variant);
            }
        }
        if w.prop_hand_r == old.baton() {
            w.prop_hand_r = new.baton();
        }
        if let Some(preset) = w
            .skin_texture
            .strip_prefix(old.root)
            .and_then(|p| p.strip_prefix("textures/skin_"))
            .and_then(|p| p.strip_suffix(".png"))
            && let Some(skin) = new.skin(preset)
        {
            w.skin_texture = skin;
        }
    }
    w.base_mesh = path;
    w.quality = quality;
    w.lod = lod;
}

/// An explicit project path is independent of the generator's naming convention.
pub(super) fn style_path(package: Option<Package>, prefix: &str, style: &str) -> String {
    if matches!(style, "" | "none" | "bald") {
        return String::new();
    }
    if project_model(style) {
        return style.to_owned();
    }
    if !style
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return String::new();
    }
    package.map_or_else(String::new, |p| p.accessory(&format!("{prefix}_{style}")))
}
