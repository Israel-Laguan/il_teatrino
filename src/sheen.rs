//! Character-level Fresnel rim light & matte subsurface wrap sheen (`MaterialExtension`).

use super::*;
use bevy::gltf::GltfMaterialName;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;
use std::collections::HashMap;

pub const SHADER_PATH: &str = "embedded://il_teatrino/shaders/mannequin_sheen.wesl";

#[derive(ShaderType, Reflect, Debug, Clone, Copy)]
pub struct MannequinSheenUniform {
    pub rim_color: Vec4,
    pub sss_color: Vec4,
    pub rim_power: f32,
    pub _pad0: f32,
    pub _pad1: f32,
    pub _pad2: f32,
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct MannequinSheen {
    #[uniform(100)]
    pub uniform: MannequinSheenUniform,
}

impl MaterialExtension for MannequinSheen {
    fn fragment_shader() -> ShaderRef {
        SHADER_PATH.into()
    }
}

pub type SheenMaterial = ExtendedMaterial<StandardMaterial, MannequinSheen>;

/// Stores the original `StandardMaterial` handle so switching sheen `"off"` restores standard PBR cleanly.
#[derive(Component, Clone)]
pub struct BaseSkinMaterial(pub Handle<StandardMaterial>);

pub fn sheen_preset(name: &str) -> Option<MannequinSheen> {
    let make = |rim: [f32; 4], sss: [f32; 4], rim_power: f32| MannequinSheen {
        uniform: MannequinSheenUniform { rim_color: Vec4::from_array(rim), sss_color: Vec4::from_array(sss), rim_power, _pad0: 0.0, _pad1: 0.0, _pad2: 0.0 },
    };
    match name {
        "off" | "none" | "" => None,
        "studio_matte" | "studio" => Some(make([0.92, 0.95, 1.0, 0.22], [1.0, 0.94, 0.88, 0.14], 3.2)),
        "warm_sss" | "sss" => Some(make([1.0, 0.92, 0.82, 0.16], [1.0, 0.72, 0.56, 0.28], 2.8)),
        "rim_hero" | "rim" => Some(make([0.88, 0.94, 1.0, 0.48], [1.0, 0.92, 0.86, 0.10], 2.6)),
        _ => None,
    }
}

#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub fn sync_mannequin_sheen(
    mut commands: Commands,
    actors: Query<(Entity, Ref<Shown<canonical::IlTeatrinoWardrobe>>), With<canonical::CanonicalHumanoidActor>>,
    children: Query<&Children>,
    mat_names: Query<&GltfMaterialName>,
    std_handles: Query<&MeshMaterial3d<StandardMaterial>>,
    base_saved: Query<Ref<BaseSkinMaterial>>,
    std_mats: Res<Assets<StandardMaterial>>,
    mut sheen_mats: ResMut<Assets<SheenMaterial>>,
    mut events: MessageReader<AssetEvent<StandardMaterial>>,
    mut variants: Local<HashMap<(AssetId<StandardMaterial>, String), AssetId<SheenMaterial>>>,
) {
    let modified: Vec<_> = events
        .read()
        .filter_map(|event| match event {
            AssetEvent::Modified { id } => Some(*id),
            _ => None,
        })
        .collect();
    variants.retain(|(base, _), id| !modified.contains(base) && sheen_mats.contains(*id));
    for (base, w) in &actors {
        let ext = sheen_preset(&w.sheen_preset);
        if ext.is_none() && !w.is_changed() {
            continue;
        }
        for e in children.iter_descendants(base) {
            if mat_names.get(e).ok().map(|m| m.0.as_str()) != Some("skin") {
                continue;
            }
            if !w.is_changed() && base_saved.get(e).is_ok_and(|saved| !saved.is_changed() && !modified.contains(&saved.0.id())) {
                continue;
            }
            if let Some(ref extension) = ext {
                let base_h = base_saved.get(e).map(|b| b.0.clone()).or_else(|_| std_handles.get(e).map(|h| h.0.clone()));
                let Ok(base_h) = base_h else { continue };
                let key = (base_h.id(), w.sheen_preset.clone());
                let ext_h = if let Some(shared) = variants.get(&key).and_then(|id| sheen_mats.get_strong_handle(*id)) {
                    shared
                } else {
                    let Some(std_mat) = std_mats.get(&base_h).cloned() else { continue };
                    let handle = sheen_mats.add(ExtendedMaterial { base: std_mat, extension: extension.clone() });
                    variants.insert(key, handle.id());
                    handle
                };
                if !base_saved.contains(e) {
                    commands.entity(e).insert(BaseSkinMaterial(base_h)).remove::<MeshMaterial3d<StandardMaterial>>();
                }
                commands.entity(e).insert(MeshMaterial3d(ext_h));
            } else if let Ok(saved) = base_saved.get(e) {
                commands.entity(e).insert(MeshMaterial3d(saved.0.clone())).remove::<(MeshMaterial3d<SheenMaterial>, BaseSkinMaterial)>();
            }
        }
    }
}

fn set_sheen(world: &mut World, params: &OperatorParameters, preset: &str) -> OperatorResult {
    let Some(root) = canonical::canonical_character(world, params) else { return OperatorResult::Cancelled };
    let Some(mut w) = canonical::dressed(world, root) else { return OperatorResult::Cancelled };
    w.sheen_preset = preset.to_string();
    canonical::commit_wardrobe(world, root, &w)
}

#[operator(
    id = "il_teatrino.canonical.set_sheen",
    allows_undo = false,
    label = "Set Skin Sheen",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        preset(String, default = "off", doc = "Preset name")
    ),
    description = "Set rim light / matte subsurface sheen preset (off|studio_matte|warm_sss|rim_hero)"
)]
pub fn canonical_set_sheen(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_sheen(w, &p, p.as_str("preset").unwrap_or("off"))
}
#[operator(
    id = "il_teatrino.canonical.sheen_off",
    allows_undo = false,
    label = "Off",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows")
    ),
    description = "Disable skin sheen/rim"
)]
pub fn sheen_off(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_sheen(w, &p, "off")
}
#[operator(
    id = "il_teatrino.canonical.sheen_studio",
    allows_undo = false,
    label = "Studio",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows")
    ),
    description = "Studio matte sheen + subtle rim"
)]
pub fn sheen_studio(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_sheen(w, &p, "studio_matte")
}
#[operator(
    id = "il_teatrino.canonical.sheen_sss",
    allows_undo = false,
    label = "Warm SSS",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows")
    ),
    description = "Warm matte subsurface wrap sheen"
)]
pub fn sheen_sss(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_sheen(w, &p, "warm_sss")
}
#[operator(
    id = "il_teatrino.canonical.sheen_rim",
    allows_undo = false,
    label = "Hero Rim",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows")
    ),
    description = "Strong studio Fresnel rim highlight"
)]
pub fn sheen_rim(In(p): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    set_sheen(w, &p, "rim_hero")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheen_presets_resolve() {
        assert!(sheen_preset("off").is_none());
        assert!(sheen_preset("unknown").is_none());
        let s = sheen_preset("studio_matte").unwrap();
        assert!(s.uniform.rim_color.w > 0.0 && s.uniform.sss_color.w > 0.0);
        let w = sheen_preset("warm_sss").unwrap();
        assert!(w.uniform.sss_color.w > s.uniform.sss_color.w);
        let r = sheen_preset("rim_hero").unwrap();
        assert!(r.uniform.rim_color.w > s.uniform.rim_color.w);
    }
}
