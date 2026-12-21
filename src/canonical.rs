//! Canonical humanoid detection (`extras.il_teatrino` v1), live skinned garment
//! slot rebinding (`IBM_TOLERANCE = 1e-3`), rigid prop sockets, proportion preview,
//! and conditional `"Il Teatrino"` dock controls.

use super::*;
use bevy::{
    gltf::{GltfExtras, GltfMaterialName, GltfSceneExtras},
    mesh::{
        morph::{MeshMorphWeights, MorphWeights},
        skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    },
};
use std::collections::{HashMap, HashSet};

pub const IBM_TOLERANCE: f32 = 1e-3;
pub const CANONICAL_SKELETON_V1: &str = "il_teatrino_humanoid_v1";
pub const DEFAULT_BASE_MESH: &str = "mannequin";

#[derive(Debug, Clone, PartialEq)]
pub struct CatalogEntry {
    pub id: String,
    pub label: String,
    pub category: String,
    pub archetype: String,
    pub path: String,
}

impl CatalogEntry {
    /// Creates a new catalog entry from a path by deriving the ID from the path.
    pub fn from_path(path: &str) -> Self {
        let id = path
            .split('/')
            .last()
            .and_then(|s| s.strip_suffix(".glb"))
            .and_then(|s| s.strip_suffix(".mid.canonical"))
            .unwrap_or(path)
            .to_string();
        Self {
            id,
            label: path.to_string(),
            category: "custom".to_string(),
            archetype: "adult".to_string(),
            path: path.to_string(),
        }
    }
}

/// Built-in base mesh collection. Mannequin is the default and first entry.
pub fn canonical_catalog() -> Vec<CatalogEntry> {
    vec![
        CatalogEntry { id: "mannequin".to_string(), label: "Mannequin (Adult v1)".to_string(), category: "lifecycle".to_string(), archetype: "adult".to_string(), path: "models/canonical/il_teatrino_humanoid_v1.glb".to_string() },
        CatalogEntry { id: "baby".to_string(), label: "Baby".to_string(), category: "lifecycle".to_string(), archetype: "baby".to_string(), path: "models/canonical/archetypes/body_baby.glb".to_string() },
        CatalogEntry { id: "kid".to_string(), label: "Kid".to_string(), category: "lifecycle".to_string(), archetype: "kid".to_string(), path: "models/canonical/archetypes/body_kid.glb".to_string() },
        CatalogEntry { id: "young".to_string(), label: "Young".to_string(), category: "lifecycle".to_string(), archetype: "young".to_string(), path: "models/canonical/archetypes/body_young.glb".to_string() },
        CatalogEntry { id: "old".to_string(), label: "Old".to_string(), category: "lifecycle".to_string(), archetype: "old".to_string(), path: "models/canonical/archetypes/body_old.glb".to_string() },
        CatalogEntry { id: "decrepit".to_string(), label: "Decrepit".to_string(), category: "lifecycle".to_string(), archetype: "decrepit".to_string(), path: "models/canonical/archetypes/body_decrepit.glb".to_string() },
        CatalogEntry { id: "dwarfism".to_string(), label: "Dwarfism".to_string(), category: "edge_case".to_string(), archetype: "dwarfism".to_string(), path: "models/canonical/archetypes/body_dwarfism.glb".to_string() },
        CatalogEntry { id: "hunchback".to_string(), label: "Hunchback".to_string(), category: "edge_case".to_string(), archetype: "hunchback".to_string(), path: "models/canonical/archetypes/body_hunchback.glb".to_string() },
        CatalogEntry { id: "pot_belly".to_string(), label: "Pot Belly".to_string(), category: "edge_case".to_string(), archetype: "pot_belly".to_string(), path: "models/canonical/archetypes/body_pot_belly.glb".to_string() },
        CatalogEntry { id: "gigantism".to_string(), label: "Gigantism".to_string(), category: "edge_case".to_string(), archetype: "gigantism".to_string(), path: "models/canonical/archetypes/body_gigantism.glb".to_string() },
        CatalogEntry { id: "chibi".to_string(), label: "Chibi".to_string(), category: "stylized".to_string(), archetype: "chibi".to_string(), path: "models/canonical/archetypes/body_chibi.glb".to_string() },
        CatalogEntry { id: "anime_young".to_string(), label: "Anime Young".to_string(), category: "stylized".to_string(), archetype: "anime_young".to_string(), path: "models/canonical/archetypes/body_anime_young.glb".to_string() },
        CatalogEntry { id: "herculean".to_string(), label: "Herculean".to_string(), category: "stylized".to_string(), archetype: "herculean".to_string(), path: "models/canonical/archetypes/body_herculean.glb".to_string() },
        CatalogEntry { id: "female".to_string(), label: "Female (Adult)".to_string(), category: "female".to_string(), archetype: "female".to_string(), path: "models/canonical/archetypes/body_female.glb".to_string() },
        CatalogEntry { id: "female_young".to_string(), label: "Female Young".to_string(), category: "female".to_string(), archetype: "female_young".to_string(), path: "models/canonical/archetypes/body_female_young.glb".to_string() },
        CatalogEntry { id: "female_old".to_string(), label: "Female Old".to_string(), category: "female".to_string(), archetype: "female_old".to_string(), path: "models/canonical/archetypes/body_female_old.glb".to_string() },
        CatalogEntry { id: "female_anime".to_string(), label: "Female Anime".to_string(), category: "female".to_string(), archetype: "female_anime".to_string(), path: "models/canonical/archetypes/body_female_anime.glb".to_string() },
        CatalogEntry { id: "female_herculean".to_string(), label: "Female Heroic".to_string(), category: "female".to_string(), archetype: "female_herculean".to_string(), path: "models/canonical/archetypes/body_female_herculean.glb".to_string() },
        CatalogEntry { id: "animated_human".to_string(), label: "Animated Human (CC0)".to_string(), category: "imported".to_string(), archetype: "adult".to_string(), path: "models/canonical/canonical_animated_human.glb".to_string() },
        CatalogEntry { id: "cesium_man".to_string(), label: "CesiumMan (CC-BY)".to_string(), category: "imported".to_string(), archetype: "adult".to_string(), path: "models/canonical/canonical_cesium_man.glb".to_string() },
        CatalogEntry { id: "rigged_figure".to_string(), label: "RiggedFigure (CC-BY)".to_string(), category: "imported".to_string(), archetype: "adult".to_string(), path: "models/canonical/canonical_rigged_figure.glb".to_string() },
        CatalogEntry { id: "suit_full".to_string(), label: "Business Suit Full".to_string(), category: "imported".to_string(), archetype: "adult".to_string(), path: "models/canonical/canonical_suit_full.glb".to_string() },
        CatalogEntry { id: "suit_body".to_string(), label: "Business Suit Body".to_string(), category: "imported".to_string(), archetype: "adult".to_string(), path: "models/canonical/canonical_suit_body.glb".to_string() },
        CatalogEntry { id: "rocketbox_female".to_string(), label: "Rocketbox Female 01".to_string(), category: "imported".to_string(), archetype: "rocketbox".to_string(), path: "models/rocketbox/Female_Adult_01.mid.canonical.glb".to_string() },
        CatalogEntry { id: "rocketbox_male".to_string(), label: "Rocketbox Male 01".to_string(), category: "imported".to_string(), archetype: "rocketbox".to_string(), path: "models/rocketbox/Male_Adult_01.mid.canonical.glb".to_string() },
    ]
}

/// Returns only the default mannequin entry - useful when you want minimal built-in catalog
pub fn default_catalog() -> Vec<CatalogEntry> {
    vec![
        CatalogEntry { 
            id: "mannequin".to_string(), 
            label: "Mannequin (Adult v1)".to_string(), 
            category: "lifecycle".to_string(), 
            archetype: "adult".to_string(), 
            path: "models/canonical/il_teatrino_humanoid_v1.glb".to_string() 
        },
    ]
}

/// Minimal built-in catalog with just the essential lifecycle archetypes
pub fn minimal_catalog() -> Vec<CatalogEntry> {
    vec![
        CatalogEntry { id: "mannequin".to_string(), label: "Mannequin (Adult v1)".to_string(), category: "lifecycle".to_string(), archetype: "adult".to_string(), path: "models/canonical/il_teatrino_humanoid_v1.glb".to_string() },
        CatalogEntry { id: "baby".to_string(), label: "Baby".to_string(), category: "lifecycle".to_string(), archetype: "baby".to_string(), path: "models/canonical/archetypes/body_baby.glb".to_string() },
        CatalogEntry { id: "kid".to_string(), label: "Kid".to_string(), category: "lifecycle".to_string(), archetype: "kid".to_string(), path: "models/canonical/archetypes/body_kid.glb".to_string() },
        CatalogEntry { id: "young".to_string(), label: "Young".to_string(), category: "lifecycle".to_string(), archetype: "young".to_string(), path: "models/canonical/archetypes/body_young.glb".to_string() },
        CatalogEntry { id: "old".to_string(), label: "Old".to_string(), category: "lifecycle".to_string(), archetype: "old".to_string(), path: "models/canonical/archetypes/body_old.glb".to_string() },
    ]
}

/// Dynamic catalog that can be extended with discovered models
#[derive(Debug, Clone, Default)]
pub struct DynamicCatalog {
    entries: Vec<CatalogEntry>,
}

impl DynamicCatalog {
    /// Creates a new dynamic catalog with the default built-in entries
    pub fn new() -> Self {
        Self {
            entries: canonical_catalog(),
        }
    }

    /// Creates a new dynamic catalog with only the mannequin default
    pub fn new_minimal() -> Self {
        Self {
            entries: default_catalog(),
        }
    }

    /// Creates a new dynamic catalog from a custom set of entries
    pub fn from_entries(entries: Vec<CatalogEntry>) -> Self {
        Self { entries }
    }

    /// Returns all entries in the catalog
    pub fn entries(&self) -> &[CatalogEntry] {
        &self.entries
    }

    /// Finds an entry by ID
    pub fn get_by_id(&self, id: &str) -> Option<&CatalogEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Finds an entry by path
    pub fn get_by_path(&self, path: &str) -> Option<&CatalogEntry> {
        self.entries.iter().find(|e| e.path == path)
    }

    /// Returns the default mannequin entry
    pub fn default_entry(&self) -> Option<&CatalogEntry> {
        self.get_by_id(DEFAULT_BASE_MESH)
    }

    /// Adds a new entry to the catalog
    pub fn add_entry(&mut self, entry: CatalogEntry) -> bool {
        if self.entries.iter().any(|e| e.id == entry.id) {
            return false;
        }
        self.entries.push(entry);
        true
    }

    /// Adds multiple entries to the catalog
    pub fn add_entries(&mut self, entries: impl IntoIterator<Item = CatalogEntry>) {
        for entry in entries {
            self.add_entry(entry);
        }
    }

    /// Removes an entry by ID
    pub fn remove_by_id(&mut self, id: &str) -> bool {
        let idx = self.entries.iter().position(|e| e.id == id);
        if let Some(idx) = idx {
            self.entries.remove(idx);
            true
        } else {
            false
        }
    }

    /// Returns the number of entries in the catalog
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Converts to a Vec<CatalogEntry> for backward compatibility
    pub fn to_vec(&self) -> Vec<CatalogEntry> {
        self.entries.clone()
    }

    /// Creates a catalog entry from a model path with default values.
    /// The ID is derived from the path filename (without extension).
    /// This is useful for dynamically discovered models.
    pub fn create_entry_from_path(path: &str) -> CatalogEntry {
        CatalogEntry::from_path(path)
    }

    /// Creates and adds a catalog entry from a model path.
    /// Returns true if the entry was added (i.e., ID didn't already exist).
    pub fn add_from_path(&mut self, path: &str) -> bool {
        let entry = CatalogEntry::from_path(path);
        self.add_entry(entry)
    }
}

/// Checks if a GLTF extras string contains il_teatrino metadata.
/// This can be used to verify if a loaded model is optimized for il_teatrino.
pub fn has_il_teatrino_extras(extras_json: &str) -> bool {
    parse_extras_json(extras_json).is_some()
}

/// Helper trait to check if a GLTF asset has il_teatrino metadata.
/// This can be implemented for Bevy's GLTF types at runtime.
pub trait IlTeatrinoOptimized {
    /// Returns true if this asset has il_teatrino extras metadata.
    fn is_il_teatrino_optimized(&self) -> bool;
}

// Implementation for GltfSceneExtras
impl IlTeatrinoOptimized for GltfSceneExtras {
    fn is_il_teatrino_optimized(&self) -> bool {
        has_il_teatrino_extras(&self.value)
    }
}

// Implementation for GltfExtras
impl IlTeatrinoOptimized for GltfExtras {
    fn is_il_teatrino_optimized(&self) -> bool {
        has_il_teatrino_extras(&self.value)
    }
}

/// Resolves a package+LOD GLB path (`quality`: `"lowpoly"` or `"highpoly"`, `lod`: `0..=2`).
pub fn package_lod_path_for(mesh_id: &str, quality: &str, lod: u8) -> String {
    let catalog = canonical_catalog();
    let Some(entry) = catalog.iter().find(|e| e.id == mesh_id) else {
        return "models/canonical/il_teatrino_humanoid_v1.glb".to_string();
    };
    if entry.category == "imported" {
        return entry.path.clone();
    }
    let clamped = lod.min(2);
    if quality == "highpoly" {
        if entry.id == DEFAULT_BASE_MESH {
            format!("models/canonical/highpoly/il_teatrino_humanoid_v1_hp_lod{clamped}.glb")
        } else {
            format!("models/canonical/highpoly/archetypes/body_{}_hp_lod{clamped}.glb", entry.archetype)
        }
    } else if quality == "midground" {
        if entry.id == DEFAULT_BASE_MESH {
            format!("models/canonical/midground/il_teatrino_humanoid_v1_mg_lod{clamped}.glb")
        } else {
            format!("models/canonical/midground/archetypes/body_{}_mg_lod{clamped}.glb", entry.archetype)
        }
    } else if clamped == 0 {
        entry.path.clone()
    } else if entry.id == DEFAULT_BASE_MESH {
        format!("models/canonical/il_teatrino_humanoid_v1_lod{clamped}.glb")
    } else {
        format!("models/canonical/archetypes/body_{}_lod{clamped}.glb", entry.archetype)
    }
}

/// Resolves a LOD GLB path (`0` = smooth high-poly, `1` = low-poly silhouette, `2` = 4-vert billboard)
/// for a given catalog base mesh ID. Imported meshes fall back to their base `path`.
pub fn lod_path_for(mesh_id: &str, lod: u8) -> String {
    package_lod_path_for(mesh_id, "lowpoly", lod)
}

/// Resolves a garment path for a given catalog base mesh ID and quality package (`lowpoly` or `highpoly`).
pub fn garment_path_for_quality(mesh_id: &str, quality: &str, slot: &str, variant: &str) -> String {
    if variant.is_empty() {
        return String::new();
    }
    let entry = canonical_catalog().into_iter().find(|e| e.id == mesh_id);
    // Rocketbox uses its own skinned clothing and a different bind skeleton.
    if entry.as_ref().is_some_and(|e| e.archetype == "rocketbox") {
        return String::new();
    }
    let arch = entry.map_or("adult", |e| e.archetype.as_str());
    if quality == "highpoly" || quality == "midground" {
        if arch == "adult" {
            format!("models/canonical/{quality}/garments/garment_{slot}_{variant}.glb")
        } else {
            format!("models/canonical/{quality}/archetypes/garments/{arch}/garment_{slot}_{variant}.glb")
        }
    } else if arch == "adult" {
        format!("models/canonical/garment_{slot}_{variant}.glb")
    } else {
        format!("models/canonical/archetypes/garments/{arch}/garment_{slot}_{variant}.glb")
    }
}

/// Resolves a garment path (`tunic`, `jacket`, `shorts`, `trousers`) for a given catalog base mesh ID.
pub fn garment_path_for(mesh_id: &str, slot: &str, variant: &str) -> String {
    if variant.is_empty() {
        return String::new();
    }
    let entry = canonical_catalog().into_iter().find(|e| e.id == mesh_id);
    // Rocketbox uses its own skinned clothing and a different bind skeleton.
    if entry.as_ref().is_some_and(|e| e.archetype == "rocketbox") {
        return String::new();
    }
    let arch = entry.map_or("adult", |e| e.archetype.as_str());
    if arch == "adult" {
        format!("models/canonical/garment_{slot}_{variant}.glb")
    } else {
        format!("models/canonical/archetypes/garments/{arch}/garment_{slot}_{variant}.glb")
    }
}

fn garment_variant_from_path(path: &str) -> Option<&'static str> {
    for v in ["tunic", "jacket", "shorts", "trousers"] {
        if path.contains(&format!("_{v}.glb")) {
            return Some(v);
        }
    }
    None
}

/// Resolves a hair/face accessory path for a given quality package (`"lowpoly"`/`"highpoly"`) and LOD (`0..=2`).
pub fn accessory_path_for(base_path: &str, quality: &str, lod: u8) -> String {
    if base_path.is_empty() || lod >= 2 {
        return String::new();
    }
    if quality != "highpoly" && quality != "midground" {
        return base_path.to_string();
    }
    let Some(rest) = base_path.strip_prefix("models/canonical/") else {
        return base_path.to_string();
    };
    if lod == 1 {
        let stem = rest.strip_suffix(".glb").unwrap_or(rest);
        format!("models/canonical/{quality}/{stem}_lod1.glb")
    } else {
        format!("models/canonical/{quality}/{rest}")
    }
}

/// Resolves a shared hair style GLB path (`straight`, `semibald`, `ponytail`, `twintails`, `afro`, `curly`).
pub fn hair_style_path(style: &str) -> String {
    match style {
        "straight" | "semibald" | "ponytail" | "twintails" | "afro" | "curly" => {
            format!("models/canonical/hair/hair_{style}.glb")
        }
        _ => String::new(),
    }
}

/// Resolves a shared male facial hair GLB path (`light_stubble`, `mustache`, `goatee`, `chin`).
pub fn facial_hair_path(style: &str) -> String {
    match style {
        "light_stubble" | "mustache" | "goatee" | "chin" => {
            format!("models/canonical/hair/facial_{style}.glb")
        }
        _ => String::new(),
    }
}

/// Resolves a shared nose GLB path (`straight`, `button`, `wide`, `long`, `aquiline`, `flat`).
pub fn nose_style_path(style: &str) -> String {
    match style {
        "straight" | "button" | "wide" | "long" | "aquiline" | "flat" => {
            format!("models/canonical/face/nose_{style}.glb")
        }
        _ => String::new(),
    }
}

/// Resolves a shared eye style GLB path (`standard`, `anime_big`, `almond_asian`, `comic`, `bored`, `round`).
pub fn eye_style_path(style: &str) -> String {
    match style {
        "standard" | "anime_big" | "almond_asian" | "comic" | "bored" | "round" => {
            format!("models/canonical/face/eyes_{style}.glb")
        }
        _ => String::new(),
    }
}

/// Resolves a shared mouth/lip style GLB path (`standard`, `full`, `thin`, `small_anime`, `comic`).
pub fn mouth_style_path(style: &str) -> String {
    match style {
        "standard" | "full" | "thin" | "small_anime" | "comic" => {
            format!("models/canonical/face/mouth_{style}.glb")
        }
        _ => String::new(),
    }
}

pub const EYEBROWS_PATH: &str = "models/canonical/face/eyebrows.glb";
pub const FX_BLUSH_PATH: &str = "models/canonical/face/fx_blush.glb";
pub const FX_TEARS_PATH: &str = "models/canonical/face/fx_tears.glb";
pub const FX_SWEAT_PATH: &str = "models/canonical/face/fx_sweat.glb";

/// Maps a named expression preset to `(eye_expr, mouth_expr, brow_expr, blush, tears, sweat)`.
pub fn expression_preset_values(preset: &str) -> Option<(&'static str, &'static str, &'static str, bool, bool, bool)> {
    match preset {
        "neutral" => Some(("open", "neutral", "neutral", false, false, false)),
        "happy" => Some(("eye_happy", "mouth_smile", "brow_happy", false, false, false)),
        "sad" => Some(("open", "mouth_sad", "brow_sad", false, false, false)),
        "angry" => Some(("open", "mouth_shout", "brow_angry", false, false, false)),
        "surprised" => Some(("eye_wide", "mouth_open", "brow_surprised", false, false, false)),
        "sleepy" => Some(("eye_sleepy", "neutral", "brow_sleepy", false, false, false)),
        "crying" => Some(("eye_crying", "mouth_sad", "brow_sad", false, true, false)),
        "embarrassed" => Some(("eye_closed", "mouth_smile", "brow_sad", true, false, true)),
        _ => None,
    }
}

/// Resolves a built-in PNG skin texture preset (`default`, `fair`, `tan`, `dark`, `freckles`, `tattoos`, `cyber`).
pub fn skin_texture_path(preset: &str) -> String {
    match preset {
        "default" | "fair" | "tan" | "dark" | "freckles" | "tattoos" | "cyber" | "mannequin_matte" | "human_midground" => {
            format!("models/canonical/textures/skin_{preset}.png")
        }
        _ => String::new(),
    }
}

/// Parses `#RRGGBB` hex color strings into Bevy `Color::srgb_u8`.
pub fn parse_hex_color(hex: &str) -> Option<Color> {
    let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if s.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(Color::srgb_u8(r, g, b))
}

#[derive(Debug, Clone, PartialEq)]
pub enum IlTeatrinoTag {
    CanonicalHumanoid {
        skeleton: String,
        archetype: String,
        slots: Vec<String>,
        sockets: Vec<String>,
        hip_height_m: f32,
        head_size_m: f32,
        head_scale: [f32; 3],
        hand_r_offset: [f32; 3],
        prop_scale: f32,
    },
    Garment {
        skeleton: String,
        slot: String,
        variant: String,
        hide_body_regions: Vec<String>,
    },
    Prop {
        socket: String,
        offset_m: [f32; 3],
        rot_deg: [f32; 3],
    },
}

/// Parses `extras` JSON from `GltfSceneExtras` or `GltfExtras`.
/// Accepts `extras.il_teatrino` as either a JSON object or a JSON-encoded string.
pub fn parse_extras_json(raw: &str) -> Option<IlTeatrinoTag> {
    let root: serde_json::Value = serde_json::from_str(raw).ok()?;
    let entry = root.get("il_teatrino")?;
    let owned: serde_json::Value;
    let obj = if let Some(s) = entry.as_str() {
        owned = serde_json::from_str(s).ok()?;
        &owned
    } else {
        entry
    };
    if obj.get("schema").and_then(|v| v.as_u64()) != Some(1) {
        return None;
    }
    match obj.get("kind").and_then(|v| v.as_str())? {
        "canonical_humanoid" => {
            let skeleton = obj.get("skeleton").and_then(|v| v.as_str())?.to_string();
            let archetype = obj.get("archetype").and_then(|v| v.as_str()).unwrap_or("adult").to_string();
            let slots = obj
                .get("slots")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            let sockets = obj
                .get("sockets")
                .and_then(|v| v.as_object())
                .map(|m| m.keys().cloned().collect())
                .unwrap_or_default();
            let hip_height_m = obj.get("hip_height_m").and_then(|v| v.as_f64()).unwrap_or(0.92) as f32;
            let head_size_m = obj.get("head_size_m").and_then(|v| v.as_f64()).unwrap_or(0.22) as f32;
            let prop_scale = obj.get("prop_scale").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
            let hand_r_offset = obj
                .get("sockets")
                .and_then(|s| s.get("hand_r"))
                .and_then(|h| h.get("offset_m"))
                .and_then(|v| v.as_array())
                .filter(|a| a.len() == 3)
                .map(|a| [a[0].as_f64().unwrap_or(0.0) as f32, a[1].as_f64().unwrap_or(0.0) as f32, a[2].as_f64().unwrap_or(0.04) as f32])
                .unwrap_or([0.0, 0.0, 0.04]);
            let head_scale = obj
                .get("head_scale")
                .and_then(|v| v.as_array())
                .filter(|a| a.len() == 3)
                .map(|a| [a[0].as_f64().unwrap_or(1.0) as f32, a[1].as_f64().unwrap_or(1.0) as f32, a[2].as_f64().unwrap_or(1.0) as f32])
                .unwrap_or([1.0, 1.0, 1.0]);
            Some(IlTeatrinoTag::CanonicalHumanoid { skeleton, archetype, slots, sockets, hip_height_m, head_size_m, head_scale, hand_r_offset, prop_scale })
        }
        "garment" => Some(IlTeatrinoTag::Garment {
            skeleton: obj.get("skeleton").and_then(|v| v.as_str())?.to_string(),
            slot: obj.get("slot").and_then(|v| v.as_str())?.to_string(),
            variant: obj.get("variant").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            hide_body_regions: obj
                .get("hide_body_regions")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                .unwrap_or_default(),
        }),
        "prop" => {
            let socket = obj.get("socket").and_then(|v| v.as_str())?.to_string();
            let vec3 = |k: &str| -> [f32; 3] {
                obj.get(k)
                    .and_then(|v| v.as_array())
                    .filter(|a| a.len() == 3)
                    .map(|a| [a[0].as_f64().unwrap_or(0.0) as f32, a[1].as_f64().unwrap_or(0.0) as f32, a[2].as_f64().unwrap_or(0.0) as f32])
                    .unwrap_or([0.0; 3])
            };
            Some(IlTeatrinoTag::Prop { socket, offset_m: vec3("offset_m"), rot_deg: vec3("rot_deg") })
        }
        _ => None,
    }
}

/// Auto-inserted on spawned actor roots whose glTF carries `extras.il_teatrino.kind == "canonical_humanoid"`.
#[derive(Component, Reflect, Default, Clone)]
#[reflect(Component, Default)]
pub struct CanonicalHumanoidActor {
    pub skeleton: String,
    pub archetype: String,
    pub slots: String,
    pub sockets: String,
    pub hip_height_m: f32,
    pub head_size_m: f32,
    pub head_scale: Vec3,
    pub hand_r_offset: Vec3,
    pub prop_scale: f32,
    pub detected_from: String,
}

/// Undoable, `.bsn`-persisted wardrobe & proportion state for a `CanonicalHumanoidActor`.
#[derive(Component, Reflect, Clone)]
#[reflect(Component, Default)]
pub struct IlTeatrinoWardrobe {
    pub base_mesh: String,
    pub quality: String,
    pub lod: u8,
    pub top: String,
    pub bottom: String,
    pub prop_hand_r: String,
    pub height_scale: f32,
    pub arm_scale: f32,
    pub leg_scale: f32,
    pub weight_preset: String,
    pub body_slim: f32,
    pub body_heavy: f32,
    pub muscularity: f32,
    pub bust: f32,
    pub waist_narrow: f32,
    /// `< 0.0` hides `body_hair` (bald); `0.0..=1.0` drives the `hair_length` morph target.
    pub hair_length: f32,
    pub hair_style: String,
    pub facial_hair: String,
    pub face_shape: String,
    pub nose_style: String,
    pub eye_style: String,
    pub mouth_style: String,
    pub eye_expr: String,
    pub mouth_expr: String,
    pub brow_expr: String,
    pub fx_blush: bool,
    pub fx_tears: bool,
    pub fx_sweat: bool,
    pub skin_texture: String,
    pub skin_color: String,
    pub hair_color: String,
    pub eye_color: String,
    pub lip_color: String,
    pub top_color: String,
    pub bottom_color: String,
    pub sheen_preset: String,
    pub has_fingers: bool,
}

impl Default for IlTeatrinoWardrobe {
    fn default() -> Self {
        Self {
            base_mesh: DEFAULT_BASE_MESH.to_string(),
            quality: "lowpoly".to_string(),
            lod: 0,
            top: String::new(),
            bottom: String::new(),
            prop_hand_r: String::new(),
            height_scale: 1.0,
            arm_scale: 1.0,
            leg_scale: 1.0,
            weight_preset: "average".to_string(),
            body_slim: 0.0,
            body_heavy: 0.0,
            muscularity: 0.0,
            bust: 0.5,
            waist_narrow: 0.0,
            hair_length: 0.0,
            hair_style: String::new(),
            facial_hair: String::new(),
            face_shape: "default".to_string(),
            nose_style: "straight".to_string(),
            eye_style: "standard".to_string(),
            mouth_style: "standard".to_string(),
            eye_expr: "open".to_string(),
            mouth_expr: "neutral".to_string(),
            brow_expr: "neutral".to_string(),
            fx_blush: false,
            fx_tears: false,
            fx_sweat: false,
            skin_texture: String::new(),
            skin_color: String::new(),
            hair_color: String::new(),
            eye_color: String::new(),
            lip_color: String::new(),
            top_color: String::new(),
            bottom_color: String::new(),
            sheen_preset: "off".to_string(),
            has_fingers: false,
        }
    }
}

#[derive(Component)]
pub struct GarmentSlotRoot {
    pub base: Entity,
    pub slot: String,
    pub path: String,
    pub hide_body_regions: Vec<String>,
}

#[derive(Component)]
pub struct PendingGarmentRebind {
    pub base: Entity,
}

#[derive(Component)]
pub struct PropSocketRoot {
    pub base: Entity,
    pub socket: String,
    pub path: String,
}

#[derive(Component, Copy, Clone)]
pub struct BaseActorScale(pub Vec3);

#[derive(Component, Copy, Clone)]
pub struct RestBoneTranslation(pub Vec3);

#[derive(Component)]
pub struct CanonicalControlsSection;

#[derive(Component)]
pub struct CanonicalStatusText;

fn find_actor_root(mut entity: Entity, parents: &Query<&ChildOf>, roots: &Query<(), With<WorldAssetRoot>>, garments: &Query<(), With<GarmentSlotRoot>>) -> Option<Entity> {
    let mut fallback = entity;
    loop {
        if garments.contains(entity) {
            return None;
        }
        if roots.contains(entity) {
            return Some(entity);
        }
        fallback = entity;
        let Ok(parent) = parents.get(entity) else {
            return Some(fallback);
        };
        entity = parent.parent();
    }
}

pub fn detect_canonical_actors(
    mut commands: Commands,
    scene_extras: Query<(Entity, &GltfSceneExtras), Added<GltfSceneExtras>>,
    node_extras: Query<(Entity, &GltfExtras), Added<GltfExtras>>,
    parents: Query<&ChildOf>,
    roots: Query<(), With<WorldAssetRoot>>,
    garments: Query<(), With<GarmentSlotRoot>>,
    existing: Query<(Option<&CanonicalHumanoidActor>, Option<&IlTeatrinoPose>, Option<&IlTeatrinoWardrobe>)>,
) {
    let mut tag_root = |source_entity: Entity, raw: &str, detected_from: &str| {
        let Some(IlTeatrinoTag::CanonicalHumanoid { skeleton, archetype, slots, sockets, hip_height_m, head_size_m, head_scale, hand_r_offset, prop_scale }) =
            parse_extras_json(raw)
        else {
            return;
        };
        let Some(actor_root) = find_actor_root(source_entity, &parents, &roots, &garments) else {
            return;
        };
        let (has_actor, has_pose, has_wardrobe) = existing.get(actor_root).map(|(a, p, w)| (a.is_some(), p.is_some(), w.is_some())).unwrap_or((false, false, false));
        let native_face = archetype == "rocketbox";
        if !has_actor {
            commands.entity(actor_root).insert(CanonicalHumanoidActor {
                skeleton,
                archetype,
                slots: slots.join(","),
                sockets: sockets.join(","),
                hip_height_m,
                head_size_m,
                head_scale: Vec3::from_array(head_scale),
                hand_r_offset: Vec3::from_array(hand_r_offset),
                prop_scale,
                detected_from: detected_from.to_string(),
            });
        }
        if !has_pose {
            commands.entity(actor_root).insert(IlTeatrinoPose::default());
        }
        if !has_wardrobe {
            let mut wardrobe = IlTeatrinoWardrobe::default();
            if native_face {
                wardrobe.eye_style.clear();
                wardrobe.mouth_style.clear();
                wardrobe.nose_style.clear();
            }
            commands.entity(actor_root).insert(wardrobe);
        }
    };

    for (e, ex) in &scene_extras {
        tag_root(e, &ex.value, "scene_extras");
    }
    for (e, ex) in &node_extras {
        tag_root(e, &ex.value, "node_extras");
    }
}

pub fn sync_garment_slots(
    mut commands: Commands,
    actors: Query<(Entity, Ref<IlTeatrinoWardrobe>), With<CanonicalHumanoidActor>>,
    existing_slots: Query<(Entity, &GarmentSlotRoot)>,
    server: Res<AssetServer>,
) {
    for (base, wardrobe) in &actors {
        if !wardrobe.is_changed() {
            continue;
        }
        for (slot, desired_path) in [("top", wardrobe.top.as_str()), ("bottom", wardrobe.bottom.as_str())] {
            let desired = if wardrobe.lod >= 2 { "" } else { desired_path };
            let mut already_matches = false;
            for (slot_entity, g) in &existing_slots {
                if g.base == base && g.slot == slot {
                    if g.path == desired && !desired.is_empty() {
                        already_matches = true;
                    } else {
                        commands.entity(slot_entity).despawn();
                    }
                }
            }
            if !already_matches && !desired.is_empty() {
                let handle: Handle<WorldAsset> = server.load(format!("{desired}#Scene0"));
                commands.spawn((
                    WorldAssetRoot(handle),
                    GarmentSlotRoot { base, slot: slot.to_string(), path: desired.to_string(), hide_body_regions: Vec::new() },
                    PendingGarmentRebind { base },
                    ChildOf(base),
                ));
            }
        }
    }
}

pub fn rebind_pending_garments(
    mut commands: Commands,
    pending: Query<(Entity, &PendingGarmentRebind)>,
    children: Query<&Children>,
    names: Query<&Name>,
    mut skins: Query<&mut SkinnedMesh>,
    ibms_assets: Res<Assets<SkinnedMeshInverseBindposes>>,
    mut garment_roots: Query<&mut GarmentSlotRoot>,
    scene_extras: Query<&GltfSceneExtras>,
    node_extras: Query<&GltfExtras>,
) {
    for (garment_root, PendingGarmentRebind { base }) in &pending {
        let Ok(garment_children) = children.get(garment_root) else { continue };
        if garment_children.is_empty() {
            continue;
        }

        // Collect base actor joints & IBMs, excluding all GarmentSlotRoot subtrees.
        let mut base_joints: HashMap<String, Entity> = HashMap::new();
        let mut base_ibms: HashMap<String, Mat4> = HashMap::new();
        let mut stack = vec![*base];
        let mut base_skin_entities = Vec::new();
        while let Some(e) = stack.pop() {
            if e != *base && garment_roots.contains(e) {
                continue;
            }
            if skins.contains(e) {
                base_skin_entities.push(e);
            }
            if let Ok(ch) = children.get(e) {
                stack.extend(ch.iter());
            }
        }
        for e in base_skin_entities {
            let Ok(skin) = skins.get(e) else { continue };
            let Some(list) = ibms_assets.get(&skin.inverse_bindposes) else { continue };
            for (&joint, ibm) in skin.joints.iter().zip(list.iter()) {
                if let Ok(n) = names.get(joint) {
                    base_joints.insert(n.as_str().to_string(), joint);
                    base_ibms.insert(n.as_str().to_string(), *ibm);
                }
            }
        }
        if base_joints.is_empty() {
            continue;
        }

        let all_garment: Vec<Entity> = children.iter_descendants(garment_root).collect();
        let mesh_entities: Vec<Entity> = all_garment.iter().copied().filter(|&e| skins.contains(e)).collect();
        if mesh_entities.is_empty() {
            continue;
        }

        // Read `hide_body_regions` from garment extras before despawning non-mesh nodes.
        let mut hide_regions = Vec::new();
        for &e in &all_garment {
            if let Some(raw) = scene_extras.get(e).ok().map(|s| s.value.as_str()).or_else(|| node_extras.get(e).ok().map(|n| n.value.as_str()))
                && let Some(IlTeatrinoTag::Garment { hide_body_regions, .. }) = parse_extras_json(raw)
                && !hide_body_regions.is_empty()
            {
                hide_regions = hide_body_regions;
                break;
            }
        }

        let mut ok = true;
        for &m in &mesh_entities {
            let Ok(skin) = skins.get(m) else {
                ok = false;
                break;
            };
            let Some(list) = ibms_assets.get(&skin.inverse_bindposes) else {
                ok = false;
                break;
            };
            if skin.joints.len() != list.len() {
                ok = false;
                break;
            }
            let mut new_joints = Vec::with_capacity(skin.joints.len());
            for (&joint, ibm) in skin.joints.iter().zip(list.iter()) {
                let Ok(name) = names.get(joint) else {
                    ok = false;
                    break;
                };
                let Some(&target) = base_joints.get(name.as_str()) else {
                    warn!("il-teatrino: garment missing base joint `{}`", name.as_str());
                    ok = false;
                    break;
                };
                if !base_ibms.get(name.as_str()).is_some_and(|b| b.abs_diff_eq(*ibm, IBM_TOLERANCE)) {
                    warn!("il-teatrino: garment IBM mismatch on joint `{}`", name.as_str());
                    ok = false;
                    break;
                }
                new_joints.push(target);
            }
            if !ok {
                break;
            }
            if let Ok(mut skin_mut) = skins.get_mut(m) {
                skin_mut.joints = new_joints;
            }
        }

        if ok {
            if let Ok(mut g) = garment_roots.get_mut(garment_root) {
                g.hide_body_regions = hide_regions;
            }
            let mesh_set: HashSet<Entity> = mesh_entities.iter().copied().collect();
            for &m in &mesh_entities {
                commands.entity(m).insert(ChildOf(garment_root));
            }
            for e in all_garment {
                if !mesh_set.contains(&e) {
                    commands.entity(e).despawn();
                }
            }
            commands.entity(garment_root).remove::<PendingGarmentRebind>();
        } else {
            commands.entity(garment_root).despawn();
        }
    }
}

/// Hides base body-region mesh nodes (`body_torso`, `body_upper_arms`, etc.) covered by active garments,
/// and hides `body_hair` when `wardrobe.hair_length < 0.0`.
pub fn sync_body_region_masks(
    actors: Query<(Entity, Option<&IlTeatrinoWardrobe>, &CanonicalHumanoidActor)>,
    garment_slots: Query<&GarmentSlotRoot>,
    children: Query<&Children>,
    names: Query<&Name>,
    mut vis: Query<&mut Visibility>,
) {
    for (base, wardrobe, actor) in &actors {
        if actor.archetype == "rocketbox" { continue; }
        let mut hidden: HashSet<&str> = HashSet::new();
        for g in &garment_slots {
            if g.base == base {
                for r in &g.hide_body_regions {
                    hidden.insert(r.as_str());
                }
            }
        }
        if wardrobe.is_some_and(|w| w.hair_length < 0.0) {
            hidden.insert("hair");
        }
        // Gather descendants once (excluding garment subtrees) so we can safely toggle `body_hands` vs `body_hands_fingers`.
        let mut nodes = Vec::new();
        let mut has_finger_node = false;
        let mut stack = vec![base];
        while let Some(e) = stack.pop() {
            if e != base && garment_slots.contains(e) {
                continue;
            }
            if let Ok(n) = names.get(e) {
                if n.as_str() == "body_hands_fingers" {
                    has_finger_node = true;
                }
                nodes.push(e);
            }
            if let Ok(ch) = children.get(e) {
                stack.extend(ch.iter());
            }
        }
        if has_finger_node {
            if wardrobe.is_some_and(|w| w.has_fingers) {
                hidden.insert("hands");
            } else {
                hidden.insert("hands_fingers");
            }
        }
        for e in nodes {
            if let Ok(n) = names.get(e)
                && let Some(region) = n.as_str().strip_prefix("body_")
            {
                let desired = if hidden.contains(region) { Visibility::Hidden } else { Visibility::Inherited };
                if let Ok(mut v) = vis.get_mut(e)
                    && *v != desired
                {
                    *v = desired;
                }
            }
        }
    }
}

pub fn sync_prop_sockets(
    mut commands: Commands,
    actors: Query<(Entity, &CanonicalHumanoidActor, &IlTeatrinoWardrobe)>,
    existing_props: Query<(Entity, &PropSocketRoot)>,
    children: Query<&Children>,
    names: Query<&Name>,
    garment_roots: Query<(), With<GarmentSlotRoot>>,
    server: Res<AssetServer>,
) {
    for (base, actor, wardrobe) in &actors {
        if wardrobe.lod >= 2 {
            for (prop_e, p) in &existing_props {
                if p.socket=="performance" {continue;}
                if p.base == base {
                    commands.entity(prop_e).despawn();
                }
            }
            continue;
        }
        let q = wardrobe.quality.as_str();
        let lod = wardrobe.lod;
        let hair_path = accessory_path_for(&hair_style_path(&wardrobe.hair_style), q, lod);
        let facial_path = accessory_path_for(&facial_hair_path(&wardrobe.facial_hair), q, lod);
        // A Rocketbox head has its own eyes, brows, nose, lips and expression rig.
        let native = actor.archetype == "rocketbox";
        let nose_path = if native { String::new() } else { accessory_path_for(&nose_style_path(&wardrobe.nose_style), q, lod) };
        let eye_path = if native { String::new() } else { accessory_path_for(&eye_style_path(&wardrobe.eye_style), q, lod) };
        let mouth_path = if native { String::new() } else { accessory_path_for(&mouth_style_path(&wardrobe.mouth_style), q, lod) };
        let brows_path = if eye_path.is_empty() { String::new() } else { accessory_path_for(EYEBROWS_PATH, q, lod) };
        let blush_path = if wardrobe.fx_blush { accessory_path_for(FX_BLUSH_PATH, q, lod) } else { String::new() };
        let tears_path = if wardrobe.fx_tears { accessory_path_for(FX_TEARS_PATH, q, lod) } else { String::new() };
        let sweat_path = if wardrobe.fx_sweat { accessory_path_for(FX_SWEAT_PATH, q, lod) } else { String::new() };
        let prop_scale = if actor.prop_scale > 0.05 { actor.prop_scale } else { 1.0 };
        let head_scale = if actor.head_scale.length_squared() > 0.01 { actor.head_scale } else { Vec3::ONE };
        let head_tf = Transform::from_scale(head_scale);
        let sockets = [
            ("hand_r", "hand.R", wardrobe.prop_hand_r.as_str(), Transform::from_translation(actor.hand_r_offset).with_scale(Vec3::splat(prop_scale))),
            ("hair", "head", hair_path.as_str(), head_tf),
            ("facial_hair", "head", facial_path.as_str(), head_tf),
            ("nose", "head", nose_path.as_str(), head_tf),
            ("eyes", "head", eye_path.as_str(), head_tf),
            ("mouth", "head", mouth_path.as_str(), head_tf),
            ("eyebrows", "head", brows_path.as_str(), head_tf),
            ("fx_blush", "head", blush_path.as_str(), head_tf),
            ("fx_tears", "head", tears_path.as_str(), head_tf),
            ("fx_sweat", "head", sweat_path.as_str(), head_tf),
        ];
        for (socket_name, joint_name, desired, tf) in sockets {
            let mut already = false;
            for (prop_e, p) in &existing_props {
                if p.socket=="performance" {continue;}
                if p.base == base && p.socket == socket_name {
                    if p.path == desired && !desired.is_empty() {
                        already = true;
                    } else {
                        commands.entity(prop_e).despawn();
                    }
                }
            }
            if already || desired.is_empty() {
                continue;
            }
            let mut stack = vec![base];
            let mut target_joint = None;
            while let Some(e) = stack.pop() {
                if e != base && garment_roots.contains(e) {
                    continue;
                }
                if e != base && names.get(e).is_ok_and(|n| n.as_str() == joint_name) {
                    target_joint = Some(e);
                    break;
                }
                if let Ok(ch) = children.get(e) {
                    stack.extend(ch.iter());
                }
            }
            if let Some(joint) = target_joint {
                let handle: Handle<WorldAsset> = server.load(format!("{desired}#Scene0"));
                commands.spawn((
                    WorldAssetRoot(handle),
                    PropSocketRoot { base, socket: socket_name.to_string(), path: desired.to_string() },
                    tf,
                    ChildOf(joint),
                ));
            }
        }
    }
}

pub fn apply_proportions(
    mut commands: Commands,
    mut actors: Query<(Entity, Ref<IlTeatrinoWardrobe>, &mut Transform, Option<&BaseActorScale>), With<CanonicalHumanoidActor>>,
) {
    for (e, wardrobe, mut tf, base_scale) in &mut actors {
        if !wardrobe.is_changed() {
            continue;
        }
        let base = base_scale.map_or(tf.scale, |b| b.0);
        if base_scale.is_none() {
            commands.entity(e).insert(BaseActorScale(base));
        }
        let h = wardrobe.height_scale.clamp(0.4, 2.0);
        tf.scale = base * h;
    }
}

/// Applies `body_slim`, `body_heavy`, and `muscularity` morph weights to both base body
/// and rebound garment meshes under each `CanonicalHumanoidActor`.
pub fn apply_morph_weights(
    actors: Query<(Entity, &IlTeatrinoWardrobe, &CanonicalHumanoidActor)>,
    children: Query<&Children>,
    meshes: Res<Assets<Mesh>>,
    mesh_handles: Query<&Mesh3d>,
    mut holders: Query<&mut MorphWeights>,
    mut mesh_morphs: Query<&mut MeshMorphWeights>,
) {
    for (base, w, actor) in &actors {
        if actor.archetype == "rocketbox" { continue; }
        let lookup = |name: &str| -> Option<f32> {
            match name {
                "body_slim" => Some(w.body_slim.clamp(0.0, 1.0)),
                "body_heavy" => Some(w.body_heavy.clamp(0.0, 1.0)),
                "muscularity" => Some(w.muscularity.clamp(0.0, 1.0)),
                "waist_narrow" => Some(w.waist_narrow.clamp(0.0, 1.0)),
                "hair_length" => Some(w.hair_length.clamp(0.0, 1.0)),
                "bust" => Some(w.bust.clamp(0.0, 1.0)),
                "face_round" => Some(if w.face_shape == "round" { 1.0 } else { 0.0 }),
                "face_pointy_chin" => Some(if w.face_shape == "pointy_chin" { 1.0 } else { 0.0 }),
                "face_double_chin" => Some(if w.face_shape == "double_chin" { 1.0 } else { 0.0 }),
                "face_wide" => Some(if w.face_shape == "wide" { 1.0 } else { 0.0 }),
                "face_square" => Some(if w.face_shape == "square" { 1.0 } else { 0.0 }),
                "eye_closed" => Some(if w.eye_expr == "eye_closed" { 1.0 } else { 0.0 }),
                "eye_sleepy" => Some(if w.eye_expr == "eye_sleepy" { 1.0 } else { 0.0 }),
                "eye_wide" => Some(if w.eye_expr == "eye_wide" { 1.0 } else { 0.0 }),
                "eye_happy" => Some(if w.eye_expr == "eye_happy" { 1.0 } else { 0.0 }),
                "eye_crying" => Some(if w.eye_expr == "eye_crying" { 1.0 } else { 0.0 }),
                "mouth_smile" => Some(if w.mouth_expr == "mouth_smile" { 1.0 } else { 0.0 }),
                "mouth_sad" => Some(if w.mouth_expr == "mouth_sad" { 1.0 } else { 0.0 }),
                "mouth_open" => Some(if w.mouth_expr == "mouth_open" { 1.0 } else { 0.0 }),
                "mouth_shout" => Some(if w.mouth_expr == "mouth_shout" { 1.0 } else { 0.0 }),
                "mouth_smirk" => Some(if w.mouth_expr == "mouth_smirk" { 1.0 } else { 0.0 }),
                "brow_happy" => Some(if w.brow_expr == "brow_happy" { 1.0 } else { 0.0 }),
                "brow_sad" => Some(if w.brow_expr == "brow_sad" { 1.0 } else { 0.0 }),
                "brow_angry" => Some(if w.brow_expr == "brow_angry" { 1.0 } else { 0.0 }),
                "brow_surprised" => Some(if w.brow_expr == "brow_surprised" { 1.0 } else { 0.0 }),
                "brow_sleepy" => Some(if w.brow_expr == "brow_sleepy" { 1.0 } else { 0.0 }),
                _ => None,
            }
        };
        for e in children.iter_descendants(base) {
            if let Ok(mut mw) = holders.get_mut(e) {
                let names = mw.first_mesh().and_then(|h| meshes.get(h)).and_then(|m| m.try_morph_target_names().ok().flatten());
                if let Some(names) = names {
                    let slice = mw.weights_mut();
                    for (i, n) in names.iter().enumerate() {
                        if let Some(val) = lookup(n)
                            && let Some(slot) = slice.get_mut(i)
                        {
                            *slot = val;
                        }
                    }
                }
            } else if let Ok(mut mmw) = mesh_morphs.get_mut(e)
                && let MeshMorphWeights::Value { weights: slice } = mmw.as_mut()
                && let Ok(mh) = mesh_handles.get(e)
                && let Some(names) = meshes.get(&mh.0).and_then(|m| m.try_morph_target_names().ok().flatten())
            {
                for (i, n) in names.iter().enumerate() {
                    if let Some(val) = lookup(n)
                        && let Some(slot) = slice.get_mut(i)
                    {
                        *slot = val;
                    }
                }
            }
        }
    }
}

pub fn vrm_to_crosswalk(name: &str) -> &str {
    match name {
        "hips" => "pelvis",
        "upperChest" => "chest",
        "leftUpperArm" => "upper_arm.L",
        "leftLowerArm" => "forearm.L",
        "leftHand" => "hand.L",
        "rightUpperArm" => "upper_arm.R",
        "rightLowerArm" => "forearm.R",
        "rightHand" => "hand.R",
        "leftUpperLeg" => "thigh.L",
        "leftLowerLeg" => "shin.L",
        "leftFoot" => "foot.L",
        "rightUpperLeg" => "thigh.R",
        "rightLowerLeg" => "shin.R",
        "rightFoot" => "foot.R",
        other => other,
    }
}

pub fn canonical_pose_spec(preset: &str) -> Option<&'static str> {
    match preset {
        "t_pose" => Some(""),
        "stand_idle" => Some("upper_arm.L=0,-5,-72;forearm.L=0,-10,0;upper_arm.R=0,5,72;forearm.R=0,10,0"),
        "stand_talk" => Some("spine=3,0,0;upper_arm.L=15,-25,-55;forearm.L=0,-65,0;upper_arm.R=0,5,72;forearm.R=0,10,0"),
        "seated" => Some("spine=4,0,0;chest=-4,0,0;upper_arm.L=0,-15,-65;forearm.L=0,-65,0;upper_arm.R=0,15,65;forearm.R=0,65,0;thigh.L=-85,0,0;shin.L=85,0,0;thigh.R=-85,0,0;shin.R=85,0,0"),
        "aim_pistol" => Some("spine=2,12,0;chest=0,8,0;neck=0,-10,0;head=0,-10,0;upper_arm.L=0,-10,-72;forearm.L=0,-20,0;upper_arm.R=0,85,5;forearm.R=0,5,0;thigh.L=-8,0,0;shin.L=8,0,0;thigh.R=10,0,0;shin.R=10,0,0"),
        "write_pad_knee" => Some("spine=10,0,0;head=18,0,0;upper_arm.L=25,-15,-45;forearm.L=0,-75,0;upper_arm.R=20,25,45;forearm.R=0,80,0;thigh.L=-75,0,0;shin.L=75,0,0;thigh.R=-75,0,0;shin.R=75,0,0"),
        _ => None,
    }
}

fn canonical_character(world: &mut World, params: &OperatorParameters) -> Option<Entity> {
    let target = params.as_str("entity");
    let mut chars = world.query_filtered::<(Entity, &Name, Has<Selected>), With<CanonicalHumanoidActor>>();
    let mut found = chars.iter(world).filter(|(_, n, selected)| target.map_or(*selected, |v| v == n.as_str()));
    if let Some((root, ..)) = found.next() {
        return found.next().is_none().then_some(root);
    }
    if target.is_none() { chars.single(world).ok().map(|v| v.0) } else { None }
}

fn commit_wardrobe(world: &mut World, root: Entity, w: &IlTeatrinoWardrobe) -> OperatorResult {
    let value = json!({
        "base_mesh": w.base_mesh,
        "quality": w.quality,
        "lod": w.lod,
        "top": w.top, "bottom": w.bottom, "prop_hand_r": w.prop_hand_r,
        "height_scale": w.height_scale, "arm_scale": w.arm_scale, "leg_scale": w.leg_scale,
        "weight_preset": w.weight_preset,
        "body_slim": w.body_slim, "body_heavy": w.body_heavy, "muscularity": w.muscularity,
        "bust": w.bust, "waist_narrow": w.waist_narrow, "hair_length": w.hair_length,
        "hair_style": w.hair_style, "facial_hair": w.facial_hair,
        "face_shape": w.face_shape, "nose_style": w.nose_style,
        "eye_style": w.eye_style, "mouth_style": w.mouth_style,
        "eye_expr": w.eye_expr, "mouth_expr": w.mouth_expr, "brow_expr": w.brow_expr,
        "fx_blush": w.fx_blush, "fx_tears": w.fx_tears, "fx_sweat": w.fx_sweat,
        "skin_texture": w.skin_texture, "skin_color": w.skin_color,
        "hair_color": w.hair_color, "eye_color": w.eye_color, "lip_color": w.lip_color,
        "top_color": w.top_color, "bottom_color": w.bottom_color, "sheen_preset": w.sheen_preset, "has_fingers": w.has_fingers,
    })
    .to_string();
    world
        .operator("component.set")
        .param("entity", root)
        .param("type_path", std::any::type_name::<IlTeatrinoWardrobe>().to_string())
        .param("field", String::new())
        .param("value", value)
        .call()
        .unwrap_or(OperatorResult::Cancelled)
}

fn switch_base_mesh(world: &mut World, root: Entity, mesh_id: &str) -> OperatorResult {
    let catalog = canonical_catalog();
    let Some(entry) = catalog.iter().find(|e| e.id == mesh_id) else {
        return OperatorResult::Cancelled;
    };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else {
        return OperatorResult::Cancelled;
    };
    w.base_mesh = entry.id.clone();
    if let Some(v) = garment_variant_from_path(&w.top) {
        w.top = garment_path_for_quality(&entry.id, &w.quality, "top", v);
    }
    if let Some(v) = garment_variant_from_path(&w.bottom) {
        w.bottom = garment_path_for_quality(&entry.id, &w.quality, "bottom", v);
    }
    let path = package_lod_path_for(&entry.id, &w.quality, w.lod);
    let handle: Handle<WorldAsset> = world.resource::<AssetServer>().load(format!("{path}#Scene0"));
    world.entity_mut(root).insert(WorldAssetRoot(handle));
    commit_wardrobe(world, root, &w)
}

fn switch_lod(world: &mut World, root: Entity, lod: u8) -> OperatorResult {
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else {
        return OperatorResult::Cancelled;
    };
    w.lod = lod.min(2);
    let path = package_lod_path_for(&w.base_mesh, &w.quality, w.lod);
    let handle: Handle<WorldAsset> = world.resource::<AssetServer>().load(format!("{path}#Scene0"));
    world.entity_mut(root).insert(WorldAssetRoot(handle));
    commit_wardrobe(world, root, &w)
}

fn switch_quality(world: &mut World, root: Entity, quality: &str) -> OperatorResult {
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else {
        return OperatorResult::Cancelled;
    };
    w.quality = match quality {
        "highpoly" => "highpoly".to_string(),
        "midground" => "midground".to_string(),
        _ => "lowpoly".to_string(),
    };
    if let Some(v) = garment_variant_from_path(&w.top) {
        w.top = garment_path_for_quality(&w.base_mesh, &w.quality, "top", v);
    }
    if let Some(v) = garment_variant_from_path(&w.bottom) {
        w.bottom = garment_path_for_quality(&w.base_mesh, &w.quality, "bottom", v);
    }
    let path = package_lod_path_for(&w.base_mesh, &w.quality, w.lod);
    let handle: Handle<WorldAsset> = world.resource::<AssetServer>().load(format!("{path}#Scene0"));
    world.entity_mut(root).insert(WorldAssetRoot(handle));
    commit_wardrobe(world, root, &w)
}

#[operator(id = "il_teatrino.canonical.set_quality", label = "Set Quality", description = "Switch a CanonicalHumanoidActor between lowpoly and highpoly matte mannequin packages")]
pub fn canonical_set_quality(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    let quality = params.as_str("quality").unwrap_or("lowpoly");
    switch_quality(world, root, quality)
}

#[operator(id = "il_teatrino.canonical.quality_lowpoly", label = "LowPoly", description = "Switch actor to lowpoly package")]
pub fn quality_lowpoly(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    switch_quality(w, root, "lowpoly")
}
#[operator(id = "il_teatrino.canonical.quality_highpoly", label = "HighPoly", description = "Switch actor to highpoly polished matte mannequin package")]
pub fn quality_highpoly(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    switch_quality(w, root, "highpoly")
}
#[operator(id = "il_teatrino.canonical.quality_midground", label = "Midground", description = "Switch actor to midground 5-20m stylized human package")]
pub fn quality_midground(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    switch_quality(w, root, "midground")
}

fn set_has_fingers(world: &mut World, params: &OperatorParameters, has_fingers: bool) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.has_fingers = has_fingers;
    commit_wardrobe(world, root, &w)
}

#[operator(id = "il_teatrino.canonical.set_hands", label = "Set Hands", description = "Toggle mannequin hands between ovoid (false) and 5-finger (true)")]
pub fn canonical_set_hands(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let hf = p.as_bool("has_fingers").unwrap_or(false);
    set_has_fingers(w, &p, hf)
}
#[operator(id = "il_teatrino.canonical.hands_ovoid", label = "Ovoid", description = "Use smooth ovoid mannequin hands")]
pub fn hands_ovoid(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_has_fingers(w, &p, false) }
#[operator(id = "il_teatrino.canonical.hands_fingers", label = "Fingers", description = "Use sculpted 5-finger mannequin hands")]
pub fn hands_fingers(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_has_fingers(w, &p, true) }
#[operator(id = "il_teatrino.canonical.toggle_fingers", label = "Toggle Fingers", description = "Toggle between ovoid and 5-finger mannequin hands")]
pub fn toggle_fingers(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let cur = w.get::<IlTeatrinoWardrobe>(root).is_some_and(|wr| wr.has_fingers);
    set_has_fingers(w, &p, !cur)
}

#[operator(id = "il_teatrino.canonical.set_lod", label = "Set LOD", description = "Switch a CanonicalHumanoidActor between LOD0 (high), LOD1 (low), and LOD2 (billboard)")]
pub fn canonical_set_lod(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    let lod = if let Some(s) = params.as_str("lod") {
        match s {
            "lod0" | "0" => 0,
            "lod1" | "1" => 1,
            "lod2" | "2" => 2,
            _ => 0,
        }
    } else if let Some(f) = params.as_float("lod") {
        (f as i32).clamp(0, 2) as u8
    } else {
        0
    };
    switch_lod(world, root, lod)
}

#[operator(id = "il_teatrino.canonical.lod_0", label = "LOD0", description = "Switch actor to smooth high-poly LOD0")]
pub fn lod_0(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    switch_lod(w, root, 0)
}
#[operator(id = "il_teatrino.canonical.lod_1", label = "LOD1", description = "Switch actor to low-poly LOD1")]
pub fn lod_1(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    switch_lod(w, root, 1)
}
#[operator(id = "il_teatrino.canonical.lod_2", label = "LOD2", description = "Switch actor to 4-vert billboard LOD2")]
pub fn lod_2(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    switch_lod(w, root, 2)
}

#[operator(id = "il_teatrino.canonical.set_base_mesh", label = "Set Base Mesh", description = "Switch a CanonicalHumanoidActor to a catalog base mesh ID")]
pub fn canonical_set_base_mesh(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    let mesh_id = params.as_str("mesh_id").unwrap_or(DEFAULT_BASE_MESH);
    switch_base_mesh(world, root, mesh_id)
}

#[operator(id = "il_teatrino.canonical.base_default", label = "Mannequin", description = "Reset base mesh to default mannequin")]
pub fn base_default(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    switch_base_mesh(world, root, DEFAULT_BASE_MESH)
}

#[operator(id = "il_teatrino.canonical.base_prev", label = "< Prev", description = "Switch to previous base mesh in catalog")]
pub fn base_prev(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    let catalog = canonical_catalog();
    let cur = world.get::<IlTeatrinoWardrobe>(root).map_or(DEFAULT_BASE_MESH, |w| w.base_mesh.as_str());
    let idx = catalog.iter().position(|e| e.id == cur).unwrap_or(0);
    let prev = (idx + catalog.len() - 1) % catalog.len();
    switch_base_mesh(world, root, &catalog[prev].id)
}

/// Maps between paired male/neutral and female base mesh IDs.
pub fn toggle_female_mesh_id(cur: &str) -> &'static str {
    match cur {
        "mannequin" => "female",
        "female" => "mannequin",
        "young" => "female_young",
        "female_young" => "young",
        "old" => "female_old",
        "female_old" => "old",
        "anime_young" => "female_anime",
        "female_anime" => "anime_young",
        "herculean" => "female_herculean",
        "female_herculean" => "herculean",
        _ => "female",
    }
}

#[operator(id = "il_teatrino.canonical.base_next", label = "Next >", description = "Switch to next base mesh in catalog")]
pub fn base_next(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    let catalog = canonical_catalog();
    let cur = world.get::<IlTeatrinoWardrobe>(root).map_or(DEFAULT_BASE_MESH, |w| w.base_mesh.as_str());
    let idx = catalog.iter().position(|e| e.id == cur).unwrap_or(0);
    let next = (idx + 1) % catalog.len();
    switch_base_mesh(world, root, &catalog[next].id)
}

#[operator(id = "il_teatrino.canonical.toggle_female", label = "Female/Male", description = "Toggle between paired male/neutral and female base mesh")]
pub fn toggle_female(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    let cur = world.get::<IlTeatrinoWardrobe>(root).map_or(DEFAULT_BASE_MESH, |w| w.base_mesh.as_str());
    let target = toggle_female_mesh_id(cur);
    switch_base_mesh(world, root, target)
}

#[operator(id = "il_teatrino.canonical.apply_pose", label = "Canonical Pose", description = "Apply a canonical pose preset to a CanonicalHumanoidActor")]
pub fn canonical_apply_pose(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let (Some(root), Some(preset)) = (canonical_character(world, &params), params.as_str("preset")) else { return OperatorResult::Cancelled };
    let Some(spec) = canonical_pose_spec(preset) else { return OperatorResult::Cancelled };
    commit_pose(world, root, preset, spec)
}

#[operator(id = "il_teatrino.canonical.set_slot", label = "Set Garment Slot", description = "Set top or bottom garment GLB path on a CanonicalHumanoidActor")]
pub fn canonical_set_slot(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let (Some(root), Some(slot), Some(path)) = (canonical_character(world, &params), params.as_str("slot"), params.as_str("path")) else {
        return OperatorResult::Cancelled;
    };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    match slot {
        "top" => w.top = path.to_string(),
        "bottom" => w.bottom = path.to_string(),
        _ => return OperatorResult::Cancelled,
    }
    commit_wardrobe(world, root, &w)
}

#[operator(id = "il_teatrino.canonical.set_prop", label = "Set Socket Prop", description = "Attach or clear a rigid prop on a CanonicalHumanoidActor socket")]
pub fn canonical_set_prop(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let (Some(root), Some(socket), Some(path)) = (canonical_character(world, &params), params.as_str("socket"), params.as_str("path")) else {
        return OperatorResult::Cancelled;
    };
    if socket != "hand_r" {
        return OperatorResult::Cancelled;
    }
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.prop_hand_r = path.to_string();
    commit_wardrobe(world, root, &w)
}

#[operator(id = "il_teatrino.canonical.set_proportions", label = "Set Proportions", description = "Set height/arm/leg scale on a CanonicalHumanoidActor")]
pub fn canonical_set_proportions(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    if let Some(h) = params.as_float("height") {
        w.height_scale = h as f32;
    }
    if let Some(a) = params.as_float("arms") {
        w.arm_scale = a as f32;
    }
    if let Some(l) = params.as_float("legs") {
        w.leg_scale = l as f32;
    }
    commit_wardrobe(world, root, &w)
}

// Panel button operators
#[operator(id = "il_teatrino.canonical.pose_tpose", label = "T-Pose", description = "Reset canonical character to T-Pose")]
pub fn pose_tpose(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    commit_pose(world, root, "t_pose", "")
}

#[operator(id = "il_teatrino.canonical.pose_idle", label = "Idle", description = "Apply canonical stand_idle pose")]
pub fn pose_idle(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    commit_pose(world, root, "stand_idle", canonical_pose_spec("stand_idle").unwrap())
}

#[operator(id = "il_teatrino.canonical.pose_seated", label = "Seated", description = "Apply canonical seated pose")]
pub fn pose_seated(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    commit_pose(world, root, "seated", canonical_pose_spec("seated").unwrap())
}

#[operator(id = "il_teatrino.canonical.pose_aim", label = "Aim", description = "Apply canonical aim_pistol pose")]
pub fn pose_aim(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    commit_pose(world, root, "aim_pistol", canonical_pose_spec("aim_pistol").unwrap())
}

fn set_slot_btn(world: &mut World, params: &OperatorParameters, slot: &str, path: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    match slot {
        "top" => w.top = path.to_string(),
        "bottom" => w.bottom = path.to_string(),
        "hand_r" => w.prop_hand_r = path.to_string(),
        _ => return OperatorResult::Cancelled,
    }
    commit_wardrobe(world, root, &w)
}

#[operator(id = "il_teatrino.canonical.top_none", label = "None", description = "Remove top garment")]
pub fn top_none(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_slot_btn(w, &p, "top", "") }
#[operator(id = "il_teatrino.canonical.top_tunic", label = "Tunic", description = "Equip tunic top")]
pub fn top_tunic(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let mesh = w.get::<IlTeatrinoWardrobe>(root).map_or(DEFAULT_BASE_MESH.to_string(), |wr| wr.base_mesh.clone());
    set_slot_btn(w, &p, "top", &garment_path_for(&mesh, "top", "tunic"))
}
#[operator(id = "il_teatrino.canonical.top_jacket", label = "Jacket", description = "Equip jacket top")]
pub fn top_jacket(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let mesh = w.get::<IlTeatrinoWardrobe>(root).map_or(DEFAULT_BASE_MESH.to_string(), |wr| wr.base_mesh.clone());
    set_slot_btn(w, &p, "top", &garment_path_for(&mesh, "top", "jacket"))
}

#[operator(id = "il_teatrino.canonical.bottom_none", label = "None", description = "Remove bottom garment")]
pub fn bottom_none(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_slot_btn(w, &p, "bottom", "") }
#[operator(id = "il_teatrino.canonical.bottom_trousers", label = "Trousers", description = "Equip trousers")]
pub fn bottom_trousers(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let mesh = w.get::<IlTeatrinoWardrobe>(root).map_or(DEFAULT_BASE_MESH.to_string(), |wr| wr.base_mesh.clone());
    set_slot_btn(w, &p, "bottom", &garment_path_for(&mesh, "bottom", "trousers"))
}
#[operator(id = "il_teatrino.canonical.bottom_shorts", label = "Shorts", description = "Equip shorts")]
pub fn bottom_shorts(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let mesh = w.get::<IlTeatrinoWardrobe>(root).map_or(DEFAULT_BASE_MESH.to_string(), |wr| wr.base_mesh.clone());
    set_slot_btn(w, &p, "bottom", &garment_path_for(&mesh, "bottom", "shorts"))
}

#[operator(id = "il_teatrino.canonical.prop_none", label = "None", description = "Clear hand_r prop")]
pub fn prop_none(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_slot_btn(w, &p, "hand_r", "") }
#[operator(id = "il_teatrino.canonical.prop_baton", label = "Baton", description = "Attach baton to hand_r")]
pub fn prop_baton(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_slot_btn(w, &p, "hand_r", "models/canonical/prop_baton.glb") }

fn set_height_btn(world: &mut World, params: &OperatorParameters, h: f32) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.height_scale = h;
    commit_wardrobe(world, root, &w)
}
#[operator(id = "il_teatrino.canonical.height_child", label = "Short", description = "Set canonical height scale to 0.88x")]
pub fn height_child(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_height_btn(w, &p, 0.88) }
#[operator(id = "il_teatrino.canonical.height_std", label = "Avg", description = "Set canonical height scale to 1.0x")]
pub fn height_std(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_height_btn(w, &p, 1.0) }
#[operator(id = "il_teatrino.canonical.height_tall", label = "Tall", description = "Set canonical height scale to 1.15x")]
pub fn height_tall(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_height_btn(w, &p, 1.15) }

pub fn weight_preset_values(preset: &str) -> Option<(f32, f32, f32)> {
    match preset {
        "slim" => Some((1.0, 0.0, 0.0)),
        "average" => Some((0.0, 0.0, 0.0)),
        "heavy" => Some((0.0, 1.0, 0.0)),
        "muscular" => Some((0.0, 0.0, 1.0)),
        _ => None,
    }
}

fn set_weight_preset(world: &mut World, params: &OperatorParameters, preset: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some((slim, heavy, musc)) = weight_preset_values(preset) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.weight_preset = preset.to_string();
    w.body_slim = slim;
    w.body_heavy = heavy;
    w.muscularity = musc;
    commit_wardrobe(world, root, &w)
}

#[operator(id = "il_teatrino.canonical.set_weight", label = "Set Weight", description = "Set weight/build morph preset (slim|average|heavy|muscular) or explicit weights")]
pub fn canonical_set_weight(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    if let Some(preset) = params.as_str("preset") {
        return set_weight_preset(world, &params, preset);
    }
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.weight_preset = "custom".to_string();
    if let Some(v) = params.as_float("slim") { w.body_slim = v as f32; }
    if let Some(v) = params.as_float("heavy") { w.body_heavy = v as f32; }
    if let Some(v) = params.as_float("muscular") { w.muscularity = v as f32; }
    commit_wardrobe(world, root, &w)
}

#[operator(id = "il_teatrino.canonical.weight_slim", label = "Slim", description = "Apply slim body morph")]
pub fn weight_slim(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_weight_preset(w, &p, "slim") }
#[operator(id = "il_teatrino.canonical.weight_avg", label = "Avg", description = "Reset body build morphs")]
pub fn weight_avg(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_weight_preset(w, &p, "average") }
#[operator(id = "il_teatrino.canonical.weight_heavy", label = "Heavy", description = "Apply heavy body morph")]
pub fn weight_heavy(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_weight_preset(w, &p, "heavy") }
#[operator(id = "il_teatrino.canonical.weight_muscular", label = "Muscular", description = "Apply muscular body morph")]
pub fn weight_muscular(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_weight_preset(w, &p, "muscular") }

pub fn hair_preset_value(preset: &str) -> Option<f32> {
    match preset {
        "bald" => Some(-1.0),
        "short" => Some(0.0),
        "medium" => Some(0.5),
        "long" => Some(1.0),
        _ => None,
    }
}

fn set_bust_val(world: &mut World, params: &OperatorParameters, v: f32) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.bust = v.clamp(0.0, 1.0);
    commit_wardrobe(world, root, &w)
}

#[operator(id = "il_teatrino.canonical.set_bust", label = "Set Bust", description = "Set female bust morph weight (0.0..1.0)")]
pub fn canonical_set_bust(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_bust_val(w, &p, p.as_float("value").unwrap_or(0.5) as f32)
}
#[operator(id = "il_teatrino.canonical.bust_s", label = "Bust S", description = "Set bust to 0.0")]
pub fn bust_s(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_bust_val(w, &p, 0.0) }
#[operator(id = "il_teatrino.canonical.bust_m", label = "Bust M", description = "Set bust to 0.5")]
pub fn bust_m(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_bust_val(w, &p, 0.5) }
#[operator(id = "il_teatrino.canonical.bust_l", label = "Bust L", description = "Set bust to 1.0")]
pub fn bust_l(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_bust_val(w, &p, 1.0) }

fn set_waist_val(world: &mut World, params: &OperatorParameters, v: f32) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.waist_narrow = v.clamp(0.0, 1.0);
    commit_wardrobe(world, root, &w)
}

#[operator(id = "il_teatrino.canonical.set_waist", label = "Set Waist", description = "Set waist_narrow morph weight (0.0..1.0)")]
pub fn canonical_set_waist(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_waist_val(w, &p, p.as_float("value").unwrap_or(0.0) as f32)
}
#[operator(id = "il_teatrino.canonical.waist_std", label = "Waist Std", description = "Reset waist_narrow to 0.0")]
pub fn waist_std(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_waist_val(w, &p, 0.0) }
#[operator(id = "il_teatrino.canonical.waist_cinch", label = "Cinch", description = "Set waist_narrow to 0.85")]
pub fn waist_cinch(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_waist_val(w, &p, 0.85) }

fn set_hair_val(world: &mut World, params: &OperatorParameters, v: f32) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.hair_length = v.clamp(-1.0, 1.0);
    commit_wardrobe(world, root, &w)
}

#[operator(id = "il_teatrino.canonical.set_hair", label = "Set Hair Length", description = "Set hair preset (bald|short|medium|long) or length (-1.0..1.0)")]
pub fn canonical_set_hair(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    if let Some(preset) = p.as_str("preset") {
        let Some(v) = hair_preset_value(preset) else { return OperatorResult::Cancelled };
        return set_hair_val(w, &p, v);
    }
    set_hair_val(w, &p, p.as_float("length").unwrap_or(0.0) as f32)
}
#[operator(id = "il_teatrino.canonical.hair_bald", label = "Bald", description = "Hide body_hair")]
pub fn hair_bald(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_hair_val(w, &p, -1.0) }
#[operator(id = "il_teatrino.canonical.hair_short", label = "Short", description = "Short hair (0.0)")]
pub fn hair_short(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_hair_val(w, &p, 0.0) }
#[operator(id = "il_teatrino.canonical.hair_med", label = "Med", description = "Medium hair (0.5)")]
pub fn hair_med(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_hair_val(w, &p, 0.5) }
#[operator(id = "il_teatrino.canonical.hair_long", label = "Long", description = "Long hair (1.0)")]
pub fn hair_long(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_hair_val(w, &p, 1.0) }

fn set_hair_style_val(world: &mut World, params: &OperatorParameters, style: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.hair_style = if style == "bald" || style == "none" { String::new() } else { style.to_string() };
    commit_wardrobe(world, root, &w)
}

#[operator(id = "il_teatrino.canonical.set_hair_style", label = "Set Hair Style", description = "Set hair style (bald|straight|semibald|ponytail|twintails|afro|curly)")]
pub fn canonical_set_hair_style(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_hair_style_val(w, &p, p.as_str("style").unwrap_or("bald"))
}
#[operator(id = "il_teatrino.canonical.hstyle_bald", label = "Bald", description = "Remove hair")]
pub fn hstyle_bald(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_hair_style_val(w, &p, "bald") }
#[operator(id = "il_teatrino.canonical.hstyle_straight", label = "Straight", description = "Straight hair")]
pub fn hstyle_straight(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_hair_style_val(w, &p, "straight") }
#[operator(id = "il_teatrino.canonical.hstyle_semibald", label = "Semibald", description = "Semibald hair")]
pub fn hstyle_semibald(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_hair_style_val(w, &p, "semibald") }
#[operator(id = "il_teatrino.canonical.hstyle_ponytail", label = "Ponytail", description = "Ponytail hair")]
pub fn hstyle_ponytail(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_hair_style_val(w, &p, "ponytail") }
#[operator(id = "il_teatrino.canonical.hstyle_twintails", label = "Twintails", description = "Twintails hair")]
pub fn hstyle_twintails(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_hair_style_val(w, &p, "twintails") }
#[operator(id = "il_teatrino.canonical.hstyle_afro", label = "Afro", description = "Afro hair")]
pub fn hstyle_afro(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_hair_style_val(w, &p, "afro") }
#[operator(id = "il_teatrino.canonical.hstyle_curly", label = "Curly", description = "Curly hair")]
pub fn hstyle_curly(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_hair_style_val(w, &p, "curly") }

fn set_facial_hair_val(world: &mut World, params: &OperatorParameters, style: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.facial_hair = if style == "none" { String::new() } else { style.to_string() };
    commit_wardrobe(world, root, &w)
}

#[operator(id = "il_teatrino.canonical.set_facial_hair", label = "Set Facial Hair", description = "Set male facial hair (none|light_stubble|mustache|goatee|chin)")]
pub fn canonical_set_facial_hair(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_facial_hair_val(w, &p, p.as_str("style").unwrap_or("none"))
}
#[operator(id = "il_teatrino.canonical.fhair_none", label = "None", description = "Remove facial hair")]
pub fn fhair_none(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_facial_hair_val(w, &p, "none") }
#[operator(id = "il_teatrino.canonical.fhair_stubble", label = "Stubble", description = "Light stubble")]
pub fn fhair_stubble(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_facial_hair_val(w, &p, "light_stubble") }
#[operator(id = "il_teatrino.canonical.fhair_mustache", label = "Mustache", description = "Mustache")]
pub fn fhair_mustache(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_facial_hair_val(w, &p, "mustache") }
#[operator(id = "il_teatrino.canonical.fhair_goatee", label = "Goatee", description = "Goatee")]
pub fn fhair_goatee(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_facial_hair_val(w, &p, "goatee") }
#[operator(id = "il_teatrino.canonical.fhair_chin", label = "Chin", description = "Chin beard")]
pub fn fhair_chin(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_facial_hair_val(w, &p, "chin") }

fn set_face_shape_val(world: &mut World, params: &OperatorParameters, shape: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.face_shape = shape.to_string();
    commit_wardrobe(world, root, &w)
}

#[operator(id = "il_teatrino.canonical.set_face_shape", label = "Set Face Shape", description = "Set face shape (default|round|pointy_chin|double_chin|wide|square)")]
pub fn canonical_set_face_shape(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_face_shape_val(w, &p, p.as_str("shape").unwrap_or("default"))
}
#[operator(id = "il_teatrino.canonical.face_default", label = "Default", description = "Default face shape")]
pub fn face_default(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_face_shape_val(w, &p, "default") }
#[operator(id = "il_teatrino.canonical.face_round", label = "Round", description = "Round face shape")]
pub fn face_round(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_face_shape_val(w, &p, "round") }
#[operator(id = "il_teatrino.canonical.face_pointy", label = "Pointy", description = "Pointy chin face shape")]
pub fn face_pointy(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_face_shape_val(w, &p, "pointy_chin") }
#[operator(id = "il_teatrino.canonical.face_double_chin", label = "DblChin", description = "Double chin face shape")]
pub fn face_double_chin(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_face_shape_val(w, &p, "double_chin") }
#[operator(id = "il_teatrino.canonical.face_wide", label = "Wide", description = "Wide face shape")]
pub fn face_wide(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_face_shape_val(w, &p, "wide") }
#[operator(id = "il_teatrino.canonical.face_square", label = "Square", description = "Square face shape")]
pub fn face_square(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_face_shape_val(w, &p, "square") }

fn set_nose_style_val(world: &mut World, params: &OperatorParameters, style: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.nose_style = if style == "none" { String::new() } else { style.to_string() };
    commit_wardrobe(world, root, &w)
}

#[operator(id = "il_teatrino.canonical.set_nose_style", label = "Set Nose", description = "Set nose style (none|straight|button|wide|long|aquiline|flat)")]
pub fn canonical_set_nose_style(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_nose_style_val(w, &p, p.as_str("style").unwrap_or("straight"))
}
#[operator(id = "il_teatrino.canonical.nose_none", label = "None", description = "Hide nose")]
pub fn nose_none(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_nose_style_val(w, &p, "none") }
#[operator(id = "il_teatrino.canonical.nose_straight", label = "Straight", description = "Straight nose")]
pub fn nose_straight(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_nose_style_val(w, &p, "straight") }
#[operator(id = "il_teatrino.canonical.nose_button", label = "Button", description = "Button nose")]
pub fn nose_button(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_nose_style_val(w, &p, "button") }
#[operator(id = "il_teatrino.canonical.nose_wide", label = "Wide", description = "Wide nose")]
pub fn nose_wide(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_nose_style_val(w, &p, "wide") }
#[operator(id = "il_teatrino.canonical.nose_long", label = "Long", description = "Long nose")]
pub fn nose_long(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_nose_style_val(w, &p, "long") }
#[operator(id = "il_teatrino.canonical.nose_aquiline", label = "Aquiline", description = "Aquiline nose")]
pub fn nose_aquiline(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_nose_style_val(w, &p, "aquiline") }
#[operator(id = "il_teatrino.canonical.nose_flat", label = "Flat", description = "Flat nose")]
pub fn nose_flat(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_nose_style_val(w, &p, "flat") }

fn set_expr_preset(world: &mut World, params: &OperatorParameters, preset: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some((eye, mouth, brow, blush, tears, sweat)) = expression_preset_values(preset) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.eye_expr = eye.to_string();
    w.mouth_expr = mouth.to_string();
    w.brow_expr = brow.to_string();
    w.fx_blush = blush;
    w.fx_tears = tears;
    w.fx_sweat = sweat;
    commit_wardrobe(world, root, &w)
}

#[operator(id = "il_teatrino.canonical.set_expression", label = "Set Expression", description = "Set linked eye/mouth/eyebrow/FX expression preset")]
pub fn canonical_set_expression(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_expr_preset(w, &p, p.as_str("preset").unwrap_or("neutral"))
}
#[operator(id = "il_teatrino.canonical.expr_neutral", label = "Neutral", description = "Neutral expression")]
pub fn expr_neutral(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_expr_preset(w, &p, "neutral") }
#[operator(id = "il_teatrino.canonical.expr_happy", label = "Happy", description = "Happy expression")]
pub fn expr_happy(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_expr_preset(w, &p, "happy") }
#[operator(id = "il_teatrino.canonical.expr_sad", label = "Sad", description = "Sad expression")]
pub fn expr_sad(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_expr_preset(w, &p, "sad") }
#[operator(id = "il_teatrino.canonical.expr_angry", label = "Angry", description = "Angry expression")]
pub fn expr_angry(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_expr_preset(w, &p, "angry") }
#[operator(id = "il_teatrino.canonical.expr_sleepy", label = "Sleepy", description = "Sleepy expression")]
pub fn expr_sleepy(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_expr_preset(w, &p, "sleepy") }
#[operator(id = "il_teatrino.canonical.expr_crying", label = "Crying", description = "Crying expression with tears")]
pub fn expr_crying(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_expr_preset(w, &p, "crying") }
#[operator(id = "il_teatrino.canonical.expr_embarrassed", label = "Embarrassed", description = "Embarrassed expression with blush and sweat")]
pub fn expr_embarrassed(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_expr_preset(w, &p, "embarrassed") }

fn set_eye_style_val(world: &mut World, params: &OperatorParameters, style: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.eye_style = style.to_string();
    commit_wardrobe(world, root, &w)
}
#[operator(id = "il_teatrino.canonical.set_eye_style", label = "Set Eye Style", description = "Set eye style (standard|anime_big|almond_asian|comic|bored|round)")]
pub fn canonical_set_eye_style(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_eye_style_val(w, &p, p.as_str("style").unwrap_or("standard"))
}
#[operator(id = "il_teatrino.canonical.eye_std", label = "Std", description = "Standard eyes")]
pub fn eye_std(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_eye_style_val(w, &p, "standard") }
#[operator(id = "il_teatrino.canonical.eye_anime", label = "Anime", description = "Anime big eyes")]
pub fn eye_anime(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_eye_style_val(w, &p, "anime_big") }
#[operator(id = "il_teatrino.canonical.eye_almond", label = "Almond", description = "Almond/Asian eyes")]
pub fn eye_almond(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_eye_style_val(w, &p, "almond_asian") }
#[operator(id = "il_teatrino.canonical.eye_comic", label = "Comic", description = "Comic eyes")]
pub fn eye_comic(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_eye_style_val(w, &p, "comic") }
#[operator(id = "il_teatrino.canonical.eye_bored", label = "Bored", description = "Bored eyes")]
pub fn eye_bored(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_eye_style_val(w, &p, "bored") }
#[operator(id = "il_teatrino.canonical.eye_round", label = "Round", description = "Round eyes")]
pub fn eye_round(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_eye_style_val(w, &p, "round") }

fn set_mouth_style_val(world: &mut World, params: &OperatorParameters, style: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.mouth_style = style.to_string();
    commit_wardrobe(world, root, &w)
}
#[operator(id = "il_teatrino.canonical.set_mouth_style", label = "Set Mouth Style", description = "Set mouth style (standard|full|thin|small_anime|comic)")]
pub fn canonical_set_mouth_style(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_mouth_style_val(w, &p, p.as_str("style").unwrap_or("standard"))
}
#[operator(id = "il_teatrino.canonical.mouth_std", label = "Std", description = "Standard mouth")]
pub fn mouth_std(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_mouth_style_val(w, &p, "standard") }
#[operator(id = "il_teatrino.canonical.mouth_full", label = "Full", description = "Full lips")]
pub fn mouth_full(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_mouth_style_val(w, &p, "full") }
#[operator(id = "il_teatrino.canonical.mouth_thin", label = "Thin", description = "Thin lips")]
pub fn mouth_thin(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_mouth_style_val(w, &p, "thin") }
#[operator(id = "il_teatrino.canonical.mouth_anime", label = "Anime", description = "Small anime mouth")]
pub fn mouth_anime(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_mouth_style_val(w, &p, "small_anime") }
#[operator(id = "il_teatrino.canonical.mouth_comic", label = "Comic", description = "Comic mouth")]
pub fn mouth_comic(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_mouth_style_val(w, &p, "comic") }

#[operator(id = "il_teatrino.canonical.set_face_fx", label = "Set Face FX", description = "Set blush/tears/sweat FX toggles")]
pub fn canonical_set_face_fx(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let Some(mut wr) = w.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    if let Some(b) = p.as_bool("blush") { wr.fx_blush = b; }
    if let Some(t) = p.as_bool("tears") { wr.fx_tears = t; }
    if let Some(s) = p.as_bool("sweat") { wr.fx_sweat = s; }
    commit_wardrobe(w, root, &wr)
}
#[operator(id = "il_teatrino.canonical.fx_toggle_blush", label = "Blush", description = "Toggle blush FX")]
pub fn fx_toggle_blush(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let Some(mut wr) = w.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    wr.fx_blush = !wr.fx_blush;
    commit_wardrobe(w, root, &wr)
}
#[operator(id = "il_teatrino.canonical.fx_toggle_tears", label = "Tears", description = "Toggle tears FX")]
pub fn fx_toggle_tears(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let Some(mut wr) = w.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    wr.fx_tears = !wr.fx_tears;
    commit_wardrobe(w, root, &wr)
}
#[operator(id = "il_teatrino.canonical.fx_toggle_sweat", label = "Sweat", description = "Toggle sweat FX")]
pub fn fx_toggle_sweat(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let Some(mut wr) = w.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    wr.fx_sweat = !wr.fx_sweat;
    commit_wardrobe(w, root, &wr)
}

fn set_skin_tex(world: &mut World, params: &OperatorParameters, path: String) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut wr) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    wr.skin_texture = path;
    wr.skin_color.clear();
    commit_wardrobe(world, root, &wr)
}

#[operator(id = "il_teatrino.canonical.set_skin_texture", label = "Set Skin Texture", description = "Set PNG skin texture by preset or asset path")]
pub fn canonical_set_skin_texture(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let path = p
        .as_str("path")
        .map(str::to_string)
        .or_else(|| p.as_str("preset").map(skin_texture_path))
        .unwrap_or_default();
    set_skin_tex(w, &p, path)
}
#[operator(id = "il_teatrino.canonical.skin_default", label = "Default", description = "Default skin PNG")]
pub fn skin_default(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_skin_tex(w, &p, skin_texture_path("default")) }
#[operator(id = "il_teatrino.canonical.skin_fair", label = "Fair", description = "Fair skin PNG")]
pub fn skin_fair(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_skin_tex(w, &p, skin_texture_path("fair")) }
#[operator(id = "il_teatrino.canonical.skin_tan", label = "Tan", description = "Tan skin PNG")]
pub fn skin_tan(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_skin_tex(w, &p, skin_texture_path("tan")) }
#[operator(id = "il_teatrino.canonical.skin_dark", label = "Dark", description = "Dark skin PNG")]
pub fn skin_dark(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_skin_tex(w, &p, skin_texture_path("dark")) }
#[operator(id = "il_teatrino.canonical.skin_freckles", label = "Freckles", description = "Freckles skin PNG")]
pub fn skin_freckles(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_skin_tex(w, &p, skin_texture_path("freckles")) }
#[operator(id = "il_teatrino.canonical.skin_tattoos", label = "Tattoos", description = "Tattoos skin PNG")]
pub fn skin_tattoos(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_skin_tex(w, &p, skin_texture_path("tattoos")) }
#[operator(id = "il_teatrino.canonical.skin_cyber", label = "Cyber", description = "Cyber skin PNG")]
pub fn skin_cyber(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult { set_skin_tex(w, &p, skin_texture_path("cyber")) }

#[operator(id = "il_teatrino.canonical.set_colors", label = "Set Colors", description = "Set hex colors for skin, hair, eyes, lips, top, bottom")]
pub fn canonical_set_colors(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let Some(mut wr) = w.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    if let Some(v) = p.as_str("skin") { wr.skin_color = v.to_string(); }
    if let Some(v) = p.as_str("hair") { wr.hair_color = v.to_string(); }
    if let Some(v) = p.as_str("eyes") { wr.eye_color = v.to_string(); }
    if let Some(v) = p.as_str("lips") { wr.lip_color = v.to_string(); }
    if let Some(v) = p.as_str("top") { wr.top_color = v.to_string(); }
    if let Some(v) = p.as_str("bottom") { wr.bottom_color = v.to_string(); }
    commit_wardrobe(w, root, &wr)
}

/// Applies per-actor PNG skin textures and semantic slot hex colors (`skin`, `hair`, `eye_iris`,
/// `lips`, `garment_top`, `garment_bottom`) by cloning `StandardMaterial` handles.
pub fn apply_material_appearance(
    mut commands: Commands,
    actors: Query<(Entity, Ref<IlTeatrinoWardrobe>), With<CanonicalHumanoidActor>>,
    children: Query<&Children>,
    mat_names: Query<&GltfMaterialName>,
    mat_handles: Query<&MeshMaterial3d<StandardMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
) {
    for (base, w) in &actors {
        if !w.is_changed() {
            continue;
        }
        let skin_tex = (!w.skin_texture.is_empty()).then(|| server.load::<Image>(w.skin_texture.clone()));
        let skin_col = parse_hex_color(&w.skin_color);
        let hair_col = parse_hex_color(&w.hair_color);
        let eye_col = parse_hex_color(&w.eye_color);
        let lip_col = parse_hex_color(&w.lip_color);
        let top_col = parse_hex_color(&w.top_color);
        let bottom_col = parse_hex_color(&w.bottom_color);
        if skin_tex.is_none() && skin_col.is_none() && hair_col.is_none() && eye_col.is_none() && lip_col.is_none() && top_col.is_none() && bottom_col.is_none() {
            continue;
        }
        for e in children.iter_descendants(base) {
            let Ok(mname) = mat_names.get(e) else { continue };
            let Ok(mh) = mat_handles.get(e) else { continue };
            let Some(mut mat) = materials.get(&mh.0).cloned() else { continue };
            let mut changed = false;
            match mname.0.as_str() {
                "skin" => {
                    if let Some(ref tex) = skin_tex {
                        mat.base_color_texture = Some(tex.clone());
                        mat.base_color = skin_col.unwrap_or(Color::WHITE);
                        changed = true;
                    } else if let Some(c) = skin_col {
                        mat.base_color_texture = None;
                        mat.base_color = c;
                        changed = true;
                    }
                }
                "hair" => if let Some(c) = hair_col { mat.base_color = c; changed = true; },
                "eye_iris" => if let Some(c) = eye_col { mat.base_color = c; changed = true; },
                "lips" => if let Some(c) = lip_col { mat.base_color = c; changed = true; },
                "garment_top" => if let Some(c) = top_col { mat.base_color = c; changed = true; },
                "garment_bottom" => if let Some(c) = bottom_col { mat.base_color = c; changed = true; },
                _ => {}
            }
            if changed {
                let new_h = materials.add(mat);
                commands.entity(e).insert(MeshMaterial3d(new_h));
            }
        }
    }
}

pub fn update_canonical_panel(
    selected: Query<(Option<&CanonicalHumanoidActor>, Option<&IlTeatrinoWardrobe>), With<Selected>>,
    mut sections: Query<&mut Node, With<CanonicalControlsSection>>,
    mut texts: Query<&mut Text, With<CanonicalStatusText>>,
) {
    let found = selected.iter().find_map(|(a, w)| a.map(|a| (a, w)));
    let display = if found.is_some() { Display::Flex } else { Display::None };
    for mut node in &mut sections {
        if node.display != display {
            node.display = display;
        }
    }
    if let Some((actor, wardrobe)) = found {
        let h = wardrobe.map_or(1.0, |w| w.height_scale);
        let mesh = wardrobe.map_or(DEFAULT_BASE_MESH, |w| w.base_mesh.as_str());
        let wt = wardrobe.map_or("average", |w| w.weight_preset.as_str());
        let lod = wardrobe.map_or(0, |w| w.lod);
        let q = wardrobe.map_or("lowpoly", |w| w.quality.as_str());
        let msg = format!("Canonical: {} [{mesh} {q} LOD{lod}] h={h:.2}x w={wt}", actor.skeleton);
        for mut text in &mut texts {
            if text.0 != msg {
                text.0 = msg.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_extras_object_and_string() {
        let obj_json = r#"{"il_teatrino":{"schema":1,"kind":"canonical_humanoid","skeleton":"il_teatrino_humanoid_v1","slots":["top","bottom"],"sockets":{"hand_r":{"joint":"hand.R"}}}}"#;
        let tag = parse_extras_json(obj_json).expect("object tag");
        assert!(matches!(tag, IlTeatrinoTag::CanonicalHumanoid { ref skeleton, .. } if skeleton == CANONICAL_SKELETON_V1));

        let str_json = r#"{"il_teatrino":"{\"schema\":1,\"kind\":\"garment\",\"skeleton\":\"il_teatrino_humanoid_v1\",\"slot\":\"top\",\"variant\":\"tunic\"}"}"#;
        let gtag = parse_extras_json(str_json).expect("string tag");
        assert!(matches!(gtag, IlTeatrinoTag::Garment { ref slot, ref variant, .. } if slot == "top" && variant == "tunic"));

        assert!(parse_extras_json(r#"{"other":123}"#).is_none());
        assert!(parse_extras_json(r#"{"il_teatrino":{"schema":99,"kind":"canonical_humanoid","skeleton":"x"}}"#).is_none());
    }

    #[test]
    fn auto_detects_scene_and_node_extras_only_for_canonical() {
        let mut app = App::new();
        app.add_systems(Update, detect_canonical_actors);

        let canonical_root = app.world_mut().spawn(WorldAssetRoot::default()).id();
        app.world_mut().spawn((
            GltfSceneExtras { value: r#"{"il_teatrino":{"schema":1,"kind":"canonical_humanoid","skeleton":"il_teatrino_humanoid_v1","slots":["top"]}}"#.into() },
            ChildOf(canonical_root),
        ));

        let node_root = app.world_mut().spawn(WorldAssetRoot::default()).id();
        app.world_mut().spawn((
            GltfExtras { value: r#"{"il_teatrino":{"schema":1,"kind":"canonical_humanoid","skeleton":"il_teatrino_humanoid_v1"}}"#.into() },
            ChildOf(node_root),
        ));

        let untagged_root = app.world_mut().spawn(WorldAssetRoot::default()).id();
        app.world_mut().spawn((GltfSceneExtras { value: r#"{"author":"someone"}"#.into() }, ChildOf(untagged_root)));

        app.update();

        assert!(app.world().get::<CanonicalHumanoidActor>(canonical_root).is_some());
        assert!(app.world().get::<IlTeatrinoWardrobe>(canonical_root).is_some());
        assert!(app.world().get::<CanonicalHumanoidActor>(node_root).is_some());
        assert!(app.world().get::<CanonicalHumanoidActor>(untagged_root).is_none());
    }

    #[test]
    fn garment_rebind_validates_ibms_and_rejects_mismatch() {
        let mut app = App::new();
        app.init_resource::<Assets<SkinnedMeshInverseBindposes>>();
        app.add_systems(Update, rebind_pending_garments);

        let ibms = vec![Mat4::IDENTITY, Mat4::from_translation(Vec3::Y).inverse()];
        let ibm_h = app.world_mut().resource_mut::<Assets<SkinnedMeshInverseBindposes>>().add(SkinnedMeshInverseBindposes::from(ibms.clone()));

        let base = app.world_mut().spawn_empty().id();
        let j0 = app.world_mut().spawn((Name::new("pelvis"), ChildOf(base))).id();
        let j1 = app.world_mut().spawn((Name::new("spine"), ChildOf(base))).id();
        app.world_mut().spawn((SkinnedMesh { inverse_bindposes: ibm_h.clone(), joints: vec![j0, j1] }, ChildOf(base)));

        // Valid garment
        let g_ok = app.world_mut().spawn((GarmentSlotRoot { base, slot: "top".into(), path: "ok.glb".into(), hide_body_regions: vec![] }, PendingGarmentRebind { base }, ChildOf(base))).id();
        let gj0 = app.world_mut().spawn((Name::new("pelvis"), ChildOf(g_ok))).id();
        let gj1 = app.world_mut().spawn((Name::new("spine"), ChildOf(g_ok))).id();
        let g_mesh = app.world_mut().spawn((SkinnedMesh { inverse_bindposes: ibm_h, joints: vec![gj0, gj1] }, ChildOf(g_ok))).id();

        // Mismatched IBM garment
        let bad_ibm_h = app.world_mut().resource_mut::<Assets<SkinnedMeshInverseBindposes>>().add(SkinnedMeshInverseBindposes::from(vec![
            Mat4::IDENTITY,
            Mat4::from_translation(Vec3::new(0.0, 5.0, 0.0)).inverse(),
        ]));
        let g_bad = app.world_mut().spawn((GarmentSlotRoot { base, slot: "bottom".into(), path: "bad.glb".into(), hide_body_regions: vec![] }, PendingGarmentRebind { base }, ChildOf(base))).id();
        let bj0 = app.world_mut().spawn((Name::new("pelvis"), ChildOf(g_bad))).id();
        let bj1 = app.world_mut().spawn((Name::new("spine"), ChildOf(g_bad))).id();
        app.world_mut().spawn((SkinnedMesh { inverse_bindposes: bad_ibm_h, joints: vec![bj0, bj1] }, ChildOf(g_bad)));

        app.update();

        assert_eq!(app.world().get::<SkinnedMesh>(g_mesh).unwrap().joints, vec![j0, j1]);
        assert!(app.world().get::<PendingGarmentRebind>(g_ok).is_none());
        assert!(app.world().get_entity(g_bad).is_err(), "mismatched garment must be despawned");
    }

    #[test]
    fn canonical_pose_presets_and_vrm_mapping_resolve() {
        assert_eq!(vrm_to_crosswalk("leftUpperArm"), "upper_arm.L");
        assert_eq!(vrm_to_crosswalk("hips"), "pelvis");
        for preset in ["t_pose", "stand_idle", "stand_talk", "seated", "aim_pistol", "write_pad_knee"] {
            assert!(canonical_pose_spec(preset).is_some(), "missing preset {preset}");
        }
    }

    #[test]
    fn catalog_defaults_to_mannequin_and_remaps_garments() {
        let cat = canonical_catalog();
        assert_eq!(cat.len(), 25);
        assert_eq!(lod_path_for("rocketbox_male", 2), "models/rocketbox/Male_Adult_01.mid.canonical.glb");
        assert!(garment_path_for_quality("rocketbox_female", "highpoly", "top", "jacket").is_empty());
        assert!(garment_path_for("rocketbox_male", "bottom", "shorts").is_empty());
        assert_eq!(cat[0].id, DEFAULT_BASE_MESH);
        assert_eq!(garment_path_for("mannequin", "top", "jacket"), "models/canonical/garment_top_jacket.glb");
        assert_eq!(garment_path_for("chibi", "top", "jacket"), "models/canonical/archetypes/garments/chibi/garment_top_jacket.glb");
        assert_eq!(garment_path_for("female", "top", "tunic"), "models/canonical/archetypes/garments/female/garment_top_tunic.glb");
        assert_eq!(garment_path_for("suit_body", "bottom", "trousers"), "models/canonical/garment_bottom_trousers.glb");
        assert_eq!(lod_path_for("mannequin", 0), "models/canonical/il_teatrino_humanoid_v1.glb");
        assert_eq!(lod_path_for("mannequin", 1), "models/canonical/il_teatrino_humanoid_v1_lod1.glb");
        assert_eq!(lod_path_for("mannequin", 2), "models/canonical/il_teatrino_humanoid_v1_lod2.glb");
        assert_eq!(lod_path_for("female", 1), "models/canonical/archetypes/body_female_lod1.glb");
        assert_eq!(lod_path_for("female", 2), "models/canonical/archetypes/body_female_lod2.glb");
        assert_eq!(lod_path_for("suit_body", 1), "models/canonical/canonical_suit_body.glb");
        assert_eq!(package_lod_path_for("mannequin", "highpoly", 0), "models/canonical/highpoly/il_teatrino_humanoid_v1_hp_lod0.glb");
        assert_eq!(package_lod_path_for("female", "highpoly", 1), "models/canonical/highpoly/archetypes/body_female_hp_lod1.glb");
        assert_eq!(garment_path_for_quality("mannequin", "highpoly", "top", "jacket"), "models/canonical/highpoly/garments/garment_top_jacket.glb");
        assert_eq!(garment_path_for_quality("female", "highpoly", "bottom", "trousers"), "models/canonical/highpoly/archetypes/garments/female/garment_bottom_trousers.glb");
        assert_eq!(accessory_path_for("models/canonical/hair/hair_afro.glb", "lowpoly", 0), "models/canonical/hair/hair_afro.glb");
        assert_eq!(accessory_path_for("models/canonical/hair/hair_afro.glb", "highpoly", 0), "models/canonical/highpoly/hair/hair_afro.glb");
        assert_eq!(accessory_path_for("models/canonical/hair/hair_afro.glb", "highpoly", 1), "models/canonical/highpoly/hair/hair_afro_lod1.glb");
        assert_eq!(accessory_path_for("models/canonical/hair/hair_afro.glb", "highpoly", 2), "");
        assert_eq!(package_lod_path_for("mannequin", "midground", 0), "models/canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb");
        assert_eq!(package_lod_path_for("female", "midground", 1), "models/canonical/midground/archetypes/body_female_mg_lod1.glb");
        assert_eq!(garment_path_for_quality("mannequin", "midground", "top", "jacket"), "models/canonical/midground/garments/garment_top_jacket.glb");
        assert_eq!(accessory_path_for("models/canonical/face/nose_straight.glb", "midground", 0), "models/canonical/midground/face/nose_straight.glb");
        assert_eq!(toggle_female_mesh_id("mannequin"), "female");
        assert_eq!(toggle_female_mesh_id("female"), "mannequin");
        assert_eq!(toggle_female_mesh_id("anime_young"), "female_anime");
        assert_eq!(weight_preset_values("slim"), Some((1.0, 0.0, 0.0)));
        assert_eq!(weight_preset_values("heavy"), Some((0.0, 1.0, 0.0)));
        assert_eq!(weight_preset_values("muscular"), Some((0.0, 0.0, 1.0)));
        assert_eq!(weight_preset_values("average"), Some((0.0, 0.0, 0.0)));
    }

    #[test]
    fn body_region_masks_hide_covered_regions() {
        let mut app = App::new();
        app.add_systems(Update, sync_body_region_masks);

        let base = app.world_mut().spawn(CanonicalHumanoidActor::default()).id();
        let torso = app.world_mut().spawn((Name::new("body_torso"), Visibility::Inherited, ChildOf(base))).id();
        let head = app.world_mut().spawn((Name::new("body_head"), Visibility::Inherited, ChildOf(base))).id();
        app.world_mut().spawn((
            GarmentSlotRoot { base, slot: "top".into(), path: "jacket.glb".into(), hide_body_regions: vec!["torso".into()] },
            ChildOf(base),
        ));

        app.update();
        assert_eq!(*app.world().get::<Visibility>(torso).unwrap(), Visibility::Hidden);
        assert_eq!(*app.world().get::<Visibility>(head).unwrap(), Visibility::Inherited);

        // Bald hair masking when wardrobe.hair_length < 0.0
        let hair = app.world_mut().spawn((Name::new("body_hair"), Visibility::Inherited, ChildOf(base))).id();
        app.world_mut().entity_mut(base).insert(IlTeatrinoWardrobe { hair_length: -1.0, ..default() });
        app.update();
        assert_eq!(*app.world().get::<Visibility>(hair).unwrap(), Visibility::Hidden);
        // `has_fingers` toggles `body_hands` vs `body_hands_fingers` when present.
        let ovoid = app.world_mut().spawn((Name::new("body_hands"), Visibility::Inherited, ChildOf(base))).id();
        let fingers = app.world_mut().spawn((Name::new("body_hands_fingers"), Visibility::Inherited, ChildOf(base))).id();
        app.world_mut().entity_mut(base).insert(IlTeatrinoWardrobe { has_fingers: false, ..default() });
        app.update();
        assert_eq!(*app.world().get::<Visibility>(ovoid).unwrap(), Visibility::Inherited);
        assert_eq!(*app.world().get::<Visibility>(fingers).unwrap(), Visibility::Hidden);

        app.world_mut().entity_mut(base).insert(IlTeatrinoWardrobe { has_fingers: true, ..default() });
        app.update();
        assert_eq!(*app.world().get::<Visibility>(ovoid).unwrap(), Visibility::Hidden);
        assert_eq!(*app.world().get::<Visibility>(fingers).unwrap(), Visibility::Inherited);

        assert_eq!(hair_preset_value("bald"), Some(-1.0));
        assert_eq!(hair_preset_value("long"), Some(1.0));
        assert_eq!(hair_style_path("ponytail"), "models/canonical/hair/hair_ponytail.glb");
        assert_eq!(hair_style_path("semibald"), "models/canonical/hair/hair_semibald.glb");
        assert_eq!(facial_hair_path("mustache"), "models/canonical/hair/facial_mustache.glb");
        assert_eq!(facial_hair_path("light_stubble"), "models/canonical/hair/facial_light_stubble.glb");
        assert_eq!(facial_hair_path("none"), "");
        assert_eq!(nose_style_path("straight"), "models/canonical/face/nose_straight.glb");
        assert_eq!(nose_style_path("aquiline"), "models/canonical/face/nose_aquiline.glb");
        assert_eq!(nose_style_path("none"), "");
        assert_eq!(eye_style_path("anime_big"), "models/canonical/face/eyes_anime_big.glb");
        assert_eq!(mouth_style_path("full"), "models/canonical/face/mouth_full.glb");
        assert_eq!(expression_preset_values("crying"), Some(("eye_crying", "mouth_sad", "brow_sad", false, true, false)));
        assert_eq!(expression_preset_values("embarrassed"), Some(("eye_closed", "mouth_smile", "brow_sad", true, false, true)));
        assert_eq!(skin_texture_path("cyber"), "models/canonical/textures/skin_cyber.png");
        assert!(parse_hex_color("#d8b268").is_some());
        assert!(parse_hex_color("invalid").is_none());
    }
}
