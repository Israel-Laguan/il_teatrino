//! Data cameras share the still's transform, projection and lifetime. Their proxy
//! meshes reference live joints and never replace scene materials or shadow casters.
use super::*;
use bevy::{
    camera::visibility::{RenderLayers, VisibilitySystems},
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

#[derive(Component)]
struct Proxy(Entity);
#[derive(Component)]
pub(crate) struct DataCamera;

pub(super) fn install(app: &mut App) {
    app.add_systems(Update, prepare.after(material_slots::apply).before(readback)).add_systems(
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
    meshes: Query<(Entity, &Mesh3d, Option<&RenderLayers>, Option<&SkinnedMesh>, Option<&MeshMorphWeights>), Without<Proxy>>,
    ids: Query<(Option<&CorePlacementBinding>, Option<&SceneNodeId>)>,
    parents: Query<&ChildOf>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut preview: ResMut<stage::preview::PreviewLayer>,
    pipelines: Res<PipelineStatus>,
) {
    let Ok((owner, mut still, mut passes)) = pending.single_mut() else { return };
    if still.dispatched {
        return;
    }
    let mut sources = BTreeMap::new();
    let mut colors = BTreeMap::new();
    for (entity, mesh, layers, ..) in &meshes {
        if layers.is_some_and(|l| !l.intersects(&RenderLayers::default())) {
            continue;
        }
        let mut id = None;
        let mut root = entity;
        for e in std::iter::once(entity).chain(parents.iter_ancestors(entity)) {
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
        let (_, mesh, _, skin, morph) = meshes.get(entity).unwrap();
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
                proxy.insert(skin.clone());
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
