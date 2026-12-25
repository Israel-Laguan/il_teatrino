//! Name the authored facial, gaze, blink and hand controls that the bound model cannot play.
use super::*;
use il_teatrino_model::channels::{BLINK, GAZE};

const GESTURES: [&str; 10] = ["fist", "point", "open", "pinch", "grip", "close", "victory", "thumbUp", "relaxed", "talk"];

/// `morphs` holds the names of the current LOD. Each entry reads `authored control: what is missing`.
pub(super) fn missing(c: &Character, profile: &RigProfile, rig: &RigBindings, morphs: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let has = |k: &str| morphs.iter().any(|n| profile.channel(n) == k);
    let mut need = |control: &str, channels: &[&str]| {
        let absent: Vec<_> = channels.iter().copied().filter(|k| !has(k)).collect();
        if !absent.is_empty() {
            out.push(format!("{control}: {}", absent.join(", ")));
        }
    };
    for (k, _) in c.face.split(';').filter_map(|item| item.split_once('=')) {
        if !morphs.iter().any(|n| n == k || k.eq_ignore_ascii_case(profile.channel(n))) {
            need(k, &[k]);
        }
    }
    if c.blink {
        need("blink", &BLINK);
    }
    if c.gaze_x != 0. || c.gaze_y != 0. {
        need("gaze", &GAZE);
    }
    if c.performance.is_empty() {
        return out;
    }
    let Some((_, s)) = read_score(&c.performance, profile) else {
        out.push("performance: invalid document".into());
        return out;
    };
    for (i, name) in V.iter().enumerate() {
        if s.cues.iter().any(|cue| cue.2 == i) {
            need("viseme", &[name]);
        }
    }
    for k in s.curves.keys().map(String::as_str) {
        match k {
            "autoBlink" => need(k, &BLINK),
            "gazeX" | "gazeY" | "saccade" => need(k, &GAZE),
            // Playback reads a track by joint name only for these two roles.
            _ if matches!(profile.bone(k), Some(Bone::Hand | Bone::Finger { .. })) => {
                if !rig.bones.contains_key(k) {
                    need(k, &["joint"]);
                }
            }
            _ if has(k) => {}
            "gripL" | "gripR" | "closeL" | "closeR" if !s.grip.as_ref().is_some_and(|g| g.has(usize::from(k.ends_with('R')))) => need(k, &["grip target"]),
            _ => {
                if let Some((_, spec)) = EXPRESSIONS.iter().find(|e| e.0 == k) {
                    let bases = spec.split_whitespace().filter_map(|pair| pair.split_once('=')).map(|(base, _)| base);
                    let absent: Vec<_> = bases.filter(|b| !["", "Left", "Right"].iter().any(|side| has(&format!("{b}{side}")))).collect();
                    need(k, &absent);
                } else if let Some((side, _)) =
                    [("left", 'L'), ("right", 'R')].into_iter().find(|(_, end)| k.strip_suffix(*end).is_some_and(|base| GESTURES.contains(&base)))
                {
                    if !["thumb", "index", "middle", "ring", "little"]
                        .iter()
                        .any(|digit| profile.finger(side, digit).is_some_and(|chain| chain.iter().any(|n| rig.bones.contains_key(n))))
                    {
                        need(k, &["finger joints"]);
                    }
                } else {
                    need(k, &[k]);
                }
            }
        }
    }
    for (k, hand) in ["hand.L", "hand.R"].into_iter().enumerate() {
        if s.grip.as_ref().is_some_and(|g| g.timed() && g.has(k)) && !rig.bones.contains_key(hand) {
            need("grip hold", &[hand]);
        }
    }
    if s.gaze.is_some() {
        need("gaze target", &GAZE);
        if !profile.eyes.as_ref().is_some_and(|eyes| eyes.iter().all(|n| rig.bones.contains_key(n))) || !rig.bones.contains_key("head") {
            out.push("gaze target: head or eye joints".into());
        }
    }
    out
}
