//! Capture inverse ray distance in a linear float target to avoid sRGB conversion.
use bevy::prelude::*;
use image::{Luma, Rgba32FImage};

/// Distances at and beyond this limit encode as black.
pub(super) const DEPTH_FAR_M: f32 = 30.0;
pub type Depth16 = image::ImageBuffer<Luma<u16>, Vec<u16>>;

pub(super) fn metres(level: u16) -> f32 {
    (1.0 - f32::from(level) / f32::from(u16::MAX)) * DEPTH_FAR_M
}

pub(super) fn fog() -> DistanceFog {
    DistanceFog { color: Color::BLACK, falloff: FogFalloff::Linear { start: 0., end: DEPTH_FAR_M }, ..default() }
}

pub fn quantize(image: &Rgba32FImage) -> Depth16 {
    Depth16::from_fn(image.width(), image.height(), |x, y| Luma([(image.get_pixel(x, y)[0].clamp(0., 1.) * f32::from(u16::MAX)).round() as u16]))
}
