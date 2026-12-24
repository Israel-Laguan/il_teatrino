//! Turn a skinned humanoid into an Il Teatrino actor.
pub mod controls;
pub mod detect;
pub mod face;
pub mod motion;
pub mod normalize;
pub mod rocketbox;

use crate::Result;
use crate::document::{Model, index};
use crate::files::Export;
use crate::scene::Tree;
use detect::Rig;
use il_teatrino_core::CanonicalBone as Bone;
use il_teatrino_model::ModelReport;
use il_teatrino_model::tag::actor_tag;
use normalize::Space;
use serde_json::{Value, json};
use std::fmt;

/// What was found and changed, for the person running the command.
pub struct Summary {
    pub convention: &'static str,
    pub joints: Vec<(&'static str, String)>,
    pub space: Space,
    pub decoded: Vec<&'static str>,
    pub fingers: usize,
    pub finger_controls: usize,
    pub aliases: usize,
    /// Each clip with its largest joint error in metres.
    pub clips: Vec<(String, f64)>,
}

fn claimed(doc: &Value) -> Option<String> {
    let raw = |v: &Value| v["extras"].get("il_teatrino").map(|_| v["extras"].to_string());
    let nodes: Vec<_> = crate::document::list(doc, "nodes").iter().filter_map(raw).collect();
    let scene = raw(&doc["scenes"][0]);
    actor_tag(scene.as_deref(), nodes.iter().map(String::as_str)).and_then(|(_, _, tag)| tag["kind"].as_str().map(str::to_owned))
}

/// Returns the finished export called `name`. Nothing is written, and a result that is not a valid actor is an error.
pub fn convert(mut model: Model, name: &str, overrides: &[(Bone, String)]) -> Result<(Export, Summary, ModelReport)> {
    let summary = canonicalize(&mut model, overrides)?;
    let (export, report) = model.export(name)?;
    if !report.passed {
        let problems: Vec<_> = report.problems.iter().map(|p| p.message.as_str()).collect();
        return Err(format!("the result would not be a valid actor: {}", problems.join("; ")));
    }
    Ok((export, summary, report))
}

/// The editor always loads the first scene, so put the one that the file selects there.
pub fn select_scene(model: &mut Model) -> Result<()> {
    let scene = model.doc.get("scene").map_or(Some(0), index).ok_or("the file selects its scene with something that is not a number")?;
    if scene > 0 {
        let scenes = model.doc["scenes"].as_array_mut().filter(|s| scene < s.len()).ok_or("the file selects a missing scene")?;
        scenes.swap(0, scene);
        model.doc["scene"] = json!(0);
    }
    Ok(())
}

pub fn canonicalize(model: &mut Model, overrides: &[(Bone, String)]) -> Result<Summary> {
    select_scene(model)?;
    if let Some(kind) = claimed(&model.doc) {
        return Err(format!("the model is already tagged as {kind}. Canonicalize the source model instead"));
    }
    let tree = Tree::new(&model.doc)?;
    let rig = detect::detect(&model.doc, &tree, overrides)?;
    let rest = tree.rest(&model.doc);
    let space = normalize::measure(&rest, &rig)?;
    let joints = Bone::CORE_BONES.map(|b| (b.crosswalk_name(), detect::label(&model.doc, &tree, rig.bones[&b]))).to_vec();

    let source = model.clone();
    let (frames, worlds) = normalize::bake(model, &tree, &rest, &rig, &space)?;
    let controls = controls::add(model, &tree, &worlds, &rig)?;
    let clips = motion::rebake(model, &source, &tree, &space, &frames, &controls)?;
    motion::add_bind_clip(model, controls.root);
    let aliases = tag(model, &tree, &rig, &worlds, &controls)?;
    model.prune();
    let finger_controls = controls.drivers.len() - Bone::CORE_BONES.len();
    let (convention, decoded, fingers) = (rig.convention, model.decoded.clone(), controls.fingers.len());
    Ok(Summary { convention, joints, space, decoded, fingers, finger_controls, aliases, clips })
}

fn tag(model: &mut Model, tree: &Tree, rig: &Rig, worlds: &[glam::DMat4], controls: &controls::Controls) -> Result<usize> {
    let name = |b: Bone| rig.bones.get(&b).and_then(|i| model.doc["nodes"][*i]["name"].as_str());
    let (floor, top) = normalize::extent(model, tree);
    let height = |b: Bone| worlds[rig.bones[&b]].w_axis.y;
    let native = name(Bone::Pelvis) == Some("Bip01 Pelvis");
    let mut bindings = if native { rocketbox::profile(&model.doc, "")? } else { json!({}) };
    bindings["height_m"] = json!(round(top - floor));
    let mut aliases = json!(face::aliases(&model.doc));
    if let (Some(all), Some(own)) = (aliases.as_object_mut(), bindings["aliases"].as_object()) {
        all.extend(own.clone());
    }
    bindings["aliases"] = aliases;
    bindings["fingers"] = json!(controls.fingers);
    if !native && let (Some(l), Some(r)) = (name(Bone::LeftEye), name(Bone::RightEye)) {
        bindings["eyes"] = json!([l, r]);
    }
    let aliases = bindings["aliases"].as_object().map_or(0, |a| a.len());
    let head = (top - height(Bone::Head)).clamp(0.1, 0.4);
    let socket = |joint: &str, offset: [f64; 3], mode: &str| json!({"joint": joint, "offset_m": offset, "rot_deg": [0., 0., 0.], "offset_mode": mode});
    let tag = json!({
        "schema": 1,
        "kind": "canonical_humanoid",
        "skeleton": "il_teatrino_humanoid_v1",
        "archetype": if native { "rocketbox" } else { "custom" },
        "rest_pose": "t_pose",
        "units": "meters",
        "facing": "+Z",
        "hip_height_m": round(height(Bone::Pelvis) - floor),
        "head_size_m": round(head),
        "bone_naming": "crosswalk",
        "slots": [],
        // The palm offsets of the mannequins.
        "sockets": {
            "hand_r": socket("hand.R", [-0.045, 0., 0.036], "boneLength"),
            "hand_l": socket("hand.L", [0.045, 0., 0.036], "boneLength"),
            "head_top": socket("head", [0., round(head), 0.], "headSize"),
        },
        "rig": bindings,
    });
    if !model.doc["scenes"][0]["extras"].is_object() {
        model.doc["scenes"][0]["extras"] = json!({});
    }
    model.doc["scenes"][0]["extras"]["il_teatrino"] = tag;
    Ok(aliases)
}

fn round(v: f64) -> f64 {
    (v * 1e4).round() / 1e4
}

impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "  rig: {}", self.convention)?;
        for (control, node) in &self.joints {
            writeln!(f, "    {control:<12} {node}")?;
        }
        writeln!(f, "  source space: {} up, facing {}, {} m per unit", self.space.up, self.space.facing, self.space.scale)?;
        if !self.decoded.is_empty() {
            writeln!(f, "  unpacked: {}", self.decoded.join(", "))?;
        }
        writeln!(f, "  fingers: {} of 10, {} aligned joints added", self.fingers, self.finger_controls)?;
        writeln!(f, "  face: {} morph targets mapped", self.aliases)?;
        for (clip, error) in &self.clips {
            writeln!(f, "  clip {clip}: within {:.3} mm", error * 1000.)?;
        }
        Ok(())
    }
}
