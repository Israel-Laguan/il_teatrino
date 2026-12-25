//! Which morph target plays which channel, whatever convention its name follows, and what a face cannot do.
use crate::channels::{EXPRESSIONS, GAZE, VISEMES};
use crate::rig::RigProfile;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};

/// Naming conventions, best first. A later one only fills in what the earlier ones leave open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum System {
    /// The name of the channel itself.
    Channel,
    Oculus,
    ArKit,
    Facs,
    SRanipal,
    Headbox,
    /// Another name that the model's tag maps.
    Tag,
}

/// ARKit's 52 blend shapes. A trailing `*` stands for `Left` and `Right`.
const ARKIT: &str = "EyeBlink* EyeLookDown* EyeLookIn* EyeLookOut* EyeLookUp* EyeSquint* EyeWide* JawForward JawLeft JawRight JawOpen MouthClose \
    MouthFunnel MouthPucker MouthLeft MouthRight MouthSmile* MouthFrown* MouthDimple* MouthStretch* MouthRollLower MouthRollUpper MouthShrugLower \
    MouthShrugUpper MouthPress* MouthLowerDown* MouthUpperUp* BrowDown* BrowInnerUp BrowOuterUp* CheekPuff CheekSquint* NoseSneer* TongueOut";

/// Action units by number, without a side. Of two for one channel, the first counts. Units without a close match have no entry.
/// The matches were compared with the ARKit shapes of the four reference heads, which carry every convention.
const FACS: [(u32, &str); 30] = [
    (1, "BrowInnerUp"),
    (2, "BrowOuterUp*"),
    (4, "BrowDown*"),
    (5, "EyeWide*"),
    (6, "CheekSquint*"),
    (44, "EyeSquint*"),
    (7, "EyeSquint*"),
    (42, "EyeSquint*"),
    (9, "NoseSneer*"),
    (10, "MouthUpperUp*"),
    (12, "MouthSmile*"),
    (13, "CheekPuff"),
    (14, "MouthDimple*"),
    (15, "MouthFrown*"),
    (16, "MouthLowerDown*"),
    (17, "MouthShrugLower"),
    (18, "MouthPucker"),
    (20, "MouthStretch*"),
    (22, "MouthFunnel"),
    (24, "MouthPress*"),
    (26, "JawOpen"),
    (27, "JawOpen"),
    (45, "EyeBlink*"),
    (43, "EyeBlink*"),
    (61, "EyeLookLeft"),
    (62, "EyeLookRight"),
    (63, "EyeLookUp*"),
    (64, "EyeLookDown*"),
    (29, "JawForward"),
    (19, "TongueOut"),
];

/// HTC's lip and eye shapes. Several can share a channel.
const SRANIPAL: &str = "Cheek_Puff_Left=CheekPuff Cheek_Puff_Right=CheekPuff Eye_Frown=BrowDown* Eye_Left_Blink=EyeBlinkLeft \
    Eye_Right_Blink=EyeBlinkRight Eye_Left_Down=EyeLookDownLeft Eye_Right_Down=EyeLookDownRight Eye_Left_Up=EyeLookUpLeft \
    Eye_Right_Up=EyeLookUpRight Eye_Left_Left=EyeLookOutLeft Eye_Left_Right=EyeLookInLeft Eye_Right_Left=EyeLookInRight \
    Eye_Right_Right=EyeLookOutRight Eye_Left_squeeze=EyeSquintLeft Eye_Right_squeeze=EyeSquintRight Eye_Left_Wide=EyeWideLeft \
    Eye_Right_Wide=EyeWideRight Jaw_Forward=JawForward Jaw_Left=JawLeft Jaw_Right=JawRight Jaw_Open=JawOpen \
    Mouth_Lower_DownLeft=MouthLowerDownLeft Mouth_Lower_DownRight=MouthLowerDownRight Mouth_Lower_Inside=MouthRollLower \
    Mouth_Upper_Inside=MouthRollUpper Mouth_Lower_Left=MouthLeft Mouth_Upper_Left=MouthLeft Mouth_Lower_Right=MouthRight \
    Mouth_Upper_Right=MouthRight Mouth_Lower_Overturn=MouthFunnel Mouth_Upper_Overturn=MouthFunnel Mouth_Lower_Overlay=MouthShrugLower \
    Mouth_Pout=MouthPucker Mouth_Sad_Left=MouthFrownLeft Mouth_Sad_Right=MouthFrownRight Mouth_Smile_Left=MouthSmileLeft \
    Mouth_Smile_Right=MouthSmileRight Mouth_Upper_UpLeft=MouthUpperUpLeft Mouth_Upper_UpRight=MouthUpperUpRight Tongue_LongStep1=TongueOut";

/// The extra shapes of the Rocketbox heads, without their number.
const HEADBOX: &str = "L_Jaw=JawLeft R_Jaw=JawRight JawOut=JawForward MouthInflated=CheekPuff MouthSmile=MouthSmile* TongueOut=TongueOut";

/// Shapes that turn both eyes sideways, with the shapes for each eye that do the same.
pub const BOTH_EYES: [(&str, [&str; 2]); 2] = [("EyeLookLeft", ["EyeLookOutLeft", "EyeLookInRight"]), ("EyeLookRight", ["EyeLookInLeft", "EyeLookOutRight"])];

/// A name without a leading `XX_12_`.
fn unnumbered<'a>(name: &'a str, prefix: &str) -> Option<&'a str> {
    let (number, rest) = name.strip_prefix(prefix)?.split_once('_')?;
    (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())).then_some(rest)
}

fn listed(table: &str, name: &str) -> Option<String> {
    table.split_whitespace().filter_map(|pair| pair.split_once('=')).find(|(k, _)| k.eq_ignore_ascii_case(name)).map(|(_, v)| v.trim_end_matches('*').into())
}

fn oculus(name: &str) -> Option<String> {
    let viseme = name.strip_prefix("viseme_").or_else(|| name.strip_prefix("v_")).or_else(|| unnumbered(name, "AA_VI_"))?;
    let viseme = match viseme.to_ascii_lowercase().as_str() {
        "ih" => "I",
        "oh" => "O",
        "ou" => "U",
        _ => viseme,
    };
    VISEMES.iter().find(|v| v.eq_ignore_ascii_case(viseme)).map(|v| (*v).to_owned())
}

fn arkit(name: &str) -> Option<String> {
    let name = unnumbered(name, "AK_").unwrap_or(name);
    let long = name.strip_suffix("_L").map(|s| format!("{s}Left")).or_else(|| name.strip_suffix("_R").map(|s| format!("{s}Right")));
    let long = long.unwrap_or_else(|| name.to_owned());
    let known = ARKIT.split_whitespace().flat_map(|shape| match shape.strip_suffix('*') {
        Some(base) => vec![format!("{base}Left"), format!("{base}Right")],
        None => vec![shape.to_owned()],
    });
    known.into_iter().find(|k| k.eq_ignore_ascii_case(&long))
}

/// `AU_12_L_LipCornerPuller`, `AU12_L`, `au12Left` and the like, with their place in the table.
fn facs(name: &str) -> Option<(usize, String)> {
    let rest = name.strip_prefix("AU").or_else(|| name.strip_prefix("au"))?.trim_start_matches('_');
    let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let number: u32 = rest[..digits].parse().ok()?;
    let side = match rest[digits..].trim_start_matches('_').split('_').next()? {
        "L" | "l" | "Left" | "left" => "Left",
        "R" | "r" | "Right" | "right" => "Right",
        _ => "",
    };
    let (i, (_, channel)) = FACS.iter().enumerate().find(|(_, (n, _))| *n == number)?;
    let channel = match channel.strip_suffix('*') {
        Some(base) => format!("{base}{side}"),
        // One side of a shape that has no sides here is not the whole shape.
        None if !side.is_empty() => return None,
        None => (*channel).to_owned(),
    };
    Some((i, channel))
}

/// Exporters put the mesh in front of the name.
fn short(name: &str) -> &str {
    name.rsplit('.').next().unwrap_or(name)
}

/// Whether this is the name of a channel, with or without its side.
fn is_channel(name: &str) -> bool {
    let whole = |shape: &str| shape.strip_suffix('*') == Some(name);
    let both_eyes = matches!(name, "EyeLookLeft" | "EyeLookRight");
    VISEMES.contains(&name) || both_eyes || arkit(name).is_some_and(|k| k == name) || ARKIT.split_whitespace().any(whole)
}

/// The channel that a morph name stands for in one of the known conventions. A name without a side plays both.
pub fn known(name: &str) -> Option<(System, String)> {
    if is_channel(name) {
        return Some((System::Channel, name.to_owned()));
    }
    let short = short(name);
    let find = |system, channel: Option<String>| channel.map(|c| (system, c));
    let own = |system, on: bool| (on && is_channel(short)).then(|| (system, short.to_owned()));
    find(System::Oculus, oculus(short))
        .or_else(|| own(System::Oculus, VISEMES.contains(&short)))
        .or_else(|| find(System::ArKit, arkit(short)))
        .or_else(|| own(System::ArKit, true))
        .or_else(|| find(System::Facs, facs(short).map(|f| f.1)))
        .or_else(|| find(System::SRanipal, listed(SRANIPAL, unnumbered(short, "SR_").unwrap_or(short))))
        .or_else(|| find(System::Headbox, unnumbered(short, "HB_").and_then(|n| listed(HEADBOX, n))))
}

/// A channel without its side.
pub fn base(channel: &str) -> &str {
    // Whole directions, not one side of something.
    if matches!(channel, "JawLeft" | "JawRight" | "MouthLeft" | "MouthRight" | "EyeLookLeft" | "EyeLookRight") {
        return channel;
    }
    channel.strip_suffix("Left").or_else(|| channel.strip_suffix("Right")).unwrap_or(channel)
}

/// Aliases for the morphs that the profile does not name. A model can carry the same shape in several conventions, and playing
/// two of them would move the face twice. So each channel gets the best convention that has it, and the rest keep their names.
pub fn aliases<'a>(names: impl IntoIterator<Item = &'a str>, profile: &RigProfile) -> BTreeMap<String, String> {
    let names: BTreeSet<&str> = names.into_iter().collect();
    let mut taken: BTreeSet<String> = names.iter().filter(|n| profile.aliases.contains_key(**n)).map(|n| profile.channel(n).to_owned()).collect();
    // Each side counts on its own, but a shape without a side is both of them.
    let is_taken = |taken: &BTreeSet<String>, k: &str| {
        // A shape for both eyes makes the same turn as one for each.
        let turns =
            BOTH_EYES.iter().any(|(both, each)| if k == *both { each.iter().any(|k| taken.contains(*k)) } else { each.contains(&k) && taken.contains(*both) });
        turns || taken.contains(base(k)) || covers(|k| taken.contains(k), k)
    };
    // Within a convention, one side is better than both at once, and FACS has several units for some channels.
    let mut found: Vec<_> = names
        .iter()
        .filter(|n| !profile.aliases.contains_key(**n))
        .filter_map(|n| known(n).map(|(system, channel)| (system, facs(short(n)).map_or(0, |f| f.0), channel == base(&channel), channel, *n)))
        .collect();
    found.sort();
    let mut out = BTreeMap::new();
    for group in found.chunk_by(|a, b| (a.0, a.1, a.2) == (b.0, b.1, b.2)) {
        let free: Vec<_> = group.iter().filter(|(.., channel, _)| !is_taken(&taken, channel)).collect();
        for (system, .., channel, name) in free {
            taken.insert(channel.clone());
            if *system != System::Channel {
                out.insert((*name).to_owned(), channel.clone());
            }
        }
    }
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Playback {
    Full,
    Part,
    None,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Source {
    pub system: System,
    pub morphs: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Expression {
    pub plays: Playback,
    pub missing: Vec<String>,
}

/// What a face can play. The same for a file and for a loaded actor.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FaceProfile {
    /// The morphs behind each channel, and the convention that names them.
    pub channels: BTreeMap<String, Source>,
    /// Channels of the expressions, visemes and gaze that nothing plays.
    pub missing: Vec<String>,
    /// Channels with a morph for one side only.
    pub one_sided: Vec<String>,
    /// Morphs that play only by their own name.
    pub unmapped: Vec<String>,
    pub expressions: BTreeMap<&'static str, Expression>,
}

/// Whether an expression moves something for a channel: the channel itself or either side of it. A shape without a side does not
/// play what an expression has on one side only.
pub fn covers(has: impl Fn(&str) -> bool, channel: &str) -> bool {
    has(channel) || ["Left", "Right"].iter().any(|side| has(&format!("{channel}{side}")))
}

/// The unscaled parts of an expression as (channel, weight).
pub fn parts(spec: &'static str) -> impl Iterator<Item = (&'static str, f32)> {
    spec.split_whitespace().filter_map(|pair| pair.split_once('=')).filter_map(|(k, v)| Some((k, v.parse().ok()?)))
}

impl FaceProfile {
    pub fn new<'a>(names: impl IntoIterator<Item = &'a str>, profile: &RigProfile) -> Self {
        let names: BTreeSet<&str> = names.into_iter().collect();
        let learned = aliases(names.iter().copied(), profile);
        let mut channels = BTreeMap::<String, Source>::new();
        let mut unmapped = vec![];
        for name in names {
            let channel = learned.get(name).map_or(profile.channel(name), String::as_str);
            let system = match known(name) {
                Some((system, k)) if k == channel => system,
                _ if channel != name => System::Tag,
                _ => {
                    unmapped.push(name.to_owned());
                    continue;
                }
            };
            channels.entry(channel.to_owned()).or_insert(Source { system, morphs: vec![] }).morphs.push(name.to_owned());
        }
        let has = |k: &str| channels.contains_key(k);
        let lacks = |k: &&str| !covers(has, k);
        let expressions: BTreeMap<_, _> = EXPRESSIONS
            .iter()
            .map(|(name, spec)| {
                let all: Vec<_> = parts(spec).map(|p| p.0).collect();
                let missing: Vec<_> = all.iter().filter(|k| lacks(k)).map(|k| (*k).to_owned()).collect();
                let plays = match missing.len() {
                    0 => Playback::Full,
                    n if n < all.len() => Playback::Part,
                    _ => Playback::None,
                };
                (*name, Expression { plays, missing })
            })
            .collect();
        let mut missing: BTreeSet<_> = expressions.values().flat_map(|e| e.missing.iter().cloned()).collect();
        // Gaze also plays from shapes that turn both eyes.
        let both = |k: &str| match k {
            "EyeLookOutLeft" | "EyeLookInRight" => has("EyeLookLeft"),
            "EyeLookInLeft" | "EyeLookOutRight" => has("EyeLookRight"),
            _ => false,
        };
        missing.extend(VISEMES.iter().chain(&GAZE).filter(|k| !has(k) && !has(base(k)) && !both(k)).map(|k| (*k).to_owned()));
        let other = |k: &str| k.strip_suffix("Left").map(|b| format!("{b}Right")).or_else(|| k.strip_suffix("Right").map(|b| format!("{b}Left")));
        let one_sided = channels.keys().filter(|k| base(k) != k.as_str() && !has(base(k)) && other(k).is_some_and(|o| !has(&o))).cloned().collect();
        Self { missing: missing.into_iter().collect(), one_sided, unmapped, expressions, channels }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn names_of_every_convention() {
        use System::*;
        for (name, expected) in [
            ("JawOpen", Some((Channel, "JawOpen"))),
            ("PP", Some((Channel, "PP"))),
            ("jawOpen", Some((ArKit, "JawOpen"))),
            ("blendShape1.eyeBlink_L", Some((ArKit, "EyeBlinkLeft"))),
            ("AK_44_MouthSmileLeft", Some((ArKit, "MouthSmileLeft"))),
            ("viseme_PP", Some((Oculus, "PP"))),
            ("viseme_sil", Some((Oculus, "Sil"))),
            ("vrc.v_oh", Some((Oculus, "O"))),
            ("AA_VI_10_aa", Some((Oculus, "aa"))),
            ("AU_12_L_LipCornerPuller", Some((Facs, "MouthSmileLeft"))),
            ("AU_12_LipCornerPuller", Some((Facs, "MouthSmile"))),
            ("AU12_R", Some((Facs, "MouthSmileRight"))),
            ("au45", Some((Facs, "EyeBlink"))),
            ("AU_26_JawDrop", Some((Facs, "JawOpen"))),
            ("AU_11_NasolabialDeepener", None),
            ("AU_13_L_CheekPuffer", None),
            ("Audio", None),
            ("SR_21_Jaw_Open", Some((SRanipal, "JawOpen"))),
            ("Eye_Left_Left", Some((SRanipal, "EyeLookOutLeft"))),
            ("Mouth_Smile_Right", Some((SRanipal, "MouthSmileRight"))),
            ("HB_03_JawOut", Some((Headbox, "JawForward"))),
            ("HB_12_TongueUp", None),
            ("body_heavy", None),
            ("MouthSmile", Some((Channel, "MouthSmile"))),
            ("EyeLookLeft", Some((Channel, "EyeLookLeft"))),
            ("head.PP", Some((Oculus, "PP"))),
            ("head.MouthSmile", Some((ArKit, "MouthSmile"))),
            ("_Neutral", None),
        ] {
            assert_eq!(known(name), expected.map(|(system, k)| (system, k.to_owned())), "{name}");
        }
    }

    #[test]
    fn a_shape_in_several_conventions_plays_once() {
        let none = RigProfile::default();
        let names = ["AK_25_JawOpen", "AU_26_JawDrop", "SR_21_Jaw_Open", "AU_12_LipCornerPuller", "AU_12_L_LipCornerPuller", "AU_12_R_LipCornerPuller"];
        let found = aliases(names, &none);
        let expected = [("AK_25_JawOpen", "JawOpen"), ("AU_12_L_LipCornerPuller", "MouthSmileLeft"), ("AU_12_R_LipCornerPuller", "MouthSmileRight")];
        assert!(found.iter().map(|(a, b)| (a.as_str(), b.as_str())).eq(expected));
        // The tag decides before any convention, and a channel's own name before the others.
        let tag = RigProfile::from_tag(&json!({"rig":{"aliases":{"open":"JawOpen"}}})).unwrap();
        assert!(aliases(["open", "jawOpen"], &tag).is_empty());
        assert!(aliases(["JawOpen", "jawOpen"], &none).is_empty());
        // Of two units for one channel, the first counts. Halves of a shape all do.
        assert!(aliases(["AU26", "AU27"], &none).keys().eq(["AU26"]));
        assert!(aliases(["head.AU26", "head.AU27"], &none).keys().eq(["head.AU26"]));
        // The sides can come from different conventions.
        assert!(aliases(["MouthSmileLeft", "mouthSmileRight", "AU12", "AU_12_L_LipCornerPuller"], &none).keys().eq(["mouthSmileRight"]));
        assert!(aliases(["MouthSmile", "mouthSmileRight"], &none).is_empty());
        assert_eq!(aliases(["Cheek_Puff_Left", "Cheek_Puff_Right"], &none).len(), 2);
        // A shape for both eyes would turn them again, whichever convention has it.
        assert!(
            aliases(["AK_15_EyeLookOutLeft", "AK_14_EyeLookInRight", "AU_61_EyesTurnLeft"], &none).keys().eq(["AK_14_EyeLookInRight", "AK_15_EyeLookOutLeft"])
        );
        assert!(aliases(["AU61", "AU62", "Eye_Left_Left", "Eye_Right_Left"], &none).keys().eq(["AU61", "AU62"]));
    }

    #[test]
    fn a_face_knows_what_it_lacks() {
        let face = FaceProfile::new(["AU12", "AU6", "AU7", "AU26", "AU61", "AU62", "browDown_L", "Wink"], &RigProfile::default());
        assert_eq!(face.expressions["broad_smile"].plays, Playback::Full);
        assert_eq!((face.expressions["angry"].plays, face.expressions["angry"].missing.join(" ").as_str()), (Playback::Part, "MouthPress NoseSneer"));
        assert_eq!(face.expressions["neutral"].plays, Playback::Full);
        // Half a smile needs a shape for that side.
        assert!(face.expressions["smirking"].missing.contains(&"MouthSmileRight".into()));
        assert!(FaceProfile::new(["MouthSmile", "CheekSquint", "EyeSquint"], &RigProfile::default()).unmapped.is_empty());
        assert_eq!((face.one_sided.join(" ").as_str(), face.unmapped.join(" ").as_str()), ("BrowDownLeft", "Wink"));
        assert!(face.missing.contains(&"EyeLookUpLeft".into()) && !face.missing.contains(&"EyeLookInLeft".into()));
        assert_eq!(face.channels["MouthSmile"], Source { system: System::Facs, morphs: vec!["AU12".into()] });
    }
}
