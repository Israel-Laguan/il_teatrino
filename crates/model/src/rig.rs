//! Optional `rig` bindings authored in the model's tag. No asset pack is required.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct RigProfile {
    pub fingers: BTreeMap<String, [String; 3]>,
    pub eyes: Option<[String; 2]>,
    pub eye_bones: Vec<String>,
    pub mouth_bones: Vec<String>,
    pub aliases: BTreeMap<String, String>,
    pub exclusive_groups: Vec<Vec<String>>,
    full_prefixes: Vec<String>,
    pub in_place_clips: Vec<String>,
    pub height_m: Option<f32>,
    /// From the joint of the hand to the skin of the palm, on a model without finger joints. The older mannequins do not say it.
    pub palm_depth_m: Option<f32>,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Bone {
    Hand,
    Finger { left: bool, digit: usize, segment: usize },
    Eye,
    Mouth,
}

pub const DIGITS: [&str; 5] = ["thumb", "index", "middle", "ring", "little"];

impl RigProfile {
    pub fn from_tag(tag: &serde_json::Value) -> Option<Self> {
        let profile: Self = Self::deserialize(tag.get("rig")?).ok()?;
        let mut seen = std::collections::HashSet::new();
        for (key, names) in &profile.fingers {
            let (digit, side) = key.split_once('.')?;
            if !DIGITS.contains(&digit) || !matches!(side, "L" | "R") {
                return None;
            }
            // Pose overrides serialize joints as name=xyz separated by semicolons.
            for name in names {
                if name.is_empty() || name.trim() != name || name.contains([';', '=']) || !seen.insert(name) {
                    return None;
                }
            }
        }
        Some(profile)
    }

    /// Joints that are listed for more than one part. `bone` picks one part and hides the others, so the report warns about
    /// them. Existing models keep the rest of their bindings.
    pub fn conflicts(&self) -> BTreeSet<&str> {
        let fingers: BTreeSet<_> = self.fingers.values().flatten().map(String::as_str).collect();
        let eyes: BTreeSet<_> = self.eyes.iter().flatten().chain(&self.eye_bones).map(String::as_str).collect();
        let mouth: BTreeSet<_> = self.mouth_bones.iter().map(String::as_str).collect();
        let twin = self.eyes.iter().filter(|[left, right]| left == right).map(|[left, _]| left.as_str());
        // `bone` always takes these two for hands.
        let hands = ["hand.L", "hand.R"].into_iter().filter(|hand| [&fingers, &eyes, &mouth].iter().any(|part| part.contains(hand)));
        let shared = (&(&fingers & &eyes) | &(&fingers & &mouth)).into_iter().chain(&eyes & &mouth);
        shared.chain(twin).chain(hands).collect()
    }

    pub fn finger(&self, side: &str, digit: &str) -> Option<&[String; 3]> {
        let side = match side {
            "left" => "L",
            "right" => "R",
            _ => return None,
        };
        self.fingers.get(&format!("{digit}.{side}"))
    }

    pub fn bone(&self, name: &str) -> Option<Bone> {
        if matches!(name, "hand.L" | "hand.R") {
            return Some(Bone::Hand);
        }
        if self.eyes.iter().flatten().chain(&self.eye_bones).any(|n| n == name) {
            return Some(Bone::Eye);
        }
        if self.mouth_bones.iter().any(|n| n == name) {
            return Some(Bone::Mouth);
        }
        self.fingers.iter().find_map(|(key, names)| {
            let segment = names.iter().position(|n| n == name)?;
            let (digit, side) = key.split_once('.')?;
            Some(Bone::Finger { left: side == "L", digit: DIGITS.iter().position(|d| *d == digit)?, segment })
        })
    }

    pub fn channel<'a>(&'a self, name: &'a str) -> &'a str {
        self.aliases.get(name).map_or(name, String::as_str)
    }

    /// Add the morph names of a model that follow a known convention. True if there were new ones.
    pub fn learn<'a>(&mut self, names: impl IntoIterator<Item = &'a str>) -> bool {
        let found = crate::face::aliases(names, self);
        let new = !found.is_empty();
        self.aliases.extend(found);
        new
    }

    pub fn needs_full(&self, face: &str, score: &str) -> bool {
        if self.full_prefixes.is_empty() {
            return false;
        }
        let listed = |name: &str| self.full_prefixes.iter().any(|p| !p.is_empty() && name.starts_with(p));
        // A score may name the channel, the native morph or a native morph that plays the channel.
        let full = |key: &str| listed(key) || listed(self.channel(key)) || self.aliases.iter().any(|(native, channel)| channel == key && listed(native));
        face.split(';').filter_map(|item| item.split_once('=')).any(|(key, _)| full(key))
            || serde_json::from_str::<serde_json::Value>(score).is_ok_and(|v| v["tracks"].as_object().is_some_and(|tracks| tracks.keys().any(|k| full(k))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn mappings_are_local_to_each_model() {
        let profile = RigProfile::from_tag(&json!({"rig":{
            "eyes":["pupil1","pupil2"], "mouth_bones":["chin"],
            "fingers":{"index.L":["proximal","middle","distal"]},
            "full_prefixes":["extra_"], "aliases":{"custom_jaw":"JawOpen"}
        }}))
        .unwrap();
        assert_eq!(profile.finger("left", "index").unwrap()[2], "distal");
        assert!(profile.finger("right", "index").is_none());
        assert_eq!(profile.bone("middle"), Some(Bone::Finger { left: true, digit: 1, segment: 1 }));
        assert_eq!(profile.bone("pupil2"), Some(Bone::Eye));
        assert_eq!(profile.bone("chin"), Some(Bone::Mouth));
        assert_eq!(profile.channel("custom_jaw"), "JawOpen");
        assert!(profile.needs_full("extra_blink=1", ""));
        assert!(profile.needs_full("", r#"{"tracks":{"extra_blink":[[0,1]]}}"#));
        let native = RigProfile::from_tag(&json!({"rig":{"full_prefixes":["AU_"],"aliases":{"AU_26":"JawOpen"}}})).unwrap();
        assert!(native.needs_full("JawOpen=1", "") && !native.needs_full("MouthClose=1", ""));
        assert!(!profile.needs_full("custom_jaw=1", r#"{"gaze":"extra_target"}"#));
        let other = RigProfile::default();
        assert_eq!(other.channel("custom_jaw"), "custom_jaw");
        assert!(!other.needs_full("extra_blink=1", ""));
        assert!(other.bone("middle").is_none());
    }

    #[test]
    fn invalid_chains_cannot_write_ambiguous_pose_overrides() {
        for chain in [json!(["a", "b"]), json!(["a", "a", "c"]), json!(["a;b", "b", "c"]), json!(["a", "b=c", "d"])] {
            assert!(RigProfile::from_tag(&json!({"rig":{"fingers":{"thumb.R":chain}}})).is_none());
        }
    }

    #[test]
    fn joints_with_two_parts_are_named_but_keep_the_other_bindings() {
        let rig = |mut part: serde_json::Value| {
            part["fingers"] = json!({"thumb.R":["b","c","d"]});
            part["in_place_clips"] = json!(["walk"]);
            RigProfile::from_tag(&json!({"rig":part})).unwrap()
        };
        for (part, name) in [
            (json!({"eyes":["a","a"]}), "a"),
            (json!({"eyes":["a","b"]}), "b"),
            (json!({"mouth_bones":["c"]}), "c"),
            (json!({"mouth_bones":["hand.L"]}), "hand.L"),
            (json!({"eye_bones":["m"],"mouth_bones":["m"]}), "m"),
        ] {
            let rig = rig(part);
            assert!(rig.conflicts().into_iter().eq([name]) && rig.in_place_clips == ["walk"]);
        }
        // Eyelids belong to the eyes.
        assert!(rig(json!({"eyes":["a","e"],"eye_bones":["a"]})).conflicts().is_empty());
    }
}
