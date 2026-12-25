//! Reset one region of an actor: its part of the performance, and what other commands saved for it.
use super::*;

pub const NAMES: [&str; 5] = ["face", "eyes", "left_hand", "right_hand", "grip"];
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Region {
    Face,
    Eyes,
    Hand(usize),
    Grip,
}
impl Region {
    pub fn parse(name: &str) -> Option<Self> {
        Some([Self::Face, Self::Eyes, Self::Hand(0), Self::Hand(1), Self::Grip][NAMES.iter().position(|n| *n == name)?])
    }
    /// The region that a track belongs to.
    fn of(track: &str, profile: &RigProfile) -> Self {
        let name = profile.channel(track);
        let side = usize::from(name.ends_with('R'));
        if name.starts_with("gaze") || name.starts_with("EyeLook") || name == "saccade" {
            return Self::Eyes;
        }
        match profile.bone(name) {
            Some(Bone::Hand) => return Self::Hand(side),
            Some(Bone::Finger { left, .. }) => return Self::Hand(usize::from(!left)),
            _ => {}
        }
        match name.strip_suffix(['L', 'R']) {
            Some("grip" | "close") => Self::Grip,
            Some(base) if gestures::TRACKS.contains(&base) => Self::Hand(side),
            _ => Self::Face,
        }
    }
}

/// A performance without one region. Empty if nothing else was in it.
fn without(performance: &str, profile: &RigProfile, region: Region) -> Result<String, String> {
    if performance.is_empty() {
        return Ok(String::new());
    }
    let (mut v, _) = check_score(performance, profile)?;
    let all = v.as_object_mut().ok_or("a performance is a JSON object")?;
    if let Some(tracks) = all.get_mut("tracks").and_then(Value::as_object_mut) {
        tracks.retain(|k, _| Region::of(k, profile) != region);
        if tracks.is_empty() {
            all.remove("tracks");
        }
    }
    let fields: &[&str] = match region {
        Region::Face => &["visemes", "faceLimits"],
        Region::Eyes => &["look", "eyes", "gaze"],
        Region::Grip => &["grip"],
        Region::Hand(_) => &[],
    };
    fields.iter().for_each(|k| _ = all.remove(*k));
    if let Region::Hand(i) = region
        && let Some(hands) = all.get_mut("gestures").and_then(Value::as_object_mut)
    {
        let [own, other] = [["L", "R"][i], ["L", "R"][1 - i]];
        let mine = hands.remove(own);
        // The other hand keeps its poses, also if it only mirrored this one.
        if hands.get(other).is_some_and(|v| v == "mirror") {
            match mine {
                Some(mine) => hands.insert(other.into(), mine),
                None => hands.remove(other),
            };
        }
        if hands.is_empty() {
            all.remove("gestures");
        }
    }
    if !["tracks", "visemes", "look", "eyes", "gaze", "grip", "gestures"].iter().any(|k| all.contains_key(*k)) {
        return Ok(String::new());
    }
    let v = v.to_string();
    check_score(&v, profile)?;
    Ok(v)
}

/// An actor without one region.
pub fn reset(old: &Character, profile: &RigProfile, region: Region) -> Result<Character, String> {
    let mut c = Character { performance: without(&old.performance, profile, region)?, ..old.clone() };
    // The performance decided about the limits of the face, and the face stays.
    if c.performance.is_empty() && !old.performance.is_empty() && !c.face.is_empty() {
        c.face_limits = serde_json::from_str::<Value>(&old.performance).is_ok_and(|v| v["faceLimits"] == true);
    }
    match region {
        Region::Face => {
            c.face.clear();
            c.face_limits = false;
            c.blink = false;
        }
        Region::Eyes => (c.gaze_x, c.gaze_y) = (0., 0.),
        _ => {}
    }
    Ok(c)
}

/// Clear a region as one undo step.
pub fn clear(w: &mut World, a: &OperatorParameters, region: Region) -> OperatorResult {
    let Some(root) = one_actor(w, a, "reset") else { return OperatorResult::Cancelled };
    let Some(c) = cuts::read::<Character>(w, root) else { return refused(w, "reset", NO_ACTOR) };
    let c = match reset(&c, RigProfile::or_empty(w.get(root)), region) {
        Ok(c) => c,
        Err(reason) => return refused(w, "reset", &reason),
    };
    let offsets = if let Region::Hand(i) = region { hands::without_offsets(w, root, i) } else { None };
    // The offsets are in another component.
    let done = jackdaw_extension::op::with_history_span(w, "Reset region", |w| {
        set_component(w, root, &c).is_finished() && offsets.is_none_or(|(preset, spec)| commit_pose(w, root, &preset, &spec).is_finished())
    });
    if done { OperatorResult::Finished } else { OperatorResult::Cancelled }
}

#[test]
fn a_region_goes_and_the_rest_stays() {
    let profile = RigProfile::from_tag(&json!({"rig":{"fingers":{"index.L":["i0","i1","i2"]},"aliases":{"AK_jaw":"JawOpen"}}})).unwrap();
    let grip = json!({"path":"props/a.glb","half":[0.01,0.01,0.1],"position":[0,1,0],"L":[0,0,0]});
    let tracks = json!({"happy":[[0,1]],"AK_jaw":[[0,1]],"autoBlink":[[0,1]],"gazeX":[[0,1]],"EyeLookUpLeft":[[0,1]],"i1":[[0,1]],"hand.R":[[0,1]],"gripL":[[0,1]],"closeL":[[0,1]]});
    let visemes = json!([{"startSec":0,"endSec":1,"viseme":"PP","weight":1}]);
    let score = json!({"version":3,"faceLimits":true,"tracks":tracks,"visemes":visemes,"look":[{"frame":0,"at":"camera"}],"eyes":{"up":9},"grip":grip,
        "gestures":{"L":[{"frame":0,"pose":"fist"}],"R":"mirror"}});
    let left = |region: &str| -> Value { serde_json::from_str(&without(&score.to_string(), &profile, Region::parse(region).unwrap()).unwrap()).unwrap() };
    let gone = |region: &str| {
        let v = left(region);
        let fields = ["visemes", "look", "eyes", "grip"].into_iter().filter(|k| v.get(*k).is_none());
        let tracks = tracks.as_object().unwrap().keys().map(String::as_str).filter(|k| v["tracks"].get(*k).is_none());
        fields.chain(tracks).map(str::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(gone("face"), ["visemes", "AK_jaw", "autoBlink", "happy"]);
    assert_eq!(gone("eyes"), ["look", "eyes", "EyeLookUpLeft", "gazeX"]);
    assert_eq!(gone("grip"), ["grip", "closeL", "gripL"]);
    assert_eq!((gone("left_hand"), gone("right_hand")), (vec!["i1".to_owned()], vec!["hand.R".to_owned()]));
    assert_eq!(left("left_hand")["gestures"], json!({"R":[{"frame":0,"pose":"fist"}]}));
    assert_eq!(left("right_hand")["gestures"], json!({"L":[{"frame":0,"pose":"fist"}]}));
    assert!(left("face").get("faceLimits").is_none() && left("eyes")["faceLimits"] == true);
    // A mirror of nothing does not wait for the next gesture.
    assert_eq!(without(r#"{"version":3,"gestures":{"R":"mirror"}}"#, &profile, Region::Hand(0)).unwrap(), "");
    // The old gaze belongs to the eyes, and a score with nothing left is no score.
    assert_eq!(without(r#"{"version":1,"gaze":"camera"}"#, &profile, Region::Eyes).unwrap(), "");
    assert!(without(r#"{"version":7}"#, &profile, Region::Eyes).is_err() && Region::parse("mouth").is_none());
}
