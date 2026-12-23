//! Canonical humanoid detection (`extras.il_teatrino` v1), live skinned garment
//! slot rebinding (`IBM_TOLERANCE = 1e-3`), rigid prop sockets, proportion preview,
//! and conditional `"Il Teatrino"` dock controls.

use super::*;
use crate::asset_paths::project_model;
use bevy::{
    gltf::{GltfExtras, GltfSceneExtras},
    mesh::{
        morph::{MeshMorphWeights, MorphWeights},
        skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
    },
};
use std::collections::{HashMap, HashSet};

pub const IBM_TOLERANCE: f32 = 1e-3;
pub const CANONICAL_SKELETON_V1: &str = "il_teatrino_humanoid_v1";

pub mod diagnostics;
mod model;
pub mod playback;
pub(crate) mod poses;
mod presets;

use model::{Target, cancel_switch, switch_model};
pub use model::{detect_canonical_actors, redetect};
pub use poses::canonical_pose_spec;
use presets::*;

/// Selectable actor metadata. A scene billboard takes precedence over a rig on a child.
pub fn parse_actor_tag(extras: &str) -> Option<IlTeatrinoTag> {
    actor_tag(&tag_value(extras)?)
}

fn actor_tag(value: &serde_json::Value) -> Option<IlTeatrinoTag> {
    parse_tag(value).filter(|tag| matches!(tag, IlTeatrinoTag::CanonicalHumanoid { .. } | IlTeatrinoTag::Billboard { .. }))
}

/// True only for the supported humanoid contract, excluding garments and props.
pub fn is_canonical_humanoid(extras: &str) -> bool {
    matches!(parse_actor_tag(extras), Some(IlTeatrinoTag::CanonicalHumanoid { .. }))
}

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

/// Parses `#RRGGBB` hex color strings into Bevy `Color::srgb_u8`.
pub fn parse_hex_color(hex: &str) -> Option<Color> {
    let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
    if s.len() != 6 || !s.is_ascii() {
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
        quality: String,
        lod: u8,
        slots: Vec<String>,
        sockets: Vec<String>,
        hip_height_m: f32,
        head_size_m: f32,
        head_scale: [f32; 3],
        hand_r_offset: [f32; 3],
        prop_scale: f32,
    },
    Billboard {
        archetype: String,
        quality: String,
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
    parse_tag(&tag_value(raw)?)
}

fn tag_value(raw: &str) -> Option<serde_json::Value> {
    let mut root: serde_json::Value = serde_json::from_str(raw).ok()?;
    let entry = root.get_mut("il_teatrino")?.take();
    match entry {
        serde_json::Value::String(s) => serde_json::from_str(&s).ok(),
        obj => Some(obj),
    }
}

fn parse_tag(obj: &serde_json::Value) -> Option<IlTeatrinoTag> {
    if obj.get("schema").and_then(|v| v.as_u64()) != Some(1) {
        return None;
    }
    match obj.get("kind").and_then(|v| v.as_str())? {
        kind @ ("canonical_humanoid" | "billboard") => {
            let skeleton = obj.get("skeleton")?.as_str()?;
            if skeleton != CANONICAL_SKELETON_V1 {
                return None;
            }
            let archetype = obj.get("archetype").and_then(|v| v.as_str()).unwrap_or("adult").to_string();
            // The generator omits quality for its lowpoly package. Standalone
            // actors without package metadata should never request sibling files.
            let lod = obj.get("lod").and_then(|v| v.as_u64());
            let quality = obj.get("quality").and_then(|v| v.as_str()).unwrap_or(if lod.is_some() { "lowpoly" } else { "" }).to_owned();
            let lod = lod.unwrap_or(0);
            if kind == "billboard" {
                return (lod == 2).then_some(IlTeatrinoTag::Billboard { archetype, quality });
            }
            let lod = u8::try_from(lod).ok()?;
            let skeleton = skeleton.to_string();
            let slots =
                obj.get("slots").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let sockets = obj.get("sockets").and_then(|v| v.as_object()).map(|m| m.keys().cloned().collect()).unwrap_or_default();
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
            Some(IlTeatrinoTag::CanonicalHumanoid {
                skeleton,
                archetype,
                quality,
                lod,
                slots,
                sockets,
                hip_height_m,
                head_size_m,
                head_scale,
                hand_r_offset,
                prop_scale,
            })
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
            base_mesh: String::new(),
            quality: String::new(),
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
            nose_style: String::new(),
            eye_style: String::new(),
            mouth_style: String::new(),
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

#[derive(Component, Clone, Copy)]
pub enum CanonicalControl {
    Package,
    Slot(&'static str),
}

impl CanonicalHumanoidActor {
    fn supports(&self, slot: &str) -> bool {
        let names = if matches!(slot, "hand_r" | "head_top") { &self.sockets } else { &self.slots };
        names.split(',').any(|name| name == slot)
    }
}

pub fn sync_garment_slots(
    mut commands: Commands,
    actors: Query<(Entity, Ref<IlTeatrinoWardrobe>, &CanonicalHumanoidActor)>,
    existing_slots: Query<(Entity, &GarmentSlotRoot)>,
    server: Res<AssetServer>,
) {
    for (base, wardrobe, actor) in &actors {
        if !wardrobe.is_changed() {
            continue;
        }
        for (slot, desired_path) in [("top", wardrobe.top.as_str()), ("bottom", wardrobe.bottom.as_str())] {
            let desired = if wardrobe.lod >= 2 || !actor.supports(slot) { "" } else { desired_path };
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

#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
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
#[allow(clippy::type_complexity)]
pub fn sync_body_region_masks(
    actors: Query<(Entity, Option<&IlTeatrinoWardrobe>, Option<&humanoid::RigBindings>), With<CanonicalHumanoidActor>>,
    garment_slots: Query<&GarmentSlotRoot>,
    children: Query<&Children>,
    names: Query<&Name>,
    mut vis: Query<&mut Visibility>,
) {
    for (base, wardrobe, rig) in &actors {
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
        if let Some(rig) = rig
            && !rig.body_regions.is_empty()
        {
            if rig.has_finger_node {
                if wardrobe.is_some_and(|w| w.has_fingers) {
                    hidden.insert("hands");
                } else {
                    hidden.insert("hands_fingers");
                }
            }
            for (region, e) in &rig.body_regions {
                let desired = if hidden.contains(region.as_str()) { Visibility::Hidden } else { Visibility::Inherited };
                if let Ok(mut v) = vis.get_mut(*e)
                    && *v != desired
                {
                    *v = desired;
                }
            }
            continue;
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
    actors: Query<(Entity, &CanonicalHumanoidActor, &IlTeatrinoWardrobe, Option<&humanoid::RigBindings>)>,
    existing_props: Query<(Entity, &PropSocketRoot)>,
    children: Query<&Children>,
    names: Query<&Name>,
    garment_roots: Query<(), With<GarmentSlotRoot>>,
    server: Res<AssetServer>,
) {
    for (base, actor, wardrobe, rig) in &actors {
        let head = actor.supports("head_top");
        if wardrobe.lod >= 2 || (!head && !actor.supports("hand_r")) {
            for (prop_e, p) in &existing_props {
                if p.socket == "performance" {
                    continue;
                }
                if p.base == base {
                    commands.entity(prop_e).despawn();
                }
            }
            continue;
        }
        let package = Package::from_actor(wardrobe);
        let hair_path = style_path(package, "hair/hair", &wardrobe.hair_style);
        let facial_path = style_path(package, "hair/facial", &wardrobe.facial_hair);
        let nose_path = style_path(package, "face/nose", &wardrobe.nose_style);
        let eye_path = style_path(package, "face/eyes", &wardrobe.eye_style);
        let mouth_path = style_path(package, "face/mouth", &wardrobe.mouth_style);
        let accessory = |enabled, stem| package.filter(|_| enabled).map_or_else(String::new, |p| p.accessory(stem));
        let brows_path = accessory(!eye_path.is_empty() && !project_model(&wardrobe.eye_style), "face/eyebrows");
        let blush_path = accessory(wardrobe.fx_blush, "face/fx_blush");
        let tears_path = accessory(wardrobe.fx_tears, "face/fx_tears");
        let sweat_path = accessory(wardrobe.fx_sweat, "face/fx_sweat");
        let prop_scale = if actor.prop_scale > 0.05 { actor.prop_scale } else { 1.0 };
        let head_scale = if actor.head_scale.length_squared() > 0.01 { actor.head_scale } else { Vec3::ONE };
        let head_tf = Transform::from_scale(head_scale);
        let sockets = [
            (
                "hand_r",
                "hand.R",
                if actor.supports("hand_r") { wardrobe.prop_hand_r.as_str() } else { "" },
                Transform::from_translation(actor.hand_r_offset).with_scale(Vec3::splat(prop_scale)),
            ),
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
            let desired = if !head && joint_name == "head" { "" } else { desired };
            let mut already = false;
            for (prop_e, p) in &existing_props {
                if p.socket == "performance" {
                    continue;
                }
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
            let target_joint = rig.and_then(|r| r.bones.get(joint_name).copied()).or_else(|| {
                let mut stack = vec![base];
                while let Some(e) = stack.pop() {
                    if e != base && garment_roots.contains(e) {
                        continue;
                    }
                    if e != base && names.get(e).is_ok_and(|n| n.as_str() == joint_name) {
                        return Some(e);
                    }
                    if let Ok(ch) = children.get(e) {
                        stack.extend(ch.iter());
                    }
                }
                None
            });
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

#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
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
    actors: Query<(Entity, &IlTeatrinoWardrobe), With<CanonicalHumanoidActor>>,
    children: Query<&Children>,
    meshes: Res<Assets<Mesh>>,
    mesh_handles: Query<&Mesh3d>,
    mut holders: Query<&mut MorphWeights>,
    mut mesh_morphs: Query<&mut MeshMorphWeights>,
) {
    for (base, w) in &actors {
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

fn canonical_character(world: &mut World, params: &OperatorParameters) -> Option<Entity> {
    let target = params.as_str("entity");
    let mut chars = world.query_filtered::<(Entity, Option<&Name>, Has<Selected>), With<CanonicalHumanoidActor>>();
    let mut found = chars.iter(world).filter(|(_, n, selected)| target.map_or(*selected, |v| n.is_some_and(|name| v == name.as_str())));
    if let Some((root, ..)) = found.next() {
        return found.next().is_none().then_some(root);
    }
    if target.is_none() { chars.single(world).ok().map(|v| v.0) } else { None }
}

pub(crate) fn commit_wardrobe(world: &mut World, root: Entity, w: &IlTeatrinoWardrobe) -> OperatorResult {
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

#[operator(id = "il_teatrino.canonical.set_quality", allows_undo = false, label = "Set Quality", params(entity(String, doc = "Target name. Omit to use selection."), quality(String, default = "lowpoly", doc = "lowpoly, highpoly or midground")), description = "Switch the current model between generated quality packages", modal, cancel = cancel_switch)]
pub fn canonical_set_quality(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let quality = params.as_str("quality").unwrap_or("lowpoly");
    switch_model(world, &params, Target::Quality(quality))
}

#[operator(id = "il_teatrino.canonical.quality_lowpoly", allows_undo = false, label = "LowPoly", params(entity(String, doc = "Target name. Omit to use selection.")), description = "Switch actor to lowpoly package", modal, cancel = cancel_switch)]
pub fn quality_lowpoly(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    switch_model(w, &p, Target::Quality("lowpoly"))
}
#[operator(id = "il_teatrino.canonical.quality_highpoly", allows_undo = false, label = "HighPoly", params(entity(String, doc = "Target name. Omit to use selection.")), description = "Switch actor to highpoly polished matte mannequin package", modal, cancel = cancel_switch)]
pub fn quality_highpoly(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    switch_model(w, &p, Target::Quality("highpoly"))
}
#[operator(id = "il_teatrino.canonical.quality_midground", allows_undo = false, label = "Midground", params(entity(String, doc = "Target name. Omit to use selection.")), description = "Switch actor to midground 5-20m stylized human package", modal, cancel = cancel_switch)]
pub fn quality_midground(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    switch_model(w, &p, Target::Quality("midground"))
}

fn set_has_fingers(world: &mut World, params: &OperatorParameters, has_fingers: bool) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.has_fingers = has_fingers;
    commit_wardrobe(world, root, &w)
}

#[operator(
    id = "il_teatrino.canonical.set_hands",
    allows_undo = false,
    label = "Set Hands",
    params(entity(String, doc = "Target name. Omit to use selection."), has_fingers(bool, default = false, doc = "Use articulated fingers")),
    description = "Toggle mannequin hands between ovoid (false) and 5-finger (true)"
)]
pub fn canonical_set_hands(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let hf = p.as_bool("has_fingers").unwrap_or(false);
    set_has_fingers(w, &p, hf)
}
#[operator(
    id = "il_teatrino.canonical.hands_ovoid",
    allows_undo = false,
    label = "Ovoid",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Use smooth ovoid mannequin hands"
)]
pub fn hands_ovoid(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_has_fingers(w, &p, false)
}
#[operator(
    id = "il_teatrino.canonical.hands_fingers",
    allows_undo = false,
    label = "Fingers",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Use sculpted 5-finger mannequin hands"
)]
pub fn hands_fingers(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_has_fingers(w, &p, true)
}
#[operator(
    id = "il_teatrino.canonical.toggle_fingers",
    allows_undo = false,
    label = "Toggle Fingers",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Toggle between ovoid and 5-finger mannequin hands"
)]
pub fn toggle_fingers(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let cur = w.get::<IlTeatrinoWardrobe>(root).is_some_and(|wr| wr.has_fingers);
    set_has_fingers(w, &p, !cur)
}

#[operator(id = "il_teatrino.canonical.set_lod", allows_undo = false, label = "Set LOD", params(entity(String, doc = "Target name. Omit to use selection."), lod(String, default = "lod0", doc = "lod0, lod1 or lod2")), description = "Switch a CanonicalHumanoidActor between LOD0 (high), LOD1 (low), and LOD2 (billboard)", modal, cancel = cancel_switch)]
pub fn canonical_set_lod(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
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
    switch_model(world, &params, Target::Lod(lod))
}

#[operator(id = "il_teatrino.canonical.lod_0", allows_undo = false, label = "LOD0", params(entity(String, doc = "Target name. Omit to use selection.")), description = "Switch actor to smooth high-poly LOD0", modal, cancel = cancel_switch)]
pub fn lod_0(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    switch_model(w, &p, Target::Lod(0))
}
#[operator(id = "il_teatrino.canonical.lod_1", allows_undo = false, label = "LOD1", params(entity(String, doc = "Target name. Omit to use selection.")), description = "Switch actor to low-poly LOD1", modal, cancel = cancel_switch)]
pub fn lod_1(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    switch_model(w, &p, Target::Lod(1))
}
#[operator(id = "il_teatrino.canonical.lod_2", allows_undo = false, label = "LOD2", params(entity(String, doc = "Target name. Omit to use selection.")), description = "Switch actor to 4-vert billboard LOD2", modal, cancel = cancel_switch)]
pub fn lod_2(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    switch_model(w, &p, Target::Lod(2))
}

#[operator(id = "il_teatrino.canonical.set_base_mesh", allows_undo = false, label = "Set Base Mesh", params(entity(String, doc = "Target name. Omit to use selection."), path(String, doc = "Asset path")), description = "Load a compatible humanoid from a project GLB or glTF path", modal, cancel = cancel_switch)]
pub fn canonical_set_base_mesh(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    switch_model(world, &params, Target::Path(params.as_str("path").unwrap_or_default()))
}

#[operator(
    id = "il_teatrino.canonical.apply_pose",
    allows_undo = false,
    label = "Canonical Pose",
    params(entity(String, doc = "Target name. Omit to use selection."), preset(String, doc = "Preset name")),
    description = "Apply a canonical pose preset to a CanonicalHumanoidActor"
)]
pub fn canonical_apply_pose(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let (Some(root), Some(preset)) = (canonical_character(world, &params), params.as_str("preset")) else { return OperatorResult::Cancelled };
    let Some(spec) = canonical_pose_spec(preset) else { return OperatorResult::Cancelled };
    commit_pose(world, root, preset, spec)
}

#[operator(
    id = "il_teatrino.canonical.set_slot",
    allows_undo = false,
    label = "Set Garment Slot",
    params(entity(String, doc = "Target name. Omit to use selection."), slot(String, doc = "Garment slot"), path(String, doc = "Asset path")),
    description = "Set top or bottom garment GLB path on a CanonicalHumanoidActor"
)]
pub fn canonical_set_slot(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let (Some(root), Some(slot), Some(path)) = (canonical_character(world, &params), params.as_str("slot"), params.as_str("path")) else {
        return OperatorResult::Cancelled;
    };
    if !matches!(slot, "top" | "bottom") {
        return OperatorResult::Cancelled;
    }
    set_slot_path(world, root, slot, path)
}

fn set_slot_path(world: &mut World, root: Entity, slot: &str, path: &str) -> OperatorResult {
    if !path.is_empty() && (!project_model(path) || !world.get::<CanonicalHumanoidActor>(root).is_some_and(|a| a.supports(slot))) {
        return OperatorResult::Cancelled;
    }
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    match slot {
        "top" => w.top = path.to_string(),
        "bottom" => w.bottom = path.to_string(),
        "hand_r" => w.prop_hand_r = path.to_string(),
        _ => return OperatorResult::Cancelled,
    }
    commit_wardrobe(world, root, &w)
}

#[operator(
    id = "il_teatrino.canonical.set_prop",
    allows_undo = false,
    label = "Set Socket Prop",
    params(entity(String, doc = "Target name. Omit to use selection."), socket(String, doc = "Prop socket"), path(String, doc = "Asset path")),
    description = "Attach or clear a rigid prop on a CanonicalHumanoidActor socket"
)]
pub fn canonical_set_prop(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let (Some(root), Some(socket), Some(path)) = (canonical_character(world, &params), params.as_str("socket"), params.as_str("path")) else {
        return OperatorResult::Cancelled;
    };
    if socket != "hand_r" {
        return OperatorResult::Cancelled;
    }
    set_slot_path(world, root, socket, path)
}

#[operator(
    id = "il_teatrino.canonical.set_proportions",
    allows_undo = false,
    label = "Set Proportions",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        height(f64, doc = "Height scale"),
        arms(f64, doc = "Arm length scale"),
        legs(f64, doc = "Leg length scale")
    ),
    description = "Set height/arm/leg scale on a CanonicalHumanoidActor"
)]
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
#[operator(
    id = "il_teatrino.canonical.pose_tpose",
    allows_undo = false,
    label = "T-Pose",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Reset canonical character to T-Pose"
)]
pub fn pose_tpose(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    commit_pose(world, root, "t_pose", "")
}

#[operator(
    id = "il_teatrino.canonical.pose_idle",
    allows_undo = false,
    label = "Idle",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Apply canonical stand_idle pose"
)]
pub fn pose_idle(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    commit_pose(world, root, "stand_idle", canonical_pose_spec("stand_idle").unwrap())
}

#[operator(
    id = "il_teatrino.canonical.pose_seated",
    allows_undo = false,
    label = "Seated",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Apply canonical seated pose"
)]
pub fn pose_seated(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    commit_pose(world, root, "seated", canonical_pose_spec("seated").unwrap())
}

#[operator(
    id = "il_teatrino.canonical.pose_aim",
    allows_undo = false,
    label = "Aim",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Apply canonical aim_pistol pose"
)]
pub fn pose_aim(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    commit_pose(world, root, "aim_pistol", canonical_pose_spec("aim_pistol").unwrap())
}

fn set_slot_btn(world: &mut World, params: &OperatorParameters, slot: &str, path: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    set_slot_path(world, root, slot, path)
}

fn equip_variant(world: &mut World, params: &OperatorParameters, slot: &str, variant: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(w) = world.get::<IlTeatrinoWardrobe>(root) else { return OperatorResult::Cancelled };
    let Some(package) = Package::from_actor(w) else { return OperatorResult::Cancelled };
    set_slot_path(world, root, slot, &package.garment(slot, variant))
}

#[operator(
    id = "il_teatrino.canonical.top_none",
    allows_undo = false,
    label = "None",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Remove top garment"
)]
pub fn top_none(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_slot_btn(w, &p, "top", "")
}
#[operator(
    id = "il_teatrino.canonical.top_tunic",
    allows_undo = false,
    label = "Tunic",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Equip tunic top"
)]
pub fn top_tunic(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    equip_variant(w, &p, "top", "tunic")
}
#[operator(
    id = "il_teatrino.canonical.top_jacket",
    allows_undo = false,
    label = "Jacket",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Equip jacket top"
)]
pub fn top_jacket(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    equip_variant(w, &p, "top", "jacket")
}

#[operator(
    id = "il_teatrino.canonical.bottom_none",
    allows_undo = false,
    label = "None",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Remove bottom garment"
)]
pub fn bottom_none(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_slot_btn(w, &p, "bottom", "")
}
#[operator(
    id = "il_teatrino.canonical.bottom_trousers",
    allows_undo = false,
    label = "Trousers",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Equip trousers"
)]
pub fn bottom_trousers(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    equip_variant(w, &p, "bottom", "trousers")
}
#[operator(
    id = "il_teatrino.canonical.bottom_shorts",
    allows_undo = false,
    label = "Shorts",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Equip shorts"
)]
pub fn bottom_shorts(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    equip_variant(w, &p, "bottom", "shorts")
}

#[operator(
    id = "il_teatrino.canonical.prop_none",
    allows_undo = false,
    label = "None",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Clear hand_r prop"
)]
pub fn prop_none(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_slot_btn(w, &p, "hand_r", "")
}
#[operator(
    id = "il_teatrino.canonical.prop_baton",
    allows_undo = false,
    label = "Baton",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Attach baton to hand_r"
)]
pub fn prop_baton(In(p): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(world, &p) else { return OperatorResult::Cancelled };
    let Some(package) = world.get::<IlTeatrinoWardrobe>(root).and_then(Package::from_actor) else { return OperatorResult::Cancelled };
    set_slot_path(world, root, "hand_r", &package.baton())
}

fn set_height_btn(world: &mut World, params: &OperatorParameters, h: f32) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.height_scale = h;
    commit_wardrobe(world, root, &w)
}
#[operator(
    id = "il_teatrino.canonical.height_child",
    allows_undo = false,
    label = "Short",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Set canonical height scale to 0.88x"
)]
pub fn height_child(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_height_btn(w, &p, 0.88)
}
#[operator(
    id = "il_teatrino.canonical.height_std",
    allows_undo = false,
    label = "Avg",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Set canonical height scale to 1.0x"
)]
pub fn height_std(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_height_btn(w, &p, 1.0)
}
#[operator(
    id = "il_teatrino.canonical.height_tall",
    allows_undo = false,
    label = "Tall",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Set canonical height scale to 1.15x"
)]
pub fn height_tall(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_height_btn(w, &p, 1.15)
}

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

#[operator(
    id = "il_teatrino.canonical.set_weight",
    allows_undo = false,
    label = "Set Weight",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        preset(String, doc = "Preset name"),
        slim(f64, doc = "Slim"),
        heavy(f64, doc = "Heavy"),
        muscular(f64, doc = "Muscular")
    ),
    description = "Set weight/build morph preset (slim|average|heavy|muscular) or explicit weights"
)]
pub fn canonical_set_weight(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    if let Some(preset) = params.as_str("preset") {
        return set_weight_preset(world, &params, preset);
    }
    let Some(root) = canonical_character(world, &params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.weight_preset = "custom".to_string();
    if let Some(v) = params.as_float("slim") {
        w.body_slim = v as f32;
    }
    if let Some(v) = params.as_float("heavy") {
        w.body_heavy = v as f32;
    }
    if let Some(v) = params.as_float("muscular") {
        w.muscularity = v as f32;
    }
    commit_wardrobe(world, root, &w)
}

#[operator(
    id = "il_teatrino.canonical.weight_slim",
    allows_undo = false,
    label = "Slim",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Apply slim body morph"
)]
pub fn weight_slim(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_weight_preset(w, &p, "slim")
}
#[operator(
    id = "il_teatrino.canonical.weight_avg",
    allows_undo = false,
    label = "Avg",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Reset body build morphs"
)]
pub fn weight_avg(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_weight_preset(w, &p, "average")
}
#[operator(
    id = "il_teatrino.canonical.weight_heavy",
    allows_undo = false,
    label = "Heavy",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Apply heavy body morph"
)]
pub fn weight_heavy(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_weight_preset(w, &p, "heavy")
}
#[operator(
    id = "il_teatrino.canonical.weight_muscular",
    allows_undo = false,
    label = "Muscular",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Apply muscular body morph"
)]
pub fn weight_muscular(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_weight_preset(w, &p, "muscular")
}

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

#[operator(
    id = "il_teatrino.canonical.set_bust",
    allows_undo = false,
    label = "Set Bust",
    params(entity(String, doc = "Target name. Omit to use selection."), value(f64, default = 0.5, doc = "Morph weight from 0 to 1")),
    description = "Set female bust morph weight (0.0..1.0)"
)]
pub fn canonical_set_bust(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_bust_val(w, &p, p.as_float("value").unwrap_or(0.5) as f32)
}
#[operator(
    id = "il_teatrino.canonical.bust_s",
    allows_undo = false,
    label = "Bust S",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Set bust to 0.0"
)]
pub fn bust_s(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_bust_val(w, &p, 0.0)
}
#[operator(
    id = "il_teatrino.canonical.bust_m",
    allows_undo = false,
    label = "Bust M",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Set bust to 0.5"
)]
pub fn bust_m(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_bust_val(w, &p, 0.5)
}
#[operator(
    id = "il_teatrino.canonical.bust_l",
    allows_undo = false,
    label = "Bust L",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Set bust to 1.0"
)]
pub fn bust_l(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_bust_val(w, &p, 1.0)
}

fn set_waist_val(world: &mut World, params: &OperatorParameters, v: f32) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.waist_narrow = v.clamp(0.0, 1.0);
    commit_wardrobe(world, root, &w)
}

#[operator(
    id = "il_teatrino.canonical.set_waist",
    allows_undo = false,
    label = "Set Waist",
    params(entity(String, doc = "Target name. Omit to use selection."), value(f64, default = 0.0, doc = "Morph weight from 0 to 1")),
    description = "Set waist_narrow morph weight (0.0..1.0)"
)]
pub fn canonical_set_waist(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_waist_val(w, &p, p.as_float("value").unwrap_or(0.0) as f32)
}
#[operator(
    id = "il_teatrino.canonical.waist_std",
    allows_undo = false,
    label = "Waist Std",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Reset waist_narrow to 0.0"
)]
pub fn waist_std(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_waist_val(w, &p, 0.0)
}
#[operator(
    id = "il_teatrino.canonical.waist_cinch",
    allows_undo = false,
    label = "Cinch",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Set waist_narrow to 0.85"
)]
pub fn waist_cinch(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_waist_val(w, &p, 0.85)
}

fn set_hair_val(world: &mut World, params: &OperatorParameters, v: f32) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.hair_length = v.clamp(-1.0, 1.0);
    commit_wardrobe(world, root, &w)
}

#[operator(
    id = "il_teatrino.canonical.set_hair",
    allows_undo = false,
    label = "Set Hair Length",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        preset(String, doc = "Preset name"),
        length(f64, default = 0.0, doc = "Hair length weight")
    ),
    description = "Set hair preset (bald|short|medium|long) or length (-1.0..1.0)"
)]
pub fn canonical_set_hair(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    if let Some(preset) = p.as_str("preset") {
        let Some(v) = hair_preset_value(preset) else { return OperatorResult::Cancelled };
        return set_hair_val(w, &p, v);
    }
    set_hair_val(w, &p, p.as_float("length").unwrap_or(0.0) as f32)
}
#[operator(
    id = "il_teatrino.canonical.hair_bald",
    allows_undo = false,
    label = "Bald",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Hide body_hair"
)]
pub fn hair_bald(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_hair_val(w, &p, -1.0)
}
#[operator(
    id = "il_teatrino.canonical.hair_short",
    allows_undo = false,
    label = "Short",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Short hair (0.0)"
)]
pub fn hair_short(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_hair_val(w, &p, 0.0)
}
#[operator(
    id = "il_teatrino.canonical.hair_med",
    allows_undo = false,
    label = "Med",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Medium hair (0.5)"
)]
pub fn hair_med(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_hair_val(w, &p, 0.5)
}
#[operator(
    id = "il_teatrino.canonical.hair_long",
    allows_undo = false,
    label = "Long",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Long hair (1.0)"
)]
pub fn hair_long(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_hair_val(w, &p, 1.0)
}

fn set_hair_style_val(world: &mut World, params: &OperatorParameters, style: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.hair_style = if style == "bald" || style == "none" { String::new() } else { style.to_string() };
    commit_wardrobe(world, root, &w)
}

#[operator(
    id = "il_teatrino.canonical.set_hair_style",
    allows_undo = false,
    label = "Set Hair Style",
    params(entity(String, doc = "Target name. Omit to use selection."), style(String, default = "bald", doc = "Style name")),
    description = "Set hair style (bald|straight|semibald|ponytail|twintails|afro|curly)"
)]
pub fn canonical_set_hair_style(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_hair_style_val(w, &p, p.as_str("style").unwrap_or("bald"))
}
#[operator(
    id = "il_teatrino.canonical.hstyle_bald",
    allows_undo = false,
    label = "Bald",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Remove hair"
)]
pub fn hstyle_bald(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_hair_style_val(w, &p, "bald")
}
#[operator(
    id = "il_teatrino.canonical.hstyle_straight",
    allows_undo = false,
    label = "Straight",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Straight hair"
)]
pub fn hstyle_straight(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_hair_style_val(w, &p, "straight")
}
#[operator(
    id = "il_teatrino.canonical.hstyle_semibald",
    allows_undo = false,
    label = "Semibald",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Semibald hair"
)]
pub fn hstyle_semibald(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_hair_style_val(w, &p, "semibald")
}
#[operator(
    id = "il_teatrino.canonical.hstyle_ponytail",
    allows_undo = false,
    label = "Ponytail",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Ponytail hair"
)]
pub fn hstyle_ponytail(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_hair_style_val(w, &p, "ponytail")
}
#[operator(
    id = "il_teatrino.canonical.hstyle_twintails",
    allows_undo = false,
    label = "Twintails",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Twintails hair"
)]
pub fn hstyle_twintails(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_hair_style_val(w, &p, "twintails")
}
#[operator(
    id = "il_teatrino.canonical.hstyle_afro",
    allows_undo = false,
    label = "Afro",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Afro hair"
)]
pub fn hstyle_afro(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_hair_style_val(w, &p, "afro")
}
#[operator(
    id = "il_teatrino.canonical.hstyle_curly",
    allows_undo = false,
    label = "Curly",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Curly hair"
)]
pub fn hstyle_curly(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_hair_style_val(w, &p, "curly")
}

fn set_facial_hair_val(world: &mut World, params: &OperatorParameters, style: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.facial_hair = if style == "none" { String::new() } else { style.to_string() };
    commit_wardrobe(world, root, &w)
}

#[operator(
    id = "il_teatrino.canonical.set_facial_hair",
    allows_undo = false,
    label = "Set Facial Hair",
    params(entity(String, doc = "Target name. Omit to use selection."), style(String, default = "none", doc = "Style name")),
    description = "Set male facial hair (none|light_stubble|mustache|goatee|chin)"
)]
pub fn canonical_set_facial_hair(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_facial_hair_val(w, &p, p.as_str("style").unwrap_or("none"))
}
#[operator(
    id = "il_teatrino.canonical.fhair_none",
    allows_undo = false,
    label = "None",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Remove facial hair"
)]
pub fn fhair_none(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_facial_hair_val(w, &p, "none")
}
#[operator(
    id = "il_teatrino.canonical.fhair_stubble",
    allows_undo = false,
    label = "Stubble",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Light stubble"
)]
pub fn fhair_stubble(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_facial_hair_val(w, &p, "light_stubble")
}
#[operator(
    id = "il_teatrino.canonical.fhair_mustache",
    allows_undo = false,
    label = "Mustache",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Mustache"
)]
pub fn fhair_mustache(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_facial_hair_val(w, &p, "mustache")
}
#[operator(
    id = "il_teatrino.canonical.fhair_goatee",
    allows_undo = false,
    label = "Goatee",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Goatee"
)]
pub fn fhair_goatee(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_facial_hair_val(w, &p, "goatee")
}
#[operator(
    id = "il_teatrino.canonical.fhair_chin",
    allows_undo = false,
    label = "Chin",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Chin beard"
)]
pub fn fhair_chin(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_facial_hair_val(w, &p, "chin")
}

fn set_face_shape_val(world: &mut World, params: &OperatorParameters, shape: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.face_shape = shape.to_string();
    commit_wardrobe(world, root, &w)
}

#[operator(
    id = "il_teatrino.canonical.set_face_shape",
    allows_undo = false,
    label = "Set Face Shape",
    params(entity(String, doc = "Target name. Omit to use selection."), shape(String, default = "default", doc = "Face shape name")),
    description = "Set face shape (default|round|pointy_chin|double_chin|wide|square)"
)]
pub fn canonical_set_face_shape(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_face_shape_val(w, &p, p.as_str("shape").unwrap_or("default"))
}
#[operator(
    id = "il_teatrino.canonical.face_default",
    allows_undo = false,
    label = "Default",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Default face shape"
)]
pub fn face_default(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_face_shape_val(w, &p, "default")
}
#[operator(
    id = "il_teatrino.canonical.face_round",
    allows_undo = false,
    label = "Round",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Round face shape"
)]
pub fn face_round(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_face_shape_val(w, &p, "round")
}
#[operator(
    id = "il_teatrino.canonical.face_pointy",
    allows_undo = false,
    label = "Pointy",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Pointy chin face shape"
)]
pub fn face_pointy(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_face_shape_val(w, &p, "pointy_chin")
}
#[operator(
    id = "il_teatrino.canonical.face_double_chin",
    allows_undo = false,
    label = "DblChin",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Double chin face shape"
)]
pub fn face_double_chin(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_face_shape_val(w, &p, "double_chin")
}
#[operator(
    id = "il_teatrino.canonical.face_wide",
    allows_undo = false,
    label = "Wide",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Wide face shape"
)]
pub fn face_wide(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_face_shape_val(w, &p, "wide")
}
#[operator(
    id = "il_teatrino.canonical.face_square",
    allows_undo = false,
    label = "Square",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Square face shape"
)]
pub fn face_square(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_face_shape_val(w, &p, "square")
}

fn set_nose_style_val(world: &mut World, params: &OperatorParameters, style: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.nose_style = if style == "none" { String::new() } else { style.to_string() };
    commit_wardrobe(world, root, &w)
}

#[operator(
    id = "il_teatrino.canonical.set_nose_style",
    allows_undo = false,
    label = "Set Nose",
    params(entity(String, doc = "Target name. Omit to use selection."), style(String, default = "straight", doc = "Style name")),
    description = "Set nose style (none|straight|button|wide|long|aquiline|flat)"
)]
pub fn canonical_set_nose_style(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_nose_style_val(w, &p, p.as_str("style").unwrap_or("straight"))
}
#[operator(
    id = "il_teatrino.canonical.nose_none",
    allows_undo = false,
    label = "None",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Hide nose"
)]
pub fn nose_none(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_nose_style_val(w, &p, "none")
}
#[operator(
    id = "il_teatrino.canonical.nose_straight",
    allows_undo = false,
    label = "Straight",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Straight nose"
)]
pub fn nose_straight(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_nose_style_val(w, &p, "straight")
}
#[operator(
    id = "il_teatrino.canonical.nose_button",
    allows_undo = false,
    label = "Button",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Button nose"
)]
pub fn nose_button(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_nose_style_val(w, &p, "button")
}
#[operator(
    id = "il_teatrino.canonical.nose_wide",
    allows_undo = false,
    label = "Wide",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Wide nose"
)]
pub fn nose_wide(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_nose_style_val(w, &p, "wide")
}
#[operator(
    id = "il_teatrino.canonical.nose_long",
    allows_undo = false,
    label = "Long",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Long nose"
)]
pub fn nose_long(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_nose_style_val(w, &p, "long")
}
#[operator(
    id = "il_teatrino.canonical.nose_aquiline",
    allows_undo = false,
    label = "Aquiline",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Aquiline nose"
)]
pub fn nose_aquiline(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_nose_style_val(w, &p, "aquiline")
}
#[operator(
    id = "il_teatrino.canonical.nose_flat",
    allows_undo = false,
    label = "Flat",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Flat nose"
)]
pub fn nose_flat(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_nose_style_val(w, &p, "flat")
}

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

#[operator(
    id = "il_teatrino.canonical.set_expression",
    allows_undo = false,
    label = "Set Expression",
    params(entity(String, doc = "Target name. Omit to use selection."), preset(String, default = "neutral", doc = "Preset name")),
    description = "Set linked eye/mouth/eyebrow/FX expression preset"
)]
pub fn canonical_set_expression(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_expr_preset(w, &p, p.as_str("preset").unwrap_or("neutral"))
}
#[operator(
    id = "il_teatrino.canonical.expr_neutral",
    allows_undo = false,
    label = "Neutral",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Neutral expression"
)]
pub fn expr_neutral(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_expr_preset(w, &p, "neutral")
}
#[operator(
    id = "il_teatrino.canonical.expr_happy",
    allows_undo = false,
    label = "Happy",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Happy expression"
)]
pub fn expr_happy(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_expr_preset(w, &p, "happy")
}
#[operator(
    id = "il_teatrino.canonical.expr_sad",
    allows_undo = false,
    label = "Sad",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Sad expression"
)]
pub fn expr_sad(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_expr_preset(w, &p, "sad")
}
#[operator(
    id = "il_teatrino.canonical.expr_angry",
    allows_undo = false,
    label = "Angry",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Angry expression"
)]
pub fn expr_angry(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_expr_preset(w, &p, "angry")
}
#[operator(
    id = "il_teatrino.canonical.expr_sleepy",
    allows_undo = false,
    label = "Sleepy",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Sleepy expression"
)]
pub fn expr_sleepy(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_expr_preset(w, &p, "sleepy")
}
#[operator(
    id = "il_teatrino.canonical.expr_crying",
    allows_undo = false,
    label = "Crying",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Crying expression with tears"
)]
pub fn expr_crying(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_expr_preset(w, &p, "crying")
}
#[operator(
    id = "il_teatrino.canonical.expr_embarrassed",
    allows_undo = false,
    label = "Embarrassed",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Embarrassed expression with blush and sweat"
)]
pub fn expr_embarrassed(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_expr_preset(w, &p, "embarrassed")
}

fn set_eye_style_val(world: &mut World, params: &OperatorParameters, style: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.eye_style = style.to_string();
    commit_wardrobe(world, root, &w)
}
#[operator(
    id = "il_teatrino.canonical.set_eye_style",
    allows_undo = false,
    label = "Set Eye Style",
    params(entity(String, doc = "Target name. Omit to use selection."), style(String, default = "standard", doc = "Style name")),
    description = "Set eye style (standard|anime_big|almond_asian|comic|bored|round)"
)]
pub fn canonical_set_eye_style(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_eye_style_val(w, &p, p.as_str("style").unwrap_or("standard"))
}
#[operator(
    id = "il_teatrino.canonical.eye_std",
    allows_undo = false,
    label = "Std",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Standard eyes"
)]
pub fn eye_std(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_eye_style_val(w, &p, "standard")
}
#[operator(
    id = "il_teatrino.canonical.eye_anime",
    allows_undo = false,
    label = "Anime",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Anime big eyes"
)]
pub fn eye_anime(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_eye_style_val(w, &p, "anime_big")
}
#[operator(
    id = "il_teatrino.canonical.eye_almond",
    allows_undo = false,
    label = "Almond",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Almond/Asian eyes"
)]
pub fn eye_almond(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_eye_style_val(w, &p, "almond_asian")
}
#[operator(
    id = "il_teatrino.canonical.eye_comic",
    allows_undo = false,
    label = "Comic",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Comic eyes"
)]
pub fn eye_comic(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_eye_style_val(w, &p, "comic")
}
#[operator(
    id = "il_teatrino.canonical.eye_bored",
    allows_undo = false,
    label = "Bored",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Bored eyes"
)]
pub fn eye_bored(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_eye_style_val(w, &p, "bored")
}
#[operator(
    id = "il_teatrino.canonical.eye_round",
    allows_undo = false,
    label = "Round",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Round eyes"
)]
pub fn eye_round(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_eye_style_val(w, &p, "round")
}

fn set_mouth_style_val(world: &mut World, params: &OperatorParameters, style: &str) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    w.mouth_style = style.to_string();
    commit_wardrobe(world, root, &w)
}
#[operator(
    id = "il_teatrino.canonical.set_mouth_style",
    allows_undo = false,
    label = "Set Mouth Style",
    params(entity(String, doc = "Target name. Omit to use selection."), style(String, default = "standard", doc = "Style name")),
    description = "Set mouth style (standard|full|thin|small_anime|comic)"
)]
pub fn canonical_set_mouth_style(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_mouth_style_val(w, &p, p.as_str("style").unwrap_or("standard"))
}
#[operator(
    id = "il_teatrino.canonical.mouth_std",
    allows_undo = false,
    label = "Std",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Standard mouth"
)]
pub fn mouth_std(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_mouth_style_val(w, &p, "standard")
}
#[operator(
    id = "il_teatrino.canonical.mouth_full",
    allows_undo = false,
    label = "Full",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Full lips"
)]
pub fn mouth_full(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_mouth_style_val(w, &p, "full")
}
#[operator(
    id = "il_teatrino.canonical.mouth_thin",
    allows_undo = false,
    label = "Thin",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Thin lips"
)]
pub fn mouth_thin(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_mouth_style_val(w, &p, "thin")
}
#[operator(
    id = "il_teatrino.canonical.mouth_anime",
    allows_undo = false,
    label = "Anime",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Small anime mouth"
)]
pub fn mouth_anime(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_mouth_style_val(w, &p, "small_anime")
}
#[operator(
    id = "il_teatrino.canonical.mouth_comic",
    allows_undo = false,
    label = "Comic",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Comic mouth"
)]
pub fn mouth_comic(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_mouth_style_val(w, &p, "comic")
}

#[operator(
    id = "il_teatrino.canonical.set_face_fx",
    allows_undo = false,
    label = "Set Face FX",
    params(entity(String, doc = "Target name. Omit to use selection."), blush(bool, doc = "Blush"), tears(bool, doc = "Tears"), sweat(bool, doc = "Sweat")),
    description = "Set blush/tears/sweat FX toggles"
)]
pub fn canonical_set_face_fx(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let Some(mut wr) = w.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    if let Some(b) = p.as_bool("blush") {
        wr.fx_blush = b;
    }
    if let Some(t) = p.as_bool("tears") {
        wr.fx_tears = t;
    }
    if let Some(s) = p.as_bool("sweat") {
        wr.fx_sweat = s;
    }
    commit_wardrobe(w, root, &wr)
}
#[operator(
    id = "il_teatrino.canonical.fx_toggle_blush",
    allows_undo = false,
    label = "Blush",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Toggle blush FX"
)]
pub fn fx_toggle_blush(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let Some(mut wr) = w.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    wr.fx_blush = !wr.fx_blush;
    commit_wardrobe(w, root, &wr)
}
#[operator(
    id = "il_teatrino.canonical.fx_toggle_tears",
    allows_undo = false,
    label = "Tears",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Toggle tears FX"
)]
pub fn fx_toggle_tears(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let Some(mut wr) = w.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    wr.fx_tears = !wr.fx_tears;
    commit_wardrobe(w, root, &wr)
}
#[operator(
    id = "il_teatrino.canonical.fx_toggle_sweat",
    allows_undo = false,
    label = "Sweat",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Toggle sweat FX"
)]
pub fn fx_toggle_sweat(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let Some(mut wr) = w.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    wr.fx_sweat = !wr.fx_sweat;
    commit_wardrobe(w, root, &wr)
}

fn set_skin_tex(world: &mut World, params: &OperatorParameters, preset: Option<&str>) -> OperatorResult {
    let Some(root) = canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut wr) = world.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    wr.skin_texture = if let Some(path) = params.as_str("path") {
        path.to_owned()
    } else if let Some(name) = preset {
        let Some(path) = Package::from_actor(&wr).and_then(|p| p.skin(name)) else { return OperatorResult::Cancelled };
        path
    } else {
        String::new()
    };
    wr.skin_color.clear();
    commit_wardrobe(world, root, &wr)
}

#[operator(
    id = "il_teatrino.canonical.set_skin_texture",
    allows_undo = false,
    label = "Set Skin Texture",
    params(entity(String, doc = "Target name. Omit to use selection."), preset(String, doc = "Preset name"), path(String, doc = "Asset path")),
    description = "Set PNG skin texture by preset or asset path"
)]
pub fn canonical_set_skin_texture(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_skin_tex(w, &p, p.as_str("preset"))
}
#[operator(
    id = "il_teatrino.canonical.skin_default",
    allows_undo = false,
    label = "Default",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Default skin PNG"
)]
pub fn skin_default(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_skin_tex(w, &p, Some("default"))
}
#[operator(
    id = "il_teatrino.canonical.skin_fair",
    allows_undo = false,
    label = "Fair",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Fair skin PNG"
)]
pub fn skin_fair(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_skin_tex(w, &p, Some("fair"))
}
#[operator(
    id = "il_teatrino.canonical.skin_tan",
    allows_undo = false,
    label = "Tan",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Tan skin PNG"
)]
pub fn skin_tan(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_skin_tex(w, &p, Some("tan"))
}
#[operator(
    id = "il_teatrino.canonical.skin_dark",
    allows_undo = false,
    label = "Dark",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Dark skin PNG"
)]
pub fn skin_dark(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_skin_tex(w, &p, Some("dark"))
}
#[operator(
    id = "il_teatrino.canonical.skin_freckles",
    allows_undo = false,
    label = "Freckles",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Freckles skin PNG"
)]
pub fn skin_freckles(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_skin_tex(w, &p, Some("freckles"))
}
#[operator(
    id = "il_teatrino.canonical.skin_tattoos",
    allows_undo = false,
    label = "Tattoos",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Tattoos skin PNG"
)]
pub fn skin_tattoos(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_skin_tex(w, &p, Some("tattoos"))
}
#[operator(
    id = "il_teatrino.canonical.skin_cyber",
    allows_undo = false,
    label = "Cyber",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Cyber skin PNG"
)]
pub fn skin_cyber(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_skin_tex(w, &p, Some("cyber"))
}

#[operator(
    id = "il_teatrino.canonical.set_colors",
    allows_undo = false,
    label = "Set Colors",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        skin(String, doc = "Skin hex colour"),
        hair(String, doc = "Hair hex colour"),
        eyes(String, doc = "Eyes hex colour"),
        lips(String, doc = "Lips hex colour"),
        top(String, doc = "Top hex colour"),
        bottom(String, doc = "Bottom hex colour")
    ),
    description = "Set hex colors for skin, hair, eyes, lips, top, bottom"
)]
pub fn canonical_set_colors(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = canonical_character(w, &p) else { return OperatorResult::Cancelled };
    let Some(mut wr) = w.get::<IlTeatrinoWardrobe>(root).cloned() else { return OperatorResult::Cancelled };
    if let Some(v) = p.as_str("skin") {
        wr.skin_color = v.to_string();
    }
    if let Some(v) = p.as_str("hair") {
        wr.hair_color = v.to_string();
    }
    if let Some(v) = p.as_str("eyes") {
        wr.eye_color = v.to_string();
    }
    if let Some(v) = p.as_str("lips") {
        wr.lip_color = v.to_string();
    }
    if let Some(v) = p.as_str("top") {
        wr.top_color = v.to_string();
    }
    if let Some(v) = p.as_str("bottom") {
        wr.bottom_color = v.to_string();
    }
    commit_wardrobe(w, root, &wr)
}

pub fn update_canonical_panel(
    selected: Query<(Option<&CanonicalHumanoidActor>, Option<&IlTeatrinoWardrobe>), With<Selected>>,
    mut sections: Query<&mut Node, With<CanonicalControlsSection>>,
    mut controls: Query<(&CanonicalControl, &mut Node), Without<CanonicalControlsSection>>,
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
        for (control, mut node) in &mut controls {
            let shown = match control {
                CanonicalControl::Package => wardrobe.and_then(Package::from_actor).is_some(),
                CanonicalControl::Slot(slot) => actor.supports(slot),
            };
            let display = if shown { Display::Flex } else { Display::None };
            if node.display != display {
                node.display = display;
            }
        }
        let h = wardrobe.map_or(1.0, |w| w.height_scale);
        let mesh = wardrobe.and_then(|w| std::path::Path::new(&w.base_mesh).file_name()).and_then(|name| name.to_str()).unwrap_or("scene");
        let wt = wardrobe.map_or("average", |w| w.weight_preset.as_str());
        let variant = wardrobe.filter(|w| !w.quality.is_empty()).map(|w| format!(" {} LOD{}", w.quality, w.lod)).unwrap_or_default();
        let msg = format!("Canonical: {} [{mesh}{variant}] h={h:.2}x w={wt}", actor.skeleton);
        for mut text in &mut texts {
            if text.0 != msg {
                text.0 = msg.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests;
