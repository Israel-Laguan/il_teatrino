//! Name the authored facial, gaze, blink and hand controls that the bound model cannot play.
use super::*;
use il_teatrino_model::channels::{BLINK, GAZE};

/// `morphs` holds the names of the current LOD. Each entry reads `authored control: what is missing`.
pub(super) fn missing(c: &Character, profile: &RigProfile, rig: &RigBindings, morphs: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    // A shape without a side serves both, and one for both eyes each of them.
    let own = |k: &str| morphs.iter().any(|n| profile.channel(n) == k);
    let has = |k: &str| own(k) || own(face::base(k));
    // Only gaze turns both eyes with one shape. A track for one eye does not.
    let turns = |k: &str| has(k) || face::BOTH_EYES.iter().any(|(both, each)| each.contains(&k) && own(both));
    // The new gaze also turns the eye joints.
    let score = read_score(&c.performance, profile).filter(|_| !c.performance.is_empty());
    let joints = [0, 1].map(|eye| profile.eyes.as_ref().is_some_and(|eyes| rig.bones.contains_key(&eyes[eye])));
    let jointed = joints == [true; 2];
    let turned = jointed && score.as_ref().is_some_and(|(_, s)| s.look.is_some());
    let mut need = |control: &str, channels: &[&str]| {
        let absent: Vec<_> = channels.iter().copied().filter(|k| if channels == GAZE { !turns(k) } else { !has(k) }).collect();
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
    if !turned && (c.gaze_x != 0. || c.gaze_y != 0.) {
        need("gaze", &GAZE);
    }
    if c.performance.is_empty() {
        return out;
    }
    let Some((_, s)) = score else {
        out.push("performance: invalid document".into());
        return out;
    };
    for (i, name) in V.iter().enumerate() {
        if s.cues.iter().any(|cue| cue.2 == i) {
            need("viseme", &[name]);
        }
    }
    let fingers = |side: &str| {
        let digits = il_teatrino_model::rig::DIGITS;
        digits.iter().any(|digit| profile.finger(side, digit).is_some_and(|chain| chain.iter().any(|n| rig.bones.contains_key(n))))
    };
    for k in s.curves.keys().map(String::as_str) {
        match k {
            "autoBlink" => need(k, &BLINK),
            "gazeX" | "gazeY" | "saccade" => {
                if !turned {
                    need(k, &GAZE);
                }
            }
            _ if gaze::TRACKS.as_flattened().contains(&k) => {
                let eye = usize::from(k.ends_with('R'));
                let side = ["Left", "Right"][eye];
                if s.look.is_none() {
                    need(k, &["eyes or look in the performance"]);
                } else if !joints[eye] && !GAZE.iter().filter(|shape| shape.ends_with(side)).all(|shape| own(shape)) {
                    need(k, &["eye joints, or shapes for each eye"]);
                }
            }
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
                    let absent: Vec<_> = face::parts(spec).map(|p| p.0).filter(|k| !face::covers(own, k)).collect();
                    need(k, &absent);
                } else if let Some((side, _)) = [("left", 'L'), ("right", 'R')]
                    .into_iter()
                    .find(|(_, end)| k.strip_suffix(*end).is_some_and(|base| matches!(base, "grip" | "close") || gestures::TRACKS.contains(&base)))
                {
                    if !fingers(side) {
                        need(k, &["finger joints"]);
                    }
                } else {
                    need(k, &[k]);
                }
            }
        }
    }
    for (beats, side) in s.gestures.iter().zip(["left", "right"]) {
        if !beats.is_empty() && !fingers(side) {
            out.push(format!("{side} gestures: finger joints"));
        }
    }
    let mut need = |control: &str, channels: &[&str]| out.push(format!("{control}: {}", channels.join(", ")));
    for (k, hand) in ["hand.L", "hand.R"].into_iter().enumerate() {
        if s.grip.as_ref().is_some_and(|g| g.timed() && g.has(k)) && !rig.bones.contains_key(hand) {
            need("grip hold", &[hand]);
        }
    }
    if let Some(gaze) = &s.look {
        if !rig.bones.contains_key("head") {
            need("look", &["head joint"]);
        }
        let absent: Vec<_> = GAZE.into_iter().filter(|k| !joints[usize::from(k.ends_with("Right"))] && !turns(k)).collect();
        if !absent.is_empty() {
            need("look", &absent);
        }
        // The shapes of one eye, not of both.
        if !jointed && gaze.limits.converge > 0. && !GAZE[4..].iter().all(|k| own(k)) {
            need("converge", &["eye joints, or shapes for each eye"]);
        }
    } else if s.gaze.is_some() {
        let absent: Vec<_> = GAZE.into_iter().filter(|k| !turns(k)).collect();
        if !absent.is_empty() {
            need("gaze target", &absent);
        }
        if !jointed || !rig.bones.contains_key("head") {
            out.push("gaze target: head or eye joints".into());
        }
    }
    out
}
