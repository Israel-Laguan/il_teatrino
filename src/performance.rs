mod channels;
pub mod material_slots;
mod texture_replacement;
use super::*;
use bevy::mesh::morph::MorphWeights;
use humanoid::{IlTeatrinoCharacter as Character, RigBindings};
use rig::Bone;
use serde_json::Value;
use std::collections::BTreeMap;
const V: [&str; 15] = ["Sil", "PP", "FF", "TH", "DD", "KK", "CH", "SS", "nn", "RR", "aa", "E", "I", "O", "U"];
const EXPRESSIONS: &[(&str, &str)] = &[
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
fn presets() -> &'static BTreeMap<String, Vec<(usize, f32)>> {
    static MAP: std::sync::OnceLock<BTreeMap<String, Vec<(usize, f32)>>> = std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = BTreeMap::<String, Vec<(usize, f32)>>::new();
        for (i, (_, spec)) in EXPRESSIONS.iter().enumerate() {
            for pair in spec.split_whitespace() {
                let (k, v) = pair.split_once('=').unwrap();
                for side in ["", "Left", "Right"] {
                    map.entry(format!("{k}{side}")).or_default().push((i, v.parse().unwrap()));
                }
            }
        }
        map
    })
}
type Curves = BTreeMap<String, Vec<(f32, f32)>>;
#[derive(Component, Default)]
pub struct Score {
    pub grip: Option<hands::Grip>,
    gaze: Option<Value>,
    curves: Curves,
    cues: Vec<(f32, f32, usize, f32)>,
    offset: f32,
    lead: f32,
    volume: f32,
    names: Vec<(Entity, Vec<String>)>,
    bones: Vec<(Entity, Quat, String, Bone)>,
    level: String,
}
fn num(v: &Value) -> Option<f32> {
    let x = v.as_f64()? as f32;
    x.is_finite().then_some(x)
}
fn unit(v: &Value) -> Option<f32> {
    num(v).filter(|x| (0.0..=1.).contains(x))
}
// Migrate in memory for playback. Only an authored edit, copy or export
// writes the upgraded score. Ungripped v1 scores keep their original version.
fn read_score(raw: &str, profile: &RigProfile) -> Option<(Value, Score)> {
    let mut v: Value = serde_json::from_str(raw).ok()?;
    if (v.get("version").is_none() || v["version"] == 1) && v.get("grip").is_some() {
        let path = v["grip"]["path"].as_str()?;
        if path.starts_with('/') || path.ends_with('/') {
            return None;
        }
        // Older files allowed redundant separators and current-directory
        // segments. Keep '..' intact so project_model still rejects traversal.
        let path = path.split('/').filter(|s| !matches!(*s, "" | ".")).collect::<Vec<_>>().join("/");
        v["grip"]["path"] = Value::String(path);
        v["version"] = json!(2);
    }
    let score = compile(&v, profile)?;
    Some((v, score))
}

fn compile(v: &Value, profile: &RigProfile) -> Option<Score> {
    let mut s = Score::default();
    v.as_object()?;
    if let Some(target) = v.get("gaze") {
        if !target.is_string() && serde_json::from_value::<[f32; 3]>(target.clone()).is_err() {
            return None;
        }
        s.gaze = Some(target.clone());
    }
    if v.get("version").is_some() && v["version"] != 1 && v["version"] != 2 {
        return None;
    }
    if let Some(g) = v.get("grip") {
        if v["version"] != 2 {
            return None;
        }
        s.grip = Some(hands::parse(g)?);
    }
    let opt = |k: &str, d| v.get(k).map_or(Some(d), num);
    s.offset = opt("offsetSec", 0.)?;
    s.lead = opt("anticipation", 0.04)?.clamp(0., 0.2);
    s.volume = opt("intensity", 1.)?.clamp(0., 1.);
    let duration = opt("durationSec", f32::MAX)?;
    if let Some(a) = v.get("visemes") {
        for c in a.as_array()? {
            let start = num(&c["startSec"])?;
            let end = num(&c["endSec"])?;
            if start < 0. || end <= start || end > duration || s.cues.last().is_some_and(|x| x.1 > start) {
                return None;
            }
            s.cues.push((start, end, V.iter().position(|n| Some(*n) == c["viseme"].as_str())?, unit(&c["weight"])?))
        }
    }
    if let Some(a) = v.get("tracks") {
        for (k, keys) in a.as_object()? {
            let name = profile.channel(k);
            if name.is_empty() || s.curves.contains_key(name) {
                return None;
            }
            let curve = s.curves.entry(name.into()).or_default();
            for pair in keys.as_array()? {
                let f = num(&pair[0])?;
                let x = num(&pair[1])?;
                if (x < 0. && !k.starts_with("gaze") && !matches!(profile.bone(k), Some(Bone::Hand | Bone::Finger { .. })))
                    || f < 0.
                    || x.abs() > 1.
                    || curve.last().is_some_and(|p| p.0 >= f)
                {
                    return None;
                }
                curve.push((f, x))
            }
            if curve.is_empty() {
                return None;
            }
        }
    }
    Some(s)
}
fn smooth(x: f32) -> f32 {
    let t = x.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
fn sample(keys: &[(f32, f32)], f: f32) -> f32 {
    let i = keys.partition_point(|p| p.0 <= f);
    if i == 0 {
        return keys[0].1;
    }
    let (a, x) = keys[i - 1];
    let Some(&(b, y)) = keys.get(i) else { return x };
    x + (y - x) * smooth((f - a) / (b - a))
}
impl Score {
    /// Name of the actor or prop this performance looks at.
    pub(crate) fn gaze_target(&self) -> Option<&str> {
        self.gaze.as_ref()?.as_str().filter(|name| *name != "camera")
    }
    pub fn get(&self, k: &str, f: f32) -> f32 {
        self.curves.get(k).map_or(0., |c| sample(c, f))
    }
    fn speech(&self, f: f32) -> [f32; 15] {
        let mut out = [0f32; 15];
        let t = f / 30. - self.offset;
        let i = self.cues.partition_point(|p| p.1 + 0.045 < t);
        for &(a, b, j, w) in &self.cues[i..] {
            if a > t + self.lead {
                break;
            }
            let x = if t < a { smooth(1. + (t - a) / self.lead.max(0.001)) } else { smooth(1. + (b - t) / 0.045) };
            out[j] = out[j].max(x * w * self.volume);
        }
        for (i, n) in V.iter().enumerate() {
            out[i] = out[i].max(self.get(n, f))
        }
        let sum = out.iter().sum::<f32>().max(1.);
        out.map(|v| v / sum)
    }
}
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub fn bind(
    mut cmds: Commands,
    actors: Query<(Entity, Ref<Character>, Ref<RigBindings>, Option<&Score>, Option<&detail::Detail>, Option<Ref<RigProfile>>)>,
    holders: Query<&MorphWeights>,
    meshes: Res<Assets<Mesh>>,
    bones: Query<(&Transform, Option<&Before>)>,
) {
    for (e, c, r, old, d, profile) in &actors {
        if c.performance.is_empty() {
            if old.is_some() {
                cmds.entity(e).remove::<Score>();
            }
            continue;
        }
        let level = d.map_or("", |d| d.current.as_str());
        if !c.is_changed() && !r.is_changed() && !profile.as_ref().is_some_and(|p| p.is_changed()) && old.is_some_and(|s| s.level == level) {
            continue;
        }
        let profile = RigProfile::or_empty(profile.as_deref());
        let Some((_, mut s)) = read_score(&c.performance, profile) else {
            cmds.entity(e).remove::<Score>();
            continue;
        };
        s.level = level.into();
        for &h in &r.faces {
            if let Some(ns) =
                holders.get(h).ok().and_then(|m| m.first_mesh()).and_then(|m| meshes.get(m)).and_then(|m| m.try_morph_target_names().ok().flatten())
            {
                s.names.push((h, ns.iter().map(|n| profile.channel(n).to_owned()).collect()))
            }
        }
        // Retry while facial meshes load. Finger-only rigs need no morph targets.
        if !r.faces.is_empty() && s.names.is_empty() {
            if old.is_some() {
                cmds.entity(e).remove::<Score>();
            }
            continue;
        }
        for (n, &id) in &r.bones {
            if let Some(role) = profile.bone(n)
                && let Ok((tf, prev)) = bones.get(id)
            {
                let rest = old.and_then(|o| o.bones.iter().find(|x| x.0 == id)).map_or_else(|| prev.map_or(tf.rotation, |b| b.0), |b| b.1);
                s.bones.push((id, r.rest.get(&id).copied().unwrap_or(rest), n.clone(), role))
            }
        }
        cmds.entity(e).insert(s);
    }
}
#[derive(Component)]
pub struct Before(Quat);
pub fn restore(mut cmds: Commands, mut bones: Query<(Entity, &Before, &mut Transform)>) {
    for (e, b, mut t) in &mut bones {
        t.rotation = b.0;
        cmds.entity(e).remove::<Before>();
    }
}
#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub fn apply(
    mut cmds: Commands,
    actors: Query<(&Score, &Character, &IlTeatrinoTrack, &RigBindings, Option<&RigProfile>), Without<stage::suspend::Suspended>>,
    targets: Query<(Entity, &Name, Option<&RigBindings>)>,
    parents: Query<&ChildOf>,
    cuts: Query<&IlTeatrinoCut>,
    state: Res<ActiveCutState>,
    mut holders: Query<&mut MorphWeights>,
    mut bones: Query<&mut Transform>,
) {
    let Some(cut) = cuts.iter().find(|c| Some(&c.name) == state.cut_name.as_ref()) else { return };
    let f = state.t * cut.duration_frames.saturating_sub(1) as f32;
    for (s, c, tr, rig, profile) in &actors {
        let profile = RigProfile::or_empty(profile);
        if tr.cut != cut.name {
            continue;
        }
        let get = |k: &str| s.get(k, f);
        let speech = s.speech(f);
        let strength = speech[1..].iter().sum::<f32>();
        let closure = speech[1];
        let mut expr = [0f32; 20];
        for (i, (name, _)) in EXPRESSIONS.iter().enumerate() {
            expr[i] = get(name).max(0.)
        }
        let total = expr.iter().sum::<f32>().max(1.);
        let phase = f / 30. + c.phase() * 5.;
        let blink = get("autoBlink") * smooth(1. - ((phase + 0.12).rem_euclid(3.9) - 0.3).abs() / 0.115);
        let world = |mut e: Entity| -> Option<Transform> {
            let mut t = *bones.get(e).ok()?;
            while let Ok(p) = parents.get(e) {
                e = p.parent();
                if let Ok(a) = bones.get(e) {
                    t = a.mul_transform(t)
                }
            }
            Some(t)
        };
        let aim = s.gaze.as_ref().and_then(|v| {
            let target = match v.as_str() {
                Some("camera") => cut.sample(state.t).0,
                Some(name) => {
                    let mut m = targets.iter().filter(|(_, n, _)| n.as_str() == name);
                    let (e, _, binding) = m.next()?;
                    if m.next().is_some() {
                        return None;
                    }
                    world(binding.and_then(|b| b.bones.get("head")).copied().unwrap_or(e))?.translation
                }
                None => Vec3::from_array(serde_json::from_value(v.clone()).ok()?),
            };
            let head = world(*rig.bones.get("head")?)?;
            let eye = |n: &str| -> Option<Vec2> {
                let delta = head.rotation.inverse() * (target - world(*rig.bones.get(n)?)?.translation);
                let depth = delta.z.max(0.35);
                Some(Vec2::new(delta.x.atan2(depth) / 0.55, delta.y.atan2(depth) / 0.4).clamp(Vec2::splat(-0.85), Vec2::splat(0.85)))
            };
            let [left, right] = profile.eyes.as_ref()?;
            Some([eye(left)?, eye(right)?])
        });
        let shift = get("saccade") * ((phase * 2.4).floor() * 72.13).sin() * 0.045;
        for (h, names) in &s.names {
            let Ok(mut holder) = holders.get_mut(*h) else { continue };
            for (name, slot) in names.iter().zip(holder.weights_mut()) {
                let n = name.as_str();
                let mut x = *slot;
                if let Some(entries) = presets().get(n) {
                    for &(j, v) in entries {
                        x += expr[j] * v / total;
                    }
                }
                if n.starts_with("EyeBlink") {
                    x = x.max(blink)
                }

                let look = aim.map_or(Vec2::ZERO, |a| a[usize::from(n.ends_with("Right"))]);
                let (gx, gy) = (get("gazeX") + shift + look.x, get("gazeY") + look.y);
                x += match n {
                    "EyeLookOutLeft" | "EyeLookInRight" => gx.max(0.),
                    "EyeLookInLeft" | "EyeLookOutRight" => (-gx).max(0.),
                    "EyeLookUpLeft" | "EyeLookUpRight" => gy.max(0.),
                    "EyeLookDownLeft" | "EyeLookDownRight" => (-gy).max(0.),
                    _ => 0.,
                };
                if let Some(j) = V.iter().position(|v| *v == n) {
                    x = speech[j]
                } else if let Some(keys) = s.curves.get(n) {
                    x = sample(keys, f)
                }
                if n.starts_with("Jaw") || n == "TongueOut" {
                    x *= 1. - strength.min(1.)
                }
                if n.starts_with("Mouth") {
                    x *= 1. - strength * 0.35 - closure * 0.65
                }
                if n == "EyeWideLeft" {
                    x *= 1. - blink.max(get("EyeBlinkLeft"))
                }
                if n == "EyeWideRight" {
                    x *= 1. - blink.max(get("EyeBlinkRight"))
                }
                if x > 0. {
                    for group in &profile.exclusive_groups {
                        if group.iter().any(|k| k == n)
                            && let Some(active) = group.iter().find(|k| get(k) > 0.)
                            && active != n
                        {
                            x = 0.;
                        }
                    }
                }
                *slot = x.clamp(0., 1.);
            }
        }
        for (id, rest, n, role) in &s.bones {
            let Ok(mut t) = bones.get_mut(*id) else { continue };
            let mut q = t.rotation;
            if let Bone::Finger { left, digit: d, segment } = *role {
                let (fist, point, open, pinch) =
                    if left { (get("fistL"), get("pointL"), get("openL"), get("pinchL")) } else { (get("fistR"), get("pointR"), get("openR"), get("pinchR")) };
                let grip = s.grip.as_ref().filter(|g| g.points[usize::from(!left)].is_some());
                let hold = if grip.is_some() { get(if left { "gripL" } else { "gripR" }).clamp(0., 1.) } else { 0. };
                let gesture = |l: &str, r: &str| get(if left { l } else { r });
                let victory = gesture("victoryL", "victoryR");
                let thumb = gesture("thumbUpL", "thumbUpR");
                let relaxed = gesture("relaxedL", "relaxedR");
                let talk = gesture("talkL", "talkR");
                let curl = (relaxed * 0.22
                    + talk * d as f32 * 0.08
                    + if d != 0 { thumb } else { 0. }
                    + if d != 1 && d != 2 { victory } else { 0. }
                    + fist
                    + if d != 1 { point } else { 0. }
                    + if d <= 1 { pinch * 0.55 } else { 0. })
                .min(1.);
                let mix = (thumb + victory + relaxed + talk + fist + point + open + pinch).clamp(0., 1.);
                let angle = if d == 0 {
                    0.55
                } else if segment == 1 {
                    1.48
                } else {
                    1.05
                };
                let bend = grip.map_or(0., |g| g.bend(if segment == 0 { 0.032 } else { 0.022 }) * if d == 0 { 0.5 } else { 1. });
                let spread = if segment == 0 {
                    match d {
                        1 => 0.14 * victory,
                        2 => -0.14 * victory,
                        0 => 0.3 * pinch,
                        _ => 0.,
                    }
                } else {
                    0.
                };
                q = q.slerp(*rest, mix.max(hold)) * Quat::from_rotation_y(spread) * Quat::from_rotation_z(curl * angle * (1. - hold) + hold * bend + get(n));
            } else if *role == Bone::Hand {
                q *= Quat::from_rotation_z(get(n))
            } else if *role == Bone::Eye && (aim.is_some() || gx_active(s) || c.gaze_x != 0. || c.gaze_y != 0.) {
                q = *rest
            } else if *role == Bone::Mouth {
                q = q.slerp(*rest, if s.cues.is_empty() { strength.max(get("JawOpen")).clamp(0., 1.) } else { 1. })
            }
            if q != t.rotation {
                cmds.entity(*id).insert(Before(t.rotation));
                t.rotation = q;
            }
        }
    }
}
fn gx_active(s: &Score) -> bool {
    s.curves.contains_key("gazeX") || s.curves.contains_key("gazeY")
}
#[operator(
    id = "il_teatrino.performance.load",
    allows_undo = false,
    label = "Load performance",
    params(entity(String, doc = "Target name. Omit to use selection."), json(String, doc = "JSON document as a string")),
    description = "Replace silent tracks and viseme sequence with version 1 or 2 JSON. Empty object resets."
)]
pub fn load(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    humanoid::edit_with_profile(w, &a, |c, profile| {
        let Some((v, _)) = a.as_str("json").and_then(|raw| read_score(raw, profile)) else { return false };
        c.performance = if v == json!({}) { String::new() } else { v.to_string() };
        true
    })
}
fn key(w: &mut World, a: &OperatorParameters, name: &str, f: f32, x: f32) -> OperatorResult {
    humanoid::edit_with_profile(w, a, |c, profile| {
        let mut v = if c.performance.is_empty() {
            json!({"version":1})
        } else {
            let Some((v, _)) = read_score(&c.performance, profile) else { return false };
            v
        };
        let k = &mut v["tracks"][name];
        if k.is_null() {
            *k = json!([])
        }
        let Some(list) = k.as_array_mut() else { return false };
        list.retain(|p| num(&p[0]) != Some(f));
        list.push(json!([f, x]));
        list.sort_by(|a, b| num(&a[0]).unwrap_or_default().total_cmp(&num(&b[0]).unwrap_or_default()));
        if compile(&v, profile).is_none() {
            return false;
        }
        c.performance = v.to_string();
        true
    })
}
#[operator(
    id = "il_teatrino.performance.set_keyframe",
    allows_undo = false,
    label = "Key performance",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        channel(String, doc = "Performance channel name"),
        frame(f64, default = 0.0, doc = "Zero-based frame"),
        weight(f64, default = 1.0, doc = "Blend weight from 0 to 1")
    ),
    description = "Key a facial channel, emotion, viseme or hand gesture at an absolute cut frame."
)]
pub fn set_keyframe(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(n) = a.as_str("channel") else { return OperatorResult::Cancelled };
    key(w, &a, n, param_f32(&a, "frame", 0.), param_f32(&a, "weight", 1.))
}
#[operator(
    id = "il_teatrino.face.inspect",
    allows_undo = false,
    label = "Inspect rig",
    params(entity(String, doc = "Target name. Omit to use selection."), path(String, doc = "Output file path")),
    writes_disk,
    description = "Write named channels, bones, weights, performance JSON and the authored controls this model cannot play."
)]
pub fn inspect(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(e) = character(w, &a) else { return OperatorResult::Cancelled };
    let (Some(r), Some(c), Some(path)) = (w.get::<RigBindings>(e), w.get::<Character>(e), a.as_str("path")) else { return OperatorResult::Cancelled };
    let profile = RigProfile::or_empty(w.get(e));
    let mut morphs = Vec::new();
    let faces: Vec<_> = r
        .faces
        .iter()
        .filter_map(|e| {
            let h = w.get::<MorphWeights>(*e)?;
            let m = w.resource::<Assets<Mesh>>().get(h.first_mesh()?)?;
            let names = m.try_morph_target_names().ok()?;
            morphs.extend(names.iter().flat_map(|n| n.iter()).cloned());
            Some(json!({"names":names,"weights":h.weights()}))
        })
        .collect();
    let data = json!({
        "bones": r.bones.keys().collect::<Vec<_>>(),
        "faces": faces,
        "rig": w.get::<RigProfile>(e),
        "lod": w.get::<detail::Detail>(e).map(|d| &d.current),
        "missing_channels": channels::missing(c, profile, r, &morphs),
        "performance": serde_json::from_str::<Value>(&c.performance).ok()
    });
    if path.ends_with(".json") && jackdaw_extension::document::write_atomic(std::path::Path::new(path), data.to_string().as_bytes()).is_ok() {
        OperatorResult::Finished
    } else {
        OperatorResult::Cancelled
    }
}
#[test]
fn deterministic_cues() {
    let profile = RigProfile::default();
    let s = compile(&json!({"tracks":{"happy":[[0,0],[30,1]]},"visemes":[{"startSec":0.1,"endSec":0.4,"viseme":"PP","weight":1}]}), &profile).unwrap();
    assert_eq!(s.get("happy", 15.), 0.5);
    assert_eq!(s.speech(6.)[1], 1.);
    assert_eq!(s.speech(30.)[1], 0.);
    assert_eq!(s.speech(6.)[1], 1.);
    assert!(compile(&json!({"tracks":{"x":[[1,2]]}}), &profile).is_none())
}
fn at_cursor(w: &mut World, a: &OperatorParameters, k: &str, x: f32) -> OperatorResult {
    let state = w.resource::<ActiveCutState>();
    let (cut, t) = (state.cut_name.clone(), state.t);
    let Some(c) = w.query::<&IlTeatrinoCut>().iter(w).find(|c| Some(&c.name) == cut.as_ref()) else { return OperatorResult::Cancelled };
    key(w, a, k, (t * c.duration_frames.saturating_sub(1) as f32).round(), x)
}
#[operator(
    id = "il_teatrino.face.set_channel",
    allows_undo = false,
    label = "Key face",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        channel(String, default = "JawOpen", doc = "Performance channel name"),
        weight(f64, default = 0.3, doc = "Blend weight from 0 to 1")
    ),
    description = "Key a face channel at the current frame."
)]
pub fn set_channel(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    at_cursor(w, &a, a.as_str("channel").unwrap_or("JawOpen"), param_f32(&a, "weight", 0.3))
}
#[operator(
    id = "il_teatrino.face.set_expression",
    allows_undo = false,
    label = "Happy",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        preset(String, default = "happy", doc = "Preset name"),
        weight(f64, default = 1.0, doc = "Blend weight from 0 to 1")
    ),
    description = "Key an expression intensity."
)]
pub fn set_expression(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let n = a.as_str("preset").unwrap_or("happy");
    if !EXPRESSIONS.iter().any(|x| x.0 == n) {
        return OperatorResult::Cancelled;
    }
    at_cursor(w, &a, n, param_f32(&a, "weight", 1.))
}
#[operator(
    id = "il_teatrino.face.set_viseme",
    allows_undo = false,
    label = "Vowel aa",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        viseme(String, default = "aa", doc = "Oculus viseme name"),
        weight(f64, default = 0.7, doc = "Blend weight from 0 to 1")
    ),
    description = "Key an Oculus viseme."
)]
pub fn set_viseme(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let n = a.as_str("viseme").unwrap_or("aa");
    if !V.contains(&n) {
        return OperatorResult::Cancelled;
    }
    at_cursor(w, &a, n, param_f32(&a, "weight", 0.7))
}
#[operator(
    id = "il_teatrino.hand.gesture",
    allows_undo = false,
    label = "Point",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        gesture(String, default = "point", doc = "Gesture name"),
        side(String, default = "right", doc = "left or right"),
        weight(f64, default = 1.0, doc = "Blend weight from 0 to 1")
    ),
    description = "Key a fist, point, pinch or open gesture."
)]
pub fn gesture(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let n = a.as_str("gesture").unwrap_or("point");
    if !matches!(n, "fist" | "point" | "open" | "pinch" | "grip" | "victory" | "thumbUp" | "relaxed" | "talk") {
        return OperatorResult::Cancelled;
    }
    let side = match a.as_str("side").unwrap_or("right") {
        "left" => "L",
        "right" => "R",
        _ => return OperatorResult::Cancelled,
    };
    at_cursor(w, &a, &format!("{n}{side}"), param_f32(&a, "weight", 1.))
}
#[operator(
    id = "il_teatrino.performance.reset",
    allows_undo = false,
    label = "Clear tracks",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Clear all performance tracks on this actor."
)]
pub fn clear_tracks(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    humanoid::edit(w, &a, |c| {
        c.performance.clear();
        true
    })
}
#[operator(
    id = "il_teatrino.performance.remove_keyframe",
    allows_undo = false,
    label = "Remove key",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        channel(String, doc = "Performance channel name"),
        frame(f64, doc = "Zero-based frame")
    ),
    description = "Remove one authored channel key."
)]
pub fn remove_keyframe(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(k) = a.as_str("channel") else { return OperatorResult::Cancelled };
    let f = param_f32(&a, "frame", -1.);
    humanoid::edit_with_profile(w, &a, |c, profile| {
        let Some((mut v, _)) = read_score(&c.performance, profile) else { return false };
        let Some(keys) = v["tracks"][k].as_array_mut() else { return false };
        let len = keys.len();
        keys.retain(|p| num(&p[0]) != Some(f));
        if len == keys.len() {
            return false;
        }
        if keys.is_empty() {
            v["tracks"].as_object_mut().unwrap().remove(k);
        }
        c.performance = v.to_string();
        true
    })
}
#[operator(
    id = "il_teatrino.performance.copy",
    allows_undo = false,
    label = "Copy acting",
    params(entity(String, doc = "Target name. Omit to use selection."), source(String, doc = "Source actor name")),
    description = "Copy performance from a named character to a compatible actor."
)]
pub fn copy_acting(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(name) = a.as_str("source") else { return OperatorResult::Cancelled };
    let mut query = w.query::<(&Name, &Character)>();
    let mut found = query.iter(w).filter(|(n, _)| n.as_str() == name);
    let Some((_, from)) = found.next() else { return OperatorResult::Cancelled };
    if found.next().is_some() || from.performance.is_empty() {
        return OperatorResult::Cancelled;
    }
    let raw = from.performance.clone();
    humanoid::edit_with_profile(w, &a, |c, profile| {
        let Some((value, _)) = read_score(&raw, profile) else { return false };
        c.performance = value.to_string();
        true
    })
}
#[operator(
    id = "il_teatrino.performance.export",
    allows_undo = false,
    label = "Export acting",
    params(entity(String, doc = "Target name. Omit to use selection."), path(String, doc = "Output file path")),
    writes_disk,
    description = "Export authored silent performance JSON."
)]
pub fn export_acting(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(e) = character(w, &a) else { return OperatorResult::Cancelled };
    if let Some(c) = w.get::<Character>(e)
        && let Some((value, _)) = read_score(&c.performance, RigProfile::or_empty(w.get(e)))
        && let Some(p) = a.as_str("path")
        && p.ends_with(".json")
        && jackdaw_extension::document::write_atomic(std::path::Path::new(p), value.to_string().as_bytes()).is_ok()
    {
        OperatorResult::Finished
    } else {
        OperatorResult::Cancelled
    }
}

#[cfg(test)]
mod tests;
