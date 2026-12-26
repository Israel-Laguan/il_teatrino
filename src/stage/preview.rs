//! Isolated preview layer bound to stable `SceneNodeId`s.
//!
//! Runtime preview writes live in [`PreviewPose`] during `Update` and are
//! applied to `Transform`/`Visibility` only for rendering (`PostUpdate`), then
//! restored to the exact authored values at the start of the next frame
//! (`First`) and on `SceneSaved` / `SceneOpened` events. Authored `.bsn` data is
//! never modified by scrubbing or previewing a cut.

use super::*;
use jackdaw_extension::document::{SceneOpened, SceneSaved};
use jackdaw_extension::scene::SceneNodeId;
use std::collections::HashMap;

/// Runtime-only preview transform/visibility computed for an entity.
/// Not `Reflect`ed and never persisted to `.bsn`.
#[derive(Component, Clone, Debug)]
pub struct PreviewPose {
    pub node_id: Option<SceneNodeId>,
    pub cut: String,
    #[allow(dead_code)]
    pub t: f32,
    pub translation: Option<Vec3>,
    pub rotation: Option<Quat>,
    pub scale: Option<Vec3>,
    pub visible: Option<Visibility>,
}

impl PreviewPose {
    /// A pose that changes nothing yet.
    pub fn empty(node_id: SceneNodeId, cut: &str, t: f32) -> Self {
        Self { node_id: Some(node_id), cut: cut.to_owned(), t, translation: None, rotation: None, scale: None, visible: None }
    }
}

/// Snapshot of an entity's authored values captured while preview is active.
#[derive(Clone, Debug)]
pub struct PreviewRecord {
    pub entity: Entity,
    pub authored_transform: Transform,
    pub authored_visibility: Visibility,
    pub written_transform: Transform,
    pub written_visibility: Visibility,
}

/// Tracks active preview writes keyed by stable `SceneNodeId` (and unkeyed entities).
#[derive(Resource, Default)]
pub struct PreviewLayer {
    pub by_node: HashMap<SceneNodeId, PreviewRecord>,
    pub unkeyed: HashMap<Entity, PreviewRecord>,
    pub applied_sample: Option<(String, f32)>,
    pub applied_epoch: u64,
    pub sample_epoch: u64,
}

impl PreviewLayer {
    pub fn record_for(&self, entity: Entity, node_id: Option<SceneNodeId>) -> Option<&PreviewRecord> {
        node_id.and_then(|id| self.by_node.get(&id)).or_else(|| self.unkeyed.get(&entity))
    }

    pub fn is_empty(&self) -> bool {
        self.by_node.is_empty() && self.unkeyed.is_empty()
    }

    /// Rebind an existing record when Jackdaw respawns an entity with the same `SceneNodeId`.
    pub fn rebind_entity(&mut self, node_id: SceneNodeId, new_entity: Entity) -> bool {
        if let Some(rec) = self.by_node.get_mut(&node_id) {
            rec.entity = new_entity;
            true
        } else {
            false
        }
    }

    /// Advance the immutable sample epoch whenever the active cut or time changes.
    pub fn bump_epoch(&mut self) -> u64 {
        self.sample_epoch = self.sample_epoch.wrapping_add(1);
        self.sample_epoch
    }
}

/// Where a node is in the document, and whether it is hidden there. While a cut is on screen, both can be those of the preview.
pub fn authored(world: &World, e: Entity) -> Option<(Transform, Visibility)> {
    let now = *world.get::<Transform>(e)?;
    let record = world.get_resource::<PreviewLayer>().and_then(|l| l.record_for(e, world.get(e).copied()));
    let record = record.filter(|r| r.entity == e);
    let seen = world.get::<Visibility>(e).copied().unwrap_or_default();
    Some((
        record.filter(|r| r.written_transform == now).map_or(now, |r| r.authored_transform),
        record.filter(|r| r.written_visibility == seen).map_or(seen, |r| r.authored_visibility),
    ))
}

/// Restore authored `Transform` and `Visibility` before `Update` / undo / save.
/// If the user explicitly edited the entity while preview was applied, keep their edit.
pub fn restore(mut layer: ResMut<PreviewLayer>, mut targets: Query<(&mut Transform, &mut Visibility)>) {
    restore_inner(&mut layer, &mut targets);
}

/// Restore all previewed entities immediately (e.g. before document save or scene reopen).
pub fn restore_world(world: &mut World) {
    let mut layer = world.remove_resource::<PreviewLayer>().unwrap_or_default();
    for (_, rec) in layer.by_node.drain() {
        restore_world_one(world, &rec);
    }
    for (_, rec) in layer.unkeyed.drain() {
        restore_world_one(world, &rec);
    }
    layer.applied_sample = None;
    world.insert_resource(layer);
}

fn restore_world_one(world: &mut World, rec: &PreviewRecord) {
    if let Some(mut tf) = world.get_mut::<Transform>(rec.entity)
        && *tf == rec.written_transform
    {
        *tf = rec.authored_transform;
    }
    if let Some(mut vis) = world.get_mut::<Visibility>(rec.entity)
        && *vis == rec.written_visibility
    {
        *vis = rec.authored_visibility;
    }
}

fn restore_inner(layer: &mut PreviewLayer, targets: &mut Query<(&mut Transform, &mut Visibility)>) {
    for (_, rec) in layer.by_node.drain() {
        restore_one(&rec, targets);
    }
    for (_, rec) in layer.unkeyed.drain() {
        restore_one(&rec, targets);
    }
    layer.applied_sample = None;
}

fn restore_one(rec: &PreviewRecord, targets: &mut Query<(&mut Transform, &mut Visibility)>) {
    let Ok((mut tf, mut vis)) = targets.get_mut(rec.entity) else { return };
    if *tf == rec.written_transform {
        *tf = rec.authored_transform;
    }
    if *vis == rec.written_visibility {
        *vis = rec.authored_visibility;
    }
}

/// Apply runtime [`PreviewPose`] values to `Transform` and `Visibility` for rendering.
pub fn apply(
    mut layer: ResMut<PreviewLayer>,
    state: Res<ActiveCutState>,
    poses: Query<(Entity, &PreviewPose, Option<&SceneNodeId>)>,
    mut targets: Query<(&mut Transform, &mut Visibility)>,
) {
    // Ensure clean baseline before applying the new frame.
    if !layer.is_empty() {
        restore_inner(&mut layer, &mut targets);
    }
    let Some(cut) = state.cut_name.as_deref() else { return };
    let mut applied_any = false;
    for (entity, pose, live_node_id) in &poses {
        if pose.cut != cut {
            continue;
        }
        let Ok((mut tf, mut vis)) = targets.get_mut(entity) else { continue };
        let authored_transform = *tf;
        let authored_visibility = *vis;
        if let Some(t) = pose.translation {
            tf.translation = t;
        }
        if let Some(r) = pose.rotation {
            tf.rotation = r;
        }
        if let Some(s) = pose.scale {
            tf.scale = s;
        }
        if let Some(v) = pose.visible {
            *vis = v;
        }
        let rec = PreviewRecord { entity, authored_transform, authored_visibility, written_transform: *tf, written_visibility: *vis };
        if let Some(node_id) = pose.node_id.or(live_node_id.copied()) {
            layer.by_node.insert(node_id, rec);
        } else {
            layer.unkeyed.insert(entity, rec);
        }
        applied_any = true;
    }
    if applied_any {
        layer.applied_sample = Some((cut.to_owned(), state.t));
        layer.applied_epoch = layer.sample_epoch;
    }
}

/// Ensure preview state is cleared when a scene opens or finishes saving.
pub fn on_scene_opened(_: On<SceneOpened>, mut layer: ResMut<PreviewLayer>, mut targets: Query<(&mut Transform, &mut Visibility)>) {
    restore_inner(&mut layer, &mut targets);
    layer.bump_epoch();
}

pub fn on_scene_saved(_: On<SceneSaved>, mut layer: ResMut<PreviewLayer>, mut targets: Query<(&mut Transform, &mut Visibility)>) {
    restore_inner(&mut layer, &mut targets);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_isolates_authored_transform_and_visibility_by_stable_node_id() {
        let mut app = App::new();
        app.init_resource::<PreviewLayer>();
        app.insert_resource(ActiveCutState { cut_name: Some("CUT-01".into()), t: 0.5 });
        app.add_systems(First, restore);
        app.add_systems(PostUpdate, apply.before(TransformSystems::Propagate));

        let node_id = SceneNodeId(0x1_0000_0001);
        let authored_tf = Transform::from_xyz(1.0, 2.0, 3.0);
        let entity = app
            .world_mut()
            .spawn((
                node_id,
                authored_tf,
                Visibility::Visible,
                PreviewPose {
                    node_id: Some(node_id),
                    cut: "CUT-01".into(),
                    t: 0.5,
                    translation: Some(Vec3::new(10.0, 20.0, 30.0)),
                    rotation: None,
                    scale: None,
                    visible: Some(Visibility::Hidden),
                },
            ))
            .id();

        app.update();
        // After PostUpdate, rendered transform is the preview value.
        assert_eq!(app.world().get::<Transform>(entity).unwrap().translation, Vec3::new(10.0, 20.0, 30.0));
        assert_eq!(*app.world().get::<Visibility>(entity).unwrap(), Visibility::Hidden);
        assert!(app.world().resource::<PreviewLayer>().by_node.contains_key(&node_id));

        // Simulate save/reopen restoring authored state before Update runs.
        restore_world(app.world_mut());
        assert_eq!(*app.world().get::<Transform>(entity).unwrap(), authored_tf);
        assert_eq!(*app.world().get::<Visibility>(entity).unwrap(), Visibility::Visible);
        assert!(app.world().resource::<PreviewLayer>().is_empty());
    }

    #[test]
    fn user_edit_during_preview_is_preserved_on_restore() {
        let mut app = App::new();
        app.init_resource::<PreviewLayer>();
        app.insert_resource(ActiveCutState { cut_name: Some("CUT-01".into()), t: 0.5 });
        app.add_systems(First, restore);
        app.add_systems(PostUpdate, apply.before(TransformSystems::Propagate));

        let node_id = SceneNodeId(0x1_0000_0002);
        let entity = app
            .world_mut()
            .spawn((
                node_id,
                Transform::from_xyz(0.0, 0.0, 0.0),
                Visibility::Inherited,
                PreviewPose {
                    node_id: Some(node_id),
                    cut: "CUT-01".into(),
                    t: 0.5,
                    translation: Some(Vec3::new(5.0, 0.0, 0.0)),
                    rotation: None,
                    scale: None,
                    visible: None,
                },
            ))
            .id();

        app.update();
        assert_eq!(app.world().get::<Transform>(entity).unwrap().translation, Vec3::new(5.0, 0.0, 0.0));

        // User edits transform explicitly while preview is active.
        let edited = Vec3::new(99.0, 1.0, 2.0);
        app.world_mut().get_mut::<Transform>(entity).unwrap().translation = edited;
        restore_world(app.world_mut());
        assert_eq!(app.world().get::<Transform>(entity).unwrap().translation, edited);
    }

    #[test]
    fn rebind_by_stable_node_id_updates_live_entity() {
        let mut layer = PreviewLayer::default();
        let node_id = SceneNodeId(0x1_0000_0003);
        let old_e = Entity::from_raw_u32(10).unwrap();
        let new_e = Entity::from_raw_u32(42).unwrap();
        layer.by_node.insert(
            node_id,
            PreviewRecord {
                entity: old_e,
                authored_transform: Transform::IDENTITY,
                authored_visibility: Visibility::Inherited,
                written_transform: Transform::from_xyz(2.0, 0.0, 0.0),
                written_visibility: Visibility::Inherited,
            },
        );
        assert!(layer.rebind_entity(node_id, new_e));
        assert_eq!(layer.by_node[&node_id].entity, new_e);
        assert!(!layer.rebind_entity(SceneNodeId(0x1_0000_9999), new_e));
    }
}
