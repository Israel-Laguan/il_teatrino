//! Stop evaluating actors nobody can see, and drop rig caches of cuts that are not on stage.
use super::*;
use bevy::{
    camera::visibility::{CascadesVisibleEntities, CubemapVisibleEntities, VisibleEntities, VisibleMeshEntities},
    ecs::{entity::EntityHashSet, system::SystemParam},
};
use humanoid::{IlTeatrinoCharacter as Character, RigBindings};
use il_teatrino_core::RigTarget;
use std::collections::HashSet;

/// Consecutive hidden frames before an actor stops animating.
const GRACE_FRAMES: u32 = 30;

/// Meshes that an active 3D camera drew last frame, or that cast a shadow for it. `ViewVisibility` is no
/// substitute: Bevy also builds shadow cascades for the editor's 2D interface camera, and those cover every mesh.
#[derive(SystemParam)]
pub struct InView<'w, 's> {
    cameras: Query<'w, 's, (Entity, &'static Camera, &'static VisibleEntities), With<Camera3d>>,
    suns: Query<'w, 's, &'static CascadesVisibleEntities>,
    points: Query<'w, 's, &'static CubemapVisibleEntities>,
    spots: Query<'w, 's, &'static VisibleMeshEntities>,
}

impl InView<'_, '_> {
    pub fn meshes(&self) -> EntityHashSet {
        let mut seen = EntityHashSet::default();
        for (camera, _, visible) in self.cameras.iter().filter(|(_, c, _)| c.is_active) {
            seen.extend(visible.entities.values().flatten());
            seen.extend(self.suns.iter().filter_map(|sun| sun.entities.get(&camera)).flatten().flat_map(|cascade| &cascade.entities));
        }
        seen.extend(self.points.iter().flat_map(|light| light.iter()).chain(&self.spots).flat_map(|faces| &faces.entities));
        seen
    }
}

/// Visibility history of one staged actor.
#[derive(Component, Default)]
pub struct Offscreen {
    hidden: u32,
    meshes: Vec<Entity>,
    /// The actor came back this frame, so its players need a fresh seek even while paused.
    pub(super) resumed: bool,
}

/// Animation, constraints, face and pose layers skip an actor carrying this marker.
#[derive(Component)]
pub struct Suspended;

#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub fn update(
    mut commands: Commands,
    state: Res<ActiveCutState>,
    transport: Res<humanoid::Transport>,
    probe: Option<Res<metrics::Probe>>,
    still: Query<(), With<capture::Still>>,
    mut actors: Query<(
        Entity,
        Ref<BoundTrack>,
        Option<&RigBindings>,
        Option<&mut Offscreen>,
        Has<Suspended>,
        Has<Selected>,
        Option<Ref<Shown<Character>>>,
        Option<Ref<Shown<IlTeatrinoPose>>>,
        Option<&Name>,
        Option<&constraints::ConstraintRig>,
    )>,
    rigs: Query<&constraints::ConstraintRig>,
    scores: Query<&performance::Score>,
    cuts: Query<&IlTeatrinoCut>,
    children: Query<&Children>,
    meshes: Query<(), With<Mesh3d>>,
    props: Query<(Entity, &canonical::PropSocketRoot)>,
    garments: Query<(Entity, &canonical::GarmentSlotRoot)>,
    view: InView,
) {
    let seen = view.meshes();
    // Rig bindings leave attachments out, and those come and go while the actor stays bound.
    let attached = props.iter().map(|(e, p)| (e, p.base)).chain(garments.iter().map(|(e, g)| (e, g.base)));
    let carrying: EntityHashSet = attached.filter(|(e, _)| children.iter_descendants(*e).any(|m| seen.contains(&m))).map(|(_, base)| base).collect();
    let playing = transport.0 || probe.is_some_and(|p| p.advancing());
    let wake_all = !still.is_empty() || (state.is_changed() && !playing);
    let frame = cuts.iter().find(|c| Some(&c.name) == state.cut_name.as_ref()).map_or(0., |c| state.t * c.duration_frames.saturating_sub(1) as f32);
    // A visible actor can look at, aim at or hold on to one that is out of frame.
    let mut watched: HashSet<&str> = scores.iter().flat_map(|s| s.gaze_targets(frame)).collect();
    for rig in &rigs {
        let targets = rig.look_at.iter().map(|l| &l.target).chain(rig.aim_at.iter().map(|a| &a.target));
        watched.extend(targets.filter_map(RigTarget::bone).map(|(id, _)| id));
        watched.extend(rig.sockets.iter().map(|s| s.placement_id.as_str()));
    }
    for (root, bound, rig, offscreen, suspended, selected, character, pose, name, constraint) in &mut actors {
        let Some(mut offscreen) = offscreen else {
            commands.entity(root).insert(Offscreen::default());
            continue;
        };
        if bound.is_added() || offscreen.meshes.is_empty() || offscreen.meshes.iter().any(|e| !meshes.contains(*e)) {
            offscreen.meshes = match rig {
                Some(rig) if !rig.primitives.is_empty() => rig.primitives.clone(),
                _ => children.iter_descendants(root).filter(|e| meshes.contains(*e)).collect(),
            };
        }
        // Constraints find an actor by either one.
        let mut ids = constraint.map(|c| c.id.as_str()).into_iter().chain(name.map(Name::as_str));
        let keep = wake_all
            || selected
            || bound.is_added()
            || offscreen.meshes.is_empty()
            || constraint.is_some_and(|c| !c.sockets.is_empty())
            || character.is_some_and(|c| c.is_changed())
            || pose.is_some_and(|p| p.is_changed())
            || ids.any(|id| watched.contains(id))
            || carrying.contains(&root)
            || offscreen.meshes.iter().any(|e| seen.contains(e));
        offscreen.hidden = if keep { 0 } else { offscreen.hidden.saturating_add(1) };
        let suspend = offscreen.hidden >= GRACE_FRAMES;
        offscreen.resumed = suspended && !suspend;
        if suspend == suspended {
            continue;
        }
        // Without a graph handle Bevy leaves every joint of the player alone. The seek state survives.
        for &player in &bound.players {
            if suspend {
                commands.entity(player).try_remove::<AnimationGraphHandle>();
            } else if let Some(graph) = &bound.graph {
                commands.entity(player).try_insert(AnimationGraphHandle(graph.clone()));
            }
        }
        if suspend {
            commands.entity(root).insert(Suspended);
        } else {
            commands.entity(root).remove::<Suspended>();
        }
    }
}

/// Drop caches of actors whose cut is not on stage. Runs after every pose layer has been restored,
/// so the joints can go back to the rest rotations that the next index reads.
pub fn release_inactive(
    mut commands: Commands,
    state: Res<ActiveCutState>,
    actors: Query<(Entity, &Shown<IlTeatrinoTrack>, &RigBindings), Without<Selected>>,
    mut bones: Query<&mut Transform>,
) {
    let Some(cut) = state.cut_name.as_deref() else { return };
    for (root, track, rig) in &actors {
        if track.cut == cut {
            continue;
        }
        for (&bone, &rest) in &rig.rest {
            if let Ok(mut tf) = bones.get_mut(bone)
                && tf.rotation != rest
            {
                tf.rotation = rest;
            }
        }
        commands.entity(root).remove::<(RigBindings, performance::Score, Offscreen, Suspended)>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::humanoid::Transport;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((bevy::app::TaskPoolPlugin::default(), AssetPlugin::default()))
            .insert_resource(ActiveCutState { cut_name: Some("a".into()), t: 0. })
            .insert_resource(Transport(true))
            .init_resource::<GraphCache>()
            .init_asset::<AnimationClip>()
            .init_asset::<AnimationGraph>()
            .init_asset::<StandardMaterial>()
            .add_systems(Update, (humanoid::index_rigs, update, stage_tracks).chain())
            .add_systems(PostUpdate, release_inactive);
        app
    }

    fn actor(app: &mut App, cut: &str) -> (Entity, Entity, Entity, Entity) {
        let world = app.world_mut();
        let root = world.spawn((IlTeatrinoTrack { cut: cut.into(), end_sec: 1., ..default() }, Character { clip: "walk.glb".into(), ..default() })).id();
        let player = world.spawn((AnimationPlayer::default(), ChildOf(root))).id();
        let skin = bevy::mesh::skinning::SkinnedMesh { inverse_bindposes: default(), joints: vec![] };
        let mesh = world.spawn((Mesh3d::default(), skin, ChildOf(root))).id();
        let head = world.spawn((Name::new("head"), Transform::IDENTITY, ChildOf(root))).id();
        (root, player, mesh, head)
    }

    fn show(world: &mut World, mesh: Entity) {
        let mut visible = VisibleEntities::default();
        visible.entities.entry(std::any::TypeId::of::<Mesh3d>()).or_default().push(mesh);
        world.spawn((Camera3d::default(), visible));
    }

    fn cascade(view: Entity, mesh: Entity) -> CascadesVisibleEntities {
        CascadesVisibleEntities { entities: [(view, vec![VisibleMeshEntities { entities: vec![mesh] }])].into_iter().collect() }
    }

    fn load_clip(app: &mut App) -> Handle<AnimationClip> {
        let server = app.world().resource::<AssetServer>().clone();
        let handle: Handle<AnimationClip> = server.load("walk.glb");
        app.world_mut().resource_mut::<Assets<AnimationClip>>().insert(&handle, AnimationClip::default()).unwrap();
        handle
    }

    fn frames(app: &mut App, n: u32) {
        for _ in 0..n {
            app.update();
        }
    }

    #[test]
    fn hidden_actors_suspend_after_the_grace_period_and_wake() {
        for wake in ["visible", "shadow", "select", "seek", "capture", "gaze", "prop", "garment"] {
            let mut app = app();
            let _clip = load_clip(&mut app);
            let (root, player, mesh, _) = actor(&mut app, "a");
            let playing = |app: &App| app.world().get::<AnimationGraphHandle>(player).is_some() && app.world().get::<Suspended>(root).is_none();
            // Shadows of a camera that shows no scene do not count.
            let interface = app.world_mut().spawn(Camera2d).id();
            app.world_mut().spawn(cascade(interface, mesh));
            frames(&mut app, GRACE_FRAMES);
            assert!(playing(&app), "{wake}");
            frames(&mut app, 5);
            assert!(!playing(&app), "{wake}");
            // Still bound, so nothing reloads when it returns.
            assert!(app.world().get::<BoundTrack>(root).is_some());
            let world = app.world_mut();
            match wake {
                "visible" => show(world, mesh),
                "shadow" => {
                    let camera = world.spawn((Camera3d::default(), VisibleEntities::default())).id();
                    world.spawn(cascade(camera, mesh));
                }
                "select" => {
                    world.entity_mut(root).insert(Selected);
                }
                "seek" => {
                    world.resource_mut::<Transport>().0 = false;
                    world.resource_mut::<ActiveCutState>().t = 0.5;
                }
                "capture" => {
                    world.spawn(capture::Still::new("a".into(), 0., 0, 1, "unused.png".into(), json!({})));
                }
                "prop" | "garment" => {
                    let item = world.spawn(ChildOf(root)).id();
                    if wake == "prop" {
                        world.entity_mut(item).insert(canonical::PropSocketRoot { base: root, socket: "hand_r".into(), path: String::new() });
                    } else {
                        let slot = canonical::GarmentSlotRoot { base: root, slot: "top".into(), path: String::new(), hide_body_regions: vec![] };
                        world.entity_mut(item).insert(slot);
                    }
                    let mesh = world.spawn((Mesh3d::default(), ChildOf(item))).id();
                    show(world, mesh);
                }
                _ => {
                    // The other actor looks at the name, not at the constraint ID.
                    world.entity_mut(root).insert((Name::new("target"), constraints::ConstraintRig { id: "other".into(), ..default() }));
                    let look = il_teatrino_core::LookAt { target: RigTarget::Bone("target:head".into()), joints: vec![], weight: 1. };
                    world.spawn(constraints::ConstraintRig { look_at: Some(look), ..default() });
                }
            }
            app.update();
            assert!(playing(&app), "{wake}");
        }
    }

    #[test]
    fn a_resumed_actor_seeks_to_the_current_time_while_paused() {
        let mut app = app();
        let clip = load_clip(&mut app);
        app.world_mut().resource_mut::<Assets<AnimationClip>>().get_mut(&clip).unwrap().set_duration(1.);
        let (root, player, mesh, _) = actor(&mut app, "a");
        frames(&mut app, GRACE_FRAMES + 5);
        app.world_mut().resource_mut::<ActiveCutState>().t = 0.75;
        app.update();
        app.world_mut().resource_mut::<Transport>().0 = false;
        app.update();
        assert!(app.world().get::<Suspended>(root).is_some());
        show(app.world_mut(), mesh);
        app.update();
        let time = app.world().get::<AnimationPlayer>(player).unwrap().playing_animations().next().unwrap().1.seek_time();
        assert_eq!(time, 0.75);
    }

    #[test]
    fn cut_switches_release_rigs_and_graphs_without_growth() {
        let mut app = app();
        let _clip = load_clip(&mut app);
        let first = actor(&mut app, "a");
        let second = actor(&mut app, "b");
        frames(&mut app, 3);
        app.world_mut().get_mut::<Transform>(first.3).unwrap().rotation = Quat::from_rotation_y(1.);
        for (cut, on, off) in [("b", second, first), ("a", first, second)].repeat(12) {
            app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some(cut.into());
            frames(&mut app, 4);
            let world = app.world();
            assert!(world.get::<RigBindings>(on.0).is_some() && world.get::<BoundTrack>(on.0).is_some());
            assert!(world.get::<RigBindings>(off.0).is_none() && world.get::<BoundTrack>(off.0).is_none());
            assert!(world.get::<AnimationGraphHandle>(off.1).is_none());
            assert_eq!(world.get::<Transform>(off.3).unwrap().rotation, Quat::IDENTITY);
            assert_eq!(world.resource::<Assets<AnimationGraph>>().len(), 1);
        }
    }
}
