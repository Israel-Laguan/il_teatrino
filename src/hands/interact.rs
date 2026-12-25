//! Commands that pick up, hold, move, release and pass on a prop at the current frame.
use super::*;
use serde_json::Value;

/// What a command knows about the current frame.
struct Now {
    frame: f32,
    /// The prop in the scene: position in metres and turn in degrees.
    prop: [[f32; 3]; 2],
}
const HANDS: [&str; 2] = ["L", "R"];

fn entries<'a>(grip: &'a mut Value, key: &str) -> Result<&'a mut Vec<Value>, String> {
    let list = &mut grip[key];
    if list.is_null() {
        *list = json!([]);
    }
    list.as_array_mut().ok_or_else(|| format!("{key} is not a list"))
}
fn at(v: &Value, key: &str, default: f32) -> f32 {
    v[key].as_f64().map_or(default, |v| v as f32)
}
/// Who has the prop at a frame, from which frame on, and when that ends.
fn carrier(grip: &Value, frame: f32) -> Option<(Option<usize>, f32, f32)> {
    let keys = grip["carry"].as_array()?;
    let k = keys.iter().rposition(|k| at(k, "frame", 0.) <= frame)?;
    let hand = HANDS.iter().position(|h| keys[k]["by"] == *h);
    Some((hand, at(&keys[k], "frame", 0.), keys.get(k + 1).map_or(f32::INFINITY, |n| at(n, "frame", 0.))))
}
/// Add a key, or replace the one at its frame.
fn carry(grip: &mut Value, now: &Now, frame: f32, by: &str, [position, rotation]: [[f32; 3]; 2]) -> Result<(), String> {
    let keys = entries(grip, "carry")?;
    if keys.is_empty() && frame > 0. {
        keys.push(json!({"frame": 0, "by": "world", "position": now.prop[0], "rotation": now.prop[1]}));
    }
    keys.retain(|k| at(k, "frame", 0.) != frame);
    keys.push(json!({"frame": frame, "by": by, "position": position, "rotation": rotation}));
    keys.sort_by(|a, b| at(a, "frame", 0.).total_cmp(&at(b, "frame", 0.)));
    Ok(())
}
fn holding(grip: &mut Value, hand: usize, frame: f32) -> Option<&mut Value> {
    let covers = |h: &&mut Value| h["hand"] == HANDS[hand] && at(h, "start", 0.) <= frame && at(h, "end", f32::INFINITY) >= frame;
    // Of two holds that meet at a frame, the first has ended.
    grip["holds"].as_array_mut()?.iter_mut().filter(covers).max_by(|a, b| at(a, "start", 0.).total_cmp(&at(b, "start", 0.)))
}
/// Make sure that a hand holds the prop from now until a frame, which may be infinite.
fn hold_until(grip: &mut Value, now: &Now, hand: usize, until: f32, options: &Value) -> Result<(), String> {
    let end = until.is_finite().then_some(until);
    if holding(grip, hand, now.frame).is_some() && options.as_object().is_some_and(|o| !o.is_empty()) {
        return Err("this hand already holds the prop, so its approach, strength and grip point cannot change here".into());
    }
    let Some(found) = holding(grip, hand, now.frame) else { return hold(grip, now, hand, end, options) };
    if at(found, "end", f32::INFINITY) < until {
        match end {
            Some(end) => found["end"] = json!(end),
            None => _ = found.as_object_mut().map(|h| h.remove("end")),
        }
    }
    Ok(())
}

/// Let a hand touch the prop from now on. `until` is a frame, if it ends.
fn hold(grip: &mut Value, now: &Now, hand: usize, until: Option<f32>, options: &Value) -> Result<(), String> {
    if holding(grip, hand, now.frame).is_some() {
        return Err("this hand already holds the prop".into());
    }
    let mut hold = json!({"hand": HANDS[hand], "start": now.frame});
    for (key, value) in options.as_object().into_iter().flatten() {
        hold[key] = value.clone();
    }
    if let Some(end) = until {
        hold["end"] = json!(end);
    }
    entries(grip, "holds")?.push(hold);
    Ok(())
}
fn pick_up(grip: &mut Value, now: &Now, hand: usize, options: &Value) -> Result<(), String> {
    let next = match carrier(grip, now.frame) {
        Some((Some(_), ..)) => return Err("a hand already carries the prop. Use grip.handoff".into()),
        Some((None, _, next)) => next,
        None => f32::INFINITY,
    };
    hold_until(grip, now, hand, next, options)?;
    carry(grip, now, now.frame, HANDS[hand], now.prop)
}
fn release(grip: &mut Value, now: &Now, hand: usize, frames: f32) -> Result<(), String> {
    let carried = carrier(grip, now.frame).filter(|c| c.0 == Some(hand));
    let hold = holding(grip, hand, now.frame).ok_or("this hand does not hold the prop")?;
    hold["end"] = json!(now.frame);
    hold["release"] = json!(frames);
    if let Some((_, from, _)) = carried {
        if from == now.frame {
            return Err("this hand takes the prop at this frame. Move the playhead on first".into());
        }
        carry(grip, now, now.frame, "world", now.prop)?;
    }
    Ok(())
}
/// The hand that has the prop lets go `overlap` frames later.
fn handoff(grip: &mut Value, now: &Now, overlap: f32, options: &Value) -> Result<(), String> {
    let Some((Some(giver), from, next)) = carrier(grip, now.frame) else { return Err("no hand carries the prop".into()) };
    if from == now.frame {
        return Err("a hand takes the prop at this frame. Move the playhead on first".into());
    }
    let taker = 1 - giver;
    hold_until(grip, now, taker, next, options)?;
    if let Some(hold) = holding(grip, giver, now.frame) {
        hold["end"] = json!(now.frame + overlap);
    }
    carry(grip, now, now.frame, HANDS[taker], now.prop)
}
fn reposition(grip: &mut Value, now: &Now, frames: f32, to: [[f32; 3]; 2]) -> Result<(), String> {
    if let Some((hand, _, next)) = carrier(grip, now.frame) {
        if hand.is_some() {
            return Err("a hand carries the prop, so it moves with the arm. Release it first".into());
        }
        if next <= now.frame + frames {
            return Err(format!("the prop already has a key at frame {next}"));
        }
    }
    if frames > 0. {
        carry(grip, now, now.frame, "world", now.prop)?;
    }
    carry(grip, now, now.frame + frames, "world", to)
}

/// Change the grip of an actor at the playhead as one undo step. The log has the reason if it cannot.
fn edit(world: &mut World, params: &OperatorParameters, change: impl FnOnce(&mut Value, &Now) -> Result<(), String>) -> OperatorResult {
    let now = match now(world, params) {
        Ok(now) => now,
        Err(reason) => {
            refuse(world, "grip", &reason);
            return OperatorResult::Cancelled;
        }
    };
    humanoid::edit_performance(world, params, "grip", |performance, profile| apply(performance, profile, |grip| change(grip, &now)))
}
fn apply(performance: &str, profile: &RigProfile, change: impl FnOnce(&mut Value) -> Result<(), String>) -> Result<String, String> {
    let (mut v, _) = performance::read_score(performance, profile).ok_or("the performance is not valid")?;
    if ["gripL", "gripR"].iter().any(|k| v["tracks"].get(*k).is_some()) {
        return Err("this grip uses gripL and gripR tracks. Remove their keys first".into());
    }
    let grip = v.get_mut("grip").ok_or("the performance has no grip")?;
    change(grip)?;
    grip::parse(grip)?;
    v["version"] = json!(3);
    let v = v.to_string();
    performance::read_score(&v, profile).ok_or("the performance would not be valid")?;
    Ok(v)
}
fn now(world: &mut World, params: &OperatorParameters) -> Result<Now, String> {
    if params.as_str("cut") == Some("scene") {
        return Err("the place of the prop is only known in a cut. Leave cut out to change the one on screen".into());
    }
    performance::cursor_for(world, params)?;
    let root = character(world, params).ok_or("no actor is selected")?;
    let state = world.resource::<ActiveCutState>();
    let (name, t) = (state.cut_name.clone(), state.t);
    let cut = world.query::<&IlTeatrinoCut>().iter(world).find(|c| Some(&c.name) == name.as_ref()).ok_or("no cut is active")?;
    let frame = (t * cut.duration_frames.saturating_sub(1) as f32).round();
    if world.get::<Shown<IlTeatrinoTrack>>(root).is_none_or(|track| Some(&track.cut) != name.as_ref()) {
        return Err("the actor has no track in the active cut".into());
    }
    // After a jump to another frame, the prop is still where it was until the next update.
    if world.get::<stage::suspend::Suspended>(root).is_some() {
        return Err("the actor is out of view, so it is not updated. Select it or bring it into view".into());
    }
    if world.get::<HandRig>(root).and_then(|h| h.placed.as_ref()).is_none_or(|(cut, at)| Some(cut) != name.as_ref() || *at != t) {
        return Err("this frame is not shown yet. Try again".into());
    }
    let mut props = world.query::<(&Held, &GlobalTransform)>();
    let (_, prop) = props.iter(world).find(|(held, _)| held.root == root).ok_or("the actor has no prop")?;
    let (_, turn, at) = prop.to_scale_rotation_translation();
    Ok(Now { frame, prop: [at.to_array(), degrees(turn)] })
}
fn hand(params: &OperatorParameters) -> Result<usize, String> {
    match params.as_str("side") {
        Some("left") => Ok(0),
        Some("right") => Ok(1),
        _ => Err("side must be left or right".into()),
    }
}
/// The fields of a new hold that the caller gave.
fn options(params: &OperatorParameters) -> Result<Value, String> {
    let mut v = json!({});
    for key in ["approach", "release", "strength"] {
        if let Some(value) = params.as_float(key) {
            v[key] = json!(value);
        }
    }
    if let Some(point) = place(params, ["x", "y", "z"])? {
        v["point"] = json!(point);
    }
    Ok(v)
}
/// Three numbers, or none of them.
fn place(params: &OperatorParameters, keys: [&str; 3]) -> Result<Option<[f64; 3]>, String> {
    match keys.map(|k| params.as_float(k)) {
        [Some(x), Some(y), Some(z)] => Ok(Some([x, y, z])),
        [None, None, None] => Ok(None),
        _ => Err(format!("give all of {} or none", keys.join(", "))),
    }
}
/// What a hand does with the prop at a frame. Each part of the grip goes from 0 to 1.
pub fn phase(score: &Score, i: usize, frame: f32) -> Value {
    let p = score.grip_phase(i, frame);
    let hold = score.grip.as_ref().and_then(|g| g.hold(i, frame));
    // JSON has no number for a hold without an end.
    let hold = hold
        .map(|h| json!({"start": h.start, "end": h.end.is_finite().then_some(h.end), "approach": h.approach, "release": h.release, "strength": h.strength}));
    json!({"touches": p.reach >= 1. && p.away <= 0., "reach": p.reach, "off_the_prop": p.away, "open": p.open, "oppose": p.oppose, "close": p.close, "hold": hold})
}
#[operator(
    id = "il_teatrino.grip.inspect",
    allows_undo = false,
    label = "Inspect grip",
    params(entity(String, doc = "Target name. Omit to use selection."), path(String, doc = "Output file path, ending in .json")),
    writes_disk,
    description = "Write the grip of an actor: its prop and shapes, where the prop is at the current frame and what carries it, what each hand does, and problems such as wrists beyond their limit or hands in each other."
)]
pub fn inspect_grip(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = one_actor(world, &params, "grip") else { return OperatorResult::Cancelled };
    let now = match now(world, &params) {
        Ok(now) => now,
        Err(reason) => return refused(world, "grip", &reason),
    };
    let raw = world.get::<Shown<humanoid::IlTeatrinoCharacter>>(root).map(|c| c.performance.clone()).unwrap_or_default();
    let grip = match performance::check_score(&raw, RigProfile::or_empty(world.get(root))) {
        Ok((v, _)) => v["grip"].clone(),
        Err(reason) => return refused(world, "grip", &reason),
    };
    let Some(score) = world.get::<Score>(root) else { return refused(world, "grip", NOT_READY) };
    let driver = score.grip.as_ref().and_then(|g| g.driver);
    let by = match carrier(&grip, now.frame) {
        Some((hand, ..)) => hand.map_or("world", |h| HANDS[h]),
        // Without keys, the prop stays with the actor or its driver, and with holds in its place.
        None => driver.map_or("actor", |h| HANDS[h]),
    };
    let found = world.get::<constraints::ConstraintDiagnostics>(root).cloned().unwrap_or_default();
    let hands: serde_json::Map<_, _> = HANDS.iter().enumerate().map(|(i, h)| (h.to_string(), phase(score, i, now.frame))).collect();
    let residuals: Vec<_> = found.contact_residuals.iter().filter(|r| r.limb.starts_with("hand.")).collect();
    // Those of the legs are in `contact.inspect`.
    let problems: Vec<_> = found.contact_problems.iter().filter(|p| !p.starts_with("foot.") && !p.starts_with("pelvis")).collect();
    let data = json!({"cut": cuts::origin(world, root), "frame": now.frame, "carried_by": by, "prop": {"position": now.prop[0], "rotation": now.prop[1]}, "hands": hands,
        "residuals": residuals, "problems": problems, "grip": grip});
    write_json(world, &params, "grip", &data)
}
#[operator(
    id = "il_teatrino.grip.pick_up",
    allows_undo = false,
    label = "Pick up",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        side(String, doc = "left or right"),
        approach(f64, doc = "Frames to reach the prop, before this frame. 15 if omitted"),
        strength(f64, doc = "How far the digits close, 0 to 1. 1 if omitted"),
        x(f64, doc = "Grip point on the prop in metres. The hand's saved point if omitted"),
        y(f64, doc = "Grip point Y"),
        z(f64, doc = "Grip point Z")
    ),
    description = "From this frame on, a hand carries the prop. The hand reaches it in the frames before."
)]
pub fn pick_up_prop(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    edit(world, &params, |grip, now| pick_up(grip, now, hand(&params)?, &options(&params)?))
}
#[operator(
    id = "il_teatrino.grip.hold",
    allows_undo = false,
    label = "Hold",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        side(String, doc = "left or right"),
        frames(f64, doc = "How long to hold. Until the end if omitted"),
        approach(f64, doc = "Frames to reach the prop, before this frame. 15 if omitted"),
        release(f64, doc = "Frames to move away afterwards. 10 if omitted"),
        strength(f64, doc = "How far the digits close, 0 to 1. 1 if omitted"),
        x(f64, doc = "Grip point on the prop in metres. The hand's saved point if omitted"),
        y(f64, doc = "Grip point Y"),
        z(f64, doc = "Grip point Z")
    ),
    description = "From this frame on, a hand holds the prop and follows it, without carrying it."
)]
pub fn hold_prop(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    edit(world, &params, |grip, now| hold(grip, now, hand(&params)?, params.as_float("frames").map(|n| now.frame + n as f32), &options(&params)?))
}
#[operator(
    id = "il_teatrino.grip.reposition",
    allows_undo = false,
    label = "Move prop",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        x(f64, doc = "Position in the scene in metres"),
        y(f64, doc = "Position Y"),
        z(f64, doc = "Position Z"),
        rx(f64, doc = "Rotation X in degrees. Omit all three to keep the turn"),
        ry(f64, doc = "Rotation Y in degrees"),
        rz(f64, doc = "Rotation Z in degrees"),
        frames(f64, default = 20.0, doc = "How long the move takes")
    ),
    description = "Move a prop that no hand carries, from this frame on. Hands that hold it follow."
)]
pub fn reposition_prop(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    edit(world, &params, |grip, now| {
        let to = place(&params, ["x", "y", "z"])?.ok_or("x, y and z are missing")?.map(|v| v as f32);
        let turn = place(&params, ["rx", "ry", "rz"])?.map_or(now.prop[1], |v| v.map(|v| v as f32));
        let frames = param_f32(&params, "frames", 20.);
        if !(0. ..f32::INFINITY).contains(&frames) {
            return Err("frames is not valid".into());
        }
        reposition(grip, now, frames.round(), [to, turn])
    })
}
#[operator(
    id = "il_teatrino.grip.release",
    allows_undo = false,
    label = "Release",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        side(String, doc = "left or right"),
        frames(f64, default = 10.0, doc = "Frames to move away")
    ),
    description = "A hand lets go at this frame. A prop that it carried stays where it is now."
)]
pub fn release_prop(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    edit(world, &params, |grip, now| release(grip, now, hand(&params)?, param_f32(&params, "frames", 10.)))
}
#[operator(
    id = "il_teatrino.grip.handoff",
    allows_undo = false,
    label = "Hand over",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        overlap(f64, default = 5.0, doc = "Frames that both hands hold on"),
        approach(f64, doc = "Frames for the other hand to reach the prop, before this frame. 15 if omitted"),
        strength(f64, doc = "How far its digits close, 0 to 1. 1 if omitted"),
        x(f64, doc = "Its grip point on the prop in metres. The hand's saved point if omitted"),
        y(f64, doc = "Grip point Y"),
        z(f64, doc = "Grip point Z")
    ),
    description = "The actor's other hand takes the prop at this frame, where it is now."
)]
pub fn handoff_prop(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    edit(world, &params, |grip, now| handoff(grip, now, param_f32(&params, "overlap", 5.), &options(&params)?))
}

#[test]
fn commands_write_a_grip_that_plays() {
    let start =
        json!({"version": 2, "grip": {"path": "props/test.glb", "half": [0.015, 0.015, 0.2], "L": [0, 0, 0.1], "R": [0, 0, -0.1], "position": [0, 1, 0.3]}});
    let mut doc = start.to_string();
    let now = |frame: f32| Now { frame, prop: [[frame, 1., 0.], [0., 90., 0.]] };
    let run = |doc: &mut String, change: &dyn Fn(&mut Value) -> Result<(), String>| {
        let new = apply(doc, &RigProfile::default(), change)?;
        *doc = new;
        Ok::<_, String>(())
    };
    let refused = |doc: &mut String, reason: &str, change: &dyn Fn(&mut Value) -> Result<(), String>| {
        let before = doc.clone();
        let found = run(doc, change).unwrap_err();
        assert!(found.contains(reason), "{found}");
        assert_eq!(*doc, before);
    };
    let none = json!({});
    refused(&mut doc, "does not hold", &|g| release(g, &now(10.), 1, 10.));
    refused(&mut doc, "no hand carries", &|g| handoff(g, &now(10.), 5., &none));
    run(&mut doc, &|g| reposition(g, &now(5.), 10., [[2., 1., 0.], [0.; 3]])).unwrap();
    run(&mut doc, &|g| pick_up(g, &now(30.), 1, &json!({"approach": 12, "strength": 0.8}))).unwrap();
    refused(&mut doc, "already carries", &|g| pick_up(g, &now(40.), 0, &none));
    refused(&mut doc, "Release it first", &|g| reposition(g, &now(40.), 10., [[0.; 3]; 2]));
    refused(&mut doc, "at this frame", &|g| release(g, &now(30.), 1, 10.));
    run(&mut doc, &|g| handoff(g, &now(60.), 5., &none)).unwrap();
    run(&mut doc, &|g| release(g, &now(90.), 0, 8.)).unwrap();
    // The right hand is free again after its release.
    run(&mut doc, &|g| hold(g, &now(100.), 1, Some(110.), &json!({"point": [0, 0, 0.15]}))).unwrap();
    refused(&mut doc, "overlap", &|g| hold(g, &now(115.), 1, None, &none));
    let v: Value = serde_json::from_str(&doc).unwrap();
    assert_eq!(v["version"], 3);
    let keys: Vec<_> = v["grip"]["carry"].as_array().unwrap().iter().map(|k| (at(k, "frame", -1.), k["by"].as_str().unwrap().to_owned())).collect();
    let expected = [(0., "world"), (5., "world"), (15., "world"), (30., "R"), (60., "L"), (90., "world")];
    assert_eq!(keys, expected.map(|(f, by)| (f, by.to_owned())));
    assert_eq!(
        v["grip"]["holds"],
        json!([{"hand": "R", "start": 30., "end": 65., "approach": 12, "strength": 0.8}, {"hand": "L", "start": 60., "end": 90., "release": 8.},
            {"hand": "R", "start": 100., "end": 110., "point": [0, 0, 0.15]}])
    );
    // A hand that already holds on keeps doing so while it carries the prop.
    let mut doc = start.to_string();
    run(&mut doc, &|g| hold(g, &now(20.), 1, Some(50.), &none)).unwrap();
    run(&mut doc, &|g| pick_up(g, &now(30.), 1, &none)).unwrap();
    run(&mut doc, &|g| hold(g, &now(60.), 0, Some(65.), &none)).unwrap();
    run(&mut doc, &|g| handoff(g, &now(62.), 5., &none)).unwrap();
    let v: Value = serde_json::from_str(&doc).unwrap();
    assert_eq!(v["grip"]["holds"], json!([{"hand": "R", "start": 20., "end": 67.}, {"hand": "L", "start": 60.}]));
    // Where two holds meet, the second one counts, in any order.
    let mut g = json!({"holds": [{"hand": "L", "start": 20}, {"hand": "L", "start": 0, "end": 20}]});
    assert_eq!(holding(&mut g, 0, 20.).unwrap()["start"], 20);
    let tracks = json!({"version": 2, "grip": start["grip"], "tracks": {"gripL": [[0, 1]]}}).to_string();
    refused(&mut tracks.clone(), "gripL and gripR tracks", &|g| pick_up(g, &now(30.), 1, &none));
}
