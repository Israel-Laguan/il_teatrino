//! Preview a shot's actors in place. Each glTF tree owns its clip and pose.
pub mod core_eval;
pub mod preview;

use super::*;
use bevy::{
    animation::graph::{AnimationGraph, AnimationGraphHandle},
    gltf::GltfMaterialName,
};
use jackdaw_extension::scene::SceneNodeId;

#[derive(Component, Reflect, Default, Clone)]
#[reflect(Component, Default)]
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
        if self.via_t <= 0. || self.via_t >= 1. {
            self.start.lerp(self.end, t)
        } else if t <= self.via_t {
            self.start.lerp(self.via, t / self.via_t)
        } else {
            self.via.lerp(self.end, (t - self.via_t) / (1. - self.via_t))
        }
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
    graph: Option<Handle<AnimationGraph>>,
    samples: Vec<(bevy::animation::graph::AnimationNodeIndex, f32)>,
}

type GraphKey = (Vec<AssetId<AnimationClip>>, Vec<bevy::animation::AnimationTargetId>, bool);
#[derive(Resource, Default)]
pub struct GraphCache(std::collections::HashMap<GraphKey, (AssetId<AnimationGraph>, Vec<bevy::animation::graph::AnimationNodeIndex>)>);
fn blend(t: f32, duration: f32) -> f32 {
    if duration <= 0. {
        return if t >= 0. { 1. } else { 0. };
    }
    let x = (t / duration).clamp(0., 1.);
    x * x * (3. - 2. * x)
}
fn seconds(t: f32, d: f32, once: bool) -> f32 {
    if once { t.clamp(0., d) } else { t.rem_euclid(d) }
}

fn clothing_matches(material: &StandardMaterial, clothing: &str) -> bool {
    material.base_color_texture.is_some() || Srgba::hex(clothing).ok().is_some_and(|color| material.base_color == Color::Srgba(color))
}

fn clothing_override(material: &StandardMaterial, color: Srgba) -> Option<StandardMaterial> {
    if material.base_color_texture.is_some() || material.base_color == Color::Srgba(color) {
        return None;
    }
    Some(StandardMaterial { base_color: Color::Srgba(color), ..material.clone() })
}

#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub fn stage_tracks(
    mut commands: Commands,
    state: Res<ActiveCutState>,
    mut roots: Query<(
        Entity,
        Ref<IlTeatrinoTrack>,
        Option<&SceneNodeId>,
        Option<&mut BoundTrack>,
        Option<Ref<humanoid::IlTeatrinoCharacter>>,
        Option<Ref<humanoid::RigBindings>>,
        Option<&detail::Detail>,
        Option<Ref<RigProfile>>,
    )>,
    children: Query<&Children>,
    mut players: Query<&mut AnimationPlayer>,
    mut slots: Query<(&GltfMaterialName, &mut MeshMaterial3d<StandardMaterial>)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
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
    for (root, track, node_id, mut bound, character, rig, detail, profile) in &mut roots {
        commands.entity(root).remove::<core_eval::CorePreview>();
        if track.cut != cut {
            if let Some(b) = bound.as_ref() {
                for &e in &b.players {
                    if let Ok(mut p) = players.get_mut(e) {
                        p.stop_all();
                    }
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
            && b.slots.iter().all(|&e| slots.get(e).is_ok_and(|(_, m)| materials.get(&m.0).is_some_and(|m| clothing_matches(m, &track.clothing))))
        {
            if !state.is_changed() && !transport.is_changed() && !capturing {
                continue;
            }
            // The stable path only touches local player state. No asset requests,
            // hierarchy walks, graph allocations or structural changes while seeking.
            let elapsed = track.seconds(state.t);
            let skip = transport.0 && !capturing && detail.is_some_and(|d| d.skip);
            for &e in &b.players {
                if let Ok(mut p) = players.get_mut(e) {
                    seek(&mut p, &b.samples, elapsed, character.as_deref(), skip);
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
        let controls = character.as_deref();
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
        if let Ok(color) = Srgba::hex(&track.clothing) {
            let slot_entities: Vec<Entity> = if let Some(r) = rig.as_deref()
                && !r.clothing_slots.is_empty()
            {
                r.clothing_slots.clone()
            } else {
                children.iter_descendants(root).collect()
            };
            for e in slot_entities {
                if let Ok((slot, mut material)) = slots.get_mut(e)
                    && slot.0 == "clothing"
                {
                    let Some(current) = materials.get(&material.0) else { continue };
                    if let Some(m) = clothing_override(current, color) {
                        material.0 = materials.add(m);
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
pub fn restore(mut commands: Commands, mut bones: Query<(Entity, &mut Transform, &RestBoneRotation)>) {
    for (e, mut tf, base) in &mut bones {
        tf.rotation = base.0;
        commands.entity(e).remove::<RestBoneRotation>();
    }
}

#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub fn pose(
    mut commands: Commands,
    children: Query<&Children>,
    roots: Query<(
        Entity,
        &IlTeatrinoPose,
        Option<&Name>,
        Option<&IlTeatrinoTrack>,
        Option<&humanoid::RigBindings>,
        Option<&core_eval::IlTeatrinoPoseVariation>,
    )>,
    garments: Query<(), With<super::canonical::GarmentSlotRoot>>,
    props: Query<(), With<super::canonical::PropSocketRoot>>,
    mut bones: Query<(&Name, &mut Transform)>,
    state: Res<ActiveCutState>,
) {
    for (root, pose, root_name, track, rig, variation) in &roots {
        if track.is_some_and(|tr| Some(tr.cut.as_str()) != state.cut_name.as_deref()) {
            continue;
        }
        let mut overrides: Vec<(String, [f32; 3])> = parse_bone_overrides(&pose.bone_overrides).into_iter().map(|(k, v)| (k.to_owned(), v)).collect();
        if let Some(var) = variation {
            let fallback = root_name.map_or("", Name::as_str);
            for (joint, delta) in var.offsets(fallback) {
                if let Some((_, existing)) = overrides.iter_mut().find(|(k, _)| k == &joint) {
                    for i in 0..3 {
                        existing[i] += delta[i];
                    }
                } else {
                    overrides.push((joint, delta));
                }
            }
        }
        if overrides.is_empty() {
            continue;
        }
        if let Some(rig) = rig {
            for (name, e) in &rig.named_bones {
                if *e == root {
                    continue;
                }
                if let Some((_, [x, y, z])) = overrides.iter().find(|(n, _)| n == name)
                    && let Ok((_, mut tf)) = bones.get_mut(*e)
                {
                    commands.entity(*e).insert(RestBoneRotation(tf.rotation));
                    tf.rotation = (tf.rotation * Quat::from_euler(EulerRot::XYZ, x.to_radians(), y.to_radians(), z.to_radians())).normalize();
                }
            }
            continue;
        }
        let mut stack = vec![root];
        while let Some(e) = stack.pop() {
            if e != root && (roots.contains(e) || garments.contains(e) || props.contains(e)) {
                continue;
            }
            if let Ok(nodes) = children.get(e) {
                stack.extend(nodes.iter());
            }
            if e == root {
                continue;
            }
            let Ok((name, mut tf)) = bones.get_mut(e) else { continue };
            if let Some((_, [x, y, z])) = overrides.iter().find(|(n, _)| n == name.as_str()) {
                commands.entity(e).insert(RestBoneRotation(tf.rotation));
                tf.rotation = (tf.rotation * Quat::from_euler(EulerRot::XYZ, x.to_radians(), y.to_radians(), z.to_radians())).normalize();
            }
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
        app.init_resource::<Assets<StandardMaterial>>();
        app.add_systems(Update, (humanoid::index_rigs, stage_tracks, pose).chain());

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

#[test]
fn textured_clothing_is_treated_as_already_bound() {
    let mut material = StandardMaterial { base_color: Color::Srgba(Srgba::hex("#804020").unwrap()), ..default() };
    assert!(clothing_matches(&material, "#804020"));
    assert!(!clothing_matches(&material, "#ffffff"));
    assert!(!clothing_matches(&material, "invalid"));
    material.base_color_texture = Some(Handle::<Image>::default());
    assert!(clothing_matches(&material, "#804020"));
    assert!(clothing_matches(&material, "#ffffff"));
    assert!(clothing_override(&material, Srgba::WHITE).is_none());
    material.base_color_texture = None;
    assert_eq!(clothing_override(&material, Srgba::WHITE).unwrap().base_color, Color::Srgba(Srgba::WHITE));
}
