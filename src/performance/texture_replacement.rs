use super::*;

/// Change only the base colour channel. Keep the source's UV transform and PBR maps.
#[derive(Clone, PartialEq)]
pub(super) enum Replacement {
    Solid(Color),
    Tint(Color),
    Texture(String, Color),
}

impl Replacement {
    pub(super) fn parse(value: &str) -> Option<Self> {
        if value.starts_with('#') {
            return Srgba::hex(value).ok().map(|c| Self::Solid(Color::Srgba(c)));
        }
        Self::texture(value, Color::WHITE)
    }

    pub(super) fn texture(path: &str, tint: Color) -> Option<Self> {
        if path.trim().is_empty() || !asset_paths::project_asset(path) {
            return None;
        }
        Some(Self::Texture(path.into(), tint))
    }

    pub(super) fn apply(&self, material: &mut StandardMaterial, server: &AssetServer) -> Option<Handle<Image>> {
        match self {
            Self::Solid(color) => {
                material.base_color = *color;
                material.base_color_texture = None;
            }
            Self::Tint(color) => material.base_color = *color,
            Self::Texture(path, color) => {
                material.base_color = *color;
                material.base_color_texture = Some(server.load(path.clone()));
                return material.base_color_texture.clone();
            }
        }
        None
    }
}
