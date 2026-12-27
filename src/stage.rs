//! Preview a shot's actors in place. Each glTF tree owns its clip and pose.
pub mod core_eval;
pub mod preview;
pub mod suspend;

use super::*;
use bevy::{
    animation::graph::{AnimationGraph, AnimationGraphHandle},
    gltf::GltfMaterialName,
};
use jackdaw_extension::scene::SceneNodeId;

#[derive(Component, Reflect, Default, Clone, Debug, PartialEq)]
#[reflect(Component, Default)]
#[component(on_insert = crate::cuts::show::<Self>, on_remove = crate::cuts::hide::<Self>)]
pub struct IlTeatrinoTrack {
    pub cut: String,
    pub start: Vec3,
    pub via: Vec3,
    pub via_t: f32,
    pub end: Vec3,
    pub clip: String,
    pub start_sec: f32,
    pub end_sec: f32,
    pub clothing: String,
}

impl IlTeatrinoTrack {
    pub fn sample(&self, t: f32) -> Vec3 {
        sequence::way(self.start, self.via, self.via_t, self.end, t)
    }
    pub fn seconds(&self, t: f32) -> f32 {
        self.start_sec + (self.end_sec - self.start_sec) * t
    }
}

#[derive(Component)]
pub struct BoundTrack {
    pub players: Vec<Entity>,
    pub slots: Vec<Entity>,
    pub seconds: f32,
    pub clip: String,
    /// It keeps the clips, also while the actor is out of view and its player has no graph.
    pub(crate) graph: Option<Handle<AnimationGraph>>,
    samples: Vec<(bevy::animation::graph::AnimationNodeIndex, f32)>,
}

#[cfg(test)]
impl BoundTrack {
    pub fn test(players: Vec<Entity>) -> Self {
        Self { players, slots: vec![], seconds: 0., clip: String::new(), graph: None, samples: vec![] }
    }
}

type GraphKey = (Vec<AssetId<AnimationClip>>, Vec<bevy::animation::AnimationTargetId>, bool);
#[derive(Resource, Default)]
pub struct GraphCache(std::collections::HashMap<GraphKey, (AssetId<AnimationGraph>, Vec<bevy::animation::graph::AnimationNodeIndex>)>);
use sequence::{fade as blend, wrap as seconds};

#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub fn stage_tracks(
    mut commands: Commands,
    state: Res<ActiveCutState>,
    mut roots: Query<(
        Entity,
        Ref<Shown<IlTeatrinoTrack>>,
        Option<&SceneNodeId>,
        Option<&mut BoundTrack>,
        Option<Ref<Shown<humanoid::IlTeatrinoCharacter>>>,
        Option<Ref<humanoid::RigBindings>>,
        Option<&detail::Detail>,
        Option<Ref<RigProfile>>,
        Option<&suspend::Offscreen>,
        Has<suspend::Suspended>,
    )>,
    children: Query<&Children>,
    mut players: Query<&mut AnimationPlayer>,
    slots: Query<(&GltfMaterialName, &MeshMaterial3d<StandardMaterial>)>,
    materials: Res<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
    clips: Res<Assets<AnimationClip>>,
    mut graphs: ResMut<Assets<AnimationGraph>>,
    mut cache: ResMut<GraphCache>,
    transport: Res<humanoid::Transport>,
    still: Query<&capture::Still>,
) {
    let Some(cut) = state.cut_name.as_deref() else { return };
    cache.0.retain(|_, (id, _)| graphs.contains(*id));
    let capturing = !still.is_empty();
    for (root, track, node_id, mut bound, character, rig, detail, profile, offscreen, suspended) in &mut roots {
        commands.entity(root).remove::<core_eval::CorePreview>();
        if track.cut != cut {
            if let Some(b) = bound.as_ref() {
                for &e in &b.players {
                    if let Ok(mut p) = players.get_mut(e) {
                        p.stop_all();
                    }
                    // Dropping the last handle frees the graph and its clips.
                    commands.entity(e).try_remove::<AnimationGraphHandle>();
                }
                commands.entity(root).remove::<BoundTrack>().remove::<PendingClip>();
            }
            commands.entity(root).remove::<PendingClip>();
            commands.entity(root).insert(preview::PreviewPose {
                node_id: node_id.copied(),
                cut: cut.to_owned(),
                t: state.t,
                translation: None,
                rotation: None,
                scale: None,
                visible: Some(Visibility::Hidden),
            });
            continue;
        }
        let pos = track.sample(state.t);
        commands.entity(root).insert(preview::PreviewPose {
            node_id: node_id.copied(),
            cut: cut.to_owned(),
            t: state.t,
            translation: Some(pos),
            rotation: None,
            scale: None,
            visible: Some(Visibility::Inherited),
        });
        // Reveal, reload and undo can replace glTF descendants under the same document root.
        if let Some(b) = bound.as_mut()
            && !track.is_changed()
            && !rig.as_ref().is_some_and(|r| r.is_changed())
            && (character.is_none() || rig.is_some())
            && !profile.as_ref().is_some_and(|p| p.is_changed())
            && !character.as_ref().is_some_and(|c| c.is_changed())
            && rig.as_ref().is_none_or(|r| b.players.iter().all(|e| r.players.contains(e)))
            && b.players.iter().all(|&e| players.get(e).is_ok_and(|p| p.playing_animations().next().is_some()))
            && b.slots.iter().all(|&e| slots.get(e).is_ok_and(|(_, m)| materials.contains(&m.0)))
        {
            let resumed = offscreen.is_some_and(|o| o.resumed);
            if suspended || (!state.is_changed() && !transport.is_changed() && !capturing && !resumed) {
                continue;
            }
            // The stable path only touches local player state. No asset requests,
            // hierarchy walks, graph allocations or structural changes while seeking.
            let elapsed = track.seconds(state.t);
            let skip = transport.0 && !capturing && detail.is_some_and(|d| d.skip);
            for &e in &b.players {
                if let Ok(mut p) = players.get_mut(e) {
                    seek(&mut p, &b.samples, elapsed, character.as_deref().map(|c| &c.0), skip);
                }
            }
            if let Some(&(node, _)) = b.samples.first()
                && let Some(player) = b.players.first().and_then(|e| players.get(*e).ok())
                && let Some(active) = player.animation(node)
            {
                b.seconds = active.seek_time();
            }
            continue;
        }
        if bound.is_some() {
            commands.entity(root).remove::<BoundTrack>();
        }
        let controls = character.as_deref().map(|c| &c.0);
        let profile = RigProfile::or_empty(profile.as_deref());
        let asset_dir = rig.as_ref().map_or("", |r| r.asset_dir.as_str());
        let key = controls.filter(|c| !c.clip.is_empty()).map(|c| c.path(asset_dir, profile, &c.clip)).unwrap_or_else(|| track.clip.clone());
        let mut status = BoundTrack { players: vec![], slots: vec![], seconds: 0., clip: key.clone(), graph: None, samples: vec![] };
        if !key.is_empty() {
            if character.is_some() && rig.is_none() {
                continue;
            }
            let mut paths = vec![key];
            let previous = controls.is_some_and(|c| !c.previous.is_empty());
            let layer = controls.is_some_and(|c| !c.layer.is_empty());
            if let Some(c) = controls {
                if previous {
                    paths.push(c.path(asset_dir, profile, &c.previous));
                }
                if layer {
                    paths.push(c.path(asset_dir, profile, &c.layer));
                }
            }
            let mut masked = vec![];
            if layer
                && let (Some(c), Some(rig)) = (controls, rig.as_deref())
                && !c.mask.is_empty()
            {
                for (name, id) in &rig.targets {
                    if !c.mask.split(',').any(|b| b.trim() == name) {
                        masked.push(*id);
                    }
                }
            }
            // The rig's traversal order and repeated joints do not change which joints are masked.
            masked.sort_unstable();
            masked.dedup();
            let handles: Vec<Handle<AnimationClip>> = paths.into_iter().map(|p| server.load(p)).collect();
            let durations: Option<Vec<f32>> = handles.iter().map(|h| clips.get(h).map(|a| a.duration().max(f32::EPSILON))).collect();
            let Some(durations) = durations else {
                commands.entity(root).insert(PendingClip(handles));
                continue;
            };
            let identity = (handles.iter().map(Handle::id).collect::<Vec<_>>(), masked, layer);
            let (graph, nodes) = if let Some((id, nodes)) = cache.0.get(&identity)
                && let Some(handle) = graphs.get_strong_handle(*id)
            {
                (handle, nodes.clone())
            } else {
                let mut g = AnimationGraph::new();
                for id in &identity.1 {
                    g.add_target_to_mask_group(*id, 0);
                }
                let nodes: Vec<_> = handles
                    .iter()
                    .enumerate()
                    .map(|(i, h)| {
                        let mask = if layer && i + 1 == handles.len() { 1 } else { 0 };
                        g.add_clip_with_mask(h.clone(), mask, 1., g.root)
                    })
                    .collect();
                let handle = graphs.add(g);
                cache.0.insert(identity, (handle.id(), nodes.clone()));
                (handle, nodes)
            };
            let elapsed = track.seconds(state.t);
            status.samples = nodes.into_iter().zip(durations).collect();
            let entities =
                if let Some(r) = rig.as_deref() { r.players.clone() } else { children.iter_descendants(root).filter(|e| players.contains(*e)).collect() };
            for e in entities {
                let Ok(mut player) = players.get_mut(e) else { continue };
                if !bound.as_ref().is_some_and(|b| b.graph.as_ref() == Some(&graph) && b.players.contains(&e)) {
                    commands.entity(e).insert(AnimationGraphHandle(graph.clone()));
                    player.stop_all();
                }
                let skipped = transport.0 && !capturing && detail.is_some_and(|d| d.skip);
                status.seconds = seek(&mut player, &status.samples, elapsed, controls, skipped);
                status.players.push(e);
            }
            if status.players.is_empty() {
                commands.entity(root).insert(PendingClip(handles));
                continue;
            }
            status.graph = Some(graph);
        }
        if Srgba::hex(&track.clothing).is_ok() {
            let slot_entities: Vec<Entity> = if let Some(r) = rig.as_deref()
                && !r.clothing_slots.is_empty()
            {
                r.clothing_slots.clone()
            } else {
                children.iter_descendants(root).collect()
            };
            for e in slot_entities {
                if let Ok((slot, material)) = slots.get(e)
                    && slot.0 == "clothing"
                {
                    if !materials.contains(&material.0) {
                        continue;
                    }
                    status.slots.push(e);
                }
            }
            if status.slots.is_empty() {
                continue;
            }
        }
        commands.entity(root).insert(status).remove::<PendingClip>();
    }
}

// Hold a strong handle between the load request and graph construction.
#[derive(Component)]
pub struct PendingClip(#[allow(dead_code)] Vec<Handle<AnimationClip>>);

// Restore the evaluated base before the next animation pass. Never compound deltas.
// Change detection is bypassed because `pose` reports every rotation that really differs.
pub fn restore(mut bones: Query<(&mut Transform, &mut RestBoneRotation)>) {
    for (mut tf, mut rest) in &mut bones {
        if rest.active {
            tf.bypass_change_detection().rotation = rest.base;
            rest.active = false;
        }
    }
}

/// Parsed overrides per actor. `bones` is filled only for an indexed rig.
#[derive(Default)]
pub struct ResolvedPose {
    visited: bool,
    joints: Vec<(String, Quat)>,
    bones: Vec<(Entity, Quat)>,
    varied: bool,
    indexed: bool,
}

fn resolve_pose(pose: &IlTeatrinoPose, name: Option<&Name>, variation: Option<&core_eval::IlTeatrinoPoseVariation>) -> Vec<(String, Quat)> {
    let mut overrides: Vec<(String, [f32; 3])> = Vec::new();
    for (joint, angles) in parse_bone_overrides(&pose.bone_overrides) {
        // The first entry for a joint wins.
        if !overrides.iter().any(|(k, _)| k == joint) {
            overrides.push((joint.to_owned(), angles));
        }
    }
    if let Some(var) = variation {
        for (joint, delta) in var.offsets(name.map_or("", Name::as_str)) {
            if let Some((_, existing)) = overrides.iter_mut().find(|(k, _)| k == &joint) {
                for i in 0..3 {
                    existing[i] += delta[i];
                }
            } else {
                overrides.push((joint, delta));
            }
        }
    }
    overrides.into_iter().map(|(joint, [x, y, z])| (joint, Quat::from_euler(EulerRot::XYZ, x.to_radians(), y.to_radians(), z.to_radians()))).collect()
}

#[expect(clippy::type_complexity, clippy::too_many_arguments, reason = "Bevy system parameters")]
pub fn pose(
    mut commands: Commands,
    children: Query<&Children>,
    roots: Query<
        (
            Entity,
            Ref<Shown<IlTeatrinoPose>>,
            Option<Ref<Name>>,
            Option<&Shown<IlTeatrinoTrack>>,
            Option<Ref<humanoid::RigBindings>>,
            Option<Ref<Shown<core_eval::IlTeatrinoPoseVariation>>>,
        ),
        Without<suspend::Suspended>,
    >,
    boundaries: Query<(), Or<(With<IlTeatrinoPose>, With<super::canonical::GarmentSlotRoot>, With<super::canonical::PropSocketRoot>)>>,
    names: Query<&Name>,
    mut bones: Query<(&mut Transform, Option<&mut RestBoneRotation>)>,
    rested: Query<Entity, With<RestBoneRotation>>,
    state: Res<ActiveCutState>,
    mut cache: Local<bevy::ecs::entity::EntityHashMap<ResolvedPose>>,
) {
    let mut write = |commands: &mut Commands, e: Entity, delta: Quat| {
        let Ok((mut tf, rest)) = bones.get_mut(e) else { return };
        let base = tf.rotation;
        let written = (base * delta).normalize();
        let same = rest.as_ref().is_some_and(|r| r.written == written);
        if same {
            // The renderer already has this rotation.
            tf.bypass_change_detection().rotation = written;
        } else {
            tf.rotation = written;
        }
        let next = RestBoneRotation { base, written, active: true };
        match rest {
            Some(mut rest) => *rest = next,
            None => {
                commands.entity(e).insert(next);
            }
        }
    };
    for (root, pose, name, track, rig, variation) in &roots {
        if track.is_some_and(|tr| Some(tr.cut.as_str()) != state.cut_name.as_deref()) {
            continue;
        }
        let known = cache.contains_key(&root);
        let resolved = cache.entry(root).or_default();
        resolved.visited = true;
        let stale = !known
            || pose.is_changed()
            || name.as_ref().is_some_and(|n| n.is_changed())
            || variation.as_ref().map_or(resolved.varied, |v| v.is_changed())
            || rig.as_ref().map_or(resolved.indexed, |r| r.is_changed() || !resolved.indexed);
        if stale {
            resolved.joints = resolve_pose(&pose, name.as_deref(), variation.as_deref().map(|v| &v.0));
            resolved.varied = variation.is_some();
            resolved.indexed = rig.is_some();
            resolved.bones.clear();
            for (joint, e) in rig.iter().flat_map(|r| &r.named_bones).filter(|(_, e)| *e != root) {
                if let Some((_, delta)) = resolved.joints.iter().find(|(n, _)| n == joint) {
                    resolved.bones.push((*e, *delta));
                }
            }
        }
        if resolved.joints.is_empty() {
            continue;
        }
        if resolved.indexed {
            for &(e, delta) in &resolved.bones {
                write(&mut commands, e, delta);
            }
            continue;
        }
        let mut found = Vec::new();
        let mut stack = vec![root];
        while let Some(e) = stack.pop() {
            if e != root && boundaries.contains(e) {
                continue;
            }
            if let Ok(nodes) = children.get(e) {
                stack.extend(nodes.iter());
            }
            if e != root {
                found.push(e);
            }
        }
        for e in found {
            let Some(delta) = names.get(e).ok().and_then(|n| resolved.joints.iter().find(|(j, _)| j == n.as_str())).map(|(_, d)| *d) else { continue };
            write(&mut commands, e, delta);
        }
    }
    // An edit to an actor that was skipped this time would go unnoticed, so resolve it afresh when it returns.
    cache.retain(|_, resolved| std::mem::take(&mut resolved.visited));
    // A joint that lost its override went back to its base without a change tick. Report it once.
    for e in &rested {
        if let Ok((mut tf, Some(rest))) = bones.get_mut(e)
            && !rest.active
        {
            tf.set_changed();
            commands.entity(e).remove::<RestBoneRotation>();
        }
    }
}

#[cfg(test)]
mod rig_cache_tests {
    use super::*;

    #[test]
    fn cached_pose_applies_to_duplicate_joint_names() {
        let mut app = App::new();
        app.init_resource::<ActiveCutState>().add_systems(Update, pose);
        let first = app.world_mut().spawn((Name::new("head"), Transform::default())).id();
        let second = app.world_mut().spawn((Name::new("head"), Transform::default())).id();
        let rig = humanoid::RigBindings { named_bones: vec![("head".into(), first), ("head".into(), second)], ..default() };
        app.world_mut().spawn((IlTeatrinoPose { bone_overrides: "head=0,90,0".into(), ..default() }, rig));
        app.update();
        for entity in [first, second] {
            let rotation = app.world().get::<Transform>(entity).unwrap().rotation;
            assert!(rotation.abs_diff_eq(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), 1e-5));
        }
    }

    #[test]
    fn poses_authored_while_their_cut_is_inactive_apply_when_it_starts() {
        let mut app = App::new();
        cuts::resolve_in(&mut app, PreUpdate);
        app.init_resource::<ActiveCutState>().add_systems(Update, (restore, pose).chain());
        let track = IlTeatrinoTrack { cut: "night".into(), ..default() };
        let actor = app.world_mut().spawn((IlTeatrinoPose { bone_overrides: "head=0,90,0".into(), ..default() }, track)).id();
        let head = app.world_mut().spawn((Name::new("head"), Transform::default(), ChildOf(actor))).id();
        let rotation = |app: &App| app.world().get::<Transform>(head).unwrap().rotation;
        app.update();
        assert_eq!(rotation(&app), Quat::IDENTITY);
        app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some("night".into());
        app.update();
        assert!(rotation(&app).abs_diff_eq(Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), 1e-5));
        app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some("day".into());
        app.update();
        app.world_mut().get_mut::<IlTeatrinoPose>(actor).unwrap().bone_overrides = "head=0,0,90".into();
        app.update();
        assert_eq!(rotation(&app), Quat::IDENTITY);
        app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some("night".into());
        app.update();
        assert!(rotation(&app).abs_diff_eq(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2), 1e-5));
    }

    #[test]
    fn unchanged_overrides_write_nothing_and_edits_restore_the_base() {
        #[derive(Resource, Default)]
        struct Written(usize);
        let mut app = App::new();
        cuts::resolve_in(&mut app, PreUpdate);
        app.init_resource::<ActiveCutState>()
            .init_resource::<Written>()
            .add_systems(Update, (restore, pose).chain())
            .add_systems(Last, |changed: Query<(), Changed<Transform>>, mut n: ResMut<Written>| n.0 = changed.iter().count());
        let rest = Quat::from_rotation_x(0.3);
        let head = app.world_mut().spawn((Name::new("head"), Transform::from_rotation(rest))).id();
        let other = app.world_mut().spawn((Name::new("head"), Transform::IDENTITY)).id();
        let rig = |e| humanoid::RigBindings { named_bones: vec![("head".into(), e)], ..default() };
        let actor = app.world_mut().spawn((IlTeatrinoPose { bone_overrides: "head=0,90,0".into(), ..default() }, rig(head))).id();
        app.world_mut().spawn((IlTeatrinoPose { bone_overrides: "head=0,0,45".into(), ..default() }, rig(other)));
        app.update();
        let rotation = |app: &App, e| app.world().get::<Transform>(e).unwrap().rotation;
        let posed = rotation(&app, head);
        assert!(posed.abs_diff_eq(rest * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), 1e-5));
        for _ in 0..3 {
            app.update();
            assert_eq!(app.world().resource::<Written>().0, 0);
            assert_eq!(rotation(&app, head), posed);
        }
        // Another actor keeps its own override while this one is cleared.
        app.world_mut().get_mut::<IlTeatrinoPose>(actor).unwrap().bone_overrides.clear();
        app.update();
        assert_eq!(app.world().resource::<Written>().0, 1);
        assert_eq!(rotation(&app, head), rest);
        assert!(app.world().get::<RestBoneRotation>(head).is_none());
        assert!(rotation(&app, other).abs_diff_eq(Quat::from_rotation_z(std::f32::consts::FRAC_PI_4), 1e-5));
        app.update();
        assert_eq!(app.world().resource::<Written>().0, 0);
        // Animation under an override still shows through.
        app.world_mut().get_mut::<Transform>(other).unwrap().rotation = Quat::IDENTITY;
        app.world_mut().get_mut::<IlTeatrinoPose>(actor).unwrap().bone_overrides = "head=10,0,0".into();
        app.update();
        assert!(rotation(&app, head).abs_diff_eq(rest * Quat::from_rotation_x(10_f32.to_radians()), 1e-5));
    }

    #[test]
    fn equivalent_layer_masks_share_one_graph() {
        let mut app = App::new();
        app.add_plugins((bevy::app::TaskPoolPlugin::default(), AssetPlugin::default()))
            .insert_resource(ActiveCutState { cut_name: Some("a".into()), t: 0. })
            .init_resource::<GraphCache>()
            .init_resource::<humanoid::Transport>()
            .init_asset::<AnimationClip>()
            .init_asset::<AnimationGraph>()
            .init_asset::<StandardMaterial>()
            .add_systems(Update, stage_tracks);
        let server = app.world().resource::<AssetServer>().clone();
        let clips: Vec<Handle<AnimationClip>> = ["walk.glb", "wave.glb"].map(|p| server.load(p)).into();
        for clip in &clips {
            app.world_mut().resource_mut::<Assets<AnimationClip>>().insert(clip, AnimationClip::default()).unwrap();
        }
        let id = |n: &str| (n.to_owned(), bevy::animation::AnimationTargetId::from_name(&Name::new(n.to_owned())));
        let mut spawn = |mask: &str, joints: &[&str]| {
            let player = app.world_mut().spawn(AnimationPlayer::default()).id();
            let rig = humanoid::RigBindings { players: vec![player], targets: joints.iter().map(|n| id(n)).collect(), ..default() };
            let actor = humanoid::IlTeatrinoCharacter { clip: "walk.glb".into(), layer: "wave.glb".into(), mask: mask.into(), ..default() };
            app.world_mut().spawn((IlTeatrinoTrack { cut: "a".into(), ..default() }, actor, rig));
        };
        spawn("arm, hand", &["leg", "foot", "arm", "hand"]);
        spawn("hand,arm,hand", &["foot", "hand", "leg", "leg", "arm"]);
        spawn("arm", &["leg", "foot", "arm", "hand"]);
        app.update();
        app.update();
        assert_eq!(app.world().resource::<Assets<AnimationGraph>>().len(), 2);
    }

    #[test]
    fn respawn_rebinds_pose_clip_and_material_override() {
        let mut app = App::new();
        app.add_plugins((bevy::app::TaskPoolPlugin::default(), AssetPlugin::default()));
        app.init_resource::<ActiveCutState>();
        app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some("CUT-01".into());
        app.world_mut().resource_mut::<ActiveCutState>().t = 0.5;
        app.init_resource::<GraphCache>();
        app.init_resource::<humanoid::Transport>();
        app.init_resource::<Assets<AnimationClip>>();
        app.init_resource::<Assets<AnimationGraph>>();
        app.init_asset::<StandardMaterial>();
        app.init_resource::<core_eval::CoreFrameState>();
        app.add_systems(Update, (humanoid::index_rigs, stage_tracks, material_slots::apply, pose).chain());

        let clip_handle = app.world_mut().resource_mut::<Assets<AnimationClip>>().add(AnimationClip::default());
        let base_mat = app.world_mut().resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial::default());
        let root = app
            .world_mut()
            .spawn((
                Transform::IDENTITY,
                Visibility::Inherited,
                IlTeatrinoTrack { cut: "CUT-01".into(), start: Vec3::ZERO, end: Vec3::X * 2.0, clothing: "#ff0000".into(), ..default() },
                IlTeatrinoPose { bone_overrides: "head=0,45,0".into(), ..default() },
                humanoid::IlTeatrinoCharacter { ..default() },
            ))
            .id();

        let spawn_tree = |world: &mut World, base_mat: Handle<StandardMaterial>| {
            let skin = world.spawn(bevy::mesh::skinning::SkinnedMesh { inverse_bindposes: default(), joints: vec![] }).id();
            let player = world.spawn(AnimationPlayer::default()).id();
            let head = world.spawn((Name::new("head"), Transform::IDENTITY)).id();
            let cloth = world.spawn((GltfMaterialName("clothing".into()), MeshMaterial3d(base_mat))).id();
            world.entity_mut(root).add_children(&[skin, player, head, cloth]);
            (skin, player, head, cloth)
        };

        let (skin1, player1, head1, cloth1) = spawn_tree(app.world_mut(), base_mat.clone());
        let _ = clip_handle;
        app.update();
        // Material override applied to clothing slot and pose applied to head.
        let m1_h = app.world().get::<MeshMaterial3d<StandardMaterial>>(cloth1).unwrap().0.clone();
        assert_eq!(app.world().resource::<Assets<StandardMaterial>>().get(&m1_h).unwrap().base_color, Color::Srgba(Srgba::hex("#ff0000").unwrap()));
        assert!(app.world().get::<Transform>(head1).unwrap().rotation.abs_diff_eq(Quat::from_rotation_y(45.0_f32.to_radians()), 1e-4));
        let builds_after_first = app.world().get::<humanoid::RigBindings>(root).unwrap().cache_builds;

        // Second tick hits cache without rebuilding.
        app.update();
        assert_eq!(app.world().get::<humanoid::RigBindings>(root).unwrap().cache_builds, builds_after_first);

        // Simulate glTF respawn: despawn old tree and spawn brand-new entities under same root.
        for e in [skin1, player1, head1, cloth1] {
            app.world_mut().despawn(e);
        }
        let (_skin2, player2, head2, cloth2) = spawn_tree(app.world_mut(), base_mat);
        app.update();

        // RigBindings invalidated and rebuilt; BoundTrack rebound to new player & clothing slot; pose reapplied to new head!
        let rig = app.world().get::<humanoid::RigBindings>(root).unwrap();
        assert!(rig.cache_builds > builds_after_first);
        assert!(rig.players.contains(&player2));
        let bound = app.world().get::<BoundTrack>(root).unwrap();
        assert_eq!(bound.slots, vec![cloth2]);
        let m2_h = app.world().get::<MeshMaterial3d<StandardMaterial>>(cloth2).unwrap().0.clone();
        assert_eq!(app.world().resource::<Assets<StandardMaterial>>().get(&m2_h).unwrap().base_color, Color::Srgba(Srgba::hex("#ff0000").unwrap()));
        assert!(app.world().get::<Transform>(head2).unwrap().rotation.abs_diff_eq(Quat::from_rotation_y(45.0_f32.to_radians()), 1e-4));
        // PreviewPose isolated: authored root Transform stays at ZERO.
        assert_eq!(app.world().get::<Transform>(root).unwrap().translation, Vec3::ZERO);
        assert_eq!(app.world().get::<preview::PreviewPose>(root).unwrap().translation, Some(Vec3::X));
    }
}

fn seek(
    player: &mut AnimationPlayer,
    samples: &[(bevy::animation::graph::AnimationNodeIndex, f32)],
    elapsed: f32,
    controls: Option<&humanoid::IlTeatrinoCharacter>,
    skipped: bool,
) -> f32 {
    let previous = controls.is_some_and(|c| !c.previous.is_empty());
    let speed = controls.map_or(1., |c| c.speed);
    let fade = controls.filter(|_| previous).map_or(1., |c| blend(elapsed - c.transition, c.fade));
    let once = controls.is_some_and(|c| c.once);
    let phase = controls.map_or(0., |c| c.phase());
    let start = controls.filter(|_| previous).map_or(0., |c| c.transition);
    let mut primary = 0.;
    for (i, &(node, duration)) in samples.iter().enumerate() {
        let t = if i == 0 && previous { (elapsed - start).max(0.) } else { elapsed };
        let offset = if once && speed < 0. { duration } else { phase * duration };
        let sample = seconds(t * speed + offset, duration, once);
        if i == 0 {
            primary = sample;
        }
        let weight = if skipped {
            0.
        } else if i == 0 {
            fade
        } else if i == 1 && previous {
            1. - fade
        } else {
            let w = controls.map_or(0., |c| c.weight);
            w / (1. - w).max(0.00001)
        };
        player.play(node).pause().set_weight(weight).set_seek_time(sample);
    }
    primary
}

#[test]
fn absolute_samples_and_transitions() {
    assert_eq!(seconds(-0.5, 2., false), 1.5);
    assert_eq!(seconds(2., 2., false), 0.);
    assert_eq!(seconds(2., 2., true), 2.);
    assert_eq!(blend(0.25, 0.5), 0.5);
    assert_eq!(blend(-1., 0.), 0.);
    assert_eq!(blend(0., 0.), 1.);
}

/// Saved scenes have such clips, so this has to stay as it is (T-118).
#[test]
fn a_seed_makes_a_one_shot_clip_start_partway() {
    let samples = [(bevy::animation::graph::AnimationNodeIndex::new(1), 2.)];
    let at = |c: &humanoid::IlTeatrinoCharacter, elapsed: f32| seek(&mut AnimationPlayer::default(), &samples, elapsed, Some(c), false);
    let mut c = humanoid::IlTeatrinoCharacter { once: true, seed: 7, ..default() };
    let start = c.phase() * 2.;
    assert!(start > 0.1 && start < 1.9, "{start}");
    // The seed shifts it as it shifts a loop. It ends earlier, and then stays at its last pose.
    assert_eq!([at(&c, 0.), at(&c, 0.05)], [start, start + 0.05]);
    assert_eq!([at(&c, 2. - start), at(&c, 2.), at(&c, 9.)], [2.; 3]);
    c.once = false;
    assert!(at(&c, 0.) == start && (at(&c, 2.) - start).abs() < 1e-5);
    // Without a seed, or backwards, all of it plays.
    c.once = true;
    c.speed = -1.;
    assert_eq!([at(&c, 0.), at(&c, 2.)], [2., 0.]);
    c.speed = 1.;
    c.seed = 0;
    assert_eq!([at(&c, 0.), at(&c, 1.5), at(&c, 9.)], [0., 1.5, 2.]);
}
