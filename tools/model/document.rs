//! Read GLB and glTF files into plain values, and write them back as one GLB that Bevy can load.
use crate::array::{Array, component_size};
use crate::{Result, meshopt_view};
use gltf::binary::Glb;
use il_teatrino_model::report::UNSUPPORTED;
use il_teatrino_model::{ModelReport, decode_data, decode_uri, inspect};
use serde_json::{Value, json};
use std::collections::{BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{Cursor, Write};
use std::path::{Component, Path, PathBuf};

const DECODED: [&str; 3] = ["EXT_meshopt_compression", "KHR_mesh_quantization", "EXT_texture_webp"];

#[derive(Clone, PartialEq)]
pub struct Image {
    pub bytes: Vec<u8>,
    /// Path beside the model, or none when embedded.
    pub uri: Option<String>,
}

#[derive(Clone)]
pub struct Model {
    pub doc: Value,
    /// Values of each accessor in `doc`.
    pub arrays: Vec<Array>,
    /// Data of each image in `doc`.
    pub images: Vec<Image>,
    /// What was unpacked while reading.
    pub decoded: Vec<&'static str>,
    /// Bytes read, with the files beside the model.
    pub size: usize,
}

/// A finished export: file names relative to the output directory. The model comes last.
pub struct Export(Vec<(String, Vec<u8>)>);

pub fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

pub fn index(value: &Value) -> Option<usize> {
    value.as_u64()?.try_into().ok()
}

/// The array under `key`, created when missing.
pub fn list_mut<'a>(value: &'a mut Value, key: &str) -> &'a mut Vec<Value> {
    if !value[key].is_array() {
        value[key] = json!([]);
    }
    value[key].as_array_mut().unwrap()
}

pub fn remove(value: &mut Value, key: &str) -> Option<Value> {
    value.as_object_mut()?.remove(key)
}

fn width(kind: &Value) -> Result<usize> {
    Ok(match kind.as_str() {
        Some("SCALAR") => 1,
        Some("VEC2") => 2,
        Some("VEC3") => 3,
        Some("VEC4" | "MAT2") => 4,
        Some("MAT3") => 9,
        Some("MAT4") => 16,
        _ => return Err(format!("unknown accessor type {kind}")),
    })
}

fn resource(dir: &Path, uri: &str) -> Result<Vec<u8>> {
    if uri.starts_with("data:") {
        return decode_data(uri).ok_or_else(|| "a data URI is damaged".into());
    }
    let name = decode_uri(uri);
    // The output embeds or copies what it reads, so a model must not be able to name any file on this computer.
    if name.contains('\\') || !Path::new(&name).components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir)) {
        return Err(format!("{uri} is outside the model's directory. Move the file next to the model"));
    }
    let file = dir.join(name);
    fs::read(&file).map_err(|e| format!("{}: {e}", file.display()))
}

fn slice<'a>(buffers: &'a [Vec<u8>], view: &Value) -> Result<&'a [u8]> {
    let start = index(&view["byteOffset"]).unwrap_or(0);
    let end = index(&view["byteLength"]).and_then(|n| start.checked_add(n));
    let buffer = index(&view["buffer"]).and_then(|i| buffers.get(i));
    buffer.zip(end).and_then(|(b, end)| b.get(start..end)).ok_or_else(|| "a buffer view reaches past the end of its buffer".into())
}

/// Unpack views, sparse values and implicit zeros.
fn read_accessors(doc: &mut Value, views: &[Vec<u8>]) -> Result<Vec<Array>> {
    let strides: Vec<_> = list(doc, "bufferViews").iter().map(|v| index(&v["byteStride"])).collect();
    let read = |spec: &Value, count: usize, width: usize, component: &Value| {
        let component = component.as_u64().unwrap_or(0);
        let size = component_size(component)? * width;
        if spec["bufferView"].is_null() {
            let bytes = count.checked_mul(size).filter(|n| *n <= 1 << 30).ok_or("an accessor is too large")?;
            return Array::read(&vec![0; bytes], size, count, width, component);
        }
        let i = index(&spec["bufferView"]).filter(|i| *i < views.len()).ok_or("an accessor names a missing buffer view")?;
        let bytes = views[i].get(index(&spec["byteOffset"]).unwrap_or(0)..).unwrap_or(&[]);
        Array::read(bytes, strides[i].unwrap_or(size), count, width, component)
    };
    let mut arrays = Vec::new();
    for acc in list_mut(doc, "accessors") {
        let (count, width) = (index(&acc["count"]).ok_or("an accessor has no count")?, width(&acc["type"])?);
        // Their columns are padded, and no mesh or animation needs them.
        if (acc["type"] == "MAT2" || acc["type"] == "MAT3") && acc["componentType"] != 5126 {
            return Err("matrices of whole numbers are not supported".into());
        }
        let mut array = read(acc, count, width, &acc["componentType"])?;
        if let Some(sparse) = remove(acc, "sparse") {
            let n = index(&sparse["count"]).ok_or("a sparse accessor has no count")?;
            let ids = read(&sparse["indices"], n, 1, &sparse["indices"]["componentType"])?.indices();
            array.overwrite(&ids, &read(&sparse["values"], n, width, &acc["componentType"])?)?;
        }
        array.normalized = acc["normalized"] == true;
        for key in ["bufferView", "byteOffset"] {
            remove(acc, key);
        }
        arrays.push(array);
    }
    Ok(arrays)
}

/// Accessors of vertex data, each with its attribute name and whether it belongs to a morph target.
pub fn attributes(doc: &Value) -> Vec<(String, usize, bool)> {
    let mut out = Vec::new();
    for primitive in list(doc, "meshes").iter().flat_map(|m| list(m, "primitives")) {
        let sets = std::iter::once((&primitive["attributes"], false)).chain(list(primitive, "targets").iter().map(|t| (t, true)));
        for (set, morph) in sets {
            out.extend(set.as_object().into_iter().flatten().filter_map(|(name, i)| Some((name.clone(), index(i)?, morph))));
        }
    }
    out
}

/// Layouts that are legal only with `KHR_mesh_quantization` become floats.
fn dequantize(doc: &Value, arrays: &mut [Array]) -> Result<()> {
    for (name, i, morph) in attributes(doc) {
        let array = arrays.get_mut(i).ok_or("a mesh names a missing accessor")?;
        let plain = match array.component() {
            5126 => true,
            _ if morph || ["POSITION", "NORMAL", "TANGENT"].contains(&name.as_str()) => false,
            5121 | 5123 => array.normalized || !name.starts_with("TEXCOORD"),
            _ => !name.starts_with("TEXCOORD"),
        };
        if !plain {
            *array = Array::floats(array.width, array.to_floats());
        }
    }
    Ok(())
}

/// Later steps index vertices without checking, so a damaged file has to stop here.
fn check_meshes(doc: &Value, arrays: &[Array]) -> Result<()> {
    for p in list(doc, "meshes").iter().flat_map(|m| list(m, "primitives")) {
        let vertices = index(&p["attributes"]["POSITION"]).map_or(0, |i| arrays[i].len());
        let sets = std::iter::once(&p["attributes"]).chain(list(p, "targets")).filter_map(Value::as_object).flat_map(|s| s.values());
        let same = sets.filter_map(index).all(|i| arrays[i].len() == vertices);
        let indices = index(&p["indices"]).map(|i| arrays.get(i).filter(|a| a.width == 1).ok_or("a mesh names a missing accessor")).transpose()?;
        if !same || indices.is_some_and(|a| a.indices().iter().any(|i| *i as usize >= vertices)) {
            return Err("a mesh is damaged: its indices and vertex data do not match".into());
        }
    }
    Ok(())
}

pub fn mime(bytes: &[u8]) -> Option<&'static str> {
    Some(match bytes {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xff, 0xd8, ..] => "image/jpeg",
        [0xab, b'K', b'T', b'X', b' ', b'2', b'0', 0xbb, ..] => "image/ktx2",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "image/webp",
        _ => return None,
    })
}

impl Model {
    pub fn read(path: &Path) -> Result<Self> {
        let bytes = fs::read(path).map_err(|e| e.to_string())?;
        Self::parse(&bytes, path.parent().unwrap_or(Path::new("")))
    }

    pub fn parse(bytes: &[u8], dir: &Path) -> Result<Self> {
        let glb = bytes.starts_with(b"glTF").then(|| Glb::from_slice(bytes)).transpose().map_err(|e| format!("not a valid GLB: {e}"))?;
        let (json, mut blob) = glb.map_or((bytes.into(), None), |g| (g.json, g.bin));
        let mut doc: Value = serde_json::from_slice(&json).map_err(|e| format!("not a glTF file: {e}"))?;
        if !doc["asset"]["version"].is_string() {
            return Err("not a glTF file: asset.version is missing".into());
        }
        // The steps below write into these entries.
        let damaged = |v: &Value| v.as_array().is_some_and(|a| a.iter().any(|item| !item.is_object()));
        if let Some((key, _)) = doc.as_object().into_iter().flatten().find(|(key, v)| !key.starts_with("extensions") && damaged(v)) {
            return Err(format!("the file is damaged: {key} holds something that is not an object"));
        }
        let used: BTreeSet<_> = ["extensionsUsed", "extensionsRequired"].iter().flat_map(|k| list(&doc, k)).filter_map(Value::as_str).collect();
        if let Some((name, fix)) = UNSUPPORTED.iter().find(|(name, _)| used.contains(name) && !DECODED.contains(name)) {
            return Err(format!("{name} is not supported. {fix}"));
        }
        let decoded: Vec<_> = DECODED.into_iter().filter(|name| used.contains(name)).collect();

        let mut files = HashMap::new();
        let mut load = |uri: &str| -> Result<Vec<u8>> {
            let data = resource(dir, uri)?;
            // Embedded data is already part of the model's own size.
            files.insert(uri.to_owned(), if uri.starts_with("data:") { 0 } else { data.len() });
            Ok(data)
        };
        let mut buffers = Vec::new();
        for (i, buffer) in list(&doc, "buffers").iter().enumerate() {
            buffers.push(match buffer["uri"].as_str() {
                Some(uri) => load(uri)?,
                // A buffer without data is the fallback of a compressed one.
                None if i == 0 => blob.take().map(Vec::from).unwrap_or_default(),
                None => Vec::new(),
            });
        }
        let mut views = Vec::new();
        for view in list(&doc, "bufferViews") {
            let ext = &view["extensions"]["EXT_meshopt_compression"];
            views.push(if ext.is_object() {
                meshopt_view::decode(ext, slice(&buffers, ext)?, index(&view["byteLength"]).unwrap_or(0))?
            } else {
                slice(&buffers, view)?.to_vec()
            });
        }
        let mut arrays = read_accessors(&mut doc, &views)?;
        dequantize(&doc, &mut arrays)?;
        check_meshes(&doc, &arrays)?;

        let mut images = Vec::new();
        for image in list_mut(&mut doc, "images") {
            let uri = remove(image, "uri").and_then(|u| u.as_str().map(str::to_owned));
            let view = remove(image, "bufferView").as_ref().and_then(index);
            let bytes = match &uri {
                Some(uri) => load(uri)?,
                None => view.and_then(|i| views.get(i)).ok_or("an image has no data")?.clone(),
            };
            let uri = uri.filter(|u| !u.starts_with("data:")).map(|u| decode_uri(&u));
            images.push(Image { bytes, uri });
        }
        let size = bytes.len() + files.values().sum::<usize>();
        let mut model = Self { doc, arrays, images, decoded, size };
        model.convert_webp()?;
        for key in ["extensionsUsed", "extensionsRequired"] {
            let kept: Vec<_> = list(&model.doc, key).iter().filter(|e| !e.as_str().is_some_and(|e| DECODED.contains(&e))).cloned().collect();
            remove(&mut model.doc, key);
            if !kept.is_empty() {
                model.doc[key] = json!(kept);
            }
        }
        for key in ["bufferViews", "buffers"] {
            remove(&mut model.doc, key);
        }
        for key in ["accessors", "images"] {
            if list(&model.doc, key).is_empty() {
                remove(&mut model.doc, key);
            }
        }
        if model.doc.to_string().contains("\"bufferView\":") {
            return Err("an extension stores its own binary data, which these tools cannot keep".into());
        }
        Ok(model)
    }

    /// Bevy 0.20 does not read `EXT_texture_webp`.
    fn convert_webp(&mut self) -> Result<()> {
        let names: BTreeSet<_> = self.images.iter().filter_map(|i| i.uri.clone()).collect();
        let mut made = HashMap::new();
        for image in self.images.iter_mut().filter(|i| mime(&i.bytes) == Some("image/webp")) {
            let pixels = image::load_from_memory(&image.bytes).map_err(|e| format!("a WebP image is damaged: {e}"))?;
            let mut png = Vec::new();
            pixels.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png).map_err(|e| e.to_string())?;
            image.bytes = png;
            // Another image may have or get the same PNG name. Embed this one instead of mixing them up.
            image.uri = image.uri.take().and_then(|old| {
                let new = Path::new(&old).with_extension("png").to_string_lossy().into_owned();
                (!names.contains(&new) && *made.entry(new.clone()).or_insert_with(|| old.clone()) == old).then_some(new)
            });
        }
        for texture in self.doc["textures"].as_array_mut().into_iter().flatten() {
            let Some(webp) = remove(&mut texture["extensions"], "EXT_texture_webp") else { continue };
            texture["source"] = webp["source"].clone();
            if texture["extensions"].as_object().is_some_and(|e| e.is_empty()) {
                remove(texture, "extensions");
            }
        }
        // Indexing a missing key adds null, which glTF does not allow.
        for texture in self.doc["textures"].as_array_mut().into_iter().flatten().filter(|t| t["extensions"].is_null()) {
            remove(texture, "extensions");
        }
        if self.doc["textures"].is_null() {
            remove(&mut self.doc, "textures");
        }
        Ok(())
    }

    /// Append an accessor and return its index.
    pub fn push(&mut self, kind: &str, array: Array) -> usize {
        list_mut(&mut self.doc, "accessors").push(json!({"type": kind}));
        self.arrays.push(array);
        self.arrays.len() - 1
    }

    pub fn array(&self, i: &Value) -> Result<&Array> {
        index(i).and_then(|i| self.arrays.get(i)).ok_or_else(|| "the file names a missing accessor".into())
    }

    /// Every place that names an accessor.
    fn accessor_slots(doc: &mut Value) -> Vec<&mut Value> {
        let mut slots = Vec::new();
        let Some(root) = doc.as_object_mut() else { return slots };
        for (key, value) in root.iter_mut() {
            for item in value.as_array_mut().into_iter().flatten() {
                match key.as_str() {
                    "meshes" => {
                        for p in item["primitives"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
                            for (field, v) in p.iter_mut() {
                                match field.as_str() {
                                    "indices" => slots.push(v),
                                    "attributes" => slots.extend(v.as_object_mut().into_iter().flat_map(|a| a.values_mut())),
                                    "targets" => {
                                        slots.extend(v.as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut).flat_map(|a| a.values_mut()))
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    "skins" => slots.extend(item.get_mut("inverseBindMatrices")),
                    "animations" => {
                        for s in item["samplers"].as_array_mut().into_iter().flatten().filter_map(Value::as_object_mut) {
                            slots.extend(s.iter_mut().filter(|(k, _)| *k == "input" || *k == "output").map(|(_, v)| v));
                        }
                    }
                    _ => {}
                }
            }
        }
        slots
    }

    /// Drop accessors that nothing uses.
    pub fn prune(&mut self) {
        let used: BTreeSet<_> = Self::accessor_slots(&mut self.doc).iter().filter_map(|v| index(v)).filter(|i| *i < self.arrays.len()).collect();
        let place: HashMap<_, _> = used.iter().enumerate().map(|(new, old)| (*old, new)).collect();
        for slot in Self::accessor_slots(&mut self.doc) {
            if let Some(new) = index(slot).and_then(|old| place.get(&old)) {
                *slot = json!(new);
            }
        }
        let mut keep = (0..self.arrays.len()).map(|i| used.contains(&i));
        self.arrays.retain(|_| keep.next().unwrap());
        let mut keep = 0..;
        list_mut(&mut self.doc, "accessors").retain(|_| used.contains(&keep.next().unwrap()));
    }

    /// Lay out the binary data. Equal blocks are stored once and mostly empty morph targets are stored sparsely.
    fn pack(&self) -> Result<(Value, Vec<u8>)> {
        let mut doc = self.doc.clone();
        let (mut blob, mut views, mut stored) = (Vec::new(), Vec::new(), HashMap::new());
        let mut store = |bytes: Vec<u8>, stride: Option<usize>| -> usize {
            *stored.entry((bytes, stride)).or_insert_with_key(|(bytes, stride)| {
                let mut view = json!({"buffer": 0, "byteOffset": blob.len(), "byteLength": bytes.len()});
                if let Some(stride) = stride {
                    view["byteStride"] = json!(stride);
                }
                blob.extend_from_slice(bytes);
                blob.resize(blob.len().next_multiple_of(4), 0);
                views.push(view);
                views.len() - 1
            })
        };
        let vertex = attributes(&doc);
        let morphs: BTreeSet<_> = vertex.iter().filter(|a| a.2).map(|a| a.1).collect();
        let bounded: BTreeSet<_> = vertex.iter().filter(|a| a.0 == "POSITION").map(|a| a.1).collect();
        let vertex: BTreeSet<_> = vertex.iter().map(|a| a.1).collect();
        for (i, (acc, array)) in list_mut(&mut doc, "accessors").iter_mut().zip(&self.arrays).enumerate() {
            acc["componentType"] = json!(array.component());
            acc["count"] = json!(array.len());
            remove(acc, "normalized");
            if array.normalized {
                acc["normalized"] = json!(true);
            }
            if bounded.contains(&i) || acc.get("min").is_some() || acc.get("max").is_some() {
                let (min, max) = array.bounds();
                (acc["min"], acc["max"]) = (json!(min), json!(max));
            }
            if morphs.contains(&i) {
                let moved: Vec<_> = (0..array.len() as u32).filter(|&e| (0..array.width).any(|c| array.get(e as usize, c) != 0.)).collect();
                if !moved.is_empty() && moved.len() * 4 < array.len() * 3 {
                    let short = array.len() <= 65535;
                    let ids = if short {
                        moved.iter().flat_map(|e| (*e as u16).to_le_bytes()).collect()
                    } else {
                        moved.iter().flat_map(|e| e.to_le_bytes()).collect()
                    };
                    acc["sparse"] = json!({
                        "count": moved.len(),
                        "indices": {"componentType": if short { 5123 } else { 5125 }, "bufferView": store(ids, None)},
                        "values": {"bufferView": store(array.select(&moved).bytes(1).0, None)},
                    });
                    continue;
                }
            }
            let (bytes, stride) = array.bytes(if vertex.contains(&i) { 4 } else { 1 });
            let padded = vertex.contains(&i) && stride != component_size(array.component())? * array.width;
            acc["bufferView"] = json!(store(bytes, padded.then_some(stride)));
        }
        for (image, data) in doc["images"].as_array_mut().into_iter().flatten().zip(&self.images) {
            remove(image, "mimeType");
            match &data.uri {
                Some(uri) => image["uri"] = json!(encode_uri(uri)),
                None => {
                    image["mimeType"] = json!(mime(&data.bytes).ok_or("an image has an unknown format")?);
                    image["bufferView"] = json!(store(data.bytes.clone(), None));
                }
            }
        }
        for key in ["images", "accessors"] {
            if list(&doc, key).is_empty() {
                remove(&mut doc, key);
            }
        }
        doc["bufferViews"] = json!(views);
        doc["buffers"] = json!([{"byteLength": blob.len()}]);
        Ok((doc, blob))
    }

    /// The GLB called `name` and the images beside it, with the report of exactly those bytes.
    pub fn export(&self, name: &str) -> Result<(Export, ModelReport)> {
        let (doc, blob) = self.pack()?;
        let glb = Glb {
            header: gltf::binary::Header { magic: *b"glTF", version: 2, length: 0 },
            json: serde_json::to_vec(&doc).map_err(|e| e.to_string())?.into(),
            bin: Some(blob.into()),
        };
        let bytes = glb.to_vec().map_err(|e| e.to_string())?;
        let find = |uri: &str| Some(self.images.iter().find(|i| i.uri.as_deref() == Some(uri))?.bytes.clone());
        let report = inspect(&bytes, &find)?;
        let mut files: Vec<(String, Vec<u8>)> = Vec::new();
        for image in &self.images {
            let Some(uri) = &image.uri else { continue };
            match files.iter().find(|(name, _)| name == uri) {
                None => files.push((uri.clone(), image.bytes.clone())),
                Some((_, bytes)) if *bytes == image.bytes => {}
                Some(_) => return Err(format!("two different images are called {uri}")),
            }
        }
        files.push((name.to_owned(), bytes));
        Ok((Export(files), report))
    }
}

fn encode_uri(path: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.~/".contains(&b);
    path.bytes().map(|b| if plain(b) { char::from(b).to_string() } else { format!("%{b:02X}") }).collect()
}

impl Export {
    pub fn size(&self) -> usize {
        self.0.iter().map(|(_, bytes)| bytes.len()).sum()
    }

    /// Write everything into `out`. Existing files are never replaced, but an identical image is reused.
    pub fn write(&self, out: &Path) -> Result<PathBuf> {
        let (model, images) = self.0.split_last().ok_or("nothing to write")?;
        let target = out.join(&model.0);
        if target.exists() {
            return Err(format!("{} already exists", target.display()));
        }
        let mut missing = Vec::new();
        for (name, bytes) in images {
            let file = out.join(name);
            match fs::read(&file) {
                Ok(old) if old == *bytes => {}
                Ok(_) => return Err(format!("{} already exists with other contents", file.display())),
                Err(_) => missing.push((file, bytes)),
            }
        }
        missing.push((target.clone(), &model.1));
        for (file, bytes) in missing {
            let fail = |e: std::io::Error| format!("{}: {e}", file.display());
            fs::create_dir_all(file.parent().unwrap_or(out)).map_err(fail)?;
            let mut open = File::create_new(&file).map_err(fail)?;
            if let Err(e) = open.write_all(bytes) {
                let _ = fs::remove_file(&file);
                return Err(fail(e));
            }
        }
        Ok(target)
    }
}
