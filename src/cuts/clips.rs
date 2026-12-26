//! Clips that Jackdaw's timeline made, played on our playhead. A cut names a clip of an object, and only then it plays here.
//!
//! Jackdaw does not export these types, so they are read by name. Only its own timeline changes them.
use super::*;
use sequence::Between;

/// The clip of an object that a cut plays: its name or its node id. Empty for none.
pub const CLIP: &str = "clip.name";
/// The time in the clip at the first frame of the cut, in seconds.
pub const START: &str = "clip.start_sec";
const TYPES: [&str; 4] = [
    "jackdaw_animation::clip::Clip",
    "jackdaw_animation::clip::AnimationTrack",
    "jackdaw_animation::clip::Vec3Keyframe",
    "jackdaw_animation::clip::QuatKeyframe",
];
const TRANSFORM: &str = "bevy_transform::components::transform::Transform";

/// What a clip does with its object.
#[derive(Default, Debug, PartialEq)]
pub struct Clip {
    duration: f32,
    speed: f32,
    /// It starts again at its end.
    again: bool,
    place: Option<(Between, Vec<(f32, Vec3)>)>,
    turn: Option<(Between, Vec<(f32, Quat)>)>,
    size: Option<(Between, Vec<(f32, Vec3)>)>,
}
impl Clip {
    /// `start` is a time in the clip, and only what comes after it is faster or slower.
    fn pose(&self, start: f32, seconds: f32) -> (Option<Vec3>, Option<Quat>, Option<Vec3>) {
        let time = sequence::wrap(start + seconds * self.speed, self.duration.max(f32::EPSILON), !self.again);
        let place = self.place.as_ref().and_then(|(how, keys)| sequence::sample(keys, time, *how));
        let turn = self.turn.as_ref().and_then(|(how, keys)| sequence::sample(keys, time, *how));
        (place, turn, self.size.as_ref().and_then(|(how, keys)| sequence::sample(keys, time, *how)))
    }
}
fn part<'a>(world: &'a World, registry: &bevy::reflect::TypeRegistry, e: Entity, path: &str) -> Option<&'a dyn PartialReflect> {
    let found = registry.get_with_type_path(path)?.data::<ReflectComponent>()?.reflect(world.get_entity(e).ok()?)?;
    Some(found.as_partial_reflect())
}
fn field<'a, T: Reflect>(value: &'a dyn PartialReflect, name: &str) -> Option<&'a T> {
    let ReflectRef::Struct(s) = value.reflect_ref() else { return None };
    s.field(name)?.try_downcast_ref::<T>()
}
fn variant(value: &dyn PartialReflect, name: &str) -> Option<String> {
    let ReflectRef::Struct(s) = value.reflect_ref() else { return None };
    let ReflectRef::Enum(e) = s.field(name)?.reflect_ref() else { return None };
    Some(e.variant_name().to_owned())
}
fn children(world: &World, e: Entity) -> impl Iterator<Item = Entity> {
    world.get::<Children>(e).into_iter().flat_map(|c| c.iter())
}
fn keys<T: Reflect + Copy>(world: &World, registry: &bevy::reflect::TypeRegistry, track: Entity, path: &str) -> Vec<(f32, T)> {
    let read = |k| part(world, registry, k, path).and_then(|k| Some((*field(k, "time")?, *field(k, "value")?)));
    let mut keys: Vec<_> = children(world, track).filter_map(read).collect();
    keys.sort_by(|a: &(f32, T), b| a.0.total_cmp(&b.0));
    keys
}
/// The clip of a node with this name or id, or why it cannot play.
pub fn read(world: &World, node: Entity, name: &str) -> Result<Clip, String> {
    let registry = world.resource::<AppTypeRegistry>().read();
    let [clip, track, vec3, quat] = TYPES;
    let clips: Vec<_> = children(world, node).filter(|e| part(world, &registry, *e, clip).is_some()).collect();
    // An id counts before a name, which can look like one.
    let by_id = clips.iter().find(|e| world.get::<SceneNodeId>(**e).map(key).as_deref() == Some(name));
    let mut by_name = clips.iter().filter(|e| world.get::<Name>(**e).is_some_and(|n| n.as_str() == name));
    let e = match (by_id, by_name.next(), by_name.next()) {
        (Some(e), ..) | (None, Some(e), None) => *e,
        (None, None, _) => return Err(format!("the object has no clip {name}")),
        _ => return Err(format!("the object has several clips {name}. Use the id of one")),
    };
    let of = part(world, &registry, e, clip).expect("found above");
    let unknown = "this version of Jackdaw stores clips in another way";
    let mut out = Clip {
        duration: *field(of, "duration").ok_or(unknown)?,
        speed: *field(of, "speed").ok_or(unknown)?,
        again: variant(of, "loop_mode").ok_or(unknown)? == "Wrap",
        ..default()
    };
    for t in children(world, e) {
        let Some(of) = part(world, &registry, t, track) else { continue };
        if field(of, "enabled") == Some(&false) {
            continue;
        }
        let how = match variant(of, "interpolation").as_deref() {
            Some("Linear") => Between::Linear,
            Some("Cubic") => Between::Cubic,
            Some("Step") => Between::Step,
            _ => return Err(unknown.into()),
        };
        let (Some(component), Some(name)) = (field::<String>(of, "component_type_path"), field::<String>(of, "field_path")) else { return Err(unknown.into()) };
        match (component.as_str(), name.as_str()) {
            (TRANSFORM, "translation") => out.place = Some((how, keys(world, &registry, t, vec3))),
            (TRANSFORM, "rotation") => out.turn = Some((how, keys(world, &registry, t, quat))),
            (TRANSFORM, "scale") => out.size = Some((how, keys(world, &registry, t, vec3))),
            _ => {
                return Err(format!(
                    "the clip {} moves {component}.{name}. Only position, turn and size of the object can play in a cut",
                    world.get::<Name>(e).map_or("", Name::as_str)
                ));
            }
        }
    }
    Ok(out)
}

/// An object that a clip moves in the active cut.
#[derive(Component)]
pub struct Played;
pub fn play(world: &mut World) {
    let Some(stage) = world.get_resource::<OnStage>() else { return };
    let clips: Vec<_> = stage.settings.nodes.iter().filter(|(_, v)| v.contains_key(CLIP)).map(|(id, v)| (id.clone(), v.clone())).collect();
    let mut played = world.query_filtered::<Entity, With<Played>>();
    let mut left: Vec<_> = played.iter(world).collect();
    if clips.is_empty() && left.is_empty() {
        return;
    }
    let (cut, frames) = (stage_cut(world), world.resource::<OnStage>().duration);
    let t = world.resource::<ActiveCutState>().t;
    let mut nodes = world.query_filtered::<(Entity, &SceneNodeId), With<Visibility>>();
    let nodes: BTreeMap<_, _> = nodes.iter(world).map(|(e, id)| (key(id), (e, *id))).collect();
    for (id, values) in clips {
        let (Some(&(e, id)), Some(cut)) = (nodes.get(&id), &cut) else { continue };
        let read_text = |k: &str| values.get(k).and_then(|v| serde_json::from_str::<Value>(v).ok());
        let Some(name) = read_text(CLIP).and_then(|v| v.as_str().filter(|n| !n.is_empty()).map(str::to_owned)) else { continue };
        // What is wrong with a clip is in `cut.get`.
        let Ok(clip) = read(world, e, &name) else { continue };
        let start = read_text(START).and_then(|v| v.as_f64()).unwrap_or(0.) as f32;
        let (translation, rotation, scale) = clip.pose(start, sequence::frame(t, frames) / sequence::FPS);
        // An actor and a node of a core scene already have a place in this frame. The clip wins only where it has keys.
        let placed = world.get::<Shown<IlTeatrinoTrack>>(e).is_some() || world.get::<stage::core_eval::CorePreview>(e).is_some();
        let before = world.get::<stage::preview::PreviewPose>(e).filter(|p| placed && p.cut == *cut).cloned();
        let mut pose = before.unwrap_or_else(|| stage::preview::PreviewPose::empty(id, cut, t));
        pose.translation = translation.or(pose.translation);
        pose.rotation = rotation.or(pose.rotation);
        pose.scale = scale.or(pose.scale);
        world.entity_mut(e).insert((Played, pose));
        left.retain(|other| *other != e);
    }
    for e in left {
        world.entity_mut(e).remove::<Played>();
        if world.get::<Shown<IlTeatrinoTrack>>(e).is_none() && world.get::<stage::core_eval::CorePreview>(e).is_none() {
            world.entity_mut(e).remove::<stage::preview::PreviewPose>();
        }
    }
}
fn stage_cut(world: &World) -> Option<String> {
    world.resource::<OnStage>().cut.clone()
}
