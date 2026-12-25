//! Authored character settings. Handles, evaluated poses and transport are runtime-only.
use super::*;
use std::collections::HashMap;

#[derive(Component, Reflect, Clone)]
#[reflect(Component, Default)]
pub struct IlTeatrinoCharacter {
    pub avatar: String,
    pub family: String,
    pub lod: String,
    pub near: f32,
    pub medium: f32,
    pub far: f32,
    pub hysteresis: f32,
    pub clip: String,
    pub previous: String,
    pub transition: f32,
    pub fade: f32,
    pub speed: f32,
    pub once: bool,
    pub in_place: bool,
    pub layer: String,
    pub mask: String,
    pub weight: f32,
    pub face: String,
    pub performance: String,
    pub blink: bool,
    pub gaze_x: f32,
    pub gaze_y: f32,
    pub tint: String,
    pub contacts: String,
    pub seed: u32,
}
impl Default for IlTeatrinoCharacter {
    fn default() -> Self {
        Self {
            avatar: String::new(),
            family: String::new(),
            lod: "auto".into(),
            near: 700.,
            medium: 300.,
            far: 100.,
            hysteresis: 0.15,
            clip: String::new(),
            previous: String::new(),
            transition: 0.,
            fade: 0.3,
            speed: 1.,
            once: false,
            in_place: false,
            layer: String::new(),
            mask: String::new(),
            weight: 1.,
            face: String::new(),
            performance: String::new(),
            blink: false,
            gaze_x: 0.,
            gaze_y: 0.,
            tint: String::new(),
            contacts: String::new(),
            seed: 0,
        }
    }
}
impl IlTeatrinoCharacter {
    pub fn path(&self, directory: &str, profile: &RigProfile, clip: &str) -> String {
        if clip.contains(['/', '#']) || clip.ends_with(".glb") || clip.ends_with(".gltf") || self.family.is_empty() {
            return clip.to_owned();
        }
        let base = clip.strip_suffix("_in_place").unwrap_or(clip);
        let variant = (self.in_place || base != clip) && profile.in_place_clips.iter().any(|name| name == base);
        let name = if variant { base } else { clip };
        format!("{directory}{}/{name}.glb#Animation{}", self.family, u8::from(variant))
    }
    pub fn phase(&self) -> f32 {
        if self.seed == 0 {
            return 0.;
        }
        let mut x = self.seed;
        x ^= x >> 16;
        x = x.wrapping_mul(0x7feb352d);
        x ^= x >> 15;
        x = x.wrapping_mul(0x846ca68b);
        x ^= x >> 16;
        (x >> 8) as f32 / 16777216.
    }
}

#[test]
fn seeds_give_every_actor_its_own_repeatable_phase() {
    let phase = |seed| IlTeatrinoCharacter { seed, ..default() }.phase();
    assert_eq!(phase(0), 0.);
    // Saved scenes depend on these exact values.
    assert_eq!([1, 2, 50].map(|s| phase(s) * 16777216.), [6850960., 13701921., 564529.]);
    let mut crowd: Vec<_> = (1..=50).map(phase).collect();
    assert!(crowd.iter().all(|p| (0.0..1.).contains(p)));
    crowd.sort_by(f32::total_cmp);
    assert!(crowd.windows(2).all(|w| w[0] < w[1]));
}

#[derive(Component, Default)]
pub struct RigBindings {
    pub asset_dir: String,
    pub bones: HashMap<String, Entity>,
    pub named_bones: Vec<(String, Entity)>,
    pub targets: Vec<(String, bevy::animation::AnimationTargetId)>,
    pub target_entities: Vec<(Entity, bevy::animation::AnimationTargetId)>,
    pub hierarchy: Vec<(Entity, Vec<Entity>, bool)>,
    pub primitives: Vec<Entity>,
    pub players: Vec<Entity>,
    pub faces: Vec<Entity>,
    pub clothing_slots: Vec<Entity>,
    pub body_regions: Vec<(String, Entity)>,
    pub has_finger_node: bool,
    pub rest: HashMap<Entity, Quat>,
    pub cache_builds: u64,
}
#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub fn index_rigs(
    mut commands: Commands,
    roots: Query<(Entity, Option<&RigBindings>, &IlTeatrinoCharacter, Option<&IlTeatrinoTrack>, Has<Selected>)>,
    state: Option<Res<ActiveCutState>>,
    children: Query<&Children>,
    sources: Query<&WorldAssetRoot>,
    names: Query<&Name>,
    transforms: Query<(&Transform, Option<&RestBoneRotation>)>,
    targets: Query<&bevy::animation::AnimationTargetId>,
    skins: Query<(), With<bevy::mesh::skinning::SkinnedMesh>>,
    players: Query<(), With<AnimationPlayer>>,
    faces: Query<(), With<bevy::mesh::morph::MorphWeights>>,
    mat_names: Query<&bevy::gltf::GltfMaterialName>,
    pose_roots: Query<(), With<IlTeatrinoPose>>,
    others: Query<(), Or<(With<canonical::PropSocketRoot>, With<canonical::GarmentSlotRoot>, With<IlTeatrinoCharacter>)>>,
) {
    let cut = state.as_ref().and_then(|s| s.cut_name.as_deref());
    for (root, old, c, track, selected) in &roots {
        // `stage::suspend::release_inactive` drops the bindings of cuts that are not on stage.
        if !selected && cut.is_some() && track.is_some_and(|t| Some(t.cut.as_str()) != cut) {
            continue;
        }
        if old.is_some_and(|o| {
            o.players.iter().all(|e| players.contains(*e))
                && o.primitives.iter().all(|e| skins.contains(*e))
                && o.faces.iter().all(|e| faces.contains(*e))
                && o.clothing_slots.iter().all(|e| mat_names.get(*e).is_ok_and(|m| m.0 == "clothing"))
                && o.body_regions.iter().all(|(region, e)| names.get(*e).is_ok_and(|n| n.as_str().strip_prefix("body_") == Some(region.as_str())))
                && o.named_bones.iter().all(|(name, e)| names.get(*e).is_ok_and(|current| current.as_str() == name))
                && o.bones.iter().all(|(name, e)| names.get(*e).is_ok_and(|current| current.as_str() == name))
                && o.target_entities.iter().all(|(e, id)| targets.get(*e).is_ok_and(|current| current == id))
                && o.hierarchy.iter().all(|(e, expected, pose_root)| {
                    pose_roots.contains(*e) == *pose_root
                        && match children.get(*e) {
                            Ok(current) => current.iter().eq(expected.iter().copied()),
                            Err(_) => expected.is_empty(),
                        }
                })
        }) {
            continue;
        }
        let mut rig = RigBindings { cache_builds: old.map_or(1, |o| o.cache_builds + 1), ..default() };
        let mut stack = vec![(root, true)];
        let mut source = None;
        while let Some((e, pose_owned)) = stack.pop() {
            if e != root && others.contains(e) {
                continue;
            }
            let pose_owned = pose_owned && (e == root || !pose_roots.contains(e));
            if source.is_none()
                && let Ok(handle) = sources.get(e)
            {
                source = handle.0.path();
            }
            let descendants = children.get(e).map(|c| c.iter().collect::<Vec<_>>()).unwrap_or_default();
            stack.extend(descendants.iter().map(|&child| (child, pose_owned)));
            rig.hierarchy.push((e, descendants, pose_roots.contains(e)));
            if players.contains(e) {
                rig.players.push(e);
            }
            if skins.contains(e) {
                rig.primitives.push(e);
            }
            if faces.contains(e) {
                rig.faces.push(e);
            }
            if mat_names.get(e).is_ok_and(|m| m.0 == "clothing") {
                rig.clothing_slots.push(e);
            }
            if let Ok(name) = names.get(e) {
                if name.as_str() == "body_hands_fingers" {
                    rig.has_finger_node = true;
                }
                if let Some(region) = name.as_str().strip_prefix("body_") {
                    rig.body_regions.push((region.to_owned(), e));
                }
                if pose_owned {
                    rig.named_bones.push((name.to_string(), e));
                }
                rig.bones.insert(name.to_string(), e);
                if let Ok((t, posed)) = transforms.get(e) {
                    // A joint may be posed by now, for example when a prop appears. Only the first index sees its rest, and
                    // in an opened scene the saved pose offsets are applied even before that.
                    let known = old.filter(|_| e != root).and_then(|o| o.rest.get(&e));
                    let rest = posed.filter(|p| p.active).map_or(t.rotation, |p| p.base);
                    rig.rest.insert(e, known.copied().unwrap_or(rest));
                }
                if let Ok(id) = targets.get(e) {
                    rig.targets.push((name.to_string(), *id));
                    rig.target_entities.push((e, *id));
                }
            }
        }
        // Jackdaw can publish the skin a tick before the named nodes.
        if !rig.players.is_empty()
            && !rig.primitives.is_empty()
            && (c.avatar.is_empty() || (rig.bones.contains_key("pelvis") && rig.bones.contains_key("head") && !rig.targets.is_empty()))
        {
            if let Some(path) = source {
                rig.asset_dir = asset_paths::directory(&path.without_label().to_string()).to_owned();
            }
            commands.entity(root).insert(rig);
        } else if old.is_some() {
            commands.entity(root).remove::<RigBindings>();
        }
    }
}

#[cfg(test)]
mod rig_cache_tests {
    use super::*;

    #[test]
    fn stale_joint_invalidates_cached_rig() {
        let mut app = App::new();
        app.add_systems(Update, index_rigs);
        let joint = app.world_mut().spawn(Name::new("head")).id();
        let mut bindings = RigBindings::default();
        bindings.bones.insert("head".into(), joint);
        let root = app.world_mut().spawn((IlTeatrinoCharacter::default(), bindings)).id();
        app.update();
        assert!(app.world().get::<RigBindings>(root).is_some());
        app.world_mut().despawn(joint);
        app.update();
        assert!(app.world().get::<RigBindings>(root).is_none());
    }

    #[test]
    fn hierarchy_change_invalidates_cached_rig() {
        let mut app = App::new();
        app.add_systems(Update, index_rigs);
        let root = app.world_mut().spawn(IlTeatrinoCharacter::default()).id();
        app.world_mut().entity_mut(root).insert(RigBindings { hierarchy: vec![(root, vec![], false)], ..default() });
        app.update();
        assert!(app.world().get::<RigBindings>(root).is_some());
        let child = app.world_mut().spawn_empty().id();
        app.world_mut().entity_mut(root).add_child(child);
        app.update();
        assert!(app.world().get::<RigBindings>(root).is_none());
    }

    #[test]
    fn pose_index_excludes_nested_pose_roots() {
        let mut app = App::new();
        app.add_systems(Update, index_rigs);
        let root = app.world_mut().spawn((IlTeatrinoCharacter::default(), IlTeatrinoPose::default())).id();
        let mesh = app.world_mut().spawn(bevy::mesh::skinning::SkinnedMesh { inverse_bindposes: default(), joints: vec![] }).id();
        let player = app.world_mut().spawn(AnimationPlayer::default()).id();
        let joint = app.world_mut().spawn(Name::new("outer")).id();
        let nested = app.world_mut().spawn(IlTeatrinoPose::default()).id();
        let nested_joint = app.world_mut().spawn(Name::new("inner")).id();
        app.world_mut().entity_mut(root).add_children(&[mesh, player, joint, nested]);
        app.world_mut().entity_mut(nested).add_child(nested_joint);
        app.update();
        let rig = app.world().get::<RigBindings>(root).unwrap();
        assert!(rig.named_bones.iter().any(|(_, e)| *e == joint));
        assert!(!rig.named_bones.iter().any(|(_, e)| *e == nested_joint));
        assert!(rig.bones.contains_key("inner"));
    }

    #[test]
    fn a_new_index_keeps_the_rest_of_posed_joints() {
        let mut app = App::new();
        app.add_systems(Update, index_rigs);
        let root = app.world_mut().spawn((IlTeatrinoCharacter::default(), Name::new("actor"), Transform::IDENTITY)).id();
        let mesh = app.world_mut().spawn(bevy::mesh::skinning::SkinnedMesh { inverse_bindposes: default(), joints: vec![] }).id();
        let player = app.world_mut().spawn(AnimationPlayer::default()).id();
        let rest = Quat::from_rotation_z(0.2);
        let finger = app.world_mut().spawn((Name::new("finger"), Transform::from_rotation(rest))).id();
        let turned = Quat::from_rotation_y(1.);
        // An opened scene has its saved pose before the first index.
        let saved = (Name::new("saved"), Transform::from_rotation(turned), RestBoneRotation { base: rest, written: turned, active: true });
        let saved = app.world_mut().spawn(saved).id();
        app.world_mut().entity_mut(root).add_children(&[mesh, player, finger, saved]);
        app.update();
        assert_eq!(app.world().get::<RigBindings>(root).unwrap().rest[&saved], rest);
        for e in [root, finger] {
            app.world_mut().get_mut::<Transform>(e).unwrap().rotation = turned;
        }
        // A prop appears, goes away and appears again.
        for builds in 2..5 {
            if builds == 3 {
                app.world_mut().entity_mut(root).detach_all_children().add_children(&[mesh, player, finger]);
            } else {
                app.world_mut().spawn((Name::new("prop"), Transform::from_rotation(turned), ChildOf(root)));
            }
            app.update();
            let rig = app.world().get::<RigBindings>(root).unwrap();
            assert_eq!((rig.cache_builds, rig.rest[&finger]), (builds, rest));
            // The user may turn the actor itself.
            assert_eq!(rig.rest[&root], turned);
            if let Some(prop) = rig.bones.get("prop") {
                assert_eq!(rig.rest[prop], turned);
            }
        }
    }
}

#[derive(Resource, Default)]
pub struct Transport(pub bool);
pub fn advance(time: Res<Time>, transport: Res<Transport>, mut state: ResMut<ActiveCutState>, cuts: Query<&IlTeatrinoCut>, still: Query<&capture::Still>) {
    if transport.0
        && still.is_empty()
        && let Some(cut) = cuts.iter().find(|c| Some(&c.name) == state.cut_name.as_ref())
    {
        state.t = (state.t + time.delta_secs() * 30. / cut.duration_frames.saturating_sub(1).max(1) as f32).min(1.);
    }
}

pub(crate) fn edit(world: &mut World, args: &OperatorParameters, change: impl FnOnce(&mut IlTeatrinoCharacter) -> bool) -> OperatorResult {
    edit_with_profile(world, args, |c, _| change(c))
}

/// Change the performance of an actor as one undo step, or tell the caller why not.
pub(crate) fn edit_performance(
    world: &mut World,
    args: &OperatorParameters,
    what: &str,
    change: impl FnOnce(&str, &RigProfile) -> Result<String, String>,
) -> OperatorResult {
    if character(world, args).is_none_or(|e| world.get::<IlTeatrinoCharacter>(e).is_none()) {
        refuse(world, what, "there is no single actor with this name, or none is selected");
        return OperatorResult::Cancelled;
    }
    let mut refused = None;
    let result = edit_with_profile(world, args, |c, profile| match change(&c.performance, profile) {
        Ok(performance) => {
            c.performance = performance;
            true
        }
        Err(reason) => {
            refused = Some(reason);
            false
        }
    });
    if let Some(reason) = refused {
        refuse(world, what, &reason);
    }
    result
}

pub(crate) fn edit_with_profile(
    world: &mut World,
    args: &OperatorParameters,
    change: impl FnOnce(&mut IlTeatrinoCharacter, &RigProfile) -> bool,
) -> OperatorResult {
    let Some(root) = character(world, args) else { return OperatorResult::Cancelled };
    let Some(mut c) = world.get::<IlTeatrinoCharacter>(root).cloned() else { return OperatorResult::Cancelled };
    if !change(&mut c, RigProfile::or_empty(world.get(root))) {
        return OperatorResult::Cancelled;
    }
    set_component(world, root, &c)
}

#[operator(
    id = "il_teatrino.lod.set",
    allows_undo = false,
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        mode(String, default = "auto", doc = "auto, cinematic, full, high, mid or low"),
        near(f64, doc = "Near threshold in pixels"),
        medium(f64, doc = "Medium threshold in pixels"),
        far(f64, doc = "Far threshold in pixels"),
        hysteresis(f64, doc = "Fractional LOD hysteresis")
    ),
    label = "Auto LOD",
    description = "Set mode (auto/cinematic/full/high/mid/low), near, medium, far in pixels and hysteresis."
)]
pub fn set_lod(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    edit(w, &a, |c| {
        c.lod = a.as_str("mode").unwrap_or("auto").into();
        c.near = param_f32(&a, "near", c.near);
        c.medium = param_f32(&a, "medium", c.medium);
        c.far = param_f32(&a, "far", c.far);
        c.hysteresis = param_f32(&a, "hysteresis", c.hysteresis);
        matches!(c.lod.as_str(), "auto" | "cinematic" | "full" | "high" | "mid" | "low")
            && c.near.is_finite()
            && c.near > c.medium
            && c.medium > c.far
            && c.far > 0.
            && (0.0..0.5).contains(&c.hysteresis)
    })
}
#[operator(
    id = "il_teatrino.lod.cinematic",
    allows_undo = false,
    label = "Close-up",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Use full facial geometry and high textures."
)]
pub fn close_up(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    edit(w, &a, |c| {
        c.lod = "cinematic".into();
        true
    })
}
/// `current` if no seed is given, and nothing if it is not a whole number that fits.
fn param_seed(a: &OperatorParameters, current: u32) -> Option<u32> {
    if a.contains_key("seed") { a.as_int("seed")?.try_into().ok() } else { Some(current) }
}
#[test]
fn an_invalid_seed_is_refused_and_a_missing_one_changes_nothing() {
    use jackdaw_extension::scene::PropertyValue as V;
    let seed = |value: Option<V>| param_seed(&OperatorParameters(value.map(|v| ("seed".to_owned(), v)).into_iter().collect()), 7);
    assert_eq!((seed(None), seed(Some(V::Int(3))), seed(Some(V::String("4".into())))), (Some(7), Some(3), Some(4)));
    for wrong in [V::Float(1.5), V::String("x".into()), V::Int(-1), V::Int(1 << 32)] {
        assert_eq!(seed(Some(wrong.clone())), None, "{wrong:?}");
    }
}
#[operator(
    id = "il_teatrino.animation.set",
    allows_undo = false,
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        clip(String, doc = "Animation clip path"),
        previous(String, doc = "Previous clip path"),
        transition(f64, doc = "Transition start in seconds"),
        fade(f64, doc = "Crossfade duration in seconds"),
        speed(f64, doc = "Playback multiplier"),
        once(bool, doc = "Stop at the last sample"),
        in_place(bool, doc = "Suppress root motion"),
        seed(i64, doc = "Shifts the clip, blinks and acting so that a crowd does not move in step. 0 is no shift")
    ),
    label = "Animation",
    description = "Set clip, speed, once, in_place, previous clip, transition and fade in seconds, and a seed from 0 to 4294967295."
)]
pub fn set_animation(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    edit(w, &a, |c| {
        c.speed = param_f32(&a, "speed", c.speed);
        c.fade = param_f32(&a, "fade", c.fade);
        c.transition = param_f32(&a, "transition", c.transition);
        c.once = param_bool(&a, "once", c.once);
        c.in_place = param_bool(&a, "in_place", c.in_place);
        let Some(seed) = param_seed(&a, c.seed) else { return false };
        c.seed = seed;
        if let Some(clip) = a.as_str("clip")
            && clip != c.clip
        {
            c.previous = c.clip.clone();
            c.clip = clip.into();
        }
        if let Some(prev) = a.as_str("previous") {
            c.previous = prev.into();
        }
        c.speed.is_finite() && c.fade.is_finite() && c.fade >= 0. && c.transition.is_finite() && c.transition >= 0.
    })
}
#[operator(
    id = "il_teatrino.animation.layer",
    allows_undo = false,
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        clip(String, default = "", doc = "Animation clip path"),
        mask(String, default = "", doc = "Bone mask"),
        weight(f64, default = 1.0, doc = "Blend weight from 0 to 1")
    ),
    label = "Body layer",
    description = "Set layer clip, comma-separated mask of exact bone names, and weight 0..1. Empty clip clears."
)]
pub fn layer(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    edit(w, &a, |c| {
        c.layer = a.as_str("clip").unwrap_or("").into();
        c.mask = a.as_str("mask").unwrap_or("").into();
        c.weight = param_f32(&a, "weight", 1.);
        (0.0..=1.).contains(&c.weight)
    })
}
#[operator(
    id = "il_teatrino.face.set",
    allows_undo = false,
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        weights(String, doc = "Morph target weights"),
        gaze_x(f64, doc = "Gaze x"),
        gaze_y(f64, doc = "Gaze y"),
        blink(bool, doc = "Enable blinking"),
        tint(String, doc = "Hex tint")
    ),
    label = "Expression",
    description = "Set weights as name=value;name=value, blink, gaze_x, gaze_y (-1..1), or tint (#RRGGBB)."
)]
pub fn face(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    edit(w, &a, |c| {
        if let Some(s) = a.as_str("weights") {
            if !s
                .split(';')
                .filter(|v| !v.is_empty())
                .all(|pair| pair.split_once('=').is_some_and(|(k, v)| !k.is_empty() && v.parse::<f32>().is_ok_and(|v| (0.0..=1.).contains(&v))))
            {
                return false;
            }
            c.face = s.into();
        }
        if let Some(s) = a.as_str("tint") {
            if !s.is_empty() && Srgba::hex(s).is_err() {
                return false;
            }
            c.tint = s.into();
        }
        c.blink = param_bool(&a, "blink", c.blink);
        c.gaze_x = param_f32(&a, "gaze_x", c.gaze_x);
        c.gaze_y = param_f32(&a, "gaze_y", c.gaze_y);
        [c.gaze_x, c.gaze_y].iter().all(|v| (-1.0..=1.).contains(v))
    })
}
#[operator(
    id = "il_teatrino.contact.set",
    allows_undo = false,
    params(entity(String, doc = "Target name. Omit to use selection."), targets(String, doc = "Contact target bindings")),
    label = "Contacts",
    description = "Set targets as foot.L=x,y,z;hand.R=x,y,z in actor-local metres. elbow.L and elbow.R set where an elbow points. Empty releases."
)]
pub fn contact(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    edit(w, &a, |c| {
        c.contacts = a.as_str("targets").unwrap_or("").into();
        let parsed = parse_bone_overrides(&c.contacts);
        parsed.len() == c.contacts.split(';').filter(|s| !s.is_empty()).count()
            && parsed.iter().all(|(name, p)| constraints::window(name).is_some() && p.iter().all(|v| v.is_finite()))
    })
}
#[operator(id = "il_teatrino.animation.play", allows_undo = false, label = "Play", params(), description = "Play active cut at 30 authored frames per second.")]
pub fn play(_: In<OperatorParameters>, mut t: ResMut<Transport>, mut state: ResMut<ActiveCutState>) -> OperatorResult {
    if state.t >= 1. {
        state.t = 0.
    }
    t.0 = true;
    OperatorResult::Finished
}
#[operator(id = "il_teatrino.animation.pause", allows_undo = false, label = "Pause", params(), description = "Hold the active cut at its current sample.")]
pub fn pause(_: In<OperatorParameters>, mut t: ResMut<Transport>) -> OperatorResult {
    t.0 = false;
    OperatorResult::Finished
}

#[operator(
    id = "il_teatrino.face.blink",
    allows_undo = false,
    label = "Blink",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Toggle deterministic blinking on the selected actor."
)]
pub fn blink(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    edit(w, &a, |c| {
        c.blink = !c.blink;
        true
    })
}
#[operator(
    id = "il_teatrino.animation.travel",
    allows_undo = false,
    label = "Travel",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Toggle root motion for locomotion clips."
)]
pub fn travel(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    edit(w, &a, |c| {
        c.in_place = !c.in_place;
        true
    })
}

#[operator(
    id = "il_teatrino.character.select",
    allows_undo = false,
    label = "Next actor",
    params(entity(String, doc = "Target name. Omit to cycle through the active cast.")),
    description = "Select a named actor, or cycle through the active cast."
)]
pub fn select(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let cut = w.resource::<ActiveCutState>().cut_name.clone();
    let mut q = w.query_filtered::<(Entity, &Name, Has<Selected>, Option<&IlTeatrinoTrack>), With<IlTeatrinoPose>>();
    let mut cast: Vec<_> = q.iter(w).filter(|(_, _, _, t)| t.is_none_or(|t| Some(&t.cut) == cut.as_ref())).map(|(e, n, s, _)| (e, n.to_string(), s)).collect();
    if cast.is_empty() {
        return OperatorResult::Cancelled;
    }
    cast.sort_by(|a, b| a.1.cmp(&b.1));
    let index = if let Some(name) = a.as_str("entity") {
        let mut found = cast.iter().enumerate().filter(|(_, v)| v.1 == name);
        let Some((i, _)) = found.next() else { return OperatorResult::Cancelled };
        if found.next().is_some() {
            return OperatorResult::Cancelled;
        }
        i
    } else {
        cast.iter().position(|v| v.2).map_or(0, |i| (i + 1) % cast.len())
    };
    w.operator("selection.select").param("entity", cast[index].0).call().unwrap_or(OperatorResult::Cancelled)
}

#[operator(
    id = "il_teatrino.animation.wave",
    allows_undo = false,
    label = "Wave",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Crossfade from the current motion to wave at the cut cursor."
)]
pub fn wave(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    let Some(root) = character(w, &a) else { return OperatorResult::Cancelled };
    let Some(track) = w.get::<IlTeatrinoTrack>(root) else { return OperatorResult::Cancelled };
    let start = track.seconds(w.resource::<ActiveCutState>().t);
    edit(w, &a, |c| {
        c.previous = c.clip.clone();
        c.clip = "wave".into();
        c.transition = start;
        c.once = true;
        true
    })
}
#[operator(
    id = "il_teatrino.face.smile",
    allows_undo = false,
    label = "Smile",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Toggle a bilateral smile."
)]
pub fn smile(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    edit(w, &a, |c| {
        c.face = if c.face.is_empty() { "MouthSmileLeft=0.9;MouthSmileRight=0.9".into() } else { String::new() };
        true
    })
}
#[operator(
    id = "il_teatrino.animation.upper_wave",
    allows_undo = false,
    label = "Arm layer",
    params(entity(String, doc = "Target name. Omit to use selection.")),
    description = "Toggle a wave on the right arm."
)]
pub fn upper_wave(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    edit(w, &a, |c| {
        if c.layer.is_empty() {
            c.layer = "wave".into();
            c.mask = "upper_arm.R,forearm.R,hand.R".into();
            c.weight = 1.;
        } else {
            c.layer.clear();
        }
        true
    })
}
