//! Resolve authored overrides afresh for each primitive. Primitives with one source and one
//! replacement share a material variant, which only their runtime bindings keep alive.
use super::texture_replacement::Replacement;
use super::*;
use bevy::gltf::GltfMaterialName;
use jackdaw_extension::scene::SceneNodeId;
use stage::core_eval::{CoreFrameState, CorePlacementBinding};
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Component, Reflect, Clone, Default)]
#[reflect(Component, Default)]
pub struct MaterialSlots {
    pub slots: BTreeMap<String, String>,
    pub cuts: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Component)]
pub struct AppliedSlot {
    pub(crate) source: Handle<StandardMaterial>,
    clone_id: AssetId<StandardMaterial>,
    replacement: Replacement,
    pub(crate) texture: Option<Handle<Image>>,
}

impl AppliedSlot {
    pub(crate) fn describe(&self) -> String {
        self.replacement.describe()
    }
}

fn core_value<'a>(frame: &'a CoreFrameState, binding: &CorePlacementBinding, slot: &str) -> Option<&'a String> {
    let state = frame.state.as_ref()?;
    let scene = state.active_scene()?;
    let p = scene.placements.get(&binding.placement_id)?;
    if let Some(value) = p.material_overrides.get(slot) {
        return Some(value);
    }
    let asset = state.library.get(&p.asset_id)?;
    if let Some(variants) = scene.assembly(asset).and_then(|a| a.materials.get(slot))
        && let Some(value) = p.assembly_choices.get(slot).and_then(|id| variants.get(id)).or_else(|| variants.values().next())
    {
        return Some(value);
    }
    asset.material_slots.get(slot)
}

fn wardrobe_value(w: &canonical::IlTeatrinoWardrobe, slot: &str) -> Option<Replacement> {
    let color = canonical::parse_hex_color(match slot {
        "skin" => &w.skin_color,
        "hair" => &w.hair_color,
        "eye_iris" => &w.eye_color,
        "lips" => &w.lip_color,
        "garment_top" => &w.top_color,
        "garment_bottom" => &w.bottom_color,
        _ => return None,
    });
    if slot == "skin" {
        if !w.skin_texture.is_empty() {
            return Replacement::texture(&w.skin_texture, color.unwrap_or(Color::WHITE));
        }
        return color.map(Replacement::Solid);
    }
    color.map(Replacement::Tint)
}

#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub fn apply(
    mut commands: Commands,
    active: Res<ActiveCutState>,
    on_stage: Option<Res<cuts::OnStage>>,
    frame: Res<CoreFrameState>,
    parents: Query<&ChildOf>,
    roots: Query<
        (
            Option<&MaterialSlots>,
            Option<&CorePlacementBinding>,
            Option<&Shown<canonical::IlTeatrinoWardrobe>>,
            Option<&Shown<IlTeatrinoTrack>>,
            Option<&SceneNodeId>,
        ),
        Or<(With<MaterialSlots>, With<CorePlacementBinding>, With<canonical::IlTeatrinoWardrobe>, With<IlTeatrinoTrack>, With<SceneNodeId>)>,
    >,
    mut meshes: Query<
        (Entity, Option<&GltfMaterialName>, Option<&mut MeshMaterial3d<StandardMaterial>>, Option<&mut sheen::BaseSkinMaterial>, Option<&AppliedSlot>),
        Or<(With<GltfMaterialName>, With<AppliedSlot>)>,
    >,
    mut materials: ResMut<Assets<StandardMaterial>>,
    server: Res<AssetServer>,
    mut events: MessageReader<AssetEvent<StandardMaterial>>,
    mut variants: Local<HashMap<(AssetId<StandardMaterial>, String), AssetId<StandardMaterial>>>,
) {
    let modified: HashSet<_> = events
        .read()
        .filter_map(|event| match event {
            AssetEvent::Modified { id } => Some(*id),
            _ => None,
        })
        .collect();
    // Meshes own the variants. An id whose last mesh is gone, or whose source changed, is never reused.
    variants.retain(|(source, _), id| !modified.contains(source) && materials.contains(*id));
    let cut = active.cut_name.as_deref();
    for (entity, name, standard, saved, previous) in &mut meshes {
        let Some(mut handle) = standard.map(|m| m.map_unchanged(|m| &mut m.0)).or_else(|| saved.map(|m| m.map_unchanged(|m| &mut m.0))) else { continue };
        // A fresh LOD or reload takes ownership of the source, even on an existing entity.
        let was_applied = previous.is_some();
        let previous = previous.filter(|p| p.clone_id == handle.id());
        let source = previous.map_or(&*handle, |p| &p.source);
        let Some(base) = materials.get(source) else { continue };
        let replacement = name.and_then(|name| {
            let slot = name.0.as_str();
            let mut fallback = None;
            for root in std::iter::once(entity).chain(parents.iter_ancestors(entity)) {
                let Ok((local, binding, wardrobe, track, id)) = roots.get(root) else { continue };
                let set = on_stage.as_ref().and_then(|s| s.material(id, slot));
                if let Some(value) = set {
                    return Replacement::parse(&value);
                }
                let value = local
                    .and_then(|m| cut.and_then(|c| m.cuts.get(c)?.get(slot)).or_else(|| m.slots.get(slot)))
                    .or_else(|| binding.and_then(|b| core_value(&frame, b, slot)));
                if let Some(value) = value {
                    return Replacement::parse(value);
                }
                // Remember the nearest legacy edit, but give the owning placement
                // a chance to override it even when the wardrobe is a child.
                fallback = fallback.or_else(|| wardrobe.and_then(|w| wardrobe_value(w, slot)));
                if fallback.is_none()
                    && let Some(track) = track
                    && cut == Some(&track.cut)
                    && slot == "clothing"
                    && base.base_color_texture.is_none()
                {
                    fallback = Srgba::hex(&track.clothing).ok().map(|color| Replacement::Tint(Color::Srgba(color)));
                }
                if binding.is_some() || local.is_some() {
                    break;
                }
            }
            fallback
        });
        let Some(replacement) = replacement else {
            if let Some(old) = previous {
                *handle = old.source.clone();
            }
            if was_applied {
                commands.entity(entity).remove::<AppliedSlot>();
            }
            continue;
        };
        if previous.is_some_and(|old| old.replacement == replacement && !modified.contains(&old.source.id())) {
            continue;
        }
        let key = (source.id(), replacement.describe());
        let (clone, texture) = if let Some(shared) = variants.get(&key).and_then(|id| materials.get_strong_handle(*id)) {
            let texture = replacement.is_texture().then(|| materials.get(&shared)?.base_color_texture.clone()).flatten();
            (shared, texture)
        } else {
            let Some(mut edited) = materials.get(source).cloned() else { continue };
            let texture = replacement.apply(&mut edited, &server);
            let clone = materials.add(edited);
            variants.insert(key, clone.id());
            (clone, texture)
        };
        commands.entity(entity).insert(AppliedSlot { source: source.clone(), clone_id: clone.id(), replacement, texture });
        *handle = clone;
    }
}

#[operator(
    id = "il_teatrino.material.set_slot",
    allows_undo = false,
    label = "Set Material Slot",
    params(
        entity(String, doc = "Name of a MaterialSlots root. Omit to use selection."),
        slot(String, doc = "Exact glTF material name"),
        value(String, doc = "Hex colour, project texture path or empty to remove"),
        cut(String, doc = "Cut name. Omit to edit the placement default.")
    ),
    description = "Edit a placement's base colour or texture through document history."
)]
pub fn set_slot(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(slot) = params.as_str("slot").filter(|s| !s.trim().is_empty()) else { return refused(world, "material", "slot must name a material") };
    let Some(value) = params.as_str("value") else { return refused(world, "material", "value is missing. Leave it empty to remove the entry") };
    if !value.is_empty() && !is_value(value) {
        return refused(world, "material", "value must be a colour as #RRGGBB or the path of a texture in the project");
    }
    let target = params.as_str("entity");
    let mut query = world.query::<(Entity, Option<&Name>, Has<Selected>, &MaterialSlots)>();
    let mut matches = query.iter(world).filter(|(_, name, selected, _)| target.map_or(*selected, |t| name.is_some_and(|n| n.as_str() == t)));
    let (root, current) = match (matches.next(), matches.next()) {
        (Some((root, _, _, current)), None) => (root, current.clone()),
        _ => return refused(world, "material", "there is no single node with MaterialSlots and this name, or none is selected"),
    };
    let mut next = current.clone();
    let Some(cut) = params.as_str("cut").filter(|name| !name.is_empty() && *name != "scene") else {
        if value.is_empty() {
            next.slots.remove(slot);
        } else {
            next.slots.insert(slot.to_owned(), value.to_owned());
        }
        return write_map(world, root, "slots", json!(next.slots));
    };
    let cut = match cuts::find(world, cut) {
        Ok(cut) => cut,
        Err(reason) => return refused(world, "material", &reason),
    };
    let Some(id) = world.get::<SceneNodeId>(root).map(cuts::key) else { return refused(world, "material", "the node is not part of the scene") };
    let name = world.get::<IlTeatrinoCut>(cut).map(|c| c.name.clone()).unwrap_or_default();
    let mut settings = world.get::<cuts::CutSettings>(cut).cloned().unwrap_or_default();
    let values = settings.nodes.entry(id).or_default();
    let key = format!("{}{slot}", cuts::MATERIAL);
    if value.is_empty() {
        values.remove(&key);
    } else {
        values.insert(key, json!(value).to_string());
    }
    settings.nodes.retain(|_, values| !values.is_empty());
    // A scene whose old form came back with undo still has the entry on the node.
    let old = next.cuts.get_mut(&name).and_then(|slots| slots.remove(slot)).is_some();
    next.cuts.retain(|_, v| !v.is_empty());
    let done = jackdaw_extension::op::with_history_span(world, "Material in cut", |world| {
        set_component(world, cut, &settings).is_finished() && (!old || write_map(world, root, "cuts", json!(next.cuts)).is_finished())
    });
    if done { OperatorResult::Finished } else { OperatorResult::Cancelled }
}
pub fn is_value(value: &str) -> bool {
    Replacement::parse(value).is_some()
}
/// Write one of the two maps. Jackdaw replaces a map field, while a write of the whole component can keep old keys.
pub fn write_map(world: &mut World, root: Entity, field: &str, data: serde_json::Value) -> OperatorResult {
    let edit = world.operator("component.set").param("entity", root).param("type_path", std::any::type_name::<MaterialSlots>().to_owned());
    match edit.param("field", field.to_owned()).param("value", data.to_string()).call() {
        Ok(done) => done,
        Err(e) => refused(world, "material", &format!("the editor did not accept the change: {e:?}")),
    }
}
