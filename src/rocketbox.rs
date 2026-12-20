//! Finger edits are local deltas after clip evaluation, persisted with the pose.
use super::*;

fn finger_names(side: &str, digit: &str) -> Option<[String; 3]> {
    let side = match side {
        "left" => "L",
        "right" => "R",
        _ => return None,
    };
    let index = ["thumb", "index", "middle", "ring", "little"].iter().position(|&name| name == digit)?;
    Some(["", "1", "2"].map(|suffix| format!("Bip01 {side} Finger{index}{suffix}")))
}

#[operator(
    id = "il_teatrino.rocketbox.finger",
    label = "Rocketbox Finger",
    description = "Set left/right finger curl in degrees on top of the pose or clip. Finger: thumb, index, middle, ring or little. Parameters: base, middle, tip, spread."
)]
pub fn finger(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = character(world, &params) else { return OperatorResult::Cancelled };
    let Some(names) = finger_names(params.as_str("side").unwrap_or(""), params.as_str("finger").unwrap_or("")) else {
        return OperatorResult::Cancelled;
    };
    if names.iter().any(|n| joint(world, root, n).is_none()) {
        return OperatorResult::Cancelled;
    }
    let Some(pose) = world.get::<IlTeatrinoPose>(root) else { return OperatorResult::Cancelled };
    let preset = pose.preset.clone();
    let mut entries: Vec<_> = pose
        .bone_overrides
        .split(';')
        .filter(|s| !s.is_empty() && !s.split_once('=').is_some_and(|(key, _)| names.iter().any(|n| n == key.trim())))
        .map(str::to_owned)
        .collect();
    let [base, middle, tip, spread] = ["base", "middle", "tip", "spread"].map(|k| param_f32(&params, k, 0.));
    if [base, middle, tip, spread].iter().any(|v| !v.is_finite()) {
        return OperatorResult::Cancelled;
    }
    for ((name, curl), splay) in names.iter().zip([base, middle, tip]).zip([spread, 0., 0.]) {
        if curl != 0. || splay != 0. {
            entries.push(format!("{name}=0,{splay},{curl}"));
        }
    }
    commit_pose(world, root, &preset, &entries.join(";"))
}

#[test]
fn finger_mapping_is_unambiguous() {
    assert_eq!(finger_names("left", "thumb").unwrap(), ["Bip01 L Finger0", "Bip01 L Finger01", "Bip01 L Finger02"]);
    assert_eq!(finger_names("right", "little").unwrap()[2], "Bip01 R Finger42");
    assert!(finger_names("right", "palm").is_none());
}

pub fn clip_path(family: &str, clip: &str, in_place: bool) -> String {
    let base = clip.strip_suffix("_in_place").unwrap_or(clip);
    let variant = (in_place || base != clip) && matches!(base, "walk" | "walk_start" | "walk_stop" | "stroll");
    format!("models/rocketbox/v2/{family}/{base}.glb#Animation{}", u8::from(variant))
}

pub fn tier_paths(avatar: &str, tier: &str) -> (String, String) {
    let path = |level: &str| format!("models/rocketbox/v2/{avatar}.{level}.glb");
    if tier == "cinematic" { (path("full"), path("high")) } else { (path(tier), path(tier)) }
}
pub fn expression_name(name: &str) -> &str {
    name.strip_prefix("AK_").or_else(|| name.strip_prefix("AA_VI_")).and_then(|s| s.split_once('_')).map_or(name, |(_, alias)| alias)
}
pub fn requires_full(name: &str) -> bool {
    name.contains('_') && !name.starts_with("AK_") && !name.starts_with("AA_VI_")
}
