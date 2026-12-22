//! Shared cut evaluation without renderer or editor state.
//!
//! The caller owns the authored state. Evaluating a frame returns a separate
//! state and never modifies the input scene.

use il_teatrino_core::{AppState, ReconcileError};

/// Evaluate an absolute, zero-based frame of a cut in the active scene.
pub fn evaluate_cut(state: &AppState, cut_id: &str, frame: u32) -> Result<AppState, ReconcileError> {
    il_teatrino_core::state_at(state, cut_id, frame)
}

#[cfg(test)]
mod tests {
    use super::*;
    use il_teatrino_core::{CameraDef, CutAnchor, CutDef, Placement, PlacementOverride, SceneDoc, Transform3D};
    use std::collections::BTreeMap;

    #[test]
    fn frame_evaluation_preserves_source_and_interpolates_sparse_override() {
        let mut scene: SceneDoc = serde_json::from_str(r#"{"schemaVersion":1,"id":"scene","name":"scene"}"#).unwrap();
        let placement: Placement =
            serde_json::from_str(r#"{"id":"actor","assetId":"actor","transform":{"pos":[0,0,0],"rot":[0,0,0],"scale":[1,1,1]}}"#).unwrap();
        scene.placements.insert(placement.id.clone(), placement);
        let camera = CameraDef::default();
        let start = CutAnchor { camera: camera.clone(), placements: BTreeMap::new(), lights: BTreeMap::new() };
        let mut end = start.clone();
        end.placements
            .insert("actor".into(), PlacementOverride { transform: Some(Transform3D { pos: [10., 0., 0.], ..Default::default() }), ..Default::default() });
        scene.cuts.push(CutDef { id: "cut".into(), name: "cut".into(), order: 0, duration_frames: 3, deterministic_seed: 0, start, end, beats: vec![] });
        let mut source = AppState { active_scene_id: Some(scene.id.clone()), ..Default::default() };
        source.scenes.insert(scene.id.clone(), scene);
        let evaluated = evaluate_cut(&source, "cut", 1).unwrap();
        assert_eq!(evaluated.active_scene().unwrap().placements["actor"].transform.pos, [5., 0., 0.]);
        assert_eq!(source.active_scene().unwrap().placements["actor"].transform.pos, [0., 0., 0.]);
        assert!(evaluate_cut(&source, "cut", 3).is_err());
        assert!(evaluate_cut(&source, "missing", 0).is_err());
    }

    /// Runs against the four generated s011 Matrix scene manifests. Rendering
    /// and asset validation require the separate Matrix lab assets.
    #[test]
    #[ignore = "set RAGATTA_MATRIX_DIR to the generated s011 scene directory"]
    fn evaluates_all_original_matrix_cuts() {
        let root = std::path::PathBuf::from(std::env::var_os("RAGATTA_MATRIX_DIR").expect("RAGATTA_MATRIX_DIR is required"));
        let mut count = 0;
        for file in ["scene-1-walk.json", "scene-2-bump.json", "scene-3-red.json", "scene-4-agent.json"] {
            let scene = il_teatrino_core::load_scene_file(&root.join(file)).unwrap();
            let mut source = AppState { active_scene_id: Some(scene.id.clone()), ..Default::default() };
            source.scenes.insert(scene.id.clone(), scene);
            let cuts = source.active_scene().unwrap().cuts.clone();
            for cut in &cuts {
                let last = cut.duration_frames.saturating_sub(1);
                for frame in [0, last / 2, last] {
                    let result = evaluate_cut(&source, &cut.id, frame).unwrap();
                    assert!(result.active_scene().is_some());
                    assert!(result.active_camera.vertical_fov_rad().is_finite());
                }
            }
            count += cuts.len();
        }
        assert_eq!(count, 12);
    }
}
