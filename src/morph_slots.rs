//! Give a mesh its own morph weights in the frame in which it comes into view.
//!
//! Bevy 0.20.1 keeps the place of each mesh's weights in a table, and `prepare_morph_descriptors` fills that table before
//! `collect_meshes_for_gpu_building` registers new meshes. So a mesh that comes into view has no row yet, and is drawn with a number
//! outside of the table until something else about it changes. Faces stayed still that way, or showed the expression of another actor.
use bevy::{
    pbr::{MeshInputUniform, MeshUniform, MorphIndices, MorphUniforms, RenderMeshInstances, collect_meshes_for_gpu_building, prepare_morph_descriptors},
    prelude::*,
    render::{
        Render, RenderApp, RenderSystems,
        batching::gpu_preprocessing::BatchedInstanceBuffers,
        mesh::{RenderMesh, allocator::MeshAllocator},
        render_asset::RenderAssets,
    },
};

type Buffers = BatchedInstanceBuffers<MeshUniform, MeshInputUniform>;

pub fn install(app: &mut App) {
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        // The CPU path has no such table.
        render.add_systems(
            Render,
            (fill, correct).chain().in_set(RenderSystems::PrepareMeshes).after(collect_meshes_for_gpu_building).run_if(resource_exists::<Buffers>),
        );
    }
}

/// The same step again, now that every mesh in view is registered. A function of its own, because Bevy orders its systems by their names.
fn fill(
    indices: ResMut<MorphIndices>,
    uniforms: ResMut<MorphUniforms>,
    instances: Res<RenderMeshInstances>,
    meshes: Res<RenderAssets<RenderMesh>>,
    allocator: Res<MeshAllocator>,
) {
    prepare_morph_descriptors(indices, uniforms, instances, meshes, allocator);
}

fn correct(indices: Res<MorphIndices>, instances: Res<RenderMeshInstances>, buffers: Res<Buffers>) {
    let (MorphIndices::Storage { gpu_descriptor_indices, .. }, RenderMeshInstances::GpuBuilding(instances)) = (&*indices, &*instances) else { return };
    for (entity, row) in gpu_descriptor_indices {
        let Some(at) = instances.get(entity).map(|i| i.gpu_specific.current_uniform_index()) else { continue };
        if let Some(mut mesh) = buffers.current_input_buffer.get(at).filter(|mesh| mesh.morph_descriptor_index != row.0) {
            mesh.morph_descriptor_index = row.0;
            buffers.current_input_buffer.set(at, mesh);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::{
        pbr::{MorphDescriptorIndex, RenderMeshInstanceGpu, RenderMeshInstancesGpu},
        render::sync_world::{MainEntity, MainEntityHashMap},
    };

    #[test]
    fn a_mesh_that_comes_into_view_gets_its_own_weights() {
        let mut world = World::new();
        let (mut rows, mut instances, mut buffers) = (MainEntityHashMap::default(), RenderMeshInstancesGpu::default(), Buffers::default());
        // Bevy gives a mesh without a row `u32::MAX`. The others are right already, in the wrong row, and without morph targets.
        let meshes = [(u32::MAX, Some(2)), (0, Some(0)), (0, Some(1)), (u32::MAX, None)].map(|(before, row)| {
            let entity = MainEntity::from(world.spawn_empty().id());
            let at = buffers.current_input_buffer.add(MeshInputUniform { morph_descriptor_index: before, tag: 7, ..default() });
            let instance = RenderMeshInstanceGpu { shared: default(), gpu_specific: default(), render_layers: None };
            instance.gpu_specific.set_current_uniform_index(at);
            instances.insert(entity, instance);
            if let Some(row) = row {
                rows.insert(entity, MorphDescriptorIndex(row));
            }
            (at, row)
        });
        world.insert_resource(MorphIndices::Storage { morph_weights_info: default(), gpu_descriptor_indices: rows, gpu_descriptor_free_list: vec![] });
        world.insert_resource(RenderMeshInstances::GpuBuilding(instances));
        world.insert_resource(buffers);
        world.run_system_cached(correct).unwrap();
        for (at, row) in meshes {
            let mesh = world.resource::<Buffers>().current_input_buffer.get(at).unwrap();
            assert_eq!((mesh.morph_descriptor_index, mesh.tag), (row.unwrap_or(u32::MAX), 7));
        }
    }
}
