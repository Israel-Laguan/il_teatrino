//! The `extras.il_teatrino` v1 contract and the order in which tags are considered.

pub const CANONICAL_SKELETON_V1: &str = "il_teatrino_humanoid_v1";

/// The first supported actor tag. Scene metadata takes precedence over a tag duplicated on the armature.
/// Returns the tag, where it was found and its JSON.
pub fn actor_tag<'a>(
    scenes: impl IntoIterator<Item = &'a str>,
    nodes: impl IntoIterator<Item = &'a str>,
) -> Option<(IlTeatrinoTag, &'static str, serde_json::Value)> {
    let scenes = scenes.into_iter().map(|raw| (raw, "scene_extras"));
    let nodes = nodes.into_iter().map(|raw| (raw, "node_extras"));
    scenes.chain(nodes).find_map(|(raw, source)| {
        let value = tag_value(raw)?;
        Some((supported_actor(&value)?, source, value))
    })
}

/// Selectable actor metadata. A scene billboard takes precedence over a rig on a child.
pub fn parse_actor_tag(extras: &str) -> Option<IlTeatrinoTag> {
    supported_actor(&tag_value(extras)?)
}

fn supported_actor(value: &serde_json::Value) -> Option<IlTeatrinoTag> {
    parse_tag(value).filter(|tag| matches!(tag, IlTeatrinoTag::CanonicalHumanoid { .. } | IlTeatrinoTag::Billboard { .. }))
}

/// True only for the supported humanoid contract, excluding garments and props.
pub fn is_canonical_humanoid(extras: &str) -> bool {
    matches!(parse_actor_tag(extras), Some(IlTeatrinoTag::CanonicalHumanoid { .. }))
}

#[derive(Debug, Clone, PartialEq)]
pub enum IlTeatrinoTag {
    CanonicalHumanoid {
        skeleton: String,
        archetype: String,
        quality: String,
        lod: u8,
        slots: Vec<String>,
        sockets: Vec<String>,
        hip_height_m: f32,
        head_size_m: f32,
        head_scale: [f32; 3],
        hand_r_offset: [f32; 3],
        prop_scale: f32,
    },
    Billboard {
        archetype: String,
        quality: String,
    },
    Garment {
        skeleton: String,
        slot: String,
        variant: String,
        hide_body_regions: Vec<String>,
    },
    Prop {
        socket: String,
        offset_m: [f32; 3],
        rot_deg: [f32; 3],
    },
}

/// Parses `extras` JSON from `GltfSceneExtras` or `GltfExtras`.
/// Accepts `extras.il_teatrino` as either a JSON object or a JSON-encoded string.
pub fn parse_extras_json(raw: &str) -> Option<IlTeatrinoTag> {
    parse_tag(&tag_value(raw)?)
}

pub fn tag_value(raw: &str) -> Option<serde_json::Value> {
    let mut root: serde_json::Value = serde_json::from_str(raw).ok()?;
    let entry = root.get_mut("il_teatrino")?.take();
    match entry {
        serde_json::Value::String(s) => serde_json::from_str(&s).ok(),
        obj => Some(obj),
    }
}

/// A number that is missing or does not fit falls back, so none can place an actor at infinity.
fn number(value: &serde_json::Value, default: f32) -> f32 {
    value.as_f64().map(|v| v as f32).filter(|v| v.is_finite()).unwrap_or(default)
}

fn vec3(value: &serde_json::Value, default: [f32; 3]) -> [f32; 3] {
    value.as_array().filter(|a| a.len() == 3).map_or(default, |a| std::array::from_fn(|i| number(&a[i], default[i])))
}

fn parse_tag(obj: &serde_json::Value) -> Option<IlTeatrinoTag> {
    if obj.get("schema").and_then(|v| v.as_u64()) != Some(1) {
        return None;
    }
    match obj.get("kind").and_then(|v| v.as_str())? {
        kind @ ("canonical_humanoid" | "billboard") => {
            let skeleton = obj.get("skeleton")?.as_str()?;
            if skeleton != CANONICAL_SKELETON_V1 {
                return None;
            }
            let archetype = obj.get("archetype").and_then(|v| v.as_str()).unwrap_or("adult").to_string();
            // The generator omits quality for its lowpoly package. Standalone
            // actors without package metadata should never request sibling files.
            let lod = obj.get("lod").and_then(|v| v.as_u64());
            let quality = obj.get("quality").and_then(|v| v.as_str()).unwrap_or(if lod.is_some() { "lowpoly" } else { "" }).to_owned();
            let lod = lod.unwrap_or(0);
            if kind == "billboard" {
                return (lod == 2).then_some(IlTeatrinoTag::Billboard { archetype, quality });
            }
            // The far level is a billboard.
            let lod = u8::try_from(lod).ok().filter(|&lod| lod < 2)?;
            let skeleton = skeleton.to_string();
            let slots =
                obj.get("slots").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let sockets = obj.get("sockets").and_then(|v| v.as_object()).map(|m| m.keys().cloned().collect()).unwrap_or_default();
            let hip_height_m = number(&obj["hip_height_m"], 0.92);
            let head_size_m = number(&obj["head_size_m"], 0.22);
            let prop_scale = number(&obj["prop_scale"], 1.);
            let hand_r_offset = vec3(&obj["sockets"]["hand_r"]["offset_m"], [0., 0., 0.04]);
            let head_scale = vec3(&obj["head_scale"], [1.; 3]);
            Some(IlTeatrinoTag::CanonicalHumanoid {
                skeleton,
                archetype,
                quality,
                lod,
                slots,
                sockets,
                hip_height_m,
                head_size_m,
                head_scale,
                hand_r_offset,
                prop_scale,
            })
        }
        "garment" => Some(IlTeatrinoTag::Garment {
            skeleton: obj.get("skeleton").and_then(|v| v.as_str())?.to_string(),
            slot: obj.get("slot").and_then(|v| v.as_str())?.to_string(),
            variant: obj.get("variant").and_then(|v| v.as_str()).unwrap_or("").to_string(),
            hide_body_regions: obj
                .get("hide_body_regions")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
                .unwrap_or_default(),
        }),
        "prop" => {
            let socket = obj.get("socket").and_then(|v| v.as_str())?.to_string();
            Some(IlTeatrinoTag::Prop { socket, offset_m: vec3(&obj["offset_m"], [0.; 3]), rot_deg: vec3(&obj["rot_deg"], [0.; 3]) })
        }
        _ => None,
    }
}
