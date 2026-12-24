//! Measure clips and heads on every avatar of the Rocketbox release: `motion RELEASE PACK REPORT.json`.
//!
//! RELEASE holds the unpacked `mid`, `full` and `animations` archives. PACK is the packed `v2` folder.
use glam::DVec3;
use il_teatrino_core::CanonicalBone as Bone;
use model_tools::Result;
use model_tools::canonicalize::canonicalize;
use model_tools::document::{Model, list};
use model_tools::motion::{Body, Patch, Performance, eye_movement, sliding};
use model_tools::optimize::clips::joint_error;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

const RATE: f64 = 60.;
const WALKS: [&str; 6] = ["walk", "stroll", "walk_start", "walk_stop", "turn_left_90", "turn_right_90"];
/// Clips with the part that is seated.
const SEATED: [(&str, f64, f64); 6] = [
    ("sit_chair_idle", 0., 1.),
    ("sit_table_idle", 0., 1.),
    ("sit_down_chair", 1., 1.),
    ("sit_down_table", 1., 1.),
    ("stand_up_chair", 0., 0.),
    ("stand_up_table", 0., 0.),
];
const HANDS: [&str; 6] = ["phone_talk", "phone_text", "drink", "newspaper", "work_table", "knock_door"];
/// Leg lengths by which the packer picks the clips of a body, within 0.5%. From `anatomy.py`.
const FAMILIES: [(&str, f64); 4] = [("female", 0.8344), ("male", 0.8023), ("female_child", 0.7001), ("male_child", 0.6338)];
/// Each eye target with the way it has to move. The left eye is on +X.
const LOOKS: [(&str, &str, DVec3); 8] = [
    ("Bip01 LEye", "EyeLookUpLeft", DVec3::Y),
    ("Bip01 LEye", "EyeLookDownLeft", DVec3::NEG_Y),
    ("Bip01 LEye", "EyeLookInLeft", DVec3::NEG_X),
    ("Bip01 LEye", "EyeLookOutLeft", DVec3::X),
    ("Bip01 REye", "EyeLookUpRight", DVec3::Y),
    ("Bip01 REye", "EyeLookDownRight", DVec3::NEG_Y),
    ("Bip01 REye", "EyeLookInRight", DVec3::X),
    ("Bip01 REye", "EyeLookOutRight", DVec3::NEG_X),
];

fn clip<'a>(model: &'a Model, name: &str) -> Result<&'a Value> {
    list(&model.doc, "animations").iter().find(|a| a["name"] == name).ok_or_else(|| format!("no clip {name}"))
}

/// The joints of a side and everything below them.
fn below(body: &Body, tops: &[&str]) -> BTreeSet<usize> {
    let tops: Vec<_> = tops.iter().filter_map(|n| body.node(n)).collect();
    body.tree.order.iter().copied().filter(|&i| tops.contains(&i) || body.tree.ancestors(i).any(|a| tops.contains(&a))).collect()
}

fn range(values: impl Iterator<Item = f64>) -> [f64; 2] {
    values.fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], v| [a.min(v), b.max(v)])
}

/// Hand to hand, then each hand to the head.
fn reach(body: &Body, performance: &Performance, time: f64) -> [f64; 3] {
    let worlds = performance.worlds(time);
    let at = |b: Bone| worlds[body.rig.bones[&b]].w_axis;
    let (left, right, head) = (at(Bone::LeftHand), at(Bone::RightHand), at(Bone::Head));
    [(left - right).length(), (left - head).length(), (right - head).length()]
}

fn motion(body: &Body, source: &Body) -> Result<Value> {
    let ball = |side: &str| body.node(&format!("Bip01 {side} Toe0")).ok_or("no toe joint");
    let balls = [ball("L")?, ball("R")?];
    let mut slides = BTreeMap::new();
    for name in WALKS {
        let p = body.perform(source, clip(source.model, name)?)?;
        let poses: Vec<_> = p.steps(RATE).into_iter().map(|t| p.worlds(t)).collect();
        let feet: Vec<_> = poses.iter().map(|w| balls.map(|n| w[n].w_axis.truncate())).collect();
        let s = sliding(&feet, RATE);
        slides.insert(name, json!({"plants": s.plants, "worst_m": s.worst, "mean_m": s.mean, "unsupported": s.unsupported}));
    }

    let parts = [("pelvis", vec!["Bip01 Pelvis", "Bip01 Spine"]), ("thigh_l", vec!["Bip01 L Thigh"]), ("thigh_r", vec!["Bip01 R Thigh"])];
    let mut patches = Vec::new();
    for (name, joints) in parts {
        patches.push((name, Patch::new(body, &joints.iter().filter_map(|n| body.node(n)).collect())?));
    }
    let soles = [("sole_l", "Bip01 L Foot"), ("sole_r", "Bip01 R Foot")];
    for (name, joint) in soles {
        patches.push((name, Patch::new(body, &below(body, &[joint]))?));
    }
    let heights = |name: &str, from: f64, to: f64| -> Result<BTreeMap<&str, [f64; 2]>> {
        let p = body.perform(source, clip(source.model, name)?)?;
        let count = if from == to { 0 } else { (p.duration() * 4.) as usize };
        let poses: Vec<_> = (0..=count).map(|i| p.worlds(p.duration() * (from + (to - from) * i as f64 / count.max(1) as f64))).collect();
        Ok(patches.iter().map(|(part, patch)| (*part, range(poses.iter().map(|w| patch.lowest(w))))).collect())
    };
    let mut seats = BTreeMap::new();
    for (name, from, to) in SEATED {
        seats.insert(name, heights(name, from, to)?);
    }
    seats.insert("standing_idle", heights("idle", 0., 1.)?);

    let mut hands = BTreeMap::new();
    let size = body.hip() / source.hip();
    for name in HANDS {
        let animation = clip(source.model, name)?;
        let (own, original) = (body.perform(source, animation)?, source.perform(source, animation)?);
        let mut worst = [0f64; 3];
        for t in own.steps(15.) {
            let (a, b) = (reach(body, &own, t), reach(source, &original, t));
            worst = std::array::from_fn(|i| worst[i].max((a[i] - b[i] * size).abs()));
        }
        hands.insert(name, json!({"hand_to_hand_m": worst[0], "left_to_head_m": worst[1], "right_to_head_m": worst[2]}));
    }
    Ok(json!({"sliding": slides, "heights_m": seats, "hands": hands}))
}

fn blend(model: &Model) -> Vec<(String, String, bool)> {
    let text = |v: &Value| v.as_str().unwrap_or("OPAQUE").to_owned();
    list(&model.doc, "materials").iter().map(|m| (m["name"].as_str().unwrap_or_default().to_owned(), text(&m["alphaMode"]), m["doubleSided"] == true)).collect()
}

fn targets(model: &Model) -> BTreeSet<String> {
    list(&model.doc, "meshes").iter().flat_map(|m| list(&m["extras"], "targetNames")).filter_map(Value::as_str).map(str::to_owned).collect()
}

fn head(file: &Path, mid: &Model) -> Result<Value> {
    let source = Model::read(file)?;
    let mut model = source.clone();
    canonicalize(&mut model, &[])?;
    let rig = &model.doc["scenes"][0]["extras"]["il_teatrino"]["rig"];
    let (all, common) = (targets(&source), targets(mid));
    let extra: Vec<_> = all.difference(&common).collect();
    let prefixes: Vec<_> = list(rig, "full_prefixes").iter().filter_map(Value::as_str).collect();
    let channels: BTreeSet<_> = rig["aliases"].as_object().into_iter().flatten().filter_map(|(_, v)| v.as_str()).collect();
    let mut problems: Vec<String> = Vec::new();
    if all.len() != 175 || extra.len() != 108 {
        problems.push(format!("{} targets, {} of them only at full detail", all.len(), extra.len()));
    }
    problems.extend(extra.iter().filter(|n| !prefixes.iter().any(|p| n.starts_with(p))).map(|n| format!("{n} does not switch to full detail")));
    problems.extend(common.iter().filter(|n| prefixes.iter().any(|p| n.starts_with(p))).map(|n| format!("{n} switches to full detail without need")));
    let grouped = list(rig, "exclusive_groups").iter().flat_map(|g| g.as_array().into_iter().flatten()).filter_map(Value::as_str);
    let unknown: BTreeSet<_> = grouped.filter(|n| !all.contains(*n) && !channels.contains(n)).collect();
    problems.extend(unknown.into_iter().map(|n| format!("exclusive group names {n}, which the head lacks")));
    if blend(&source) != blend(&model) {
        problems.push("a material changed its transparency".into());
    }
    let mut looks = BTreeMap::new();
    for eye in ["Bip01 LEye", "Bip01 REye"] {
        let moved = match eye_movement(&model, eye) {
            Ok(moved) => moved,
            Err(e) => {
                problems.push(e);
                continue;
            }
        };
        for (_, channel, way) in LOOKS.iter().filter(|(e, _, _)| *e == eye) {
            let found = moved.iter().find(|(name, _)| rig["aliases"][name.as_str()] == *channel);
            let Some((_, found)) = found else {
                problems.push(format!("no {channel}"));
                continue;
            };
            // It has to go the named way, and mostly that way.
            if found.dot(*way) < 5e-4 || found.dot(*way) < 0.7 * found.length() {
                problems.push(format!("{channel} moves the eye by {found:.5}"));
            }
            looks.insert(*channel, found.to_array());
        }
    }
    let transparent = blend(&source).iter().filter(|(_, mode, _)| mode != "OPAQUE").count();
    Ok(json!({"targets": all.len(), "only_full": extra.len(), "transparent_materials": transparent, "eye_movement_m": looks, "problems": problems}))
}

fn avatar(release: &Path, name: &str, sources: &[Body; 2]) -> Value {
    let read = || -> Result<Value> {
        let model = Model::read(&release.join(format!("mid/{name}.mid.glb")))?;
        let joints = list(&model.doc, "skins").iter().map(|s| list(s, "joints").len()).max();
        let mut converted = model.clone();
        let binding = canonicalize(&mut converted, &[]).and_then(|s| {
            let report = converted.export("test.glb")?.1;
            let problems: Vec<_> = report.problems.iter().map(|p| &p.message).collect();
            Ok(json!({"passed": report.passed, "controls": s.joints.len(), "fingers": s.fingers, "problems": problems}))
        });
        let body = Body::new(&model)?;
        let leg = body.leg();
        let family = FAMILIES.iter().find(|(_, l)| (leg / l - 1.).abs() < 0.005).map(|(f, _)| *f);
        // The packer refuses a body without a family. Its name still tells which clips to try.
        let female = family.map_or(name.contains("Female"), |f| f.starts_with("female"));
        let source = &sources[usize::from(!female)];
        let or_error = |v: Result<Value>| v.unwrap_or_else(|e| json!({"error": e}));
        Ok(json!({
            "joints": joints, "hip_m": body.hip(), "leg_m": leg, "family": family,
            "binding": or_error(binding), "motion": or_error(motion(&body, source)),
            "head": or_error(head(&release.join(format!("full/{name}.full.glb")), &model)),
        }))
    };
    read().unwrap_or_else(|e| json!({"error": e}))
}

/// Largest joint difference in metres between a packed clip and its source, at the packed keys and halfway between them.
fn packed(release: &Path, pack: &Path, name: &str, family: &str, source: &Body) -> Result<Value> {
    let model = Model::read(&release.join(format!("mid/{name}.mid.glb")))?;
    let body = Body::new(&model)?;
    let native: Vec<_> = list(&source.model.doc, "nodes").iter().filter_map(|n| n["name"].as_str()).collect();
    let mut out = BTreeMap::new();
    for animation in list(&source.model.doc, "animations") {
        let clip_name = animation["name"].as_str().ok_or("a clip has no name")?;
        let file = Model::read(&pack.join(format!("{family}/{clip_name}.glb")))?;
        let small = Body::skeleton(&file, &body)?;
        let (small, original) = (small.play(&list(&file.doc, "animations")[0])?, body.perform(source, animation)?);
        let pairs: Vec<_> = native.iter().filter_map(|n| Some((small.body.node(n)?, body.node(n)?))).collect();
        let worst = |between: bool| {
            let mut times = small.times(between);
            times.extend(original.times(between));
            let error = |t: f64| {
                let (a, b) = (small.worlds(t), original.worlds(t));
                pairs.iter().map(|&(i, j)| joint_error(&a[i], &b[j], 1.)).fold(0., f64::max)
            };
            times.into_iter().map(error).fold(0., f64::max)
        };
        out.insert(clip_name, json!({"joints": pairs.len(), "at_keys_m": worst(false), "between_keys_m": worst(true)}));
    }
    Ok(json!(out))
}

/// Whether a measurement is missing. A finding about the avatar itself, such as a missing eye joint, is a result and not a failure.
fn failed(result: &Value) -> bool {
    result["error"].is_string()
        || result["binding"]["passed"] == false
        || result.as_object().is_some_and(|parts| parts.values().any(|p| p["error"].is_string()))
}

fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [release, pack, report] = args.as_slice() else { return Err("usage: motion RELEASE PACK REPORT.json".into()) };
    let (release, pack) = (Path::new(release), Path::new(pack));
    let [female, male] = ["female", "male"].map(|s| Model::read(&release.join(format!("animations/rocketbox-anims-{s}.glb"))));
    let (female, male) = (female?, male?);
    let adult = Model::read(&release.join("mid/Female_Adult_01.mid.glb"))?;
    let adult = Body::new(&adult)?;
    let sources = [Body::skeleton(&female, &adult)?, Body::skeleton(&male, &adult)?];
    let files = std::fs::read_dir(release.join("mid")).map_err(|e| e.to_string())?;
    let mut names: Vec<_> = files.filter_map(|f| f.ok()?.file_name().to_str()?.strip_suffix(".mid.glb").map(str::to_owned)).collect();
    names.sort();

    let next = AtomicUsize::new(0);
    let work = || {
        let mut out = Vec::new();
        while let Some(name) = names.get(next.fetch_add(1, Ordering::Relaxed)) {
            out.push((name.clone(), avatar(release, name, &sources)));
        }
        out
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).max(1));
    let avatars: BTreeMap<_, _> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        workers.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    let mut clips = BTreeMap::new();
    for (name, family) in [("Female_Adult_01", "female"), ("Male_Adult_01", "male"), ("Female_Child_01", "female_child"), ("Male_Child_01", "male_child")] {
        let source = &sources[usize::from(!name.contains("Female"))];
        clips.insert(family, packed(release, pack, name, family, source).unwrap_or_else(|e| json!({"error": e})));
    }
    let failed: Vec<_> =
        avatars.iter().filter(|(_, a)| failed(a)).map(|(n, _)| n.as_str()).chain(clips.iter().filter(|(_, c)| failed(c)).map(|(f, _)| *f)).collect();
    let text = serde_json::to_string_pretty(&json!({"rate": RATE, "avatars": avatars, "packed_clips": clips})).map_err(|e| e.to_string())?;
    std::fs::write(report, text).map_err(|e| e.to_string())?;
    if failed.is_empty() { Ok(()) } else { Err(format!("could not measure {}. The report has the reasons", failed.join(", "))) }
}
