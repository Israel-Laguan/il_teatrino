//! Project paths shared by character, prop and animation loading.

/// A scene file in the default project asset source, without a subasset label.
pub(crate) fn project_model(path: &str) -> bool {
    let Ok(asset) = bevy::asset::AssetPath::try_parse(path) else {
        return false;
    };
    asset.source().as_str().is_none()
        && asset.label().is_none()
        && !path.contains(['\\', ':', '\0'])
        && path.split('/').all(|part| !matches!(part, "" | "." | ".."))
        && asset
            .path()
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("glb") || e.eq_ignore_ascii_case("gltf"))
}

/// Keep the separator so sibling names also work at the asset root.
pub(crate) fn directory(path: &str) -> &str {
    path.rfind('/').map_or("", |i| &path[..=i])
}
