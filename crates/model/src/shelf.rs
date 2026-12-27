//! What a model file is for: an actor, a clip for actors, or a prop. And how large a prop is, for a hand to hold it.
use crate::{decode_data, tag};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    /// The names are those of the converter, and empty for other models. `clips` tells whether the file has clips of its own.
    Actor {
        avatar: String,
        family: String,
        clips: bool,
    },
    /// Motion without a body.
    Clip,
    Prop,
    /// Clothes, buildings and models that cannot act.
    Other,
}
/// Larger things are scenery, and no hand holds them.
const LARGEST: f32 = 2.;
/// A prop with more parts than this is one box.
const PARTS: usize = 6;

/// How many bytes hold everything that `document` needs, from the first 20 of a file.
pub fn head(start: &[u8]) -> Option<usize> {
    let size = u32::from_le_bytes(start.get(12..16)?.try_into().ok()?);
    (start.starts_with(b"glTF") && start.get(16..20)? == b"JSON").then(|| 20 + size as usize)
}
/// The JSON of a GLB, of its head alone, or of a glTF.
pub fn document(bytes: &[u8]) -> Option<Value> {
    let json = if bytes.starts_with(b"glTF") { bytes.get(20..head(bytes)?)? } else { bytes };
    serde_json::from_slice(json).ok().filter(Value::is_object)
}
fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v[key].as_array().map_or(&[], Vec::as_slice)
}

pub fn kind(doc: &Value) -> Kind {
    let raw: Vec<_> = list(doc, "scenes").iter().chain(list(doc, "nodes")).filter_map(|v| v.get("extras")).map(Value::to_string).collect();
    let clips = !list(doc, "animations").is_empty();
    if let Some((tag::IlTeatrinoTag::CanonicalHumanoid { .. }, _, tag)) = tag::actor_tag(raw.iter().map(String::as_str), []) {
        let text = |key: &str| tag[key].as_str().unwrap_or_default().to_owned();
        return Kind::Actor { avatar: text("avatar"), family: text("family"), clips };
    }
    if list(doc, "meshes").is_empty() {
        return if clips { Kind::Clip } else { Kind::Other };
    }
    let tags: Vec<_> = raw.iter().filter_map(|raw| tag::parse_extras_json(raw)).collect();
    if tags.iter().any(|t| matches!(t, tag::IlTeatrinoTag::Prop { .. })) {
        return Kind::Prop;
    }
    let small = || bounds(doc).is_some_and(|b| b.half.iter().all(|h| *h * 2. <= LARGEST));
    if tags.is_empty() && list(doc, "skins").is_empty() && small() { Kind::Prop } else { Kind::Other }
}

/// A box in the frame of the prop, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub at: [f32; 3],
    pub half: [f32; 3],
}
type Corners = [[f32; 3]; 2];
fn around(points: impl IntoIterator<Item = [f32; 3]>) -> Option<Corners> {
    let grow = |c: Option<Corners>, p: [f32; 3]| {
        let [low, high] = c.unwrap_or([p, p]);
        Some([std::array::from_fn(|i| low[i].min(p[i])), std::array::from_fn(|i| high[i].max(p[i]))])
    };
    points.into_iter().fold(None, grow)
}
fn block([low, high]: Corners) -> Block {
    Block { at: std::array::from_fn(|i| (low[i] + high[i]) / 2.), half: std::array::from_fn(|i| (high[i] - low[i]) / 2.) }
}

type Matrix = [[f32; 4]; 4];
fn floats<const N: usize>(v: &Value) -> Option<[f32; N]> {
    let v: Vec<_> = v.as_array()?.iter().filter_map(|x| x.as_f64().map(|x| x as f32)).collect();
    v.try_into().ok()
}
/// By columns, as in the file.
fn local(node: &Value) -> Matrix {
    if let Some(m) = floats::<16>(&node["matrix"]) {
        return std::array::from_fn(|c| std::array::from_fn(|r| m[c * 4 + r]));
    }
    let t = floats(&node["translation"]).unwrap_or([0.; 3]);
    let [x, y, z, w] = floats(&node["rotation"]).unwrap_or([0., 0., 0., 1.]);
    let s = floats::<3>(&node["scale"]).unwrap_or([1.; 3]);
    let turn = [
        [1. - 2. * (y * y + z * z), 2. * (x * y + z * w), 2. * (x * z - y * w)],
        [2. * (x * y - z * w), 1. - 2. * (x * x + z * z), 2. * (y * z + x * w)],
        [2. * (x * z + y * w), 2. * (y * z - x * w), 1. - 2. * (x * x + y * y)],
    ];
    std::array::from_fn(|c| {
        std::array::from_fn(|r| {
            if c == 3 {
                if r == 3 { 1. } else { t[r] }
            } else if r == 3 {
                0.
            } else {
                turn[c][r] * s[c]
            }
        })
    })
}
fn times(a: &Matrix, b: &Matrix) -> Matrix {
    std::array::from_fn(|c| std::array::from_fn(|r| (0..4).map(|k| a[k][r] * b[c][k]).sum()))
}
fn moved(m: &Matrix, p: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|r| m[0][r] * p[0] + m[1][r] * p[1] + m[2][r] * p[2] + m[3][r])
}
/// Every primitive of the first scene with its place. The stage shows that one, also if the file names another.
fn placed(doc: &Value) -> Vec<(&Value, Matrix)> {
    let index = |v: &Value| v.as_u64().map(|i| i as usize);
    let nodes = list(doc, "nodes");
    let scene = &doc["scenes"][0];
    let one = std::array::from_fn(|c| std::array::from_fn(|r| f32::from(u8::from(c == r))));
    let mut open: Vec<(usize, Matrix)> = list(scene, "nodes").iter().filter_map(index).map(|n| (n, one)).collect();
    let mut out = vec![];
    let mut seen = vec![false; nodes.len()];
    while let Some((n, parent)) = open.pop() {
        // A broken file can name a node as its own child.
        let Some(node) = nodes.get(n).filter(|_| !std::mem::replace(&mut seen[n], true)) else { continue };
        let here = times(&parent, &local(node));
        if let Some(mesh) = index(&node["mesh"]) {
            out.extend(list(&doc["meshes"][mesh], "primitives").iter().map(|p| (p, here)));
        }
        open.extend(list(node, "children").iter().filter_map(index).map(|c| (c, here)));
    }
    out
}
/// The box around all of it, by what the file says about its vertices.
fn bounds(doc: &Value) -> Option<Block> {
    let mut points = vec![];
    for (primitive, m) in placed(doc) {
        let a = &doc["accessors"][primitive["attributes"]["POSITION"].as_u64()? as usize];
        let (low, high) = (floats::<3>(&a["min"])?, floats::<3>(&a["max"])?);
        points.extend((0..8).map(|i| moved(&m, std::array::from_fn(|k| if i >> k & 1 == 0 { low[k] } else { high[k] }))));
    }
    around(points).filter(|c| c.iter().flatten().all(|v| v.is_finite())).map(block)
}

/// The numbers of an accessor. None for compressed ones.
fn numbers<const N: usize>(doc: &Value, buffers: &[Option<Vec<u8>>], accessor: u64, size: usize) -> Option<Vec<[u8; N]>> {
    let int = |v: &Value| v.as_u64().unwrap_or(0) as usize;
    let a = doc["accessors"].get(accessor as usize)?;
    let view = doc["bufferViews"].get(a["bufferView"].as_u64()? as usize)?;
    if a.get("sparse").is_some() || view.get("extensions").is_some() {
        return None;
    }
    let data = buffers.get(int(&view["buffer"]))?.as_ref()?;
    let start = int(&view["byteOffset"]).checked_add(int(&a["byteOffset"]))?;
    let step = view["byteStride"].as_u64().map_or(size, |s| s as usize);
    let count = int(&a["count"]);
    // A broken file can ask for more than it has.
    (count <= data.len()).then_some(())?;
    (0..count)
        .map(|i| {
            let from = start.checked_add(i.checked_mul(step)?)?;
            let bytes = data.get(from..from.checked_add(size)?)?;
            Some(std::array::from_fn(|k| bytes.get(k).copied().unwrap_or(0)))
        })
        .collect()
}
fn root(of: &mut [usize], mut i: usize) -> usize {
    while of[i] != i {
        of[i] = of[of[i]];
        i = of[i];
    }
    i
}
/// A box around each part that hangs together, such as the handle and the head of a hammer.
fn parts(doc: &Value, buffers: &[Option<Vec<u8>>]) -> Option<Vec<Corners>> {
    let mut welded: HashMap<[i32; 3], usize> = HashMap::new();
    let (mut points, mut of) = (vec![], vec![]);
    for (primitive, m) in placed(doc) {
        let accessor = primitive["attributes"]["POSITION"].as_u64()?;
        let a = &doc["accessors"][accessor as usize];
        if a["componentType"] != 5126 || primitive.get("extensions").is_some() || primitive["mode"].as_u64().is_some_and(|m| m != 4) {
            return None;
        }
        let vertices: Vec<usize> = numbers::<12>(doc, buffers, accessor, 12)?
            .into_iter()
            .map(|b| {
                let p = moved(&m, std::array::from_fn(|k| f32::from_le_bytes([b[k * 4], b[k * 4 + 1], b[k * 4 + 2], b[k * 4 + 3]])));
                // Vertices with different normals are in the same place.
                *welded.entry(p.map(|v| (v * 1e4).round() as i32)).or_insert_with(|| {
                    points.push(p);
                    of.push(of.len());
                    of.len() - 1
                })
            })
            .collect();
        let corners: Vec<usize> = match primitive["indices"].as_u64() {
            None => (0..vertices.len()).collect(),
            Some(i) => {
                let size = match doc["accessors"][i as usize]["componentType"].as_u64()? {
                    5121 => 1,
                    5123 => 2,
                    5125 => 4,
                    _ => return None,
                };
                numbers::<4>(doc, buffers, i, size)?.into_iter().map(|b| u32::from_le_bytes(b) as usize).collect()
            }
        };
        for triangle in corners.as_chunks::<3>().0 {
            let first = *vertices.get(triangle[0])?;
            for corner in &triangle[1..] {
                let (a, b) = (root(&mut of, first), root(&mut of, *vertices.get(*corner)?));
                of[a] = b;
            }
        }
    }
    let mut found: HashMap<usize, Vec<[f32; 3]>> = HashMap::new();
    for (i, p) in points.iter().enumerate() {
        found.entry(root(&mut of, i)).or_default().push(*p);
    }
    let mut out: Vec<_> = found.into_values().filter_map(around).collect();
    out.sort_by(|a, b| a.as_flattened().partial_cmp(b.as_flattened()).unwrap_or(std::cmp::Ordering::Equal));
    Some(out)
}

/// The boxes that stand for a prop, the longest first. `resolve` reads files that a glTF refers to.
pub fn blocks(bytes: &[u8], resolve: &dyn Fn(&str) -> Option<Vec<u8>>) -> Option<Vec<Block>> {
    let doc = document(bytes)?;
    let whole = bounds(&doc)?;
    // The chunk after the JSON has 8 bytes of its own first.
    let inside = head(bytes).and_then(|end| bytes.get(end + 8..)).map(<[u8]>::to_vec);
    let buffer = |b: &Value| match b["uri"].as_str() {
        Some(uri) if uri.starts_with("data:") => decode_data(uri),
        Some(uri) => resolve(&crate::decode_uri(uri)),
        None => inside.clone(),
    };
    let buffers: Vec<_> = list(&doc, "buffers").iter().map(buffer).collect();
    let mut all = parts(&doc, &buffers).unwrap_or_default();
    // Decorations inside another part do not change what a hand feels.
    let size = |c: &Corners| (0..3).map(|i| f64::from(c[1][i] - c[0][i])).product::<f64>();
    all.sort_by(|a, b| size(b).total_cmp(&size(a)));
    let mut kept: Vec<Corners> = vec![];
    for c in all {
        if !kept.iter().any(|k| (0..3).all(|i| k[0][i] - 1e-3 <= c[0][i] && c[1][i] <= k[1][i] + 1e-3)) {
            kept.push(c);
        }
        // More parts can only add boxes, and a model can have thousands.
        if kept.len() > PARTS {
            break;
        }
    }
    let mut out: Vec<_> = if kept.is_empty() || kept.len() > PARTS { vec![whole] } else { kept.into_iter().map(block).collect() };
    // A flat part, such as a sheet of paper, still needs a thickness.
    out.iter_mut().for_each(|b| b.half = b.half.map(|h| h.max(1e-3)));
    let long = |b: &Block| b.half.into_iter().fold(0., f32::max);
    out.sort_by(|a, b| long(b).total_cmp(&long(a)));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A glTF of boxes, each with its middle and half size. Every corner is there three times, as with hard edges.
    fn boxes(all: &[Block]) -> Vec<u8> {
        let (mut data, mut indices) = (vec![], vec![]);
        let mut corners = vec![];
        for (n, b) in all.iter().enumerate() {
            for _ in 0..3 {
                for i in 0..8 {
                    let p: [f32; 3] = std::array::from_fn(|k| b.at[k] + if i >> k & 1 == 0 { -b.half[k] } else { b.half[k] });
                    corners.push(p);
                    data.extend(p.iter().flat_map(|v| v.to_le_bytes()));
                }
            }
            // Each face uses its own copy of the corners.
            for (copy, face) in
                [[0, 1, 3], [0, 3, 2], [4, 5, 7], [4, 7, 6], [0, 1, 5], [0, 5, 4], [2, 3, 7], [2, 7, 6], [0, 2, 6], [0, 6, 4], [1, 3, 7], [1, 7, 5]]
                    .iter()
                    .enumerate()
            {
                indices.extend(face.iter().flat_map(|i| ((n * 24 + copy % 3 * 8 + i) as u16).to_le_bytes()));
            }
        }
        let [low, high] = around(corners.iter().copied()).unwrap();
        let (positions, count) = (data.len(), indices.len() / 2);
        data.extend(indices);
        let doc = json!({
            "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [0]}], "nodes": [{"children": [1]}, {"mesh": 0}],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
            "accessors": [
                {"bufferView": 0, "componentType": 5126, "count": corners.len(), "type": "VEC3", "min": low, "max": high},
                {"bufferView": 1, "componentType": 5123, "count": count, "type": "SCALAR"},
            ],
            "bufferViews": [{"buffer": 0, "byteLength": positions}, {"buffer": 0, "byteOffset": positions, "byteLength": count * 2}],
            "buffers": [{"byteLength": data.len()}],
        });
        glb(&doc, &data)
    }
    fn glb(doc: &Value, data: &[u8]) -> Vec<u8> {
        let mut json = doc.to_string().into_bytes();
        json.resize(json.len().next_multiple_of(4), b' ');
        let mut out = b"glTF".to_vec();
        for n in [2, 28 + json.len() + data.len(), json.len()] {
            out.extend((n as u32).to_le_bytes());
        }
        out.extend(b"JSON");
        out.extend(json);
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(b"BIN\0");
        out.extend(data);
        out
    }
    fn near(a: &[Block], b: &[Block]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.at.iter().chain(&a.half).zip(b.at.iter().chain(&b.half)).all(|(x, y)| (x - y).abs() < 1e-5))
    }
    const HANDLE: Block = Block { at: [0., 0., 0.16], half: [0.015, 0.015, 0.18] };
    const HEAD: Block = Block { at: [0., 0., 0.365], half: [0.0225, 0.0225, 0.02] };

    #[test]
    fn a_handle_and_its_head_are_two_boxes_with_the_longer_one_first() {
        let label = Block { at: [0., 0.01, 0.1], half: [0.005, 0.005, 0.02] };
        let found = blocks(&boxes(&[HEAD, label, HANDLE]), &|_| None).unwrap();
        assert!(near(&found, &[HANDLE, HEAD]), "{found:?}");
        // The parts do not depend on the order of the file.
        assert_eq!(found, blocks(&boxes(&[HANDLE, HEAD]), &|_| None).unwrap());
    }
    #[test]
    fn a_prop_that_cannot_be_read_in_parts_is_one_box() {
        let whole = Block { at: [0., 0., 0.1825], half: [0.0225, 0.0225, 0.2025] };
        let mut file = boxes(&[HANDLE, HEAD]);
        let end = head(&file).unwrap();
        file.truncate(end + 8);
        assert!(near(&blocks(&file, &|_| None).unwrap(), &[whole]));
        let many: Vec<_> = (0..9).map(|i| Block { at: [i as f32 * 0.1, 0., 0.], half: [0.02; 3] }).collect();
        assert_eq!(blocks(&boxes(&many), &|_| None).unwrap().len(), 1);
        assert_eq!(blocks(b"glTF", &|_| None), None);
        assert_eq!(blocks(b"{}", &|_| None), None);
    }
    #[test]
    fn the_first_scene_is_measured_because_the_stage_shows_it() {
        let file = boxes(&[HANDLE]);
        let mut doc = document(&file).unwrap();
        doc["nodes"][1]["translation"] = json!([0, 0, 0]);
        doc["nodes"].as_array_mut().unwrap().push(json!({"mesh": 0, "scale": [3, 3, 3]}));
        doc["scenes"] = json!([{"nodes": [0]}, {"nodes": [2]}]);
        doc["scene"] = json!(1);
        assert!(near(&blocks(&glb(&doc, &file[head(&file).unwrap() + 8..]), &|_| None).unwrap(), &[HANDLE]));
    }
    #[test]
    fn nodes_move_and_scale_the_prop() {
        let file = boxes(&[HANDLE]);
        let mut doc = document(&file).unwrap();
        // A quarter turn around X brings Z to -Y.
        doc["nodes"][0] = json!({"children": [1, 0], "scale": [2, 2, 2], "translation": [1, 0, 0], "rotation": [std::f32::consts::FRAC_1_SQRT_2, 0, 0, std::f32::consts::FRAC_1_SQRT_2]});
        let found = blocks(&glb(&doc, &file[head(&file).unwrap() + 8..]), &|_| None).unwrap();
        assert!(near(&found, &[Block { at: [1., -0.32, 0.], half: [0.03, 0.36, 0.03] }]), "{found:?}");
    }
    #[test]
    fn files_are_told_apart_by_what_they_hold() {
        let kind_of = |doc: Value| kind(&doc);
        let actor =
            json!({"il_teatrino": {"schema": 1, "kind": "canonical_humanoid", "skeleton": tag::CANONICAL_SKELETON_V1, "avatar": "Ana", "family": "adult"}});
        assert_eq!(
            kind_of(json!({"scenes": [{"extras": actor}], "meshes": [{}], "skins": [{}], "animations": [{}]})),
            Kind::Actor { avatar: "Ana".into(), family: "adult".into(), clips: true }
        );
        assert_eq!(kind_of(json!({"nodes": [{}], "animations": [{}]})), Kind::Clip);
        assert_eq!(kind_of(json!({"scenes": [{"extras": {"il_teatrino": {"schema": 1, "kind": "prop", "socket": "hand_r"}}}], "meshes": [{}]})), Kind::Prop);
        let garment = json!({"il_teatrino": {"schema": 1, "kind": "garment", "skeleton": "s", "slot": "top"}});
        assert_eq!(kind_of(json!({"scenes": [{"extras": garment}], "meshes": [{}]})), Kind::Other);
        assert_eq!(kind(&document(&boxes(&[HANDLE])).unwrap()), Kind::Prop);
        assert_eq!(kind(&document(&boxes(&[Block { at: [0.; 3], half: [4., 3., 4.] }])).unwrap()), Kind::Other);
        let mut skinned = document(&boxes(&[HANDLE])).unwrap();
        skinned["skins"] = json!([{}]);
        assert_eq!(kind(&skinned), Kind::Other);
    }
    #[test]
    fn the_head_of_a_file_is_enough_to_know_its_kind() {
        let file = boxes(&[HANDLE]);
        let end = head(&file[..20]).unwrap();
        assert_eq!(document(&file[..end]), document(&file));
        assert_eq!(head(b"{\"asset\":{\"version\":\"2.0\"}}"), None);
    }
}
