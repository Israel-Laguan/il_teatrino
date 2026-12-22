//! FK coverage and angular-error diagnostics (T-008).
//!
//! Computes unmapped pose joints, core-bone coverage (out of 17 `CanonicalBone::CORE_BONES`),
//! and per-bone angular FK error in degrees against `il_teatrino_core::canonical::evaluate_canonical_world_rotations`.

use super::*;
use il_teatrino_core::canonical::{BoneFkError, CanonicalBone, CanonicalPose, FkCheckReport, evaluate_canonical_world_rotations};

pub const DEFAULT_FK_THRESHOLD_DEG: f32 = 1.0;

/// Live FK diagnostics attached to a rigged character root for panel & provenance reporting.
#[derive(Component, Clone, Debug, Default)]
pub struct FkDiagnostics {
    pub mapped_core: usize,
    pub total_core: usize,
    pub missing_core: Vec<CanonicalBone>,
    pub unmapped_pose_joints: Vec<String>,
    pub max_error_deg: f32,
    pub threshold_deg: f32,
    pub passed: bool,
    pub report: Option<FkCheckReport>,
}

impl FkDiagnostics {
    pub fn coverage_pct(&self) -> f32 {
        if self.total_core == 0 { 0.0 } else { (self.mapped_core as f32 / self.total_core as f32) * 100.0 }
    }

    pub fn summary_line(&self) -> String {
        let mut line = format!("FK: {}/{} core ({:.0}%)", self.mapped_core, self.total_core, self.coverage_pct());
        if self.report.is_some() {
            let status = if self.passed { "PASS" } else { "FAIL" };
            line.push_str(&format!(" · max {:.2}° {status}", self.max_error_deg));
        }
        if !self.missing_core.is_empty() {
            let names: Vec<_> = self.missing_core.iter().map(|b| b.crosswalk_name()).collect();
            line.push_str(&format!("\nMissing core: {}", names.join(", ")));
        }
        if !self.unmapped_pose_joints.is_empty() {
            line.push_str(&format!("\nUnmapped pose joints: {}", self.unmapped_pose_joints.join(", ")));
        }
        line
    }
}

/// Evaluate FK bone-direction error between live joint world rotations and a canonical pose.
pub fn compute_fk_report(
    rig: &humanoid::RigBindings,
    pose: &CanonicalPose,
    world_rot_of: impl Fn(Entity) -> Option<Quat>,
    profile: Option<&il_teatrino_core::RigProfile>,
    threshold_deg: f32,
) -> FkCheckReport {
    let expected_world = evaluate_canonical_world_rotations(pose);
    let mut missing_core_bones = Vec::new();
    let mut bones = Vec::new();
    let mut max_error_deg = 0.0_f32;

    for bone in CanonicalBone::CORE_BONES {
        let node_name = profile
            .and_then(|p| p.bones.get(&bone))
            .map(|bp| bp.node_name.as_str())
            .unwrap_or_else(|| bone.crosswalk_name());
        let Some(&entity) = rig.bones.get(node_name) else {
            missing_core_bones.push(bone);
            continue;
        };
        let Some(actual_world) = world_rot_of(entity) else {
            missing_core_bones.push(bone);
            continue;
        };
        let dir = bone.canonical_direction();
        let expected_dir = (expected_world.get(&bone).copied().unwrap_or(Quat::IDENTITY) * dir).normalize();
        let rest_corr = profile
            .and_then(|p| p.bones.get(&bone))
            .map(|bp| Quat::from_array(bp.tpose_correction_world).normalize())
            .unwrap_or(Quat::IDENTITY);
        let actual_dir = ((actual_world * rest_corr) * dir).normalize();
        let dot = expected_dir.dot(actual_dir).clamp(-1.0, 1.0);
        let angular_error_deg = dot.acos().to_degrees();
        max_error_deg = max_error_deg.max(angular_error_deg);
        bones.push(BoneFkError {
            bone,
            node_name: node_name.to_owned(),
            angular_error_deg,
            expected_dir: expected_dir.to_array(),
            actual_dir: actual_dir.to_array(),
        });
    }

    let passed = missing_core_bones.is_empty() && max_error_deg <= threshold_deg;
    FkCheckReport { passed, threshold_deg, max_error_deg, missing_core_bones, bones }
}

/// Update [`FkDiagnostics`] on rigged characters.
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub fn update(
    mut commands: Commands,
    actors: Query<(
        Entity,
        &humanoid::RigBindings,
        Option<&IlTeatrinoPose>,
        Option<&playback::CanonicalPlayback>,
        Option<&playback::CanonicalRigProfile>,
        Option<&FkDiagnostics>,
    )>,
    transforms: Query<&Transform>,
    parents: Query<&ChildOf>,
) {
    for (root, rig, pose, playback, profile, existing) in &actors {
        let core_profile = profile.map(|p| &p.0);
        let mut missing_core = Vec::new();
        for bone in CanonicalBone::CORE_BONES {
            let node_name = core_profile
                .and_then(|p| p.bones.get(&bone))
                .map(|bp| bp.node_name.as_str())
                .unwrap_or_else(|| bone.crosswalk_name());
            if !rig.bones.contains_key(node_name) {
                missing_core.push(bone);
            }
        }
        let unmapped_pose_joints: Vec<String> = pose
            .map(|p| unmapped_pose_joints(p, rig).into_iter().map(str::to_owned).collect())
            .unwrap_or_default();

        let report = playback.and_then(playback::CanonicalPlayback::sample_pose).map(|sample| {
            let world_rot = |mut e: Entity| -> Option<Quat> {
                let mut rot = transforms.get(e).ok()?.rotation;
                while let Ok(p) = parents.get(e) {
                    e = p.parent();
                    if e == root {
                        break;
                    }
                    if let Ok(tf) = transforms.get(e) {
                        rot = tf.rotation * rot;
                    }
                }
                Some(rot.normalize())
            };
            compute_fk_report(rig, &sample, world_rot, core_profile, DEFAULT_FK_THRESHOLD_DEG)
        });

        let total_core = CanonicalBone::CORE_BONES.len();
        let mapped_core = total_core - missing_core.len();
        let max_error_deg = report.as_ref().map_or(0.0, |r| r.max_error_deg);
        let passed = report.as_ref().map_or(missing_core.is_empty(), |r| r.passed);

        let diag = FkDiagnostics {
            mapped_core,
            total_core,
            missing_core,
            unmapped_pose_joints,
            max_error_deg,
            threshold_deg: DEFAULT_FK_THRESHOLD_DEG,
            passed,
            report,
        };

        let changed = existing.is_none_or(|prev| {
            prev.mapped_core != diag.mapped_core
                || prev.missing_core != diag.missing_core
                || prev.unmapped_pose_joints != diag.unmapped_pose_joints
                || (prev.max_error_deg - diag.max_error_deg).abs() > 1e-3
                || prev.passed != diag.passed
                || prev.report.is_some() != diag.report.is_some()
        });
        if changed {
            commands.entity(root).insert(diag);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fk_report_measures_angular_error_and_missing_core_bones() {
        let mut rig = humanoid::RigBindings::default();
        let mut rots = std::collections::HashMap::new();
        for (i, bone) in CanonicalBone::CORE_BONES.iter().enumerate() {
            if *bone == CanonicalBone::RightFoot {
                continue;
            }
            let e = Entity::from_raw_u32(i as u32 + 1).unwrap();
            rig.bones.insert(bone.crosswalk_name().into(), e);
            rots.insert(e, Quat::IDENTITY);
        }
        let pose = CanonicalPose { id: "t".into(), label: "T".into(), rotations: Default::default(), root_translation_hip_units: [0.0; 3] };
        let report = compute_fk_report(&rig, &pose, |e| rots.get(&e).copied(), None, 1.0);
        assert_eq!(report.missing_core_bones, vec![CanonicalBone::RightFoot]);
        assert!(!report.passed);
        assert!(report.max_error_deg < 1e-3);

        // Add RightFoot rotated by 5 degrees and assert FAIL (> 1.0° threshold).
        let rf = Entity::from_raw_u32(99).unwrap();
        rig.bones.insert("foot.R".into(), rf);
        rots.insert(rf, Quat::from_rotation_y(5.0_f32.to_radians()));
        let report2 = compute_fk_report(&rig, &pose, |e| rots.get(&e).copied(), None, 1.0);
        assert!(report2.missing_core_bones.is_empty());
        assert!(!report2.passed);
        assert!((report2.max_error_deg - 5.0).abs() < 0.05);

        // Align RightFoot and assert PASS.
        rots.insert(rf, Quat::IDENTITY);
        let report3 = compute_fk_report(&rig, &pose, |e| rots.get(&e).copied(), None, 1.0);
        assert!(report3.passed);
        assert!(report3.max_error_deg < 1e-3);
    }
}
