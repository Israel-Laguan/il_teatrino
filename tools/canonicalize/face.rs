//! Map the morph names of ARKit and Oculus exports to performance channels.
use crate::document::list;
use il_teatrino_model::channels::VISEMES;
use serde_json::Value;
use std::collections::BTreeMap;

/// ARKit's 52 blend shapes. A trailing `*` stands for `Left` and `Right`.
const ARKIT: &str = "EyeBlink* EyeLookDown* EyeLookIn* EyeLookOut* EyeLookUp* EyeSquint* EyeWide* JawForward JawLeft JawRight JawOpen MouthClose \
    MouthFunnel MouthPucker MouthLeft MouthRight MouthSmile* MouthFrown* MouthDimple* MouthStretch* MouthRollLower MouthRollUpper MouthShrugLower \
    MouthShrugUpper MouthPress* MouthLowerDown* MouthUpperUp* BrowDown* BrowInnerUp BrowOuterUp* CheekPuff CheekSquint* NoseSneer* TongueOut";

fn channel(name: &str) -> Option<String> {
    let short = name.rsplit('.').next()?;
    if let Some(viseme) = short.strip_prefix("viseme_").or_else(|| short.strip_prefix("v_")) {
        let viseme = match viseme.to_ascii_lowercase().as_str() {
            "ih" => "I",
            "oh" => "O",
            "ou" => "U",
            _ => viseme,
        };
        return VISEMES.iter().find(|v| v.eq_ignore_ascii_case(viseme)).map(|v| (*v).to_owned());
    }
    let long = short.strip_suffix("_L").map(|s| format!("{s}Left")).or_else(|| short.strip_suffix("_R").map(|s| format!("{s}Right")));
    let long = long.unwrap_or_else(|| short.to_owned());
    let known = ARKIT.split_whitespace().flat_map(|shape| match shape.strip_suffix('*') {
        Some(base) => vec![format!("{base}Left"), format!("{base}Right")],
        None => vec![shape.to_owned()],
    });
    known.into_iter().find(|k| k.eq_ignore_ascii_case(&long))
}

pub fn aliases(doc: &Value) -> BTreeMap<String, String> {
    let names = list(doc, "meshes").iter().flat_map(|m| list(&m["extras"], "targetNames")).filter_map(Value::as_str);
    names.filter_map(|n| Some((n.to_owned(), channel(n)?))).filter(|(name, channel)| name != channel).collect()
}

#[test]
fn known_morph_names() {
    for (name, expected) in [
        ("jawOpen", Some("JawOpen")),
        ("blendShape1.eyeBlink_L", Some("EyeBlinkLeft")),
        ("mouthSmileRight", Some("MouthSmileRight")),
        ("viseme_PP", Some("PP")),
        ("viseme_sil", Some("Sil")),
        ("vrc.v_oh", Some("O")),
        ("body_heavy", None),
    ] {
        assert_eq!(channel(name).as_deref(), expected, "{name}");
    }
}
