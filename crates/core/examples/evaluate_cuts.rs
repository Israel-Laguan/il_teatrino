//! Print the evaluated state of every cut at its start, quarter, midpoint, three-quarter and end.
//!
//! An editor track is one straight move with one pose. A cut with a mid-shot path corner or pose
//! change is therefore split into segments, each with its first and last state.
//!
//! cargo run -p core --example evaluate_cuts -- library.json scene.json ... > samples.json
use il_teatrino_core::{AppState, load_library_file, load_scene_file, state_at};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

fn evaluate(app: &AppState, cut: &str, frame: u32) -> Result<Value, Box<dyn std::error::Error>> {
    let state = state_at(app, cut, frame)?;
    let scene = state.active_scene().ok_or("no active scene")?;
    let mut placements = BTreeMap::new();
    for p in state.effective_placements().into_iter().filter(|p| p.visible) {
        let asset = state.library.get(&p.asset_id).ok_or_else(|| format!("unknown asset {}", p.asset_id))?;
        let selection = p.pose_or_anim.as_deref().unwrap_or("");
        let pose = scene.pose(asset, selection);
        let clip = pose.and_then(|v| v.source_clip.as_ref()).or_else(|| asset.clips.iter().find(|c| *c == selection));
        let seconds = pose.and_then(|v| v.sample_time_sec).or(p.anim_time_sec).unwrap_or_default();
        let nodes = asset.joint_nodes();
        let mut bones = BTreeMap::<String, [f32; 3]>::new();
        for (bone, rot) in pose.iter().flat_map(|v| v.euler_overrides(asset)).chain(scene.pose_variation(&p)) {
            let (name, rot) = nodes.get(&bone).map_or_else(|| (bone, rot), |b| (b.node().to_owned(), b.apply(rot)));
            let sum = bones.entry(name).or_default();
            for axis in 0..3 {
                sum[axis] += rot[axis];
            }
        }
        let t = &p.transform;
        placements.insert(
            p.id.clone(),
            json!({"asset": p.asset_id, "pos": t.pos, "rot": t.rot, "scale": t.scale, "materials": p.material_overrides,
                "pose": selection, "bones": bones, "clip": clip, "seconds": seconds}),
        );
    }
    let c = &state.active_camera;
    Ok(json!({"frame": frame, "eye": c.pos, "target": c.target, "roll": c.roll_deg, "focal": c.focal_length_mm, "sensor": c.sensor_height_mm,
        "fov": c.vertical_fov_rad().to_degrees(), "placements": placements, "lights": scene.lights}))
}

/// Numbers may move at a constant rate from `a` through `b`. Everything else must stay the same.
fn straight(a: &Value, b: &Value, c: &Value, steps: f64) -> bool {
    match (a, b, c) {
        (Value::Number(a), Value::Number(b), Value::Number(c)) => {
            let [a, b, c] = [a, b, c].map(|v| v.as_f64().unwrap_or(f64::NAN));
            (c - (a + (b - a) * steps)).abs() < 2e-4
        }
        (Value::Array(a), Value::Array(b), Value::Array(c)) => {
            a.len() == b.len() && b.len() == c.len() && a.iter().zip(b).zip(c).all(|((a, b), c)| straight(a, b, c, steps))
        }
        (Value::Object(a), Value::Object(b), Value::Object(c)) => {
            a.len() == b.len()
                && b.len() == c.len()
                // The field of view follows the focal length, which is what the lens interpolates.
                && a.iter().all(|(k, a)| k == "fov" || matches!((b.get(k), c.get(k)), (Some(b), Some(c)) if straight(a, b, c, steps)))
        }
        _ => a == b && b == c,
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let library = args.next().ok_or("usage: evaluate_cuts LIBRARY.json SCENE.json ...")?;
    let mut app = AppState::default();
    for asset in load_library_file(Path::new(&library))? {
        app.library.insert(asset.id.clone(), asset);
    }
    let mut shots = vec![];
    for path in args {
        let scene = load_scene_file(Path::new(&path))?;
        let cuts: Vec<_> = scene.cuts.iter().map(|c| (c.id.clone(), c.duration_frames)).collect();
        app.active_scene_id = Some(scene.id.clone());
        app.scenes.insert(scene.id.clone(), scene);
        for (id, n) in cuts {
            let wanted: Vec<u32> = (0..5).map(|quarter| (n.saturating_sub(1) * quarter + 2) / 4).collect();
            let frames = (0..n).map(|f| evaluate(&app, &id, f)).collect::<Result<Vec<_>, _>>()?;
            let mut segments = vec![];
            let mut start = 0;
            while start < frames.len() {
                let mut end = start;
                while end + 1 < frames.len() && straight(&frames[start], &frames[start + 1], &frames[end + 1], (end + 1 - start) as f64) {
                    end += 1;
                }
                let samples: Vec<_> = wanted.iter().filter(|f| (start..=end).contains(&(**f as usize))).map(|f| &frames[*f as usize]).collect();
                if !samples.is_empty() {
                    segments.push(json!({"start": frames[start], "end": frames[end], "samples": samples}));
                }
                start = end + 1;
            }
            shots.push(json!({"cut": id, "duration_frames": n, "scene": path, "segments": segments}));
        }
    }
    println!("{}", serde_json::to_string(&shots)?);
    Ok(())
}
