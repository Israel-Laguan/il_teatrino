//! Limit texture sizes without mixing up color, normal and data textures.
use crate::Result;
use crate::document::{Model, index, list, mime};
use glam::Vec3;
use il_teatrino_model::image::size;
use il_teatrino_model::{texture_image, texture_slots};
use image::{DynamicImage, ImageFormat, ImageReader, codecs::jpeg::JpegEncoder, imageops::FilterType};
use std::collections::BTreeSet;
use std::io::Cursor;

/// What the shader reads from an image.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    Color,
    Normal,
    Data,
}

fn role(slot: &str) -> Role {
    match slot {
        "normalTexture" | "clearcoatNormalTexture" => Role::Normal,
        "emissiveTexture" | "diffuseTexture" | "specularGlossinessTexture" => Role::Color,
        _ if slot.ends_with("ColorTexture") => Role::Color,
        _ => Role::Data,
    }
}

/// The roles of each image, from the material slots that use it.
pub fn roles(model: &Model) -> Vec<BTreeSet<Role>> {
    let mut out = vec![BTreeSet::new(); model.images.len()];
    let textures = list(&model.doc, "textures");
    for (slot, texture) in list(&model.doc, "materials").iter().flat_map(texture_slots) {
        if let Some(roles) = textures.get(texture).and_then(texture_image).and_then(|i| out.get_mut(i)) {
            roles.insert(role(&slot));
        }
    }
    out
}

pub fn shrink(model: &mut Model, limit: Option<u32>) -> Result<Vec<String>> {
    let Some(limit) = limit else { return Ok(Vec::new()) };
    let roles = roles(model);
    let mut changes = Vec::new();
    for (i, roles) in roles.iter().enumerate() {
        let image = &mut model.images[i];
        let (w, h) = size(&image.bytes).ok_or("an image is damaged or has an unknown format")?;
        if w.max(h) <= limit || roles.is_empty() {
            continue;
        }
        let name = model.doc["images"][i]["name"].as_str().or(image.uri.as_deref()).map_or_else(|| format!("image {i}"), str::to_owned);
        let new = if mime(&image.bytes) == Some("image/ktx2") { drop_levels(&image.bytes, limit) } else { Some(resize(&image.bytes, limit, roles)?) };
        match new {
            Some(bytes) => {
                let (nw, nh) = size(&bytes).ok_or("resizing failed")?;
                changes.push(format!("{name}: {w}x{h} to {nw}x{nh}"));
                image.bytes = bytes;
            }
            None => return Err(format!("{name} is {w}x{h} and stores no smaller level. Export it with mipmaps, or as PNG")),
        }
    }
    Ok(changes)
}

fn linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 { v * 12.92 } else { 1.055 * v.powf(1. / 2.4) - 0.055 }
}

/// Average colors as light, normals as directions and everything else as plain numbers.
fn resize(bytes: &[u8], limit: u32, roles: &BTreeSet<Role>) -> Result<Vec<u8>> {
    let damaged = |e: image::ImageError| format!("an image is damaged: {e}");
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let format = reader.format();
    let source = reader.decode().map_err(damaged)?;
    let kind = source.color();
    let only = |role| roles.len() == 1 && roles.contains(&role);
    let mut pixels = source.to_rgba32f();
    if only(Role::Color) {
        pixels.pixels_mut().for_each(|p| p.0[..3].iter_mut().for_each(|v| *v = linear(*v)));
    }
    let mut pixels = DynamicImage::ImageRgba32F(pixels).resize(limit, limit, FilterType::Triangle).to_rgba32f();
    for p in pixels.pixels_mut() {
        if only(Role::Color) {
            p.0[..3].iter_mut().for_each(|v| *v = srgb(*v));
        } else if only(Role::Normal) {
            let n = (Vec3::new(p.0[0], p.0[1], p.0[2]) * 2. - 1.).normalize_or(Vec3::Z) * 0.5 + 0.5;
            p.0[..3].copy_from_slice(&n.to_array());
        }
    }
    let pixels = DynamicImage::ImageRgba32F(pixels);
    let small: DynamicImage = match kind {
        image::ColorType::L8 => pixels.to_luma8().into(),
        image::ColorType::La8 => pixels.to_luma_alpha8().into(),
        image::ColorType::Rgb8 => pixels.to_rgb8().into(),
        image::ColorType::L16 => pixels.to_luma16().into(),
        image::ColorType::La16 => pixels.to_luma_alpha16().into(),
        image::ColorType::Rgb16 => pixels.to_rgb16().into(),
        image::ColorType::Rgba16 => pixels.to_rgba16().into(),
        _ => pixels.to_rgba8().into(),
    };
    let mut out = Vec::new();
    if format == Some(ImageFormat::Jpeg) {
        small.write_with_encoder(JpegEncoder::new_with_quality(&mut out, 92)).map_err(damaged)?;
    } else {
        small.write_to(&mut Cursor::new(&mut out), ImageFormat::Png).map_err(damaged)?;
    }
    Ok(out)
}

/// Remove the largest levels of a KTX2 texture. The remaining blocks are copied, so nothing is compressed twice.
fn drop_levels(bytes: &[u8], limit: u32) -> Option<Vec<u8>> {
    use ktx2::{Header, LevelIndex, Reader};
    let reader = Reader::new(bytes).ok()?;
    let mut header = reader.header();
    // Global compression data describes every level, so it cannot be cut.
    if header.index.sgd_byte_length != 0 || header.pixel_depth > 1 {
        return None;
    }
    let levels: Vec<_> = reader.levels().map(|l| (l.data, l.uncompressed_byte_length)).collect();
    let first = (0..levels.len()).find(|l| (header.pixel_width.max(header.pixel_height) >> l) <= limit)?;
    let levels = &levels[first..];
    let section = |offset: u32, length: u32| bytes.get(offset as usize..(offset + length) as usize);
    let dfd = section(header.index.dfd_byte_offset, header.index.dfd_byte_length)?;
    let kvd = section(header.index.kvd_byte_offset, header.index.kvd_byte_length)?;

    header.pixel_width = (header.pixel_width >> first).max(1);
    header.pixel_height = (header.pixel_height >> first).max(1);
    header.level_count = levels.len() as u32;
    header.index.dfd_byte_offset = (Header::LENGTH + levels.len() * LevelIndex::LENGTH) as u32;
    header.index.kvd_byte_offset = if kvd.is_empty() { 0 } else { header.index.dfd_byte_offset + header.index.dfd_byte_length };
    header.index.sgd_byte_offset = 0;
    let mut out = header.as_bytes().to_vec();
    out.resize(header.index.dfd_byte_offset as usize, 0);
    out.extend_from_slice(dfd);
    out.extend_from_slice(kvd);
    // Uncompressed levels start at a multiple of their block size. 48 covers every size up to 16 bytes.
    let align = if header.supercompression_scheme.is_some() { 1 } else { 48 };
    for (i, (data, uncompressed)) in levels.iter().enumerate().rev() {
        out.resize(out.len().next_multiple_of(align), 0);
        let entry = LevelIndex { byte_offset: out.len() as u64, byte_length: data.len() as u64, uncompressed_byte_length: *uncompressed };
        out[Header::LENGTH + i * LevelIndex::LENGTH..][..LevelIndex::LENGTH].copy_from_slice(&entry.as_bytes());
        out.extend_from_slice(data);
    }
    Reader::new(&out).ok()?;
    Some(out)
}

/// The stored layout that decides how the shader reads an image: format, channels and transfer function.
pub fn signature(bytes: &[u8]) -> Option<String> {
    if mime(bytes) == Some("image/ktx2") {
        let reader = ktx2::Reader::new(bytes).ok()?;
        let header = reader.header();
        return Some(format!("ktx2 {:?} {:?} {:?}", header.format, reader.color_model(), reader.transfer_function()));
    }
    let reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let format = reader.format()?;
    let color = image::ImageDecoder::color_type(&reader.into_decoder().ok()?);
    Some(format!("{format:?} {color:?}"))
}

impl Model {
    /// Remove images that no texture names.
    pub fn drop_unused_images(&mut self) {
        let used: BTreeSet<_> = list(&self.doc, "textures").iter().filter_map(texture_image).collect();
        if used.len() == self.images.len() {
            return;
        }
        let place = |old: &serde_json::Value| used.iter().position(|u| Some(*u) == index(old));
        for texture in self.doc["textures"].as_array_mut().into_iter().flatten() {
            let sources = texture.get_mut("source");
            if let Some(source) = sources
                && let Some(new) = place(source)
            {
                *source = new.into();
            }
        }
        let mut keep = 0..;
        self.images.retain(|_| used.contains(&keep.next().unwrap()));
        let mut keep = 0..;
        if let Some(images) = self.doc["images"].as_array_mut() {
            images.retain(|_| used.contains(&keep.next().unwrap()));
        }
        for key in ["images", "textures"] {
            if list(&self.doc, key).is_empty() {
                crate::document::remove(&mut self.doc, key);
            }
        }
    }
}
