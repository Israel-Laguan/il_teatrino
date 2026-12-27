//! What one capture request was rendered from. A dispatched readback is only valid while this stays the same.
use super::*;
use bevy::ecs::system::SystemParam;
use bevy::mesh::{morph::MeshMorphWeights, skinning::SkinnedMesh};
use std::fmt::Write;

/// Render state as of the last completed frame. `Update` runs before preview writes, so every
/// `GlobalTransform` read here is the one the renderer extracted.
#[derive(SystemParam)]
pub struct SceneInputs<'w, 's> {
    cuts: Query<'w, 's, (&'static IlTeatrinoCut, Option<&'static camera::IlTeatrinoLens>)>,
    named: Query<'w, 's, (&'static Name, &'static GlobalTransform)>,
    followed: Option<Res<'w, Followed>>,
    post: Option<Res<'w, post_process::ActivePostProcess>>,
    preview: Option<Res<'w, stage::preview::PreviewLayer>>,
    #[expect(clippy::type_complexity, reason = "Bevy query")]
    meshes: Query<
        'w,
        's,
        (
            Entity,
            &'static Mesh3d,
            &'static GlobalTransform,
            Option<&'static MeshMaterial3d<StandardMaterial>>,
            Option<&'static MeshMaterial3d<sheen::SheenMaterial>>,
            Option<&'static SkinnedMesh>,
            Option<&'static MeshMorphWeights>,
        ),
    >,
    globals: Query<'w, 's, &'static GlobalTransform>,
    overlay: Query<'w, 's, (), With<jackdaw_extension::EditorEntity>>,
    #[expect(clippy::type_complexity, reason = "Bevy query")]
    lights: Query<
        'w,
        's,
        (Entity, &'static GlobalTransform, Option<&'static DirectionalLight>, Option<&'static PointLight>, Option<&'static SpotLight>),
        Or<(With<DirectionalLight>, With<PointLight>, With<SpotLight>)>,
    >,
    standard: Option<Res<'w, Assets<StandardMaterial>>>,
    sheen: Option<Res<'w, Assets<sheen::SheenMaterial>>>,
    slots: Query<'w, 's, (Entity, &'static bevy::gltf::GltfMaterialName, &'static material_slots::AppliedSlot)>,
}

/// Where the camera of a cut follows someone to, as the last frame was drawn. Outside of that moment, the editor can have an actor
/// where the document has it, and not where the cut does.
#[derive(Resource, Default)]
pub struct Followed(Option<(String, Vec3, Option<Vec3>)>);
impl Followed {
    /// The place for this cut. None if the camera follows nobody, or the cut was not drawn yet.
    pub(super) fn of(&self, cut: &str) -> Option<(Vec3, Option<Vec3>)> {
        self.0.as_ref().filter(|(name, ..)| name == cut).map(|(_, at, look)| (*at, *look))
    }
}
pub(super) fn follow(
    state: Res<ActiveCutState>,
    cuts: Query<(&IlTeatrinoCut, Option<&camera::IlTeatrinoLens>)>,
    named: Query<(&Name, &GlobalTransform)>,
    mut followed: ResMut<Followed>,
) {
    let cut = cuts.iter().find(|(c, _)| Some(&c.name) == state.cut_name.as_ref());
    let place = cut.and_then(|(cut, lens)| resolve_follow_pos(lens, &named).map(|(at, look)| (cut.name.clone(), at, look)));
    if followed.0 != place {
        followed.0 = place;
    }
}

/// Camera and post-processing settings recorded with the request.
pub(super) fn camera_settings(sample: &camera::CameraSample, post: &post_process::IlTeatrinoPostProcess) -> serde_json::Value {
    json!({
        "eye": sample.eye.to_array(),
        "target": sample.target.to_array(),
        "fov_degrees": sample.fov_deg,
        "roll_degrees": sample.roll_deg,
        "focal_length_mm": sample.focal_length_mm,
        "sensor_height_mm": sample.sensor_height_mm,
        "post_process": format!("{post:?}"),
    })
}

impl SceneInputs<'_, '_> {
    /// The first request input that no longer matches the live scene.
    pub(super) fn changed(&self, still: &Still, state: &ActiveCutState) -> Option<&'static str> {
        if state.cut_name.as_ref() != Some(&still.cut) || state.t != still.sample {
            return Some("sample changed");
        }
        if self.preview.as_ref().is_some_and(|p| p.sample_epoch != still.required_epoch) {
            return Some("scene revision changed");
        }
        // Requests built without an authored camera have nothing to compare.
        if still.settings.get("eye").is_none() || self.post.is_none() {
            return None;
        }
        match self.camera_changed(still) {
            None => Some("cut removed"),
            Some(changed) => changed.then_some("camera or renderer settings changed"),
        }
    }
    /// Whether the camera or the post-processing is another one by now. None if the cut is gone.
    pub(super) fn camera_changed(&self, still: &Still) -> Option<bool> {
        let post = self.post.as_ref()?;
        let (cut, lens) = self.cuts.iter().find(|(c, _)| c.name == still.cut)?;
        let follow = self.followed.as_ref().and_then(|f| f.of(&cut.name)).or_else(|| resolve_follow_pos(lens, &self.named));
        let sample = camera::sample_cut_camera(cut, lens, still.sample, follow);
        let live = camera_settings(&sample, &post.0);
        let same = live.as_object().unwrap().iter().all(|(key, value)| still.settings.get(key) == Some(value));
        Some(!same)
    }

    /// Hash everything the frame draws: geometry, materials, poses, morphs and lights.
    pub(super) fn fingerprint(&self, cut: &str, scope: &CaptureScope) -> String {
        let mut meshes = Vec::new();
        let mut standard = std::collections::BTreeSet::new();
        let mut sheens = std::collections::BTreeSet::new();
        for (entity, mesh, transform, material, sheen, skin, morph) in &self.meshes {
            if self.is_overlay(entity, scope) || !scope.includes(entity, cut) {
                continue;
            }
            let mut hash = blake3::Hasher::new();
            let mut pose = |t: &GlobalTransform| {
                for value in t.to_matrix().to_cols_array() {
                    hash.update(&value.to_le_bytes());
                }
            };
            pose(transform);
            for joint in skin.iter().flat_map(|s| &s.joints) {
                if let Ok(t) = self.globals.get(*joint) {
                    pose(t);
                }
            }
            hash.update(format!("{:?} {:?} {:?}", mesh.0.id(), material.map(|m| m.id()), sheen.map(|m| m.id())).as_bytes());
            hash.update(format!("{morph:?}").as_bytes());
            standard.extend(material.map(|m| m.id()));
            sheens.extend(sheen.map(|m| m.id()));
            meshes.push((entity, hash.finalize()));
        }
        meshes.sort_by_key(|(entity, _)| *entity);
        let mut text = String::new();
        for (entity, hash) in meshes {
            let _ = writeln!(text, "{entity} {hash}");
        }
        for id in standard {
            let _ = writeln!(text, "{id:?} {:?}", self.standard.as_ref().and_then(|m| m.get(id)));
        }
        for id in sheens {
            let _ = writeln!(text, "{id:?} {:?}", self.sheen.as_ref().and_then(|m| m.get(id)).map(|m| (&m.base, &m.extension)));
        }
        let mut lights: Vec<_> = self.lights.iter().filter(|(e, ..)| scope.includes(*e, cut)).collect();
        lights.sort_by_key(|(e, ..)| *e);
        let _ = write!(text, "{lights:?}");
        blake3::hash(text.as_bytes()).to_hex().to_string()
    }

    /// Named material replacements in effect, without session-specific asset ids.
    pub(super) fn bindings(&self, cut: &str, scope: &CaptureScope) -> Vec<String> {
        let mut out: Vec<_> =
            self.slots.iter().filter(|(e, ..)| scope.includes(*e, cut)).map(|(_, name, slot)| format!("{}={}", name.0, slot.describe())).collect();
        out.sort();
        out.dedup();
        out
    }

    /// Editor gizmos and icons follow the mouse and the viewport, so they never count as scene input.
    fn is_overlay(&self, entity: Entity, scope: &CaptureScope) -> bool {
        std::iter::once(entity).chain(scope.parents.iter_ancestors(entity)).any(|e| self.overlay.contains(e))
    }
}
