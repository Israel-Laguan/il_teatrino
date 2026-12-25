//! The `gestures` of a performance: poses of each hand with their frames.
use super::*;
use il_teatrino_core::{Beat, Bends, Gesture};
use il_teatrino_model::rig::DIGITS;

const HANDS: [&str; 2] = ["L", "R"];
/// Frames to reach a pose without an `ease` of its own.
const EASE: f32 = 10.;

/// Read the `gestures` of a performance, or say what is wrong with them.
pub fn parse(v: &Value) -> Result<[Vec<Beat>; 2], String> {
    let all = v.as_object().ok_or("gestures is not an object")?;
    if let Some(k) = all.keys().find(|k| !HANDS.contains(&k.as_str())) {
        return Err(format!("{k} is not a hand. Use L and R"));
    }
    let read = |hand: &str| match all.get(hand) {
        None => Ok(vec![]),
        Some(list) => beats(list).map_err(|e| format!("{hand}: {e}")),
    };
    let mirror = |hand: &str| all.get(hand).is_some_and(|v| v == "mirror");
    match [mirror("L"), mirror("R")] {
        [true, true] => Err("both hands mirror each other".into()),
        // The angles count from the anatomy, so they are the same for both hands.
        [true, _] => read("R").map(|r| [r.clone(), r]),
        [_, true] => read("L").map(|l| [l.clone(), l]),
        _ => Ok([read("L")?, read("R")?]),
    }
}

fn beats(v: &Value) -> Result<Vec<Beat>, String> {
    let mut out: Vec<Beat> = vec![];
    for (i, key) in v.as_array().filter(|a| !a.is_empty()).ok_or("not a list with entries, or \"mirror\"")?.iter().enumerate() {
        let at = |e: &str| format!("entry {i}: {e}");
        let frame = num(&key["frame"]).filter(|f| *f >= 0.).ok_or_else(|| at("frame is missing"))?;
        if out.last().is_some_and(|b| b.frame >= frame) {
            return Err(at("frames must increase"));
        }
        let field = |name: &str, default: f32, fits: &dyn Fn(f32) -> bool| match key.get(name) {
            None => Ok(default),
            Some(v) => num(v).filter(|v| fits(*v)).ok_or_else(|| at(&format!("{name} is not valid"))),
        };
        out.push(Beat {
            frame,
            ease: field("ease", EASE, &|v| v >= 0.)?,
            mix: mix(&key["pose"]).ok_or_else(|| at("pose must name a gesture, or several with a weight above 0"))?,
            weight: field("weight", 1., &|v| (0.0..=1.).contains(&v))?,
            extra: extra(key.get("fingers")).ok_or_else(|| at("fingers needs up to five angles in degrees for each finger"))?,
        });
    }
    Ok(out)
}

fn mix(v: &Value) -> Option<Vec<(Gesture, f32)>> {
    if let Some(name) = v.as_str() {
        return Some(vec![(Gesture::parse(name)?, 1.)]);
    }
    let all: Option<Vec<_>> = v.as_object()?.iter().map(|(name, weight)| Some((Gesture::parse(name)?, num(weight).filter(|w| *w > 0.)?))).collect();
    all.filter(|all| !all.is_empty() && all.iter().map(|m| m.1).sum::<f32>().is_finite())
}

fn extra(v: Option<&Value>) -> Option<[Bends; 5]> {
    let mut out = [[0.; 5]; 5];
    let Some(v) = v else { return Some(out) };
    for (name, angles) in v.as_object()? {
        let angles = angles.as_array().filter(|a| a.len() <= 5)?;
        for (to, angle) in out[DIGITS.iter().position(|d| d == name)?].iter_mut().zip(angles) {
            *to = num(angle).filter(|a| a.abs() <= 180.)?;
        }
    }
    Some(out)
}

/// Gesture tracks of older scores, without their side.
pub const TRACKS: [&str; 8] = ["fist", "point", "open", "pinch", "victory", "thumbUp", "relaxed", "talk"];

/// Whether a hand has gestures as tracks. Those keep their own angles.
pub fn has_tracks(names: impl Fn(&str) -> bool, hand: usize) -> bool {
    TRACKS.iter().any(|t| names(&format!("{t}{}", HANDS[hand])))
}

/// The old gesture tracks of a hand that play at a frame, with their weights.
pub fn playing(score: &Score, hand: usize, frame: f32) -> Vec<(String, f32)> {
    let all = TRACKS.iter().map(|t| format!("{t}{}", HANDS[hand])).map(|name| (score.get(&name, frame), name));
    all.filter(|(weight, _)| *weight > 0.).map(|(weight, name)| (name, weight)).collect()
}
/// Key a gesture in a score. A hand that already has gesture tracks keeps them, so an old score looks the same.
pub fn key(performance: &str, profile: &RigProfile, hands: &[usize], name: &str, frame: f32, weight: f32, ease: Option<f32>) -> Result<String, String> {
    let mut v = if performance.is_empty() { fresh() } else { read_score(performance, profile).ok_or("the performance is not valid")?.0 };
    for &hand in hands {
        let side = HANDS[hand];
        // These two belong to the grip.
        if matches!(name, "grip" | "close") || has_tracks(|k| v["tracks"].get(k).is_some(), hand) {
            if ease.is_some() || !(TRACKS.contains(&name) || matches!(name, "grip" | "close")) {
                return Err(format!("the {} hand has gesture tracks. Remove their keys to use {name} or ease", ["left", "right"][hand]));
            }
            put(&mut v["tracks"][format!("{name}{side}")], frame, json!([frame, weight]), |k| num(&k[0]))?;
            continue;
        }
        Gesture::parse(name).ok_or_else(|| format!("there is no gesture {name}"))?;
        if v["gestures"][side] == "mirror" {
            v["gestures"][side] = v["gestures"][HANDS[1 - hand]].clone();
        }
        let mut beat = json!({"frame": frame, "pose": name, "weight": weight});
        if let Some(ease) = ease {
            beat["ease"] = json!(ease);
        }
        put(&mut v["gestures"][side], frame, beat, |k| num(&k["frame"]))?;
        v["version"] = json!(3);
    }
    let v = v.to_string();
    read_score(&v, profile).ok_or("the frame, weight or ease is not valid")?;
    Ok(v)
}

/// Add an entry to a list in the order of its frames, or replace the one at its frame.
pub fn put(list: &mut Value, frame: f32, entry: Value, at: impl Fn(&Value) -> Option<f32>) -> Result<(), String> {
    if list.is_null() {
        *list = json!([]);
    }
    let list = list.as_array_mut().ok_or("the performance is not valid")?;
    list.retain(|k| at(k) != Some(frame));
    list.push(entry);
    list.sort_by(|a, b| at(a).unwrap_or_default().total_cmp(&at(b).unwrap_or_default()));
    Ok(())
}

#[test]
fn gestures_are_read_and_mirrored() {
    let read = |v: Value| parse(&v);
    let [l, r] = read(json!({"L":"mirror","R":[{"frame":0,"pose":"relaxed"},{"frame":24,"pose":{"fist":0.6,"point":0.4},"weight":0.9,"ease":8,"fingers":{"index":[5,0,-3]}}]})).unwrap();
    assert_eq!(l, r);
    assert_eq!((r[0].ease, r[1].ease, r[1].weight, r[1].extra[1]), (EASE, 8., 0.9, [5., 0., -3., 0., 0.]));
    assert_eq!(r[1].mix, [(Gesture::Fist, 0.6), (Gesture::Point, 0.4)]);
    for (bad, reason) in [
        (json!({"L":"mirror","R":"mirror"}), "mirror each other"),
        (json!({"left":[]}), "not a hand"),
        (json!({"L":[]}), "not a list"),
        (json!({"L":[{"pose":"fist"}]}), "frame is missing"),
        (json!({"L":[{"frame":3,"pose":"fist"},{"frame":3,"pose":"open"}]}), "increase"),
        (json!({"L":[{"frame":0,"pose":"wave"}]}), "name a gesture"),
        (json!({"L":[{"frame":0,"pose":{"fist":0}}]}), "name a gesture"),
        (json!({"L":[{"frame":0,"pose":"fist","weight":2}]}), "weight is not valid"),
        (json!({"L":[{"frame":0,"pose":"fist","ease":-1}]}), "ease is not valid"),
        (json!({"L":[{"frame":0,"pose":"fist","fingers":{"toe":[1]}}]}), "five angles"),
    ] {
        let found = read(bad).unwrap_err();
        assert!(found.contains(reason), "{found}");
    }
}

#[test]
fn keyed_gestures_leave_old_scores_alone() {
    let profile = RigProfile::default();
    let run = |doc: &str, hands: &[usize], name: &str, frame: f32, ease| key(doc, &profile, hands, name, frame, 1., ease);
    let doc = run("", &[0, 1], "present", 30., Some(6.)).unwrap();
    let doc = run(&doc, &[1], "fist", 10., None).unwrap();
    let v: Value = serde_json::from_str(&run(&doc, &[1], "phone", 10., None).unwrap()).unwrap();
    assert_eq!((&v["version"], &v["faceLimits"]), (&json!(3), &json!(true)));
    assert_eq!(v["gestures"]["R"], json!([{"frame":10.,"pose":"phone","weight":1.},{"frame":30.,"pose":"present","weight":1.,"ease":6.}]));
    assert_eq!(v["gestures"]["L"].as_array().unwrap().len(), 1);
    // The other hand of an old score can have the new ones.
    let old = json!({"version":1,"tracks":{"fistR":[[0,1]]}}).to_string();
    let v: Value = serde_json::from_str(&run(&old, &[1], "point", 5., None).unwrap()).unwrap();
    assert_eq!(v, json!({"version":1,"tracks":{"fistR":[[0,1]],"pointR":[[5.,1.]]}}));
    assert!(run(&old, &[1], "phone", 5., None).unwrap_err().contains("gesture tracks"));
    let v: Value = serde_json::from_str(&run(&old, &[0], "phone", 5., None).unwrap()).unwrap();
    assert!(v["version"] == 3 && v.get("faceLimits").is_none() && v["tracks"]["fistR"] == json!([[0, 1]]));
    // Editing one hand of a mirrored pair separates them.
    let pair = json!({"version":3,"gestures":{"R":[{"frame":0,"pose":"open"}],"L":"mirror"}}).to_string();
    let v: Value = serde_json::from_str(&run(&pair, &[0], "fist", 9., None).unwrap()).unwrap();
    assert_eq!((v["gestures"]["L"].as_array().unwrap().len(), v["gestures"]["R"].as_array().unwrap().len()), (2, 1));
    assert!(run("", &[0], "wave", 0., None).is_err());
}
