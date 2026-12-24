//! Pack a model the way common web optimizers do: quantized, meshopt-compressed and with WebP textures.
use glam::{DMat4, DVec3};
use gltf::binary::{Glb, Header};
use meshopt::ffi;
use model_tools::array::{Array, Data};
use model_tools::document::{Model, attributes, index, list};
use serde_json::{Value, json};
use std::io::Cursor;

/// Largest position a 16-bit value can store here, in metres.
const RANGE: f32 = 2.;

fn encode_vertices(bytes: &[u8], stride: usize) -> Vec<u8> {
    let count = bytes.len() / stride;
    // SAFETY: the output has the size the library asks for and the input holds `count * stride` bytes.
    unsafe {
        let mut out = vec![0; ffi::meshopt_encodeVertexBufferBound(count, stride)];
        let size = ffi::meshopt_encodeVertexBuffer(out.as_mut_ptr(), out.len(), bytes.as_ptr().cast(), count, stride);
        out.truncate(size);
        out
    }
}

pub fn compress(model: &Model) -> Vec<u8> {
    let mut model = model.clone();
    let mut filters = vec![("NONE", None::<Vec<u8>>); model.arrays.len()];
    for (name, i, _) in attributes(&model.doc) {
        let Data::F32(values) = &model.arrays[i].data else { continue };
        match name.as_str() {
            "POSITION" => {
                let data = values.iter().map(|v| (v / RANGE * 32767.).round() as i16).collect();
                model.arrays[i] = Array { data: Data::I16(data), width: 3, normalized: true };
            }
            "NORMAL" if values.len() < 200_000 => {
                let four: Vec<f32> = values.as_chunks::<3>().0.iter().flat_map(|n| [n[0], n[1], n[2], 1.]).collect();
                let mut out = vec![0u32; values.len() / 3];
                // SAFETY: `out` has four bytes per vertex and `four` has four floats.
                unsafe { ffi::meshopt_encodeFilterOct(out.as_mut_ptr().cast(), out.len(), 4, 8, four.as_ptr()) };
                filters[i] = ("OCTAHEDRAL", Some(out.iter().flat_map(|w| w.to_ne_bytes()).collect()));
                model.arrays[i] = Array { data: Data::I8(vec![0; values.len()]), width: 3, normalized: true };
            }
            "TEXCOORD_0" => {
                let mut out = vec![0u32; values.len()];
                // SAFETY: two floats of input and output per vertex.
                unsafe {
                    let mode = ffi::meshopt_EncodeExpMode_meshopt_EncodeExpSeparate;
                    ffi::meshopt_encodeFilterExp(out.as_mut_ptr().cast(), values.len() / 2, 8, 20, values.as_ptr(), mode);
                }
                filters[i] = ("EXPONENTIAL", Some(out.iter().flat_map(|w| w.to_ne_bytes()).collect()));
            }
            _ => {}
        }
    }
    // The bind matrices undo the quantization scale.
    for skin in list(&model.doc, "skins") {
        let i = index(&skin["inverseBindMatrices"]).unwrap();
        let grow = DMat4::from_scale(DVec3::splat(RANGE.into()));
        let a = &model.arrays[i];
        let scaled = (0..a.len()).flat_map(|e| (DMat4::from_cols_array(&std::array::from_fn(|c| a.get(e, c))) * grow).as_mat4().to_cols_array()).collect();
        model.arrays[i] = Array::floats(16, scaled);
    }

    let indices: Vec<_> = list(&model.doc, "meshes").iter().flat_map(|m| list(m, "primitives")).filter_map(|p| index(&p["indices"])).collect();
    let vertices: Vec<_> = attributes(&model.doc).into_iter().map(|a| a.1).collect();
    let (mut blob, mut views, mut fallback) = (Vec::new(), Vec::new(), 0);
    let mut doc = model.doc.clone();
    for (i, (acc, array)) in doc["accessors"].as_array_mut().unwrap().iter_mut().zip(&model.arrays).enumerate() {
        let (bytes, stride) = match &filters[i].1 {
            Some(bytes) => (bytes.clone(), bytes.len() / array.len()),
            None => array.bytes(if indices.contains(&i) { 1 } else { 4 }),
        };
        let (mode, data) = if indices.contains(&i) {
            ("TRIANGLES", meshopt::encode_index_buffer(&array.indices(), array.indices().iter().max().unwrap().wrapping_add(1) as usize).unwrap())
        } else {
            ("ATTRIBUTES", encode_vertices(&bytes, stride))
        };
        let mut view = json!({"buffer": 1, "byteOffset": fallback, "byteLength": bytes.len(), "extensions": {"EXT_meshopt_compression": {
            "buffer": 0, "byteOffset": blob.len(), "byteLength": data.len(), "byteStride": stride, "count": array.len(), "mode": mode, "filter": filters[i].0,
        }}});
        if vertices.contains(&i) {
            view["byteStride"] = json!(stride);
        }
        fallback += bytes.len().next_multiple_of(4);
        blob.extend(data);
        blob.resize(blob.len().next_multiple_of(4), 0);
        (acc["bufferView"], acc["componentType"], acc["count"]) = (json!(views.len()), json!(array.component()), json!(array.len()));
        if array.normalized {
            acc["normalized"] = json!(true);
        }
        views.push(view);
    }
    for (image, data) in doc["images"].as_array_mut().into_iter().flatten().zip(&model.images) {
        let mut webp = Vec::new();
        image::load_from_memory(&data.bytes).unwrap().write_to(&mut Cursor::new(&mut webp), image::ImageFormat::WebP).unwrap();
        *image = json!({"mimeType": "image/webp", "bufferView": views.len()});
        views.push(json!({"buffer": 0, "byteOffset": blob.len(), "byteLength": webp.len()}));
        blob.extend(webp);
        blob.resize(blob.len().next_multiple_of(4), 0);
    }
    for texture in doc["textures"].as_array_mut().into_iter().flatten() {
        let source = texture.as_object_mut().unwrap().remove("source").unwrap();
        texture["extensions"] = json!({"EXT_texture_webp": {"source": source}});
    }
    doc["bufferViews"] = json!(views);
    doc["buffers"] = json!([{"byteLength": blob.len()}, {"byteLength": fallback, "extensions": {"EXT_meshopt_compression": {"fallback": true}}}]);
    let extensions: Value = json!(["EXT_meshopt_compression", "KHR_mesh_quantization", "EXT_texture_webp"]);
    (doc["extensionsUsed"], doc["extensionsRequired"]) = (extensions.clone(), extensions);
    let header = Header { magic: *b"glTF", version: 2, length: 0 };
    Glb { header, json: serde_json::to_vec(&doc).unwrap().into(), bin: Some(blob.into()) }.to_vec().unwrap()
}
