//! Everything in the file, whether or not Il Teatrino uses it.
use crate::image;
use crate::report::Problem;
use serde::Serialize;
use serde_json::Value;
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

/// Undo the percent encoding of a relative URI.
pub fn decode_uri(uri: &str) -> String {
    let bytes = uri.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = uri.get(i + 1..i + 3).filter(|h| bytes[i] == b'%' && h.bytes().all(|b| b.is_ascii_hexdigit()));
        if let Some(hex) = hex {
            out.push(u8::from_str_radix(hex, 16).unwrap_or_default());
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap_or_else(|_| uri.to_owned())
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
    let mut missing = |uri: &str| {
        problems.push(Problem::new("missing_resource", format!("{uri} was not found next to the model"), "Put the file back or export the model as one GLB."))
    };

    for uri in list(doc, "buffers").iter().filter_map(|b| b["uri"].as_str()).filter(|uri| !uri.starts_with("data:")) {
        if resolve(&decode_uri(uri)).is_none() {
            missing(uri);
        }
    }
    let views = list(doc, "bufferViews");
    let images = list(doc, "images")
        .iter()
        .map(|image| {
            let uri = image["uri"].as_str().filter(|uri| !uri.starts_with("data:"));
            let external = uri.and_then(|uri| resolve(&decode_uri(uri)));
            if let (Some(uri), None) = (uri, &external) {
                missing(uri);
            }
            let view = index(&image["bufferView"]).and_then(|i| views.get(i)).filter(|v| index(&v["buffer"]) == Some(0));
            let embedded = view.and_then(|v| {
                let start = index(&v["byteOffset"]).unwrap_or(0);
                blob?.get(start..start.checked_add(index(&v["byteLength"])?)?)
            });
            let data = external.as_deref().or(embedded);
            Image { name: name(image), uri: uri.map(str::to_owned), bytes: data.map(|d| d.len() as u64), size: data.and_then(image::size) }
        })
        .collect();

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
