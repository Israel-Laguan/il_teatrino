//! One report for the command line, the panel and MCP.
use crate::capabilities::{self, Capability, Status};
use crate::face::FaceProfile;
use crate::inventory::{self, Inventory, index, list};
use crate::tag::{self, CANONICAL_SKELETON_V1};
use gltf::binary::Glb;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;

/// Extensions that change how a file is read and that Bevy 0.20 does not support, with the way around each.
pub const UNSUPPORTED: [(&str, &str); 7] = [
    ("EXT_meshopt_compression", "Run canonicalize or optimize, which unpack it."),
    ("KHR_mesh_quantization", "Run canonicalize or optimize, which unpack it."),
    ("EXT_texture_webp", "Run canonicalize or optimize, which convert the images to PNG."),
    ("KHR_draco_mesh_compression", "Export the model without Draco compression."),
    ("KHR_texture_basisu", "Export the textures as PNG or JPEG."),
    ("EXT_mesh_gpu_instancing", "Export the model without instancing."),
    ("KHR_animation_pointer", "Export the animation as ordinary node or morph tracks."),
];

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ModelReport {
    pub schema: u32,
    /// True for a canonical humanoid without problems.
    pub passed: bool,
    pub claim: Claim,
    pub inventory: Inventory,
    pub capabilities: BTreeMap<&'static str, Capability>,
    /// Which morph plays which channel, and what each expression lacks.
    pub face: FaceProfile,
    pub problems: Vec<Problem>,
    /// Facts that only a loaded scene can prove.
    pub needs_scene: Vec<&'static str>,
}

/// What the metadata says, before anything is checked.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Claim {
    /// `canonical_humanoid`, `billboard`, `garment`, `prop` or none.
    pub kind: Option<String>,
    /// `scene_extras` or `node_extras`.
    pub source: Option<&'static str>,
    pub tag: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Problem {
    pub code: &'static str,
    pub message: String,
    pub fix: String,
}

impl Problem {
    pub(crate) fn new(code: &'static str, message: impl Into<String>, fix: impl Into<String>) -> Self {
        Self { code, message: message.into(), fix: fix.into() }
    }
}

/// Nodes of scene 0, parents first.
fn reachable(doc: &Value) -> Vec<usize> {
    let nodes = list(doc, "nodes");
    let mut seen = vec![false; nodes.len()];
    let mut stack: Vec<_> = list(&doc["scenes"][0], "nodes").iter().rev().filter_map(index).collect();
    let mut out = Vec::new();
    while let Some(i) = stack.pop() {
        if seen.get(i) != Some(&false) {
            continue;
        }
        seen[i] = true;
        out.push(i);
        stack.extend(list(&nodes[i], "children").iter().rev().filter_map(index));
    }
    out
}

fn why_rejected(raw: &str) -> String {
    let Some(value) = tag::tag_value(raw) else { return "extras.il_teatrino is not a JSON object".into() };
    if value["schema"] != 1 {
        return format!("schema {} is not supported, expected 1", value["schema"]);
    }
    match value["kind"].as_str() {
        Some("canonical_humanoid" | "billboard") if value["skeleton"] != CANONICAL_SKELETON_V1 => {
            format!("skeleton {} is not supported, expected {CANONICAL_SKELETON_V1:?}", value["skeleton"])
        }
        Some("canonical_humanoid") => "a humanoid needs lod 0 or 1".into(),
        Some("billboard") => "a billboard needs lod 2".into(),
        Some("garment" | "prop") => "a required field is missing".into(),
        _ => format!("kind {} is not supported", value["kind"]),
    }
}

fn claim(doc: &Value, reachable: &[usize], problems: &mut Vec<Problem>) -> Claim {
    let nodes = list(doc, "nodes");
    let raw = |v: &Value| v["extras"].get("il_teatrino").map(|_| v["extras"].to_string());
    let scene = raw(&doc["scenes"][0]);
    let on_nodes: Vec<_> = reachable.iter().filter_map(|&i| raw(&nodes[i])).collect();
    let tags = || on_nodes.iter().map(String::as_str);
    for (raw, place) in scene.as_deref().map(|raw| (raw, "scene")).into_iter().chain(tags().map(|raw| (raw, "node"))) {
        if tag::parse_extras_json(raw).is_none() {
            let message = format!("The {place} tag is ignored: {}", why_rejected(raw));
            problems.push(Problem::new("invalid_tag", message, "See the extras.il_teatrino v1 contract."));
        }
    }
    if let Some((_, source, tag)) = tag::actor_tag(scene.as_deref(), tags()) {
        return Claim { kind: tag["kind"].as_str().map(str::to_owned), source: Some(source), tag: Some(tag) };
    }
    // Garments and props are valid files but never actors.
    let part = scene.as_deref().map(|raw| (raw, "scene_extras")).into_iter().chain(tags().map(|raw| (raw, "node_extras")));
    let part = part.filter(|(raw, _)| tag::parse_extras_json(raw).is_some()).find_map(|(raw, source)| Some((tag::tag_value(raw)?, source)));
    match part {
        Some((tag, source)) => Claim { kind: tag["kind"].as_str().map(str::to_owned), source: Some(source), tag: Some(tag) },
        None => Claim { kind: None, source: None, tag: None },
    }
}

/// Inspect scene 0 of a GLB or glTF file. `resolve` returns the bytes of a file named relative to the model.
pub fn inspect(bytes: &[u8], resolve: &dyn Fn(&str) -> Option<Vec<u8>>) -> Result<ModelReport, String> {
    let glb = bytes.starts_with(b"glTF").then(|| Glb::from_slice(bytes)).transpose().map_err(|e| format!("not a valid GLB: {e}"))?;
    let json = glb.as_ref().map_or(bytes, |g| &g.json);
    let doc: Value = serde_json::from_slice(json).map_err(|e| format!("not a glTF file: {e}"))?;
    if !doc["asset"]["version"].is_string() {
        return Err("not a glTF file: asset.version is missing".into());
    }
    if list(&doc, "scenes").is_empty() {
        return Err("the file has no scene".into());
    }

    let mut problems = Vec::new();
    let used = list(&doc, "extensionsUsed").iter().chain(list(&doc, "extensionsRequired"));
    let mut used: Vec<_> = used.filter_map(Value::as_str).collect();
    used.sort_unstable();
    used.dedup();
    let blocked: Vec<_> = UNSUPPORTED.iter().filter(|(name, _)| used.contains(name)).collect();
    for (name, fix) in &blocked {
        problems.push(Problem::new("unsupported_extension", format!("Bevy cannot load {name}"), *fix));
    }
    // The same crate, features and checks as Bevy's loader. The extensions above have better advice than its error.
    if blocked.is_empty() {
        let valid = serde_json::from_value::<gltf::json::Root>(doc.clone()).map_err(|e| e.to_string());
        if let Err(e) = valid.and_then(|root| gltf::Document::from_json(root).map(|_| ()).map_err(|e| e.to_string())) {
            problems.push(Problem::new("invalid_gltf", format!("The loader rejects this file: {e}"), "Export the model again or run a glTF validator."));
        }
    }

    let reachable = reachable(&doc);
    let claim = claim(&doc, &reachable, &mut problems);
    let inventory = inventory::collect(&doc, glb.as_ref().and_then(|g| g.bin.as_deref()), &reachable, resolve, &mut problems);
    let (capabilities, face) = capabilities::evaluate(&doc, &reachable, &claim, &inventory, &mut problems);
    let needs_scene = vec![
        "Joints, morph targets and animation player are bound to the actor",
        "Garments match the inverse bind matrices of the body",
        "Meshes, textures and poses look right",
    ];
    let passed = claim.kind.as_deref() == Some("canonical_humanoid") && problems.is_empty();
    Ok(ModelReport { schema: 1, passed, claim, inventory, capabilities, face, problems, needs_scene })
}

impl fmt::Display for ModelReport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let i = &self.inventory;
        match self.claim.kind.as_deref() {
            Some("canonical_humanoid") => writeln!(f, "canonical humanoid v1")?,
            Some(kind) => writeln!(f, "{kind}, not a selectable humanoid")?,
            None => writeln!(f, "no supported humanoid tag")?,
        }
        let joints = i.skins.iter().map(|s| s.joints.len()).max().unwrap_or(0);
        writeln!(f, "  {} triangles, {} vertices, {} meshes, {} materials", i.triangles, i.vertices, i.meshes.len(), i.materials.len())?;
        writeln!(f, "  {} skins, up to {joints} joints, {} morph targets", i.skins.len(), i.morph_targets.len())?;
        writeln!(f, "  {} images, {} animations", i.images.len(), i.animations.len())?;
        for (name, c) in &self.capabilities {
            writeln!(f, "  {name:<10} {:<11} {}", c.status.label(), c.evidence)?;
            if !c.missing.is_empty() {
                writeln!(f, "{:14}missing: {}", "", c.missing.join(", "))?;
            }
            if !c.fix.is_empty() && c.status != Status::Verified {
                writeln!(f, "{:14}fix: {}", "", c.fix)?;
            }
        }
        for p in &self.problems {
            writeln!(f, "  problem: {}. {}", p.message, p.fix)?;
        }
        Ok(())
    }
}
