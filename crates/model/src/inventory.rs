//! Everything in the file, whether or not Il Teatrino uses it.
use crate::image;
use crate::report::Problem;
use crate::uri::{decode_data, decode_uri};
use serde::Serialize;
use serde_json::Value;
use std::borrow::Cow;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Inventory {
    /// Nodes reachable from scene 0.
    pub nodes: usize,
    pub skins: Vec<Skin>,
    pub meshes: Vec<Mesh>,
    pub materials: Vec<Material>,
    pub images: Vec<Image>,
    pub animations: Vec<Animation>,
    pub morph_targets: BTreeSet<String>,
    pub triangles: u64,
    pub vertices: u64,
    pub extensions_used: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Skin {
    pub name: Option<String>,
    pub joints: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Mesh {
    pub name: Option<String>,
    pub primitives: Vec<Primitive>,
    pub morph_targets: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Primitive {
    pub material: Option<usize>,
    pub vertices: u64,
    pub triangles: u64,
    pub skinned: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Material {
    pub name: Option<String>,
    /// Texture slot and image index. The slot decides the color space.
    pub textures: Vec<(String, usize)>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Image {
    pub name: Option<String>,
    /// Path beside the model, or none when embedded.
    pub uri: Option<String>,
    pub bytes: Option<u64>,
    pub size: Option<(u32, u32)>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Animation {
    pub name: Option<String>,
    pub channels: usize,
    pub duration_sec: f64,
}

pub(crate) fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value[key].as_array().map_or(&[], Vec::as_slice)
}

pub(crate) fn index(value: &Value) -> Option<usize> {
    value.as_u64()?.try_into().ok()
}

fn name(value: &Value) -> Option<String> {
    value["name"].as_str().map(str::to_owned)
}

/// Names a mesh's morph targets as Il Teatrino addresses them.
pub(crate) fn morph_names(mesh: &Value) -> Vec<String> {
    let count = list(&mesh["primitives"][0], "targets").len();
    let names = list(&mesh["extras"], "targetNames");
    (0..count).map(|i| names.get(i).and_then(Value::as_str).map_or_else(|| format!("target{i}"), str::to_owned)).collect()
}

/// Texture slots of a material, including those inside extensions, with their texture index.
pub fn texture_slots(material: &Value) -> Vec<(String, usize)> {
    fn visit(value: &Value, out: &mut Vec<(String, usize)>) {
        let Some(object) = value.as_object() else { return };
        for (key, child) in object {
            match index(&child["index"]) {
                Some(i) if key.ends_with("Texture") => out.push((key.clone(), i)),
                _ if key != "extras" => visit(child, out),
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    visit(material, &mut out);
    out
}

/// The image behind a texture. Compressed formats name it in an extension.
pub fn texture_image(texture: &Value) -> Option<usize> {
    let extensions = texture["extensions"].as_object().into_iter().flat_map(|e| e.values());
    extensions.map(|e| &e["source"]).chain([&texture["source"]]).find_map(index)
}

/// Bytes of a file beside the model or inside a data URI.
fn load(uri: &str, resolve: &dyn Fn(&str) -> Option<Vec<u8>>, problems: &mut Vec<Problem>) -> Option<Vec<u8>> {
    let embedded = uri.starts_with("data:");
    let data = if embedded { decode_data(uri) } else { resolve(&decode_uri(uri)) };
    if data.is_none() {
        problems.push(if embedded {
            Problem::new("damaged_resource", "A data URI is damaged", "Export the model again.")
        } else {
            Problem::new("missing_resource", format!("{uri} was not found next to the model"), "Put the file back or export the model as one GLB.")
        });
    }
    data
}

const PACKED: &str = "EXT_meshopt_compression";

/// Whether buffer `i` only stands in for compressed data. Such a buffer has no data of its own, and marking it is optional.
fn is_fallback(doc: &Value, i: usize) -> bool {
    let (views, buffers) = (list(doc, "bufferViews"), list(doc, "buffers"));
    let source = |v: &Value| index(&v["extensions"][PACKED]["buffer"]).filter(|&b| b < buffers.len());
    let mut users = views.iter().filter(|v| index(&v["buffer"]) == Some(i)).peekable();
    let known = users.peek().is_some() || buffers[i]["extensions"][PACKED]["fallback"] == true;
    known && users.all(|v| source(v).is_some() && index(&v["extensions"][PACKED]["byteLength"]).is_some()) && !views.iter().any(|v| source(v) == Some(i))
}

/// The data of each buffer that an image needs. Too little data is a problem, because the loader would refuse the file or draw nothing.
fn buffers<'a>(doc: &Value, blob: Option<&'a [u8]>, resolve: &dyn Fn(&str) -> Option<Vec<u8>>, problems: &mut Vec<Problem>) -> Vec<Option<Cow<'a, [u8]>>> {
    let views = list(doc, "bufferViews");
    // Geometry can be large, and nothing here reads it.
    let wanted: Vec<_> = list(doc, "images").iter().filter_map(|image| index(&views.get(index(&image["bufferView"])?)?["buffer"])).collect();
    let mut out = Vec::new();
    for (i, buffer) in list(doc, "buffers").iter().enumerate() {
        let uri = buffer["uri"].as_str();
        let data = match uri {
            Some(uri) => load(uri, resolve, problems).map(Cow::Owned),
            None => blob.filter(|_| i == 0).map(Cow::Borrowed),
        };
        let fallback = uri.is_none() && is_fallback(doc, i);
        let (length, found) = (index(&buffer["byteLength"]).unwrap_or(0), data.as_ref().map(|d| d.len()));
        if !fallback && (uri.is_none() || found.is_some()) && found.unwrap_or(0) < length {
            let message = format!("buffer {i} has {} of its {length} bytes", found.unwrap_or(0));
            problems.push(Problem::new("damaged_resource", message, "Copy the file again or export the model again."));
        }
        out.push(data.filter(|_| wanted.contains(&i)));
    }
    let too_long = |range: &Value| {
        let end = index(&range["byteLength"]).and_then(|n| n.checked_add(index(&range["byteOffset"]).unwrap_or(0)));
        let length = index(&range["buffer"]).and_then(|b| index(&list(doc, "buffers").get(b)?["byteLength"]));
        end.zip(length).is_some_and(|(end, length)| end > length)
    };
    for (i, view) in views.iter().enumerate() {
        if too_long(view) || too_long(&view["extensions"][PACKED]) {
            problems.push(Problem::new("damaged_resource", format!("buffer view {i} reaches past the end of its buffer"), "Export the model again."));
        }
    }
    out
}

pub(crate) fn collect(
    doc: &Value,
    blob: Option<&[u8]>,
    reachable: &[usize],
    resolve: &dyn Fn(&str) -> Option<Vec<u8>>,
    problems: &mut Vec<Problem>,
) -> Inventory {
    let accessors = list(doc, "accessors");
    let accessor = |i: &Value| index(i).and_then(|i| accessors.get(i));
    let count = |i: &Value| accessor(i).and_then(|a| a["count"].as_u64());
    let buffers = buffers(doc, blob, resolve, problems);
    let views = list(doc, "bufferViews");
    let mut images = Vec::new();
    for (i, image) in list(doc, "images").iter().enumerate() {
        let uri = image["uri"].as_str();
        let data = match uri {
            Some(uri) => load(uri, resolve, problems).map(Cow::Owned),
            None => index(&image["bufferView"]).and_then(|i| views.get(i)).and_then(|v| {
                let start = index(&v["byteOffset"]).unwrap_or(0);
                buffers.get(index(&v["buffer"])?)?.as_deref()?.get(start..start.checked_add(index(&v["byteLength"])?)?).map(Cow::Borrowed)
            }),
        };
        let uri = uri.filter(|uri| !uri.starts_with("data:")).map(str::to_owned);
        let size = data.as_deref().and_then(image::size);
        // WebP is reported as an extension.
        if size.is_none() && data.as_ref().is_some_and(|d| d.get(8..12) != Some(b"WEBP")) {
            let name = uri.clone().unwrap_or_else(|| format!("image {i}"));
            problems.push(Problem::new("damaged_resource", format!("{name} is not a PNG, JPEG or KTX2 image"), "Export the texture again."));
        }
        images.push(Image { name: name(image), uri, bytes: data.map(|d| d.len() as u64), size });
    }

    let nodes = list(doc, "nodes");
    let mut inventory = Inventory {
        nodes: reachable.len(),
        images,
        extensions_used: list(doc, "extensionsUsed").iter().filter_map(|e| Some(e.as_str()?.to_owned())).collect(),
        ..Default::default()
    };
    for skin in list(doc, "skins") {
        let joints = list(skin, "joints").iter().filter_map(|j| nodes.get(index(j)?)).map(|n| name(n).unwrap_or_default()).collect();
        inventory.skins.push(Skin { name: name(skin), joints });
    }
    for mesh in list(doc, "meshes") {
        let mut primitives = Vec::new();
        for p in list(mesh, "primitives") {
            let vertices = count(&p["attributes"]["POSITION"]).unwrap_or(0);
            let corners = count(&p["indices"]).unwrap_or(vertices);
            let triangles = match p["mode"].as_u64().unwrap_or(4) {
                4 => corners / 3,
                5 | 6 => corners.saturating_sub(2),
                _ => 0,
            };
            inventory.vertices += vertices;
            inventory.triangles += triangles;
            primitives.push(Primitive { material: index(&p["material"]), vertices, triangles, skinned: p["attributes"].get("JOINTS_0").is_some() });
        }
        let names = morph_names(mesh);
        inventory.meshes.push(Mesh { name: name(mesh), primitives, morph_targets: names.len() });
        inventory.morph_targets.extend(names);
    }
    let textures = list(doc, "textures");
    for material in list(doc, "materials") {
        let slots = texture_slots(material).into_iter().filter_map(|(slot, i)| Some((slot, texture_image(textures.get(i)?)?))).collect();
        inventory.materials.push(Material { name: name(material), textures: slots });
    }
    for animation in list(doc, "animations") {
        let ends = list(animation, "samplers").iter().filter_map(|s| accessor(&s["input"])?["max"][0].as_f64());
        inventory.animations.push(Animation { name: name(animation), channels: list(animation, "channels").len(), duration_sec: ends.fold(0., f64::max) });
    }
    inventory
}
