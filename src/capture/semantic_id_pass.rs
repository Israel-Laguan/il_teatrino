//! Data cameras share the still's transform, projection and lifetime. Their proxy
//! meshes reference live joints and never replace scene materials or shadow casters.
use super::*;
use bevy::{
    camera::visibility::{NoFrustumCulling, RenderLayers, VisibilitySystems},
    core_pipeline::tonemapping::{DebandDither, Tonemapping},
    light::NotShadowCaster,
    mesh::{morph::MeshMorphWeights, skinning::SkinnedMesh},
};
use jackdaw_extension::{EditorEntity, scene::SceneNodeId};
use sha2::{Digest, Sha256};
use stage::core_eval::CorePlacementBinding;

/// Preserve the existing placement palette across exports. Reserve black for background.
fn mask_rgb(id: &str) -> [u8; 3] {
    let hash = Sha256::digest(id.as_bytes());
    [hash[0], hash[1], hash[2]].map(|byte| byte | 0x40)
}

#[derive(Component)]
pub struct AuxiliaryPasses {
    pub(super) targets: [Handle<Image>; 2],
    layers: [RenderLayers; 2],
    sources: BTreeMap<Entity, (AssetId<Mesh>, String)>,
    proxies: Vec<Entity>,
}

#[cfg(test)]
impl AuxiliaryPasses {
    pub(super) fn for_targets(targets: [Handle<Image>; 2]) -> Self {
        Self { targets, layers: default(), sources: default(), proxies: vec![] }
    }
}

#[derive(Component)]
pub(super) struct Proxy(pub(super) Entity);
#[derive(Component)]
pub(crate) struct DataCamera;

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, prepare.after(material_slots::apply).after(canonical::rebind_pending_garments).before(readback)).add_systems(
        PostUpdate,
        sync.after(TransformSystems::Propagate).after(VisibilitySystems::VisibilityPropagate).before(VisibilitySystems::CheckVisibility),
    );
}

pub(super) fn spawn(commands: &mut Commands, still: Entity, images: &mut Assets<Image>, size: UVec2, projection: Projection, used: &Query<&RenderLayers>) {
    let first = used.iter().flat_map(RenderLayers::iter).max().unwrap_or(0) + 1;
    let layers = [first, first + 1].map(|i| RenderLayers::none().with(i));
    let targets = [TextureFormat::Rgba32Float, TextureFormat::Rgba8UnormSrgb].map(|format| images.add(Image::new_target_texture(size.x, size.y, format, None)));
    commands.entity(still).insert(DebandDither::Disabled);
    for (index, target) in targets.iter().enumerate() {
        let mut camera = commands.spawn((
            DataCamera,
            EditorEntity,
            ChildOf(still),
            Camera3d::default(),
            Transform::IDENTITY,
            Camera { order: -7 + index as isize, clear_color: ClearColorConfig::Custom(Color::BLACK), ..default() },
            RenderTarget::from(target.clone()),
            projection.clone(),
            Msaa::Off,
            bevy::render::view::NoIndirectDrawing,
            Tonemapping::None,
            DebandDither::Disabled,
            layers[index].clone(),
        ));
        if index == 0 {
            camera.insert((bevy::camera::Hdr, depth_pass::fog()));
        }
    }
    commands.entity(still).insert(AuxiliaryPasses { targets, layers, sources: default(), proxies: vec![] });
}

#[expect(clippy::type_complexity, clippy::too_many_arguments, reason = "Bevy system parameters")]
fn prepare(
    mut commands: Commands,
    mut pending: Query<(Entity, &mut Still, &mut AuxiliaryPasses)>,
    meshes: Query<(Entity, &Mesh3d, Option<&SkinnedMesh>, Option<&MeshMorphWeights>), Without<Proxy>>,
    ids: Query<(Option<&CorePlacementBinding>, Option<&SceneNodeId>)>,
    scope: CaptureScope,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut preview: ResMut<stage::preview::PreviewLayer>,
    pipelines: Res<PipelineStatus>,
) {
    let Ok((owner, mut still, mut passes)) = pending.single_mut() else { return };
    // A garment can wait several frames for its base skin. Never cache the
    // temporary joints that rebind_pending_garments will despawn.
    if still.dispatched || scope.waiting_for_garments(&still.cut) {
        return;
    }
    let mut sources = BTreeMap::new();
    let mut colors = BTreeMap::new();
    for (entity, mesh, ..) in &meshes {
        if !scope.includes(entity, &still.cut) {
            continue;
        }
        let mut id = None;
        let mut root = entity;
        for e in std::iter::once(entity).chain(scope.parents.iter_ancestors(entity)) {
            root = e;
            let Ok((binding, node)) = ids.get(e) else { continue };
            if let Some(binding) = binding.filter(|b| !b.placement_id.is_empty()) {
                id = Some(binding.placement_id.clone());
                break;
            }
            if id.is_none()
                && let Some(node) = node
            {
                id = Some(format!("node:{}", node.0));
            }
        }
        let id = id.unwrap_or_else(|| format!("entity:{}", root.to_bits()));
        let rgb = mask_rgb(&id);
        if let Some(other) = colors.insert(rgb, id.clone())
            && other != id
        {
            error!("Semantic colour collision between {other} and {id}");
            commands.entity(owner).despawn();
            return;
        }
        sources.insert(entity, (mesh.0.id(), id));
    }
    if sources == passes.sources && still.settings.get("semantic_ids").is_some() {
        return;
    }
    for old in passes.proxies.drain(..) {
        commands.entity(old).try_despawn();
    }
    let mut palette = BTreeMap::new();
    let flat = |color| StandardMaterial { base_color: color, unlit: true, fog_enabled: true, ..default() };
    let white = materials.add(flat(Color::WHITE));
    let mut legend = BTreeMap::new();
    for ([r, g, b], id) in colors {
        palette.insert(id.clone(), materials.add(flat(Color::srgb_u8(r, g, b))));
        legend.insert(id, [r, g, b]);
    }
    for (&entity, (_, id)) in &sources {
        let (_, mesh, skin, morph) = meshes.get(entity).unwrap();
        for (i, material) in [&white, &palette[id]].into_iter().enumerate() {
            let mut proxy = commands.spawn((
                EditorEntity,
                ChildOf(owner),
                Proxy(entity),
                mesh.clone(),
                MeshMaterial3d(material.clone()),
                passes.layers[i].clone(),
                NotShadowCaster,
            ));
            if let Some(skin) = skin {
                // The bounds of the mesh are those of its bind pose, which may lie outside the view.
                proxy.insert((skin.clone(), NoFrustumCulling));
            }
            if let Some(morph) = morph {
                proxy.insert(morph.clone());
            }
            passes.proxies.push(proxy.id());
        }
    }
    passes.sources = sources;
    still.settings["semantic_ids"] = json!(legend);
    still.settings["depth_far_m"] = json!(depth_pass::DEPTH_FAR_M);
    // A model may finish loading or change LOD while waiting for pipelines.
    still.required_epoch = preview.bump_epoch();
    pipelines.submit_epoch(still.required_epoch);
}

fn sync(
    sources: Query<(&GlobalTransform, &InheritedVisibility, Option<&MeshMorphWeights>), Without<Proxy>>,
    mut proxies: Query<(&Proxy, &mut GlobalTransform, &mut InheritedVisibility, Option<&mut MeshMorphWeights>)>,
) {
    for (proxy, mut global, mut visible, morph) in &mut proxies {
        let Ok((tf, visibility, weights)) = sources.get(proxy.0) else {
            *visible = InheritedVisibility::HIDDEN;
            continue;
        };
        *global = *tf;
        *visible = *visibility;
        if let (Some(mut dest), Some(src)) = (morph, weights) {
            *dest = src.clone();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::skinning::SkinnedMeshInverseBindposes;

    #[test]
    fn garment_proxies_wait_for_rebind_and_use_the_base_joints() {
        let mut app = App::new();
        install(&mut app);
        app.init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<SkinnedMeshInverseBindposes>>()
            .init_resource::<stage::preview::PreviewLayer>()
            .init_resource::<PipelineStatus>()
            .add_systems(Update, canonical::rebind_pending_garments);
        let world = app.world_mut();
        let ibms = world.resource_mut::<Assets<SkinnedMeshInverseBindposes>>().add(SkinnedMeshInverseBindposes::from(vec![Mat4::IDENTITY]));
        let base = world.spawn_empty().id();
        let garment = world
            .spawn((
                ChildOf(base),
                canonical::GarmentSlotRoot { base, slot: "top".into(), path: "shirt.glb".into(), hide_body_regions: vec![] },
                canonical::PendingGarmentRebind { base },
            ))
            .id();
        let old = world.spawn((Name::new("spine"), ChildOf(garment))).id();
        world.spawn((Mesh3d::default(), ChildOf(garment), SkinnedMesh { inverse_bindposes: ibms.clone(), joints: vec![old] }));
        let owner = world
            .spawn((
                Still::new("shot".into(), 0., 1, 1, "unused.png".into(), json!({})),
                AuxiliaryPasses { targets: default(), layers: [RenderLayers::layer(1), RenderLayers::layer(2)], sources: default(), proxies: vec![] },
            ))
            .id();
        app.update();
        let world = app.world_mut();
        assert!(world.get::<AuxiliaryPasses>(owner).unwrap().proxies.is_empty());
        let spine = world.spawn((Name::new("spine"), ChildOf(base))).id();
        world.spawn((ChildOf(base), SkinnedMesh { inverse_bindposes: ibms, joints: vec![spine] }));
        app.update();
        let world = app.world();
        assert!(world.get_entity(old).is_err());
        let proxies = &world.get::<AuxiliaryPasses>(owner).unwrap().proxies;
        assert_eq!(proxies.len(), 2);
        for &proxy in proxies {
            assert_eq!(world.get::<SkinnedMesh>(proxy).unwrap().joints, [spine]);
            assert!(world.get::<NoFrustumCulling>(proxy).is_some());
        }
    }
}
