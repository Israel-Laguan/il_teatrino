use super::*;
use bevy::image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor};

/// Change only the base colour channel. Keep the source's opacity, UV transform and PBR maps.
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

    pub(super) fn describe(&self) -> String {
        let hex = |c: &Color| c.to_srgba().to_hex();
        match self {
            Self::Solid(color) => hex(color),
            Self::Tint(color) => format!("tint {}", hex(color)),
            Self::Texture(path, color) => format!("{path} {}", hex(color)),
        }
    }

    pub(super) fn is_texture(&self) -> bool {
        matches!(self, Self::Texture(..))
    }

    pub(super) fn apply(&self, material: &mut StandardMaterial, server: &AssetServer) -> Option<Handle<Image>> {
        let (color, texture) = match self {
            // A cutout or blended texture holds the shape, so the colour tints it instead of replacing it.
            Self::Solid(color) if material.alpha_mode == AlphaMode::Opaque => (color, None),
            Self::Solid(color) | Self::Tint(color) => (color, material.base_color_texture.clone()),
            Self::Texture(path, color) => (color, Some(load(server, path))),
        };
        material.base_color = color.with_alpha(color.alpha() * material.base_color.alpha());
        material.base_color_texture = texture;
        self.is_texture().then(|| material.base_color_texture.clone()).flatten()
    }
}

/// glTF textures are sRGB colour and repeat by default. Bevy's plain image load would clamp tiled UVs.
fn load(server: &AssetServer, path: &str) -> Handle<Image> {
    let repeat =
        ImageSamplerDescriptor { address_mode_u: ImageAddressMode::Repeat, address_mode_v: ImageAddressMode::Repeat, ..ImageSamplerDescriptor::linear() };
    server
        .load_builder()
        .with_settings(move |s: &mut ImageLoaderSettings| {
            s.is_srgb = true;
            s.sampler = ImageSampler::Descriptor(repeat.clone());
        })
        .load(path.to_owned())
}
