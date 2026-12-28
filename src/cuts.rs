//! Settings that belong to a cut. A cut stores only what differs from the scene, for each node by its permanent id.
//!
//! Playback never reads the settings of an actor directly. It reads [`Shown`], which holds the actor's own component with the
//! values of the active cut over it. Nothing of that is saved.
use super::*;
use bevy::animation::graph::AnimationGraphHandle;
use bevy::ecs::{lifecycle::HookContext, world::DeferredWorld};
use bevy::reflect::{ReflectMut, ReflectRef};
use canonical::IlTeatrinoWardrobe;
use humanoid::IlTeatrinoCharacter;
use jackdaw_extension::document::SceneOpened;
use jackdaw_extension::scene::SceneNodeId;
use serde_json::Value;
use stage::core_eval::{IlTeatrinoLightKey, IlTeatrinoPoseVariation, ImportedCut};
use std::any::TypeId;
use std::collections::{BTreeMap, BTreeSet};

pub mod change;
pub mod clips;
pub mod compare;
pub mod copy;
pub mod files;
pub mod labels;
pub mod notes;
pub mod order;
pub mod otio;
pub mod scenes;
pub mod sheet;
pub mod spread;
pub(crate) mod state;
pub mod takes;
#[cfg(test)]
mod tests;

/// What one cut sets on one node: a field such as `character.clip`, and its value as JSON.
pub type Values = BTreeMap<String, String>;
/// Whether a node is in shot.
pub const SHOWN: &str = "shown";
/// The colour or texture of a material slot follows this.
pub const MATERIAL: &str = "material.";
/// A track that names no cut: the actor is in shot where a cut says so. With this name, it is in shot unless a cut says no.
pub const EVERYWHERE: &str = "*";
/// The track of an actor that is not in shot. No cut can have this name.
const NOWHERE: &str = "\0";

/// The settings of a cut, on its node. Keys are `SceneNodeId`s as text, because JSON clients round large numbers.
#[derive(Component, Reflect, Default, Clone, PartialEq, Debug)]
#[reflect(Component, Default)]
pub struct CutSettings {
    pub nodes: BTreeMap<String, BTreeMap<String, String>>,
}

/// Components whose fields a cut can set.
pub struct Group {
    pub name: &'static str,
    /// Fields that are the same in every cut: who the actor is, and not what it does.
    fixed: &'static [&'static str],
}
const TRACK: Group = Group { name: "track", fixed: &["cut"] };
const POSE: Group = Group { name: "pose", fixed: &[] };
const VARIATION: Group = Group { name: "variation", fixed: &["placement_id"] };
const CHARACTER: Group = Group { name: "character", fixed: &["avatar", "family", "lod", "near", "medium", "far", "hysteresis", "seed"] };
const WARDROBE: Group = Group {
    name: "wardrobe",
    fixed: &[
        "base_mesh",
        "quality",
        "lod",
        "height_scale",
        "arm_scale",
        "leg_scale",
        "weight_preset",
        "body_slim",
        "body_heavy",
        "muscularity",
        "bust",
        "waist_narrow",
        "hair_length",
        "hair_style",
        "facial_hair",
        "face_shape",
        "nose_style",
        "eye_style",
        "mouth_style",
        "has_fingers",
    ],
};
const LIGHT: Group = Group { name: "light", fixed: &["cut", "light_id"] };

impl Group {
    pub fn of<T: 'static>() -> Option<&'static Self> {
        Self::by_type(TypeId::of::<T>())
    }
    fn by_type(id: TypeId) -> Option<&'static Self> {
        let all: [(TypeId, &Self); 6] = [
            (TypeId::of::<IlTeatrinoTrack>(), &TRACK),
            (TypeId::of::<IlTeatrinoPose>(), &POSE),
            (TypeId::of::<IlTeatrinoPoseVariation>(), &VARIATION),
            (TypeId::of::<IlTeatrinoCharacter>(), &CHARACTER),
            (TypeId::of::<IlTeatrinoWardrobe>(), &WARDROBE),
            (TypeId::of::<IlTeatrinoLightKey>(), &LIGHT),
        ];
        all.into_iter().find(|(t, _)| *t == id).map(|(_, g)| g)
    }
    fn by_name(name: &str) -> Option<&'static Self> {
        [&TRACK, &POSE, &VARIATION, &CHARACTER, &WARDROBE, &LIGHT].into_iter().find(|g| g.name == name)
    }
    fn key(&self, field: &str) -> String {
        format!("{}.{field}", self.name)
    }
    pub fn is_fixed(&self, field: &str) -> bool {
        self.fixed.contains(&field)
    }
}

/// A field as JSON text. None for a kind of field that no group has, and for a number that is not finite.
fn text(field: &dyn PartialReflect) -> Option<String> {
    let of = |v: serde_json::Result<String>| v.ok().filter(|v| !v.contains("null"));
    let field = field.try_as_reflect()?.as_any();
    if let Some(v) = field.downcast_ref::<String>() {
        return serde_json::to_string(v).ok();
    }
    field
        .downcast_ref::<f32>()
        .map(serde_json::to_string)
        .or_else(|| field.downcast_ref::<bool>().map(serde_json::to_string))
        .or_else(|| field.downcast_ref::<u32>().map(serde_json::to_string))
        .or_else(|| field.downcast_ref::<u8>().map(serde_json::to_string))
        .or_else(|| field.downcast_ref::<u64>().map(serde_json::to_string))
        .or_else(|| field.downcast_ref::<Vec3>().map(|v| serde_json::to_string(&v.to_array())))
        .and_then(of)
}
/// Read a field from JSON, or say what it needs to be.
fn set(field: &mut dyn PartialReflect, value: &Value) -> Result<(), &'static str> {
    fn put<T>(slot: &mut T, value: Option<T>, what: &'static str) -> Result<(), &'static str> {
        *slot = value.ok_or(what)?;
        Ok(())
    }
    let number = |v: &Value| v.as_f64().map(|v| v as f32).filter(|v| v.is_finite());
    let field = field.try_as_reflect_mut().ok_or("something else")?.as_any_mut();
    if let Some(slot) = field.downcast_mut::<String>() {
        put(slot, value.as_str().map(str::to_owned), "a text")
    } else if let Some(slot) = field.downcast_mut::<f32>() {
        put(slot, number(value), "a number")
    } else if let Some(slot) = field.downcast_mut::<bool>() {
        put(slot, value.as_bool(), "true or false")
    } else if let Some(slot) = field.downcast_mut::<u32>() {
        put(slot, value.as_u64().and_then(|v| v.try_into().ok()), "a whole number")
    } else if let Some(slot) = field.downcast_mut::<u8>() {
        put(slot, value.as_u64().and_then(|v| v.try_into().ok()), "a whole number up to 255")
    } else if let Some(slot) = field.downcast_mut::<u64>() {
        put(slot, value.as_u64(), "a whole number")
    } else if let Some(slot) = field.downcast_mut::<Vec3>() {
        let all = value.as_array().filter(|a| a.len() == 3).and_then(|a| Some([number(&a[0])?, number(&a[1])?, number(&a[2])?]));
        put(slot, all.map(Vec3::from_array), "three numbers")
    } else {
        Err("something else")
    }
}
fn fields(value: &dyn PartialReflect) -> Vec<(String, &dyn PartialReflect)> {
    let ReflectRef::Struct(s) = value.reflect_ref() else { return vec![] };
    (0..s.field_len()).filter_map(|i| Some((s.name_at(i)?.to_owned(), s.field_at(i)?))).collect()
}
fn field_mut<'a>(value: &'a mut dyn PartialReflect, name: &str) -> Option<&'a mut dyn PartialReflect> {
    let ReflectMut::Struct(s) = value.reflect_mut() else { return None };
    s.field_mut(name)
}
/// Set one field of a component from JSON, or say why not.
pub fn set_field(component: &mut dyn PartialReflect, name: &str, value: &Value) -> Result<(), String> {
    let field = field_mut(component, name).ok_or_else(|| format!("there is no field {name}"))?;
    set(field, value).map_err(|wanted| format!("{name} must be {wanted}"))
}
/// A component as JSON, without the fields that `skip` names.
pub fn object(component: &dyn PartialReflect, skip: &[&str]) -> Value {
    let all = fields(component).into_iter().filter(|(name, _)| !skip.contains(&name.as_str()));
    all.filter_map(|(name, field)| Some((name, serde_json::from_str(&text(field)?).ok()?))).collect::<serde_json::Map<_, _>>().into()
}

/// The component with the values of a cut over it. A value that does not fit is left out, and `cut.get` names it.
pub fn over<T: Reflect + Clone>(own: &T, values: Option<&Values>) -> T {
    let mut out = own.clone();
    let (Some(group), Some(values)) = (Group::of::<T>(), values) else { return out };
    let prefix = group.key("");
    for (key, value) in values.range(prefix.clone()..).take_while(|(k, _)| k.starts_with(&prefix)) {
        let name = &key[prefix.len()..];
        if !group.is_fixed(name)
            && let Ok(value) = serde_json::from_str(value)
        {
            _ = set_field(&mut out, name, &value);
        }
    }
    out
}

/// A component as the active cut shows it. Every `T` gets one when it is inserted.
#[derive(Component, Clone, Deref, Debug, PartialEq)]
pub struct Shown<T: Send + Sync + 'static>(pub T);
pub fn show<T: Component + Clone>(mut world: DeferredWorld, ctx: HookContext) {
    let Some(own) = world.get::<T>(ctx.entity).cloned() else { return };
    world.commands().entity(ctx.entity).try_insert_if_new(Shown(own));
}
pub fn hide<T: Component + Clone>(mut world: DeferredWorld, ctx: HookContext) {
    world.commands().entity(ctx.entity).try_remove::<Shown<T>>();
}

/// The settings of the active cut, for all systems of a frame.
#[derive(Resource, Default)]
pub struct OnStage {
    cut: Option<String>,
    duration: u32,
    settings: CutSettings,
    /// Whether any node has a material of its own here. Most cuts have none, and every mesh asks.
    materials: bool,
}
impl OnStage {
    pub fn values(&self, id: Option<&SceneNodeId>) -> Option<&Values> {
        if self.settings.nodes.is_empty() {
            return None;
        }
        self.settings.nodes.get(&key(id?))
    }
    pub fn material(&self, id: Option<&SceneNodeId>, slot: &str) -> Option<String> {
        let value = self.materials.then(|| self.value(id, &format!("{MATERIAL}{slot}")))??;
        value.as_str().map(str::to_owned)
    }
    pub fn value(&self, id: Option<&SceneNodeId>, key: &str) -> Option<Value> {
        serde_json::from_str(self.values(id)?.get(key)?).ok()
    }
}
pub fn key(id: &SceneNodeId) -> String {
    id.0.to_string()
}

fn pick(state: Res<ActiveCutState>, cuts: Query<(&IlTeatrinoCut, Option<Ref<CutSettings>>)>, mut stage: ResMut<OnStage>) {
    // Two cuts can have one name after Jackdaw's Duplicate. Commands refuse that name.
    let found = cuts.iter().find(|(c, _)| Some(&c.name) == state.cut_name.as_ref());
    let duration = found.map_or(0, |(c, _)| c.duration_frames);
    let empty = CutSettings::default();
    let own = found.and_then(|(_, s)| s);
    let changed = own.as_ref().map_or(!stage.settings.nodes.is_empty(), |s| s.is_changed());
    let settings = own.as_deref().unwrap_or(&empty);
    if stage.cut != state.cut_name || stage.duration != duration || (changed && stage.settings != *settings) {
        let materials = settings.nodes.values().any(|v| v.keys().any(|k| k.starts_with(MATERIAL)));
        *stage = OnStage { cut: state.cut_name.clone(), duration, settings: settings.clone(), materials };
    }
}
fn resolve<T: Component + Reflect + Clone + PartialEq>(stage: Res<OnStage>, mut all: Query<(Ref<T>, &mut Shown<T>, Option<&SceneNodeId>)>) {
    for (own, mut shown, id) in &mut all {
        if stage.is_changed() || own.is_changed() || shown.is_added() {
            shown.set_if_neq(Shown(over(&*own, stage.values(id))));
        }
    }
}
/// The track of an actor in a cut, and whether that cut shows it.
pub fn track(own: &IlTeatrinoTrack, home: Vec3, values: Option<&Values>, cut: &str, duration: u32) -> (IlTeatrinoTrack, bool) {
    let shown = values.and_then(|v| v.get(SHOWN)).map_or(own.cut == cut || own.cut == EVERYWHERE, |v| v == "true");
    let mut base = own.clone();
    if own.cut.is_empty() || own.cut == EVERYWHERE {
        // Without a way of its own, the actor stands where the scene has it, and its clip plays from the start.
        if [own.start, own.via, own.end] == [Vec3::ZERO; 3] {
            (base.start, base.end) = (home, home);
        }
        if own.end_sec == 0. && own.start_sec == 0. {
            base.end_sec = sequence::last_frame(duration) / sequence::FPS;
        }
    }
    (IlTeatrinoTrack { cut: if shown { cut } else { NOWHERE }.to_owned(), ..over(&base, values) }, shown)
}
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
fn resolve_tracks(stage: Res<OnStage>, mut all: Query<(Ref<IlTeatrinoTrack>, &mut Shown<IlTeatrinoTrack>, Option<&SceneNodeId>, Option<&Transform>)>) {
    let Some(cut) = stage.cut.as_deref() else { return };
    for (own, mut shown, id, home) in &mut all {
        let home = home.map_or(Vec3::ZERO, |h| h.translation);
        // Only an actor without a way of its own stands where the scene has it. The preview marks every place as changed.
        let moved = (own.cut.is_empty() || own.cut == EVERYWHERE)
            && shown.cut != NOWHERE
            && !stage.values(id).is_some_and(|v| v.contains_key("track.start") && v.contains_key("track.end"));
        if stage.is_changed() || own.is_changed() || shown.is_added() || moved {
            shown.set_if_neq(Shown(track(&own, home, stage.values(id), cut, stage.duration).0));
        }
    }
}
/// Whether an actor that only some cuts move stands still here, as its model is.
fn still(own: &IlTeatrinoTrack, values: Option<&Values>) -> bool {
    let plays = |k: &String| k.starts_with("track.") || ["character.clip", "character.layer", "character.performance"].contains(&k.as_str());
    own.cut == EVERYWHERE && !values.is_some_and(|v| v.keys().any(plays))
}
/// Every cut starts from the model. A clip leaves joints that the next one does not move where they were, and an actor that stands
/// still has no clip at all. Such an actor loses its track here, and gets it back where a cut has a way for it.
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
fn stand(
    mut commands: Commands,
    stage: Res<OnStage>,
    mut last: Local<Option<String>>,
    actors: Query<(Entity, &IlTeatrinoTrack, Option<&SceneNodeId>, Has<Shown<IlTeatrinoTrack>>, Option<&BoundTrack>, Option<&humanoid::AtRest>)>,
    mut joints: Query<(&mut Transform, Has<canonical::RestBoneTranslation>)>,
    mut players: Query<&mut AnimationPlayer>,
) {
    let switched = *last != stage.cut;
    if switched {
        last.clone_from(&stage.cut);
    }
    for (e, own, id, shown, bound, rest) in &actors {
        let mut reset = switched;
        match (still(own, stage.values(id)), shown) {
            (false, false) => _ = commands.entity(e).insert(Shown(own.clone())),
            (true, true) => {
                reset = true;
                // Without a track, nothing else would end these.
                commands.entity(e).remove::<(Shown<IlTeatrinoTrack>, BoundTrack, stage::PendingClip, stage::preview::PreviewPose)>();
                commands.entity(e).remove::<(performance::Score, stage::suspend::Suspended, stage::suspend::Offscreen)>();
                for player in bound.iter().flat_map(|b| &b.players) {
                    if let Ok(mut p) = players.get_mut(*player) {
                        p.stop_all();
                    }
                    commands.entity(*player).try_remove::<AnimationGraphHandle>();
                }
            }
            _ => {}
        }
        if !reset {
            continue;
        }
        for (joint, rest) in rest.iter().flat_map(|r| &r.0) {
            let Ok((mut t, scaled)) = joints.get_mut(*joint) else { continue };
            if scaled {
                t.rotation = rest.rotation;
            } else {
                *t = *rest;
            }
            // Each of these would put the last cut back.
            commands.entity(*joint).try_remove::<(
                RestBoneRotation,
                constraints::BeforeContact,
                performance::Before,
                performance::gaze::Before,
                canonical::playback::BeforeCanonicalPlayback,
            )>();
        }
    }
}
/// A node without a track that the active cut hides or shows.
#[derive(Component)]
pub struct Hidden;
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
fn hide_nodes(
    mut commands: Commands,
    stage: Res<OnStage>,
    state: Res<ActiveCutState>,
    nodes: Query<
        (Entity, &SceneNodeId, Option<&stage::preview::PreviewPose>, Has<Hidden>, Has<clips::Played>, Has<stage::core_eval::CorePreview>),
        (Without<Shown<IlTeatrinoTrack>>, With<Visibility>),
    >,
) {
    if stage.settings.nodes.is_empty() && !stage.is_changed() {
        return;
    }
    for (e, id, pose, hidden, played, placed) in &nodes {
        let shown = stage.value(Some(id), SHOWN).and_then(|v| v.as_bool());
        let (Some(shown), Some(cut)) = (shown, &state.cut_name) else {
            if hidden {
                commands.entity(e).remove::<Hidden>();
                // Someone else may move the node by now.
                if !played && !placed {
                    commands.entity(e).remove::<stage::preview::PreviewPose>();
                }
            }
            continue;
        };
        // An imported scene or a clip may already place this node.
        let mut to = pose.filter(|p| p.cut == *cut).cloned().unwrap_or_else(|| stage::preview::PreviewPose::empty(*id, cut, state.t));
        to.visible = Some(if shown { Visibility::Inherited } else { Visibility::Hidden });
        commands.entity(e).insert((Hidden, to));
    }
}

/// Everything that reads [`Shown`] comes after this.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct Resolve;
pub fn install(app: &mut App) {
    app.register_type::<CutSettings>()
        .register_type::<takes::Takes>()
        .register_type::<order::CutOrder>()
        .init_resource::<order::Reel>()
        .init_resource::<compare::Marks>()
        .init_resource::<compare::Files>()
        .init_resource::<sheet::Sheet>()
        .add_observer(on_opened);
    app.add_systems(PreUpdate, order::play);
    resolve_in(app, Update);
    app.add_systems(Update, (clips::play, hide_nodes).chain().after(stage::stage_tracks).after(stage::core_eval::sync_core_placements));
    app.add_systems(First, |mut target: ResMut<EditCut>| {
        target.bypass_change_detection().0 = None;
    });
}
/// The systems that bring the settings of the active cut to the actors. Tests run them before their own.
pub fn resolve_in(app: &mut App, schedule: impl bevy::ecs::schedule::ScheduleLabel) {
    app.init_resource::<OnStage>().init_resource::<EditCut>().init_resource::<ActiveCutState>().add_systems(
        schedule,
        (
            pick,
            (
                (stand, resolve_tracks).chain(),
                resolve::<IlTeatrinoPose>,
                resolve::<IlTeatrinoPoseVariation>,
                resolve::<IlTeatrinoCharacter>,
                resolve::<IlTeatrinoWardrobe>,
            ),
        )
            .chain()
            .in_set(Resolve),
    );
}

/// Which cut the running command changes: its `cut` parameter. Commands set it when they look for their actor.
#[derive(Resource, Default)]
pub struct EditCut(Option<String>);
pub fn aim(world: &mut World, params: &OperatorParameters) {
    world.insert_resource(EditCut(params.as_str("cut").filter(|c| !c.is_empty()).map(str::to_owned)));
}
/// Where an edit goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// The actor itself. Every cut without a value of its own follows.
    Scene,
    Cut(Entity),
}
/// The cut with this id or name, or why there is none.
pub fn find(world: &mut World, name: &str) -> Result<Entity, String> {
    let mut query = world.query::<(Entity, &IlTeatrinoCut, Option<&Name>, Option<&SceneNodeId>)>();
    let all: Vec<_> = query.iter(world).map(|(e, c, n, i)| (e, [i.map(key).as_deref(), Some(&c.name), n.map(Name::as_str)].map(|v| v == Some(name)))).collect();
    // The id counts first, then the name inside the cut, then the name of its node.
    let found: Vec<_> = (0..3).map(|way| all.iter().filter(|(_, by)| by[way]).map(|(e, _)| *e).collect::<Vec<_>>()).find(|f| !f.is_empty()).unwrap_or_default();
    match found[..] {
        [cut] => Ok(cut),
        [] => Err(format!("there is no cut {name}")),
        _ if found.iter().any(|e| world.get::<ImportedCut>(*e).is_none()) && found.iter().any(|e| world.get::<ImportedCut>(*e).is_some()) => {
            // The copy in the document wins. The imported one goes with the next frame.
            let own: Vec<_> = found.iter().filter(|e| world.get::<ImportedCut>(**e).is_none()).collect();
            if let [cut] = own[..] { Ok(*cut) } else { Err(format!("{} cuts are named {name} inside. Give the copies another name first", own.len())) }
        }
        _ => Err(format!("{} cuts are named {name} inside. Give the copies another name first", found.len())),
    }
}
/// The active cut, if there is one.
pub fn active(world: &mut World) -> Result<Option<Entity>, String> {
    let Some(name) = world.get_resource::<ActiveCutState>().and_then(|s| s.cut_name.clone()) else { return Ok(None) };
    find(world, &name).map(Some)
}
/// Where the running command puts its edits of a node.
pub fn target(world: &mut World, node: Entity) -> Result<Target, String> {
    match world.get_resource::<EditCut>().and_then(|c| c.0.clone()).as_deref() {
        Some("scene") => return Ok(Target::Scene),
        Some(name) => return find(world, name).map(Target::Cut),
        None => {}
    }
    let Some(cut) = active(world)? else { return Ok(Target::Scene) };
    let Some(own) = world.get::<IlTeatrinoTrack>(node).cloned() else { return Ok(Target::Cut(cut)) };
    let name = world.get::<IlTeatrinoCut>(cut).map(|c| c.name.clone()).unwrap_or_default();
    if track(&own, Vec3::ZERO, values(world, cut, node).as_ref(), &name, 0).1 {
        return Ok(Target::Cut(cut));
    }
    Err(format!("the actor is not in the active cut {name}. Name another cut with the parameter cut, or use cut=scene to change it in every cut"))
}
/// Whether the running command changes what the picture shows. Without a cut on stage, that is the node itself.
pub fn on_screen(world: &mut World, node: Entity) -> bool {
    let active = active(world).ok().flatten();
    match target(world, node) {
        Ok(Target::Cut(cut)) => Some(cut) == active,
        _ => active.is_none(),
    }
}
/// What a cut sets on a node.
pub fn values(world: &World, cut: Entity, node: Entity) -> Option<Values> {
    world.get::<CutSettings>(cut)?.nodes.get(&key(world.get::<SceneNodeId>(node)?)).cloned()
}
/// A component as the cut has it that the running command changes.
pub fn read<T: Component + Reflect + Clone>(world: &mut World, node: Entity) -> Option<T> {
    let own = world.get::<T>(node)?.clone();
    Some(match target(world, node) {
        Ok(Target::Cut(cut)) => over(&own, values(world, cut, node).as_ref()),
        _ => own,
    })
}

/// Change a component in the cut that the running command is for. None if the change belongs to the node itself.
pub fn write<T: Component + Reflect + Clone + Default>(world: &mut World, node: Entity, new: &T) -> Option<OperatorResult> {
    let group = Group::of::<T>()?;
    // A node outside of the document cannot have settings.
    let id = key(world.get::<SceneNodeId>(node)?);
    let cut = match target(world, node) {
        Ok(Target::Cut(cut)) => Ok(cut),
        Ok(Target::Scene) => return None,
        Err(reason) => Err(reason),
    };
    let own = world.get::<T>(node).cloned();
    let old = over(own.as_ref().unwrap_or(&T::default()), cut.as_ref().ok().and_then(|cut| values(world, *cut, node)).as_ref());
    // What stays the same in every cut goes to the node.
    let (mut here, mut fixed) = (BTreeMap::new(), None);
    for ((name, was), (_, now)) in fields(&old).into_iter().zip(fields(new)) {
        if was.reflect_partial_eq(now) == Some(true) {
            continue;
        }
        let Some(value) = text(now) else { return Some(refused(world, group.name, &format!("{name} is not a finite number"))) };
        if group.is_fixed(&name) {
            let to = fixed.get_or_insert_with(|| own.clone().unwrap_or_default());
            _ = set_field(to, &name, &serde_json::from_str(&value).unwrap_or_default());
        } else {
            here.insert(group.key(&name), value);
        }
    }
    let named = world.get_resource::<EditCut>().is_some_and(|c| c.0.is_some());
    let cut = match cut {
        Ok(cut) => Some(cut),
        // Who an actor is can change without a cut, but a name that no cut has is a mistake.
        Err(_) if here.is_empty() && fixed.is_some() && !named => None,
        Err(reason) => return Some(refused(world, group.name, &reason)),
    };
    if here.is_empty() && fixed.is_none() {
        return Some(OperatorResult::Finished);
    }
    let done = jackdaw_extension::op::with_history_span(world, format!("Edit {}", group.name), |world| {
        let node_done = fixed.is_none_or(|fixed| write_document(world, node, &fixed).is_finished());
        let Some(cut) = cut.filter(|_| node_done && !here.is_empty()) else { return node_done };
        let mut settings = world.get::<CutSettings>(cut).cloned().unwrap_or_default();
        settings.nodes.entry(id).or_default().extend(here);
        write_document(world, cut, &settings).is_finished()
    });
    Some(if done { OperatorResult::Finished } else { OperatorResult::Cancelled })
}

/// Set every field that a cut can have, also those that are as in the scene. A light needs that to follow the cut at all.
pub fn write_all<T: Component + Reflect + Clone + Default>(world: &mut World, node: Entity, new: &T) -> OperatorResult {
    let (Some(group), Some(id)) = (Group::of::<T>(), world.get::<SceneNodeId>(node).map(key)) else { return write_document(world, node, new) };
    match target(world, node) {
        Ok(Target::Scene) => write_document(world, node, new),
        Err(reason) => refused(world, group.name, &reason),
        Ok(Target::Cut(cut)) => {
            let values = all(new, group);
            if values.len() != fields(new).iter().filter(|(n, _)| !group.is_fixed(n)).count() {
                return refused(world, group.name, "a number is not finite");
            }
            let mut settings = world.get::<CutSettings>(cut).cloned().unwrap_or_default();
            settings.nodes.entry(id).or_default().extend(values);
            // What is the same in every cut stays on the node.
            let mut own = world.get::<T>(node).cloned().unwrap_or_default();
            let mut fixed = false;
            for (name, value) in fields(new).into_iter().filter(|(n, _)| group.is_fixed(n)) {
                let value = text(value).and_then(|v| serde_json::from_str::<Value>(&v).ok()).unwrap_or_default();
                fixed |= object(&own, &[])[&name] != value && set_field(&mut own, &name, &value).is_ok();
            }
            let done = jackdaw_extension::op::with_history_span(world, format!("Edit {}", group.name), |world| {
                write_document(world, cut, &settings).is_finished() && (!fixed || write_document(world, node, &own).is_finished())
            });
            if done { OperatorResult::Finished } else { OperatorResult::Cancelled }
        }
    }
}

/// Which cut the picture is from and what it sets on a node, for commands that inspect.
pub fn origin(world: &World, node: Entity) -> Value {
    let stage = world.get_resource::<OnStage>();
    let set: Vec<_> = stage.and_then(|s| s.values(world.get(node))).into_iter().flatten().map(|(k, _)| k.clone()).collect();
    json!({"name": stage.and_then(|s| s.cut.clone()), "sets": set})
}

fn on_opened(_: On<SceneOpened>, mut commands: Commands) {
    commands.queue(|world: &mut World| {
        let moves = migration(world);
        if moves.is_empty() {
            return;
        }
        let done = jackdaw_extension::op::with_history_span(world, "Move settings to their cuts", |world| {
            moves.into_iter().all(|m| match m {
                Move::Settings(e, v) => write_document(world, e, &v).is_finished(),
                Move::Track(e) => write_document(world, e, &IlTeatrinoTrack::default()).is_finished(),
                Move::Light(e, v) => write_document(world, e, &v).is_finished(),
                Move::Materials(e, v) => material_slots::write_map(world, e, "cuts", json!(v.cuts)).is_finished(),
            })
        });
        if !done {
            warn!("il-teatrino: this scene keeps some old settings, which still play");
        }
    });
}
/// One step of moving an old scene to settings per cut.
pub enum Move {
    Settings(Entity, CutSettings),
    /// The track goes back to its defaults, and names no cut.
    Track(Entity),
    Light(Entity, IlTeatrinoLightKey),
    Materials(Entity, material_slots::MaterialSlots),
}
/// What moves tracks, light keys and materials that name a cut to that cut. Names that no cut has stay as they are, because a core
/// scene can bring that cut later. Playback also reads the old form. The settings come first, so that nothing is lost halfway.
pub fn migration(world: &mut World) -> Vec<Move> {
    let mut cuts = world.query_filtered::<(Entity, &IlTeatrinoCut, Option<&CutSettings>), Without<ImportedCut>>();
    let cuts: Vec<_> = cuts.iter(world).map(|(e, c, s)| (e, c.name.clone(), s.cloned().unwrap_or_default())).collect();
    let known = |name: &str| !name.is_empty() && cuts.iter().any(|c| c.1 == name);
    let mut found: Vec<(String, String, Values)> = vec![];
    let mut moves = vec![];
    for (e, id, old) in world.query::<(Entity, &SceneNodeId, &IlTeatrinoTrack)>().iter(world).filter(|t| known(&t.2.cut)) {
        let plain = all(&IlTeatrinoTrack::default(), &TRACK);
        let mut values = all(old, &TRACK);
        // Zero means something here: the actor stands there, and its clip stands still.
        values.retain(|k, v| matches!(k.as_str(), "track.start" | "track.end" | "track.start_sec" | "track.end_sec") || plain.get(k) != Some(v));
        values.insert(SHOWN.into(), "true".into());
        found.push((old.cut.clone(), key(id), values));
        moves.push(Move::Track(e));
    }
    for (e, id, old) in world.query::<(Entity, &SceneNodeId, &IlTeatrinoLightKey)>().iter(world).filter(|l| known(&l.2.cut)) {
        found.push((old.cut.clone(), key(id), all(old, &LIGHT)));
        moves.push(Move::Light(e, IlTeatrinoLightKey { cut: String::new(), ..old.clone() }));
    }
    for (e, id, old) in world.query::<(Entity, &SceneNodeId, &material_slots::MaterialSlots)>().iter(world) {
        let mut left = old.clone();
        left.cuts.retain(|cut, slots| {
            let moves = known(cut);
            if moves {
                found.push((cut.clone(), key(id), slots.iter().map(|(slot, v)| (format!("{MATERIAL}{slot}"), Value::from(v.as_str()).to_string())).collect()));
            }
            !moves
        });
        if left.cuts != old.cuts {
            moves.push(Move::Materials(e, left));
        }
    }
    let settings = cuts.into_iter().filter_map(|(cut, name, mut settings)| {
        let mut mine = found.iter().filter(|f| f.0 == name).peekable();
        mine.peek()?;
        for (_, id, values) in mine {
            let node = settings.nodes.entry(id.clone()).or_default();
            values.iter().for_each(|(k, v)| _ = node.entry(k.clone()).or_insert_with(|| v.clone()));
        }
        Some(Move::Settings(cut, settings))
    });
    settings.collect::<Vec<_>>().into_iter().chain(moves).collect()
}
/// Every field of a component that a cut can set.
fn all(value: &dyn PartialReflect, group: &Group) -> Values {
    fields(value).into_iter().filter(|(n, _)| !group.is_fixed(n)).filter_map(|(n, f)| Some((group.key(&n), text(f)?))).collect()
}
