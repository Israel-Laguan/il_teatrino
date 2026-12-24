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
            let lod = u8::try_from(lod).ok()?;
            let skeleton = skeleton.to_string();
            let slots =
                obj.get("slots").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default();
            let sockets = obj.get("sockets").and_then(|v| v.as_object()).map(|m| m.keys().cloned().collect()).unwrap_or_default();
            let hip_height_m = obj.get("hip_height_m").and_then(|v| v.as_f64()).unwrap_or(0.92) as f32;
            let head_size_m = obj.get("head_size_m").and_then(|v| v.as_f64()).unwrap_or(0.22) as f32;
            let prop_scale = obj.get("prop_scale").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
            let hand_r_offset = obj
                .get("sockets")
                .and_then(|s| s.get("hand_r"))
                .and_then(|h| h.get("offset_m"))
                .and_then(|v| v.as_array())
                .filter(|a| a.len() == 3)
                .map(|a| [a[0].as_f64().unwrap_or(0.0) as f32, a[1].as_f64().unwrap_or(0.0) as f32, a[2].as_f64().unwrap_or(0.04) as f32])
                .unwrap_or([0.0, 0.0, 0.04]);
            let head_scale = obj
                .get("head_scale")
                .and_then(|v| v.as_array())
                .filter(|a| a.len() == 3)
                .map(|a| [a[0].as_f64().unwrap_or(1.0) as f32, a[1].as_f64().unwrap_or(1.0) as f32, a[2].as_f64().unwrap_or(1.0) as f32])
                .unwrap_or([1.0, 1.0, 1.0]);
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
            let vec3 = |k: &str| -> [f32; 3] {
                obj.get(k)
                    .and_then(|v| v.as_array())
                    .filter(|a| a.len() == 3)
                    .map(|a| [a[0].as_f64().unwrap_or(0.0) as f32, a[1].as_f64().unwrap_or(0.0) as f32, a[2].as_f64().unwrap_or(0.0) as f32])
                    .unwrap_or([0.0; 3])
            };
            Some(IlTeatrinoTag::Prop { socket, offset_m: vec3("offset_m"), rot_deg: vec3("rot_deg") })
        }
        _ => None,
    }
}
