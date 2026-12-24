//! Performance channel names. A model's own morph names map to these through `rig.aliases`.

pub const VISEMES: [&str; 15] = ["Sil", "PP", "FF", "TH", "DD", "KK", "CH", "SS", "nn", "RR", "aa", "E", "I", "O", "U"];
pub const GAZE: [&str; 8] =
    ["EyeLookUpLeft", "EyeLookUpRight", "EyeLookDownLeft", "EyeLookDownRight", "EyeLookInLeft", "EyeLookInRight", "EyeLookOutLeft", "EyeLookOutRight"];
pub const BLINK: [&str; 2] = ["EyeBlinkLeft", "EyeBlinkRight"];
/// Expression presets as weighted channels. A name without a side also drives its `Left` and `Right` channels.
pub const EXPRESSIONS: &[(&str, &str)] = &[
    ("neutral", ""),
    ("happy", "MouthSmile=.72 CheekSquint=.42 EyeSquint=.14"),
    ("subtle_smile", "MouthSmile=.26 CheekSquint=.1"),
    ("broad_smile", "MouthSmile=.95 CheekSquint=.55 JawOpen=.23"),
    ("sad", "MouthFrown=.64 BrowInnerUp=.78 MouthShrugLower=.24"),
    ("angry", "BrowDown=.88 EyeSquint=.46 MouthPress=.55 NoseSneer=.18"),
    ("afraid", "BrowInnerUp=.92 EyeWide=.8 MouthStretch=.45 JawOpen=.35"),
    ("surprised", "BrowInnerUp=.72 BrowOuterUp=.8 EyeWide=.85 JawOpen=.58"),
    ("disgusted", "NoseSneer=.9 MouthUpperUp=.6 BrowDown=.38"),
    ("confused", "BrowOuterUpLeft=.86 BrowDownRight=.5 MouthLeft=.26"),
    ("suspicious", "EyeSquint=.55 BrowOuterUpRight=.55 MouthPress=.26"),
    ("nervous", "MouthStretch=.48 BrowInnerUp=.42 EyeWide=.33"),
    ("worried", "BrowInnerUp=.8 BrowDown=.23 MouthFrown=.34"),
    ("embarrassed", "MouthSmile=.37 EyeSquint=.32 BrowInnerUp=.36"),
    ("concentrating", "BrowDown=.45 EyeSquint=.31 MouthPress=.4"),
    ("tired", "EyeBlink=.46 BrowInnerUp=.18 JawOpen=.12"),
    ("crying", "BrowInnerUp=.9 MouthFrown=.8 EyeSquint=.8 JawOpen=.3"),
    ("smirking", "MouthSmileRight=.77 MouthDimpleRight=.47 BrowOuterUpRight=.34"),
    ("determined", "BrowDown=.55 MouthPress=.62 JawForward=.22"),
    ("in_pain", "EyeBlink=.73 NoseSneer=.66 BrowDown=.58 MouthStretch=.5 JawOpen=.37"),
];
