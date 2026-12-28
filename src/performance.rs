mod channels;
pub mod gaze;
mod gestures;
pub mod material_slots;
mod region;
mod texture_replacement;
use super::*;
use bevy::mesh::morph::MorphWeights;
use humanoid::{IlTeatrinoCharacter as Character, RigBindings};
use il_teatrino_core::{Beat, Phase};
use il_teatrino_model::channels::{EXPRESSIONS, VISEMES as V};
use il_teatrino_model::face;
use il_teatrino_model::limits::{self, Limits, Lips};
use rig::Bone;
use serde_json::Value;
use std::collections::BTreeMap;
/// By channel: the expression, its weight there, and whether it plays on both sides alike.
type Presets = BTreeMap<String, Vec<(usize, f32, bool)>>;
fn presets() -> &'static Presets {
    static MAP: std::sync::OnceLock<Presets> = std::sync::OnceLock::new();
    MAP.get_or_init(|| {
        let mut map = Presets::new();
        for (i, (_, spec)) in EXPRESSIONS.iter().enumerate() {
            for pair in spec.split_whitespace() {
                let (k, v) = pair.split_once('=').unwrap();
                for side in ["", "Left", "Right"] {
                    map.entry(format!("{k}{side}")).or_default().push((i, v.parse().unwrap(), face::base(k) == k));
                }
            }
        }
        map
    })
}
type Curves = BTreeMap<String, Vec<(f32, f32)>>;
#[derive(Component, Default)]
pub struct Score {
    pub grip: Option<hands::grip::Grip>,
    gaze: Option<Value>,
    /// Replaces `gaze`, with its own system.
    look: Option<gaze::Gaze>,
    eyes: [gaze::EyeShapes; 2],
    curves: Curves,
    cues: Vec<(f32, f32, usize, f32)>,
    offset: f32,
    lead: f32,
    volume: f32,
    /// Poses of both hands, instead of tracks.
    pub gestures: [Vec<Beat>; 2],
    /// Keep channels that work against each other apart.
    limited: bool,
    faces: Vec<Face>,
    bones: Vec<(Entity, Quat, String, Bone)>,
    level: String,
}
struct Face {
    mesh: Entity,
    names: Vec<String>,
    /// Factors that let both sides move as far. All 1 without limits.
    balance: Vec<f32>,
    limits: Option<Limits>,
}
impl Face {
    /// `parts` are the meshes that share the weights. Hair and eyelashes can come before the face.
    fn new(entity: Entity, names: Vec<String>, parts: &[&Mesh], groups: Option<&Vec<Vec<String>>>) -> Self {
        let mut balance = vec![1.; names.len()];
        let mut limits = groups.map(|g| Limits::new(&names, g));
        if let Some(found) = &mut limits {
            let morphs: Vec<_> = parts.iter().filter_map(|m| m.try_morph_targets().ok()).collect();
            // Several shapes can play a channel. The limits count each of them, so their mean is what one counts for.
            let moves = |channel: &str| {
                let shapes: Vec<_> = (0..names.len()).filter(|i| names[*i] == channel).collect();
                let mean = |all: &[bevy::mesh::morph::MorphAttributes], count: usize, v: usize| {
                    (shapes.iter().map(|i| all[i * count + v].position).sum::<Vec3>() / shapes.len() as f32).to_array()
                };
                (!shapes.is_empty()).then(|| {
                    let of = |all: &&Vec<bevy::mesh::morph::MorphAttributes>| {
                        let count = all.len() / names.len();
                        (0..count).map(|v| mean(all, count, v)).collect::<Vec<_>>()
                    };
                    morphs.iter().flat_map(of).collect::<Vec<_>>()
                })
            };
            if let Some(jaw) = moves("JawOpen") {
                let rest: Vec<_> = parts
                    .iter()
                    .filter(|m| m.try_morph_targets().is_ok())
                    .filter_map(|m| m.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3())
                    .flatten()
                    .copied()
                    .collect();
                let lips = moves("MouthPucker").and_then(|pucker| Lips::find(&rest, &jaw, &pucker));
                if let Some(close) = moves("MouthClose")
                    && let Some(share) = limits::closing(&close.iter().zip(&jaw).map(|(c, j)| [c[1], j[1]]).collect::<Vec<_>>())
                {
                    let share = lips.as_ref().map_or(share, |lips| lips.closing(share, &rest, &jaw, &close));
                    *found = std::mem::take(found).with_closing(share);
                }
                if let (Some(lips), Some(pp)) = (lips, moves("PP")) {
                    *found = std::mem::take(found).with_room(lips.room(&rest, &jaw, &pp));
                }
            }
            let size = |i: usize| {
                let of = |all: &Vec<bevy::mesh::morph::MorphAttributes>| {
                    let count = all.len() / names.len();
                    all[i * count..(i + 1) * count].iter().map(|m| m.position.length_squared()).sum::<f32>()
                };
                morphs.iter().map(|all| of(all)).sum::<f32>().sqrt()
            };
            for (left, name) in names.iter().enumerate().filter(|(_, n)| face::base(n) != n.as_str()) {
                let Some(other) = name.strip_suffix("Left").map(|b| format!("{b}Right")) else { continue };
                if let Some(right) = names.iter().position(|n| *n == other) {
                    [balance[left], balance[right]] = limits::balance(size(left), size(right));
                }
            }
        }
        Self { mesh: entity, balance, limits, names }
    }
}
/// The faces of an actor at its current level of detail. Empty while they load.
fn faces(
    r: &RigBindings,
    profile: &RigProfile,
    limited: bool,
    holders: &Query<&MorphWeights>,
    meshes: &Assets<Mesh>,
    children: &Query<&Children>,
    primitives: &Query<&Mesh3d>,
) -> Vec<Face> {
    let read = |h: &Entity| {
        let mesh = meshes.get(holders.get(*h).ok()?.first_mesh()?)?;
        let names = mesh.try_morph_target_names().ok()??.iter().map(|n| profile.channel(n).to_owned()).collect();
        let parts: Vec<_> = children.get(*h).into_iter().flatten().filter_map(|e| meshes.get(&primitives.get(*e).ok()?.0)).collect();
        let parts = if parts.is_empty() { std::slice::from_ref(&mesh) } else { &parts };
        Some(Face::new(*h, names, parts, limited.then_some(&profile.exclusive_groups)))
    };
    r.faces.iter().filter_map(read).collect()
}
/// The faces of an actor without a performance whose `face.set` weights have limits.
#[derive(Component)]
pub struct Limited {
    faces: Vec<Face>,
    level: String,
}
/// Keep the weights of `face.set` apart. A performance has limits of its own.
pub fn limit(actors: Query<&Limited, Without<stage::suspend::Suspended>>, mut holders: Query<&mut MorphWeights>) {
    let _time = metrics::clock(metrics::Part::Faces);
    for face in actors.iter().flat_map(|a| &a.faces) {
        if let (Ok(mut holder), Some(limits)) = (holders.get_mut(face.mesh), &face.limits) {
            limits.apply(holder.weights_mut());
        }
    }
}
/// What an operator starts a score with.
pub(crate) fn fresh() -> Value {
    json!({"version": 3, "faceLimits": true})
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
pub fn read_score(raw: &str, profile: &RigProfile) -> Option<(Value, Score)> {
    check_score(raw, profile).ok()
}
/// The same, or what is wrong with the score.
pub fn check_score(raw: &str, profile: &RigProfile) -> Result<(Value, Score), String> {
    let mut v: Value = serde_json::from_str(raw).map_err(|e| format!("this is not JSON: {e}"))?;
    if (v.get("version").is_none() || v["version"] == 1) && v.get("grip").is_some() {
        let path = v["grip"]["path"].as_str().filter(|p| !p.starts_with('/') && !p.ends_with('/')).ok_or("grip: path must name a model in the project")?;
        // Older files allowed redundant separators and current-directory
        // segments. Keep '..' intact so project_model still rejects traversal.
        let path = path.split('/').filter(|s| !matches!(*s, "" | ".")).collect::<Vec<_>>().join("/");
        v["grip"]["path"] = Value::String(path);
        v["version"] = json!(2);
    }
    let score = compile(&v, profile)?;
    Ok((v, score))
}

fn compile(v: &Value, profile: &RigProfile) -> Result<Score, String> {
    let mut s = Score::default();
    v.as_object().ok_or("a performance is a JSON object")?;
    let needs = |field: &str, version: i32| format!("{field} needs version {version}");
    if let Some(target) = v.get("gaze") {
        if !target.is_string() && serde_json::from_value::<[f32; 3]>(target.clone()).is_err() {
            return Err("gaze must be camera, a name or three numbers".into());
        }
        s.gaze = Some(target.clone());
    }
    if v.get("version").is_some() && ![1, 2, 3].iter().any(|n| v["version"] == *n) {
        return Err("version must be 1, 2 or 3".into());
    }
    if let Some(g) = v.get("grip") {
        if v["version"] != 3 && (v["version"] != 2 || hands::grip::Grip::is_new(g)) {
            return Err(needs("a grip with shapes, holds or carry", 3));
        }
        s.grip = Some(hands::grip::parse(g).map_err(|e| format!("grip: {e}"))?);
    }
    if v.get("look").is_some() || v.get("eyes").is_some() {
        if v["version"] != 3 {
            return Err(needs("look or eyes", 3));
        }
        s.look = Some(gaze::parse(v.get("look"), v.get("eyes"), v.get("gaze"))?);
    }
    if let Some(limited) = v.get("faceLimits") {
        if v["version"] != 3 {
            return Err(needs("faceLimits", 3));
        }
        s.limited = limited.as_bool().ok_or("faceLimits must be true or false")?;
    }
    if let Some(g) = v.get("gestures") {
        if v["version"] != 3 {
            return Err(needs("gestures", 3));
        }
        s.gestures = gestures::parse(g).map_err(|e| format!("gestures: {e}"))?;
    }
    let opt = |k: &str, d| v.get(k).map_or(Ok(d), |v| num(v).ok_or_else(|| format!("{k} is not a number")));
    s.offset = opt("offsetSec", 0.)?;
    s.lead = opt("anticipation", 0.04)?.clamp(0., 0.2);
    s.volume = opt("intensity", 1.)?.clamp(0., 1.);
    let duration = opt("durationSec", f32::MAX)?;
    if let Some(a) = v.get("visemes") {
        for (i, c) in a.as_array().ok_or("visemes is not a list")?.iter().enumerate() {
            let at = |e: &str| format!("viseme {i}: {e}");
            let start = num(&c["startSec"]).ok_or_else(|| at("startSec is missing"))?;
            let end = num(&c["endSec"]).ok_or_else(|| at("endSec is missing"))?;
            if start < 0. || end <= start || end > duration || s.cues.last().is_some_and(|x| x.1 > start) {
                return Err(at("it overlaps the one before, ends before it starts or is beyond durationSec"));
            }
            let shape = V.iter().position(|n| Some(*n) == c["viseme"].as_str()).ok_or_else(|| at(&format!("viseme must be one of {}", V.join(", "))))?;
            s.cues.push((start, end, shape, unit(&c["weight"]).ok_or_else(|| at("weight must be from 0 to 1"))?))
        }
    }
    if let Some(a) = v.get("tracks") {
        for (k, keys) in a.as_object().ok_or("tracks is not an object")? {
            let at = |e: &str| format!("track {k}: {e}");
            let name = profile.channel(k);
            if name.is_empty() || s.curves.contains_key(name) {
                return Err(at("another track plays the same channel, or it has no name"));
            }
            let signed = k.starts_with("gaze") || matches!(profile.bone(k), Some(Bone::Hand | Bone::Finger { .. }));
            let curve = s.curves.entry(name.into()).or_default();
            for pair in keys.as_array().ok_or_else(|| at("it is not a list of keys"))? {
                let (Some(f), Some(x)) = (num(&pair[0]), num(&pair[1])) else { return Err(at("a key is a frame and a weight")) };
                if x.abs() > 1. || (x < 0. && !signed) {
                    return Err(at(&format!("the weight {x} must be from {} to 1", if signed { -1 } else { 0 })));
                }
                if f < 0. || curve.last().is_some_and(|p| p.0 >= f) {
                    return Err(at("frames must increase, from 0 on"));
                }
                curve.push((f, x))
            }
            if curve.is_empty() {
                return Err(at("it has no keys"));
            }
        }
    }
    // A hand has either kind of gesture.
    if (0..2).any(|i| !s.gestures[i].is_empty() && gestures::has_tracks(|k| s.curves.contains_key(k), i)) {
        return Err("a hand cannot have gestures and old gesture tracks".into());
    }
    // Holds and tracks would both move the hand.
    if s.grip.as_ref().is_some_and(|g| g.timed()) && ["gripL", "gripR"].iter().any(|k| s.curves.contains_key(*k)) {
        return Err("a grip cannot have holds or carry and gripL or gripR tracks".into());
    }
    Ok(s)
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
    fn old_target(&self) -> Option<&str> {
        self.gaze.as_ref()?.as_str().filter(|name| *name != "camera")
    }
    /// Names of the actors and objects this performance looks at, at a frame.
    pub(crate) fn gaze_targets(&self, frame: f32) -> impl Iterator<Item = &str> {
        self.old_target().into_iter().chain(self.look.iter().flat_map(move |gaze| gaze.names(frame)))
    }
    /// The same for all frames.
    fn gaze_names(&self) -> impl Iterator<Item = &str> {
        self.old_target().into_iter().chain(self.look.iter().flat_map(|gaze| &gaze.looks).filter_map(|(_, target)| target.name()))
    }
    /// The new gaze, if anything moves the eyes. Limits alone leave them to the clip.
    fn aims(&self, c: &Character) -> Option<&gaze::Gaze> {
        let moved = || ["gazeX", "gazeY", "saccade"].iter().chain(gaze::TRACKS.as_flattened()).any(|k| self.curves.contains_key(*k));
        self.look.as_ref().filter(|gaze| !gaze.looks.is_empty() || c.gaze_x != 0. || c.gaze_y != 0. || moved())
    }
    pub fn gaze_limits(&self) -> gaze::Degrees {
        gaze::Degrees(self.look.as_ref().map(|gaze| gaze.limits).unwrap_or_default())
    }
    /// Small deterministic jumps of both eyes, as a part of their range.
    fn saccade(&self, c: &Character, f: f32) -> f32 {
        self.get("saccade", f) * (((f / 30. + c.phase() * 5.) * 2.4).floor() * 72.13).sin() * 0.045
    }
    pub fn get(&self, k: &str, f: f32) -> f32 {
        self.curves.get(k).map_or(0., |c| sample(c, f))
    }
    /// The mean of both sides, for a morph that has none. None if neither is keyed.
    fn both_sides(&self, name: &str, f: f32) -> Option<f32> {
        if !name.starts_with(char::is_uppercase) || face::base(name) != name {
            return None;
        }
        let sides = ["Left", "Right"].map(|side| self.curves.get(&format!("{name}{side}")).map(|keys| sample(keys, f)));
        (sides != [None; 2]).then(|| sides.map(|v| v.unwrap_or(0.)).iter().sum::<f32>() / 2.)
    }
    /// How far a hand is in its grip. `closeL` and `closeR` close the digits less than the hand reaches.
    pub fn grip_phase(&self, i: usize, f: f32) -> Phase {
        let Some(g) = self.grip.as_ref().filter(|g| g.has(i)) else { return Phase::default() };
        let close = ["closeL", "closeR"][i];
        let close = self.curves.contains_key(close).then(|| self.get(close, f).clamp(0., 1.));
        if g.timed() {
            let mut phase = g.hold(i, f).map(|h| h.phase(f)).unwrap_or_default();
            phase.oppose *= close.unwrap_or(1.);
            phase.close *= close.unwrap_or(1.);
            return phase;
        }
        let grip = self.get(["gripL", "gripR"][i], f).clamp(0., 1.);
        Phase::even(grip, close.unwrap_or(grip))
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
/// The meshes whose morph names the rig profile knows.
#[derive(Component)]
pub struct Learned(Vec<AssetId<Mesh>>);
/// Map morph names of a known convention that the model's tag does not list, so that the same score plays on more faces.
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub fn learn(
    mut cmds: Commands,
    actors: Query<(Entity, &RigBindings, Option<Ref<RigProfile>>, Option<&Learned>), With<Character>>,
    holders: Query<&MorphWeights>,
    meshes: Res<Assets<Mesh>>,
) {
    for (e, rig, profile, learned) in &actors {
        let faces: Vec<_> = rig.faces.iter().filter_map(|e| holders.get(*e).ok()?.first_mesh()).collect();
        let ids: Vec<_> = faces.iter().map(|m| m.id()).collect();
        if faces.is_empty() || (learned.is_some_and(|l| l.0 == ids) && !profile.as_ref().is_some_and(|p| p.is_changed())) {
            continue;
        }
        // Try again while a face is loading.
        let Some(loaded) = faces.iter().map(|m| meshes.get(*m)).collect::<Option<Vec<_>>>() else { continue };
        let names = loaded.iter().filter_map(|m| m.try_morph_target_names().ok().flatten()).flatten().map(String::as_str);
        let mut known = RigProfile::or_empty(profile.as_deref()).clone();
        if known.learn(names) {
            cmds.entity(e).insert(known);
        }
        cmds.entity(e).insert(Learned(ids));
    }
}
#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub fn bind(
    mut cmds: Commands,
    actors: Query<(Entity, Ref<Shown<Character>>, Ref<RigBindings>, Option<&Score>, Option<&detail::Detail>, Option<Ref<RigProfile>>, Option<&Limited>)>,
    holders: Query<&MorphWeights>,
    meshes: Res<Assets<Mesh>>,
    bones: Query<(&Transform, Option<&Before>)>,
    children: Query<&Children>,
    primitives: Query<&Mesh3d>,
    skins: gaze::Skins,
) {
    for (e, c, r, old, d, profile, limited) in &actors {
        let level = d.map_or("", |d| d.current.as_str());
        let alone = c.performance.is_empty() && c.face_limits;
        if limited.is_some() && !alone {
            cmds.entity(e).remove::<Limited>();
        }
        if alone && (r.is_changed() || profile.as_ref().is_some_and(|p| p.is_changed()) || limited.is_none_or(|l| l.level != level)) {
            // Try again while a face is loading.
            let faces = faces(&r, RigProfile::or_empty(profile.as_deref()), true, &holders, &meshes, &children, &primitives);
            if faces.len() == r.faces.len() {
                cmds.entity(e).insert(Limited { faces, level: level.into() });
            }
        }
        if c.performance.is_empty() {
            if old.is_some() {
                cmds.entity(e).remove::<Score>();
            }
            continue;
        }
        if !c.is_changed() && !r.is_changed() && !profile.as_ref().is_some_and(|p| p.is_changed()) && old.is_some_and(|s| s.level == level) {
            continue;
        }
        let profile = RigProfile::or_empty(profile.as_deref());
        let Some((_, mut s)) = read_score(&c.performance, profile) else {
            cmds.entity(e).remove::<Score>();
            continue;
        };
        s.level = level.into();
        s.faces = faces(&r, profile, s.limited, &holders, &meshes, &children, &primitives);
        // Retry while facial meshes load. Finger-only rigs need no morph targets.
        if !r.faces.is_empty() && s.faces.is_empty() {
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
        if s.look.is_some() {
            let eyes = profile.eyes.as_ref().map_or([None; 2], |names| names.each_ref().map(|n| r.bones.get(n).copied()));
            let mut parts = vec![];
            for face in &s.faces {
                // The mesh can also be on the entity with the weights.
                for child in children.get(face.mesh).into_iter().flatten().copied().chain([face.mesh]) {
                    let Some(mesh) = primitives.get(child).ok().and_then(|m| meshes.get(&m.0)) else { continue };
                    if mesh.try_morph_targets().is_err() {
                        continue;
                    }
                    parts.push(gaze::Part { mesh, names: &face.names, eyes: eyes.map(|eye| skins.place(child, eye?, e, &r)) });
                }
            }
            s.eyes = gaze::measure(&parts, eyes.map(|eye| eye.is_some()));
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
    actors: Query<
        (&Score, &Shown<Character>, &Shown<IlTeatrinoTrack>, &RigBindings, Option<&RigProfile>, Option<&hands::HandRig>),
        Without<stage::suspend::Suspended>,
    >,
    targets: Query<(Entity, &Name, Option<&RigBindings>)>,
    parents: Query<&ChildOf>,
    cuts: Query<&IlTeatrinoCut>,
    state: Res<ActiveCutState>,
    mut holders: Query<&mut MorphWeights>,
    mut bones: Query<&mut Transform>,
) {
    let Some(cut) = cuts.iter().find(|c| Some(&c.name) == state.cut_name.as_ref()) else { return };
    let f = state.t * cut.duration_frames.saturating_sub(1) as f32;
    for (s, c, tr, rig, profile, hands) in &actors {
        let profile = RigProfile::or_empty(profile);
        if tr.cut != cut.name {
            continue;
        }
        let get = |k: &str| s.get(k, f);
        let grips = [0, 1].map(|i| s.grip_phase(i, f));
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
        let aim = s.gaze.as_ref().filter(|_| s.look.is_none()).and_then(|v| {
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
        let shift = s.saccade(c, f);
        // How far the jaw is open, for its joints.
        let mut jaw = 0f32;
        let time = metrics::clock(metrics::Part::Faces);
        for face in &s.faces {
            let Ok(mut holder) = holders.get_mut(face.mesh) else { continue };
            for ((name, slot), side) in face.names.iter().zip(holder.weights_mut()).zip(&face.balance) {
                let n = name.as_str();
                let mut x = *slot;
                if let Some(entries) = presets().get(n) {
                    for &(j, v, both) in entries {
                        let weight = expr[j] * v / total;
                        x += if both { limits::balanced(weight, *side) } else { weight };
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
                    // Shapes for both eyes.
                    "EyeLookLeft" => gx.max(0.),
                    "EyeLookRight" => (-gx).max(0.),
                    "EyeLookUp" => gy.max(0.),
                    "EyeLookDown" => (-gy).max(0.),
                    _ => 0.,
                };
                if let Some(j) = V.iter().position(|v| *v == n) {
                    x = speech[j]
                } else if let Some(keys) = s.curves.get(n) {
                    x = sample(keys, f)
                } else if let Some(keyed) = s.both_sides(n, f) {
                    x = keyed
                }
                if n.starts_with("Jaw") || n == "TongueOut" {
                    x *= 1. - strength.min(1.)
                }
                if n.starts_with("Mouth") {
                    x *= 1. - strength * 0.35 - closure * 0.65
                }
                // With limits, any blink counts, not only a keyed one.
                if n == "EyeWideLeft" && face.limits.is_none() {
                    x *= 1. - blink.max(get("EyeBlinkLeft"))
                }
                if n == "EyeWideRight" && face.limits.is_none() {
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
            if let Some(limits) = &face.limits {
                jaw = jaw.max(limits.apply(holder.weights_mut()));
            }
        }
        drop(time);
        let poses = [0, 1].map(|i| il_teatrino_core::gesture::at(&s.gestures[i], f, |g| hands.map_or(g.bends(), |h| h.gesture(i, g))));
        for part in [metrics::Part::Faces, metrics::Part::Hands] {
            let _time = metrics::clock(part);
            // The eyes and the jaw count as the face.
            let own = |role: &Bone| matches!(role, Bone::Eye | Bone::Mouth) == matches!(part, metrics::Part::Faces);
            for (id, rest, n, role) in s.bones.iter().filter(|b| own(&b.3)) {
                let Ok(mut t) = bones.get_mut(*id) else { continue };
                let mut q = t.rotation;
                if let Bone::Finger { left, digit: d, segment } = *role {
                    let (fist, point, open, pinch) = if left {
                        (get("fistL"), get("pointL"), get("openL"), get("pinchL"))
                    } else {
                        (get("fistR"), get("pointR"), get("openR"), get("pinchR"))
                    };
                    let phase = grips[usize::from(!left)];
                    let hold = phase.open;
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
                    let held = hands.map_or(Quat::IDENTITY, |h| {
                        Quat::IDENTITY.slerp(h.hold(usize::from(!left), d, segment), if (d, segment) == (0, 0) { phase.oppose } else { phase.close })
                    });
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
                    q = if let Some(pose) = &poses[usize::from(!left)] {
                        let (weight, bends) = pose[d];
                        let turn = hands.map_or(Quat::IDENTITY, |h| h.hand(usize::from(!left)).digit(d, bends)[segment]);
                        q.slerp(*rest * turn, weight).slerp(*rest, hold) * held * Quat::from_rotation_z(get(n))
                    } else {
                        q.slerp(*rest, mix.max(hold)) * held * Quat::from_rotation_y(spread) * Quat::from_rotation_z(curl * angle * (1. - hold) + get(n))
                    };
                } else if *role == Bone::Hand {
                    q *= Quat::from_rotation_z(get(n))
                } else if *role == Bone::Eye && (aim.is_some() || s.aims(c).is_some() || gx_active(s) || c.gaze_x != 0. || c.gaze_y != 0.) {
                    q = *rest
                } else if *role == Bone::Mouth {
                    // The clip's jaw and the morphs would add up. A quarter open is enough for the morphs to take over.
                    let open = strength.max(get("JawOpen")).max(jaw * 4.);
                    q = q.slerp(*rest, if s.cues.is_empty() { open.clamp(0., 1.) } else { 1. })
                }
                if q != t.rotation {
                    cmds.entity(*id).insert(Before(t.rotation));
                    t.rotation = q;
                }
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
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        json(String, doc = "JSON document as a string")
    ),
    description = "Replace silent tracks and viseme sequence with version 1, 2 or 3 JSON. Empty object resets."
)]
pub fn load(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    humanoid::edit_performance(w, &a, "performance", |_, profile| {
        let (v, _) = check_score(a.as_str("json").ok_or("json is missing")?, profile)?;
        Ok(if v == json!({}) { String::new() } else { v.to_string() })
    })
}
fn key(w: &mut World, a: &OperatorParameters, name: &str, f: f32, x: f32) -> OperatorResult {
    humanoid::edit_performance(w, a, "key", |old, profile| {
        let mut v = if old.is_empty() { fresh() } else { check_score(old, profile)?.0 };
        // The tracks of one eye belong to the new gaze.
        if gaze::TRACKS.as_flattened().contains(&name) && v.get("look").is_none() && v.get("eyes").is_none() {
            v["eyes"] = json!({});
            v["version"] = json!(3);
        }
        let k = &mut v["tracks"][name];
        if k.is_null() {
            *k = json!([])
        }
        let list = k.as_array_mut().ok_or("the track is not a list")?;
        list.retain(|p| num(&p[0]) != Some(f));
        list.push(json!([f, x]));
        list.sort_by(|a, b| num(&a[0]).unwrap_or_default().total_cmp(&num(&b[0]).unwrap_or_default()));
        compile(&v, profile)?;
        Ok(v.to_string())
    })
}
#[operator(
    id = "il_teatrino.performance.set_keyframe",
    allows_undo = false,
    label = "Key performance",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        channel(String, doc = "Performance channel name"),
        frame(f64, default = 0.0, doc = "Zero-based frame"),
        weight(f64, default = 1.0, doc = "Blend weight from 0 to 1")
    ),
    description = "Key a facial channel, emotion, viseme or hand gesture at an absolute cut frame. gazeXL, gazeYL, gazeXR and gazeYR turn one eye, from -1 to 1 of its range."
)]
pub fn set_keyframe(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(n) = a.as_str("channel") else { return refused(w, "key", "channel is missing") };
    key(w, &a, n, param_f32(&a, "frame", 0.), param_f32(&a, "weight", 1.))
}
pub fn hand_tracks(score: Option<&Score>, hand: usize, frame: f32) -> Vec<(String, f32)> {
    score.map(|s| gestures::playing(s, hand, frame)).unwrap_or_default()
}
/// The morphs of an actor at its current level of detail.
pub fn morphs(w: &World, e: Entity) -> Vec<String> {
    let (Some(r), Some(meshes)) = (w.get::<RigBindings>(e), w.get_resource::<Assets<Mesh>>()) else { return vec![] };
    let names = r.faces.iter().filter_map(|e| meshes.get(w.get::<MorphWeights>(*e)?.first_mesh()?)?.try_morph_target_names().ok()?);
    names.flatten().cloned().collect()
}
/// What the actor cannot play, from its rig, its face and the names it looks at.
pub fn missing(w: &mut World, e: Entity) -> Vec<String> {
    let (Some(r), Some(c)) = (w.get::<RigBindings>(e), w.get::<Shown<Character>>(e)) else { return vec![] };
    let mut found = channels::missing(c, RigProfile::or_empty(w.get(e)), r, &morphs(w, e));
    found.extend(gaze::lost(w, e));
    found
}
#[operator(
    id = "il_teatrino.face.inspect",
    allows_undo = false,
    label = "Inspect rig",
    params(entity(String, doc = "Target name. Omit to use selection."), path(String, doc = "Output file path")),
    writes_disk,
    description = "Write named channels, bones, weights, performance JSON, which morph plays each channel, what each expression lacks, and the authored controls this model cannot play."
)]
pub fn inspect(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(e) = one_actor(w, &a, "inspect") else { return OperatorResult::Cancelled };
    let (Some(r), Some(c)) = (w.get::<RigBindings>(e), w.get::<Shown<Character>>(e)) else { return refused(w, "inspect", NOT_READY) };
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
    let mut data = json!({
        "cut": cuts::origin(w, e),
        "bones": r.bones.keys().collect::<Vec<_>>(),
        "faces": faces,
        "rig": w.get::<RigProfile>(e),
        "lod": w.get::<detail::Detail>(e).map(|d| &d.current),
        "face": face::FaceProfile::new(morphs.iter().map(String::as_str), profile),
        "performance": serde_json::from_str::<Value>(&c.performance).ok()
    });
    data["missing_channels"] = json!(missing(w, e));
    write_json(w, &a, "inspect", &data)
}
#[test]
fn deterministic_cues() {
    let profile = RigProfile::default();
    let s = compile(&json!({"tracks":{"happy":[[0,0],[30,1]]},"visemes":[{"startSec":0.1,"endSec":0.4,"viseme":"PP","weight":1}]}), &profile).unwrap();
    assert_eq!(s.get("happy", 15.), 0.5);
    assert_eq!(s.speech(6.)[1], 1.);
    assert_eq!(s.speech(30.)[1], 0.);
    assert_eq!(s.speech(6.)[1], 1.);
    assert!(compile(&json!({"tracks":{"x":[[1,2]]}}), &profile).is_err())
}
fn expressions() -> String {
    EXPRESSIONS.iter().map(|e| e.0).collect::<Vec<_>>().join(", ")
}
/// The frame for a command that works at the playhead. A frame of the playhead means nothing in another cut.
pub(crate) fn cursor_for(w: &mut World, a: &OperatorParameters) -> Result<f32, String> {
    let frame = cursor(w).ok_or(NO_CUT)?;
    match a.as_str("cut").filter(|c| !matches!(*c, "" | "scene")) {
        Some(name) if Some(cuts::find(w, name)?) != cuts::active(w)? => {
            Err(format!("this command works at the playhead. Show the cut {name} with cut.apply first"))
        }
        _ => Ok(frame),
    }
}
/// The frame that the active cut shows.
pub(crate) fn cursor(w: &mut World) -> Option<f32> {
    let state = w.resource::<ActiveCutState>();
    let (cut, t) = (state.cut_name.clone(), state.t);
    let c = w.query::<&IlTeatrinoCut>().iter(w).find(|c| Some(&c.name) == cut.as_ref())?;
    Some((t * c.duration_frames.saturating_sub(1) as f32).round())
}
fn at_cursor(w: &mut World, a: &OperatorParameters, k: &str, x: f32) -> OperatorResult {
    let frame = match cursor_for(w, a) {
        Ok(frame) => frame,
        Err(reason) => return refused(w, "key", &reason),
    };
    key(w, a, k, frame, x)
}
#[operator(
    id = "il_teatrino.face.set_channel",
    allows_undo = false,
    label = "Key face",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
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
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        preset(String, default = "happy", doc = "Preset name"),
        weight(f64, default = 1.0, doc = "Blend weight from 0 to 1")
    ),
    description = "Key an expression intensity."
)]
pub fn set_expression(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let n = a.as_str("preset").unwrap_or("happy");
    if !EXPRESSIONS.iter().any(|x| x.0 == n) {
        return refused(w, "expression", &format!("there is no {n}. Use {}", expressions()));
    }
    at_cursor(w, &a, n, param_f32(&a, "weight", 1.))
}
#[operator(
    id = "il_teatrino.face.set_viseme",
    allows_undo = false,
    label = "Vowel aa",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        viseme(String, default = "aa", doc = "Oculus viseme name"),
        weight(f64, default = 0.7, doc = "Blend weight from 0 to 1")
    ),
    description = "Key an Oculus viseme."
)]
pub fn set_viseme(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let n = a.as_str("viseme").unwrap_or("aa");
    if !V.contains(&n) {
        return refused(w, "viseme", &format!("there is no {n}. Use {}", V.join(", ")));
    }
    at_cursor(w, &a, n, param_f32(&a, "weight", 0.7))
}
#[operator(
    id = "il_teatrino.hand.gesture",
    allows_undo = false,
    label = "Point",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        gesture(String, default = "point", doc = "relaxed, open, fist, point, pinch, thumbUp, victory, talk, present, cylinder, precision, phone or write"),
        side(String, default = "right", doc = "left, right or both"),
        weight(f64, default = 1.0, doc = "From the clip (0) to the gesture (1)"),
        ease(f64, doc = "Frames to get there, before this frame. 10 if omitted")
    ),
    description = "Key a hand gesture at the current frame. The hand reaches it in the frames before. A hand with older gesture tracks keeps using those."
)]
pub fn gesture(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let hands: &[usize] = match a.as_str("side").unwrap_or("right") {
        "left" => &[0],
        "right" => &[1],
        "both" => &[0, 1],
        _ => return refused(w, "gesture", "side must be left, right or both"),
    };
    let frame = match cursor_for(w, &a) {
        Ok(frame) => frame,
        Err(reason) => return refused(w, "gesture", &reason),
    };
    let ease = a.as_float("ease").map(|v| v as f32);
    let name = a.as_str("gesture").unwrap_or("point");
    humanoid::edit_performance(w, &a, "gesture", |old, profile| gestures::key(old, profile, hands, name, frame, param_f32(&a, "weight", 1.), ease))
}
#[operator(
    id = "il_teatrino.performance.reset",
    allows_undo = false,
    label = "Clear tracks",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        region(String, doc = "face, eyes, left_hand, right_hand or grip. The whole performance if omitted")
    ),
    description = "Clear all performance tracks on this actor, or only one region, with what face.set, hand.finger and hand.wrist saved for it. contact.set and other joints stay."
)]
pub fn clear_tracks(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    match a.as_str("region") {
        None => humanoid::edit(w, &a, "reset", |c| {
            c.performance.clear();
            Ok(())
        }),
        Some(name) => match region::Region::parse(name) {
            Some(region) => region::clear(w, &a, region),
            None => refused(w, "reset", &format!("{name} is not a region. Use {}", region::NAMES.join(", "))),
        },
    }
}
#[operator(
    id = "il_teatrino.face.blend",
    allows_undo = false,
    label = "Blend expressions",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        mix(String, doc = "Expressions with weights from 0 to 1, as happy=0.6;surprised=0.3. If they add up to more than 1, they share it"),
        ease(f64, default = 10.0, doc = "Frames to get there, before this frame")
    ),
    description = "Key a mix of expressions at the current frame. Every other expression fades out in the same frames. neutral=1 fades all of them out."
)]
pub fn blend_expressions(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let frame = cursor_for(w, &a);
    humanoid::edit_performance(w, &a, "blend", |old, profile| blend(old, profile, a.as_str("mix").ok_or("mix is missing")?, frame?, param_f32(&a, "ease", 10.)))
}
/// Key a mix of expressions at a frame, and let the others go.
fn blend(old: &str, profile: &RigProfile, mix: &str, frame: f32, ease: f32) -> Result<String, String> {
    if !(0. ..f32::INFINITY).contains(&ease) {
        return Err("ease must be 0 or more frames".into());
    }
    let mut wanted = BTreeMap::new();
    for pair in mix.split(';').map(str::trim).filter(|p| !p.is_empty()) {
        let (name, weight) = pair.split_once('=').ok_or_else(|| format!("{pair} is not a name with a weight, as happy=0.6"))?;
        let name = EXPRESSIONS.iter().map(|e| e.0).find(|e| *e == name.trim()).ok_or_else(|| format!("there is no {name}. Use {}", expressions()))?;
        let weight = weight.trim().parse().ok().filter(|v| (0.0..=1.).contains(v)).ok_or_else(|| format!("the weight of {name} must be from 0 to 1"))?;
        if wanted.insert(name, weight).is_some() {
            return Err(format!("{name} is there twice"));
        }
    }
    if wanted.is_empty() {
        return Err("mix names no expression. Use neutral=1 for none".into());
    }
    let (mut v, score) = if old.is_empty() { (fresh(), Score::default()) } else { check_score(old, profile)? };
    for (name, _) in EXPRESSIONS {
        let given = wanted.get(name).copied();
        let empty = vec![];
        let keys = score.curves.get(*name).unwrap_or(&empty);
        // Start from what plays now, but not before a key that is already in between.
        let last = keys.iter().rev().map(|k| k.0).find(|f| *f < frame);
        let start = (frame - ease).max(last.unwrap_or(0.)).clamp(0., frame);
        let [from, now] = [start, frame].map(|f| score.get(name, f));
        if given.is_none() && from == 0. && now == 0. {
            continue;
        }
        let mut keys = keys.clone();
        keys.retain(|k| k.0 != frame);
        if start < frame && !keys.iter().any(|k| k.0 == start) {
            keys.push((start, from));
        }
        keys.push((frame, given.unwrap_or(0.)));
        keys.sort_by(|a, b| a.0.total_cmp(&b.0));
        // The document may name the channel in another way.
        let track = v["tracks"].as_object().and_then(|t| t.keys().find(|k| profile.channel(k) == *name)).cloned().unwrap_or_else(|| (*name).to_owned());
        v["tracks"][track] = json!(keys);
    }
    compile(&v, profile)?;
    Ok(v.to_string())
}
#[operator(
    id = "il_teatrino.performance.remove_keyframe",
    allows_undo = false,
    label = "Remove key",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        channel(String, doc = "Performance channel name, look, or gestures.L or gestures.R"),
        frame(f64, doc = "Zero-based frame")
    ),
    description = "Remove one authored channel or gesture key."
)]
pub fn remove_keyframe(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(k) = a.as_str("channel") else { return refused(w, "key", "channel is missing") };
    let f = param_f32(&a, "frame", -1.);
    humanoid::edit_performance(w, &a, "key", |old, profile| without_key(old, profile, k, f).ok_or_else(|| format!("{k} has no key at frame {f}")))
}
fn without_key(performance: &str, profile: &RigProfile, channel: &str, frame: f32) -> Option<String> {
    let (mut v, _) = read_score(performance, profile)?;
    // Gestures have their own list for each hand.
    let (group, name) = channel.split_once('.').filter(|(g, hand)| *g == "gestures" && matches!(*hand, "L" | "R")).unwrap_or(("tracks", channel));
    if channel == "look" {
        let keys = v["look"].as_array_mut()?;
        let len = keys.len();
        keys.retain(|k| num(&k["frame"]) != Some(frame));
        if len == keys.len() {
            return None;
        }
        if keys.is_empty() {
            v.as_object_mut()?.remove("look");
            // Tracks of one eye need one of the two fields.
            if v["eyes"].is_null() && gaze::TRACKS.as_flattened().iter().any(|k| v["tracks"].get(*k).is_some()) {
                v["eyes"] = json!({});
            }
        }
        let v = v.to_string();
        return read_score(&v, profile).map(|_| v);
    }
    let keys = v[group][name].as_array_mut()?;
    let len = keys.len();
    keys.retain(|p| num(p.get("frame").unwrap_or(&p[0])) != Some(frame));
    if len == keys.len() {
        return None;
    }
    if keys.is_empty() {
        v[group].as_object_mut()?.remove(name);
    }
    // The other hand may mirror this one.
    let v = v.to_string();
    read_score(&v, profile).map(|_| v)
}
#[operator(
    id = "il_teatrino.performance.copy",
    allows_undo = false,
    label = "Copy acting",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        source(String, doc = "Source actor name")
    ),
    description = "Copy performance from a named character to a compatible actor."
)]
pub fn copy_acting(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(name) = a.as_str("source") else { return refused(w, "copy", "source is missing") };
    cuts::aim(w, &a);
    let mut query = w.query_filtered::<(&Name, Entity), With<Character>>();
    let mut found = query.iter(w).filter(|(n, _)| n.as_str() == name);
    let found = (found.next(), found.next());
    let raw = match found {
        (Some((_, from)), None) => cuts::read::<Character>(w, from).map(|c| c.performance).unwrap_or_default(),
        (None, _) => return refused(w, "copy", &format!("there is no actor {name}")),
        _ => return refused(w, "copy", &format!("several actors are named {name}")),
    };
    humanoid::edit_performance(w, &a, "copy", |_, profile| {
        if raw.is_empty() {
            return Err(format!("{name} has no performance"));
        }
        // The names of fingers and shapes belong to the actor that gets it.
        Ok(check_score(&raw, profile)?.0.to_string())
    })
}
#[operator(
    id = "il_teatrino.performance.export",
    allows_undo = false,
    label = "Export acting",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        path(String, doc = "Output file path")
    ),
    writes_disk,
    description = "Export authored silent performance JSON."
)]
pub fn export_acting(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(e) = one_actor(w, &a, "export") else { return OperatorResult::Cancelled };
    let raw = cuts::read::<Character>(w, e).map(|c| c.performance).unwrap_or_default();
    if raw.is_empty() {
        return refused(w, "export", "the actor has no performance");
    }
    match check_score(&raw, RigProfile::or_empty(w.get(e))) {
        Ok((value, _)) => write_json(w, &a, "export", &value),
        Err(reason) => refused(w, "export", &reason),
    }
}

#[cfg(test)]
mod reliability;
#[cfg(test)]
mod tests;
