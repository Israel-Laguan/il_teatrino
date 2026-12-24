//! Compare what the tag claims with what the file contains.
use crate::channels::{EXPRESSIONS, GAZE, VISEMES};
use crate::inventory::{Inventory, index, list, morph_names};
use crate::report::{Claim, Problem};
use crate::rig::RigProfile;
use il_teatrino_core::CanonicalBone;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// The file proves it.
    Verified,
    /// The tag says so and the file does not prove it.
    Claimed,
    Missing,
    /// The file has something Il Teatrino cannot use as it is.
    Unsupported,
    Unknown,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::Verified => "verified",
            Self::Claimed => "claimed",
            Self::Missing => "missing",
            Self::Unsupported => "unsupported",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Capability {
    pub status: Status,
    pub evidence: String,
    pub missing: Vec<String>,
    pub fix: String,
}

fn capability(status: Status, evidence: impl Into<String>, missing: Vec<String>, fix: &str) -> Capability {
    Capability { status, evidence: evidence.into(), missing, fix: fix.into() }
}

/// Reachable nodes by name. Poses address joints by name, so a repeated name is ambiguous.
struct Names<'a> {
    nodes: &'a [Value],
    by_name: HashMap<&'a str, Vec<usize>>,
    parents: HashMap<usize, usize>,
}

impl<'a> Names<'a> {
    fn new(doc: &'a Value, reachable: &[usize]) -> Self {
        let nodes = list(doc, "nodes");
        let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();
        let mut parents = HashMap::new();
        for &i in reachable {
            if let Some(name) = nodes[i]["name"].as_str() {
                by_name.entry(name).or_default().push(i);
            }
            parents.extend(list(&nodes[i], "children").iter().filter_map(index).map(|child| (child, i)));
        }
        Self { nodes, by_name, parents }
    }

    fn has(&self, name: &str) -> bool {
        self.by_name.contains_key(name)
    }

    fn descends(&self, mut node: usize, ancestor: usize) -> bool {
        // Bounded, because a broken file can hold a cycle.
        for _ in 0..self.nodes.len() {
            match self.parents.get(&node) {
                Some(&p) if p == ancestor => return true,
                Some(&p) => node = p,
                None => return false,
            }
        }
        false
    }

    fn unrotated(&self, i: usize) -> bool {
        let close = |v: &Value, expected: &[f64]| {
            v.as_array().is_none_or(|a| a.len() == expected.len() && a.iter().zip(expected).all(|(a, b)| a.as_f64().is_some_and(|a| (a - b).abs() < 1e-3)))
        };
        let node = &self.nodes[i];
        let m: Vec<_> = list(node, "matrix").iter().filter_map(Value::as_f64).collect();
        let matrix = m.len() != 16 || (0..3).all(|c| (0..3).all(|r| (m[c * 4 + r] - f64::from(u8::from(c == r))).abs() < 1e-3));
        [1., -1.].iter().any(|w| close(&node["rotation"], &[0., 0., 0., *w])) && close(&node["scale"], &[1.; 3]) && matrix
    }
}

fn posing(names: &Names, doc: &Value, reachable: &[usize], claimed: bool, problems: &mut Vec<Problem>) -> Capability {
    let (nodes, all) = (list(doc, "nodes"), list(doc, "skins"));
    // A skin that no mesh of the scene uses moves nothing.
    let used: BTreeSet<_> = reachable.iter().map(|&i| &nodes[i]).filter(|n| !n["mesh"].is_null()).filter_map(|n| index(&n["skin"])).collect();
    let skins: Vec<_> = used.into_iter().filter_map(|i| Some((i, all.get(i)?))).collect();
    let controls: BTreeMap<_, _> = CanonicalBone::CORE_BONES.iter().filter_map(|b| Some((*b, names.by_name.get(b.crosswalk_name())?))).collect();
    let missing: Vec<_> = CanonicalBone::CORE_BONES.iter().filter(|b| !controls.contains_key(b)).map(|b| b.crosswalk_name().to_owned()).collect();
    let evidence = format!("{} of 17 controls, {} skins", controls.len(), skins.len());
    if skins.is_empty() {
        if claimed {
            problems.push(Problem::new("unrigged", "The tag declares a humanoid but no mesh in the scene has a skin", "Export the model with its armature."));
        }
        return capability(Status::Missing, "no mesh in the scene has a skin", missing, "Rig the model before using it as an actor.");
    }
    if !claimed {
        let fix = if missing.is_empty() { "Add the extras.il_teatrino v1 tag." } else { "Run canonicalize to add the controls and the tag." };
        return capability(Status::Unsupported, evidence, missing, fix);
    }

    let mut faults = Vec::new();
    for (bone, nodes) in &controls {
        let name = bone.crosswalk_name();
        let [node] = nodes.as_slice() else {
            faults.push(format!("{name} is used by {} nodes", nodes.len()));
            continue;
        };
        if let Some(parent) = bone.parent()
            && let Some([p]) = controls.get(&parent).map(|n| n.as_slice())
            && !names.descends(*node, *p)
        {
            faults.push(format!("{name} is not below {}", parent.crosswalk_name()));
        }
        if !names.unrotated(*node) {
            faults.push(format!("{name} has a rotated or scaled rest pose"));
        }
    }
    let pelvis = controls.get(&CanonicalBone::Pelvis).and_then(|n| n.first());
    for (i, skin) in &skins {
        let moved = pelvis.is_none_or(|&p| list(skin, "joints").iter().filter_map(index).any(|j| j == p || names.descends(j, p)));
        if !moved {
            faults.push(format!("skin {i} does not follow the controls"));
        }
    }
    // A control that carries no skin joint would turn without moving the body.
    let mut moving = BTreeSet::new();
    for joint in skins.iter().flat_map(|(_, s)| list(s, "joints")).filter_map(index) {
        let mut next = Some(joint);
        while let Some(node) = next.filter(|n| moving.insert(*n)) {
            next = names.parents.get(&node).copied();
        }
    }
    let idle: Vec<_> = controls.iter().filter(|(_, nodes)| !nodes.iter().any(|n| moving.contains(n))).collect();
    if !idle.is_empty() {
        faults.push(format!("no skin follows {}", idle.iter().map(|(b, _)| b.crosswalk_name()).collect::<Vec<_>>().join(", ")));
    }
    if !missing.is_empty() {
        faults.push(format!("missing controls: {}", missing.join(", ")));
    }
    if faults.is_empty() {
        return capability(Status::Verified, evidence, missing, "");
    }
    let fix = "Run canonicalize on the source model.";
    problems.extend(faults.into_iter().map(|fault| Problem::new("invalid_controls", fault, fix)));
    capability(Status::Claimed, evidence, missing, fix)
}

fn fingers(names: &Names, rig: &RigProfile) -> Capability {
    let bound = |chain: &[String; 3]| chain.iter().all(|n| names.has(n));
    let count = rig.fingers.values().filter(|c| bound(c)).count();
    let missing = ["L", "R"].iter().flat_map(|side| crate::rig::DIGITS.map(|d| format!("{d}.{side}"))).filter(|k| !rig.fingers.get(k).is_some_and(bound));
    let status = match (count, rig.fingers.len()) {
        (0, 0) => Status::Missing,
        (n, all) if n < all => Status::Claimed,
        _ => Status::Verified,
    };
    capability(status, format!("{count} of 10 finger chains"), missing.collect(), "List three joints per finger under rig.fingers, or run canonicalize.")
}

/// Counts the channels a model can play out of those Il Teatrino uses. Only expressions fill in the side of a name.
fn morphs(channels: &BTreeSet<&str>, wanted: &[&str], sides: &[&str], fix: &str) -> Capability {
    let has = |k: &str| sides.iter().any(|side| channels.contains(format!("{k}{side}").as_str()));
    let missing: Vec<_> = wanted.iter().filter(|k| !has(k)).map(|k| (*k).to_owned()).collect();
    let found = wanted.len() - missing.len();
    let status = match found {
        0 => Status::Missing,
        n if n < wanted.len() => Status::Claimed,
        _ => Status::Verified,
    };
    capability(status, format!("{found} of {} channels", wanted.len()), missing, fix)
}

pub(crate) fn evaluate(
    doc: &Value,
    reachable: &[usize],
    claim: &Claim,
    inventory: &Inventory,
    problems: &mut Vec<Problem>,
) -> BTreeMap<&'static str, Capability> {
    let names = Names::new(doc, reachable);
    let claimed = claim.kind.as_deref() == Some("canonical_humanoid");
    let tag = claim.tag.as_ref().unwrap_or(&Value::Null);
    let rig = RigProfile::from_tag(tag);
    if tag.get("rig").is_some() && rig.is_none() {
        problems.push(Problem::new(
            "invalid_rig",
            "The rig bindings are malformed, so all of them are ignored",
            "Compare the rig object with the v1 contract.",
        ));
    }
    let rig = rig.unwrap_or_default();
    let conflicts = rig.conflicts();
    if !conflicts.is_empty() {
        let names = conflicts.into_iter().collect::<Vec<_>>().join(", ");
        let message = format!("The rig bindings use {names} for more than one part, and only one of them applies");
        problems.push(Problem::new("invalid_rig", message, "List each joint for one part. The hand controls are always hands."));
    }

    let alias = "Name the morph targets after the channels, or map them in rig.aliases.";
    let (nodes, meshes) = (list(doc, "nodes"), list(doc, "meshes"));
    // Meshes outside the scene stay in the inventory, but nothing can play them.
    let morph_targets: BTreeSet<_> = reachable.iter().filter_map(|&i| meshes.get(index(&nodes[i]["mesh"])?)).flat_map(morph_names).collect();
    let channels: BTreeSet<_> = morph_targets.iter().map(|n| rig.channel(n)).collect();
    let bases: BTreeSet<_> = EXPRESSIONS.iter().flat_map(|(_, spec)| spec.split_whitespace()).filter_map(|pair| Some(pair.split_once('=')?.0)).collect();
    // A sided name such as BrowDownLeft is covered by its base.
    let wanted: Vec<_> =
        bases.iter().copied().filter(|b| !["Left", "Right"].iter().any(|s| b.strip_suffix(s).is_some_and(|base| bases.contains(base)))).collect();

    let mut gaze = morphs(&channels, &GAZE, &[""], "Add the eye morph targets and list both eye joints in rig.eyes.");
    let eyes = rig.eyes.iter().flatten().filter(|n| names.has(n)).count();
    gaze.evidence += &format!(", {eyes} of 2 eye joints");
    if eyes < 2 {
        gaze.missing.push("eye joints".into());
        if gaze.status == Status::Verified {
            gaze.status = Status::Claimed;
        }
    }

    let animated = !inventory.animations.is_empty();
    let clips: Vec<_> = inventory.animations.iter().enumerate().map(|(i, a)| a.name.clone().unwrap_or_else(|| format!("Animation{i}"))).collect();
    let animation_fix = "Add a clip. Bevy creates an animation player only for models that contain one.";
    let animation = if animated {
        capability(Status::Verified, format!("{} clips: {}", clips.len(), clips.join(", ")), vec![], "")
    } else {
        capability(Status::Missing, "no clips", vec![], animation_fix)
    };

    let mut lost = Vec::new();
    let declared = tag["sockets"].as_object().cloned().unwrap_or_default();
    for (socket, spec) in &declared {
        // The editor attaches these to a fixed control, whatever the tag says.
        let fixed = [("hand_r", "hand.R"), ("hand_l", "hand.L"), ("head_top", "head")].into_iter().find(|(name, _)| name == socket).map(|(_, joint)| joint);
        let joint = spec["joint"].as_str().or(fixed).unwrap_or("head");
        if !names.has(joint) {
            lost.push(format!("{socket} ({joint})"));
        } else if let Some(fixed) = fixed.filter(|f| *f != joint) {
            lost.push(format!("{socket} (attached to {fixed}, not {joint})"));
        }
    }
    let list = declared.keys().cloned().collect::<Vec<_>>().join(", ");
    let sockets = match (declared.is_empty(), lost.is_empty()) {
        (true, _) => capability(Status::Missing, "none declared", vec![], "Declare hand_r or head_top under sockets to attach props and hair."),
        (_, true) => capability(Status::Verified, list, vec![], ""),
        _ => capability(Status::Claimed, list, lost, "Name the control of each socket: hand.R, hand.L or head."),
    };
    let slots = tag["slots"].as_array().map(|s| s.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", ")).unwrap_or_default();
    let garments = if slots.is_empty() {
        capability(Status::Missing, "no slots declared", vec![], "Only bodies that share the garments' bind matrices can declare slots.")
    } else {
        capability(Status::Claimed, slots, vec![], "Load each garment in the editor to check its bind matrices.")
    };

    BTreeMap::from([
        ("posing", posing(&names, doc, reachable, claimed, problems)),
        ("fingers", fingers(&names, &rig)),
        ("face", morphs(&channels, &wanted, &["", "Left", "Right"], alias)),
        ("visemes", morphs(&channels, &VISEMES, &[""], alias)),
        ("gaze", gaze),
        ("sockets", sockets),
        ("garments", garments),
        ("animation", animation),
    ])
}
