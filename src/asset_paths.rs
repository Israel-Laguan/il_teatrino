//! Project paths shared by character, prop and animation loading.

/// A relative file in the default project source, without a subasset label.
pub(crate) fn project_asset(path: &str) -> bool {
    let Ok(asset) = bevy::asset::AssetPath::try_parse(path) else {
        return false;
    };
    asset.source().as_str().is_none()
        && asset.label().is_none()
        && !path.contains(['\\', ':', '\0'])
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

/// A scene file in the default project asset source, without a subasset label.
pub(crate) fn project_model(path: &str) -> bool {
    project_asset(path)
        && std::path::Path::new(path).extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("glb") || e.eq_ignore_ascii_case("gltf"))
}

/// Keep the separator so sibling names also work at the asset root.
pub(crate) fn directory(path: &str) -> &str {
    path.rfind('/').map_or("", |i| &path[..=i])
}

pub(crate) fn tier_paths(directory: &str, avatar: &str, tier: &str) -> (String, String) {
    let path = |level: &str| format!("{directory}{avatar}.{level}.glb");
    if tier == "cinematic" { (path("full"), path("high")) } else { (path(tier), path(tier)) }
}

#[test]
fn tier_and_clip_paths_follow_the_actor() {
    use crate::{humanoid, rig::RigProfile};
    let profile = RigProfile::from_tag(&serde_json::json!({"rig":{"in_place_clips":["walk"]}})).unwrap();
    for directory in ["", "cast/ensemble/"] {
        let source = format!("{directory}Lead.mid.glb");
        let dir = self::directory(&source);
        assert_eq!(tier_paths(dir, "Lead", "cinematic"), (format!("{directory}Lead.full.glb"), format!("{directory}Lead.high.glb")));
        let actor = humanoid::IlTeatrinoCharacter { family: "adult".into(), in_place: true, ..Default::default() };
        assert_eq!(actor.path(dir, &profile, "walk"), format!("{directory}adult/walk.glb#Animation1"));
        assert_eq!(actor.path(dir, &RigProfile::default(), "walk"), format!("{directory}adult/walk.glb#Animation0"));
        assert_eq!(actor.path(dir, &profile, "spin_in_place"), format!("{directory}adult/spin_in_place.glb#Animation0"));
        assert_eq!(actor.path(dir, &profile, "animation/turn.glb#Animation0"), "animation/turn.glb#Animation0");
        assert_eq!(actor.path(dir, &profile, "turn.glb#Animation0"), "turn.glb#Animation0");
    }
}
