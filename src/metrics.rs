//! Optional in-process frame sampler. No file I/O during the measurement window.
use super::*;
use bevy::animation::graph::{AnimationGraph, AnimationGraphHandle};
use std::time::Instant;

#[derive(Resource, Default)]
pub struct Probe {
    start: Option<Instant>,
    last: Option<Instant>,
    animation_ms: f64,
    samples: Vec<[f64; 2]>,
    remaining: usize,
    warmup: usize,
    advance: bool,
    path: String,
}

impl Probe {
    pub(crate) fn advancing(&self) -> bool {
        self.advance && self.remaining > 0
    }
}

pub fn install(app: &mut App) {
    app.init_resource::<Probe>()
        .add_systems(PreUpdate, advance)
        .add_systems(PostUpdate, begin.before(bevy::app::AnimationSystems))
        .add_systems(PostUpdate, end.after(bevy::app::AnimationSystems).before(TransformSystems::Propagate))
        .add_systems(Last, record);
}

#[operator(
    id = "il_teatrino.performance.sample",
    allows_undo = false,
    label = "Measure frames",
    params(
        path(String, doc = "Output file path"),
        frames(i64, default = 1, doc = "Number of frames, 1 to 10000"),
        warmup(i64, default = 0, doc = "Frames to discard first, 0 to 1000"),
        advance(bool, default = false, doc = "Advance the active cut at 30 fps")
    ),
    writes_disk,
    description = "Write frame and animation-system timings to a JSON path. frames=1..10000 after warmup=0..1000 discarded frames. advance=true advances the active cut at 30 Hz."
)]
pub fn sample(In(args): In<OperatorParameters>, mut commands: Commands, mut probe: ResMut<Probe>) -> OperatorResult {
    let Some(path) = args.as_str("path").filter(|p| p.ends_with(".json")) else { return cannot(&mut commands, "sample", "path must end in .json") };
    let n = args.as_int("frames").unwrap_or(1);
    let warmup = args.as_int("warmup").unwrap_or(0);
    if !(1..=10000).contains(&n) || !(0..=1000).contains(&warmup) {
        return cannot(&mut commands, "sample", "frames must be from 1 to 10000, and warmup from 0 to 1000");
    }
    if probe.remaining > 0 {
        return cannot(&mut commands, "sample", "another sample is still running");
    }
    *probe =
        Probe { path: path.into(), remaining: (n + warmup) as usize + 1, warmup: warmup as usize, advance: param_bool(&args, "advance", false), ..default() };
    OperatorResult::Finished
}
fn advance(probe: Res<Probe>, mut state: ResMut<ActiveCutState>, cuts: Query<&IlTeatrinoCut>) {
    if probe.remaining > 0
        && probe.advance
        && let Some(c) = cuts.iter().find(|c| Some(&c.name) == state.cut_name.as_ref())
    {
        state.t = (state.t + 1. / c.duration_frames.saturating_sub(1).max(1) as f32).fract();
    }
}
fn begin(mut probe: ResMut<Probe>) {
    if probe.remaining > 0 {
        probe.start = Some(Instant::now());
    }
}
fn end(mut probe: ResMut<Probe>) {
    if let Some(t) = probe.start.take() {
        probe.animation_ms = t.elapsed().as_secs_f64() * 1000.;
    }
}
#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
fn record(
    mut probe: ResMut<Probe>,
    actors: Query<(&Shown<IlTeatrinoTrack>, Option<&BoundTrack>)>,
    state: Res<ActiveCutState>,
    details: Query<(&Name, &detail::Detail)>,
    suspended: Query<(), With<stage::suspend::Suspended>>,
    rigs: Query<(), With<humanoid::RigBindings>>,
    clips: Res<Assets<AnimationClip>>,
    sheens: Option<Res<Assets<sheen::SheenMaterial>>>,
    graphs: Res<Assets<AnimationGraph>>,
    meshes: Res<Assets<Mesh>>,
    images: Res<Assets<Image>>,
    materials: Res<Assets<StandardMaterial>>,
    players: Query<&AnimationPlayer>,
    primitives: Query<(Entity, &Mesh3d), With<bevy::mesh::skinning::SkinnedMesh>>,
    view: stage::suspend::InView,
) {
    if probe.remaining == 0 {
        return;
    }
    if let Some(t) = probe.last.replace(Instant::now()) {
        let ms = probe.animation_ms;
        probe.samples.push([t.elapsed().as_secs_f64() * 1000., ms]);
    }
    probe.remaining -= 1;
    if probe.remaining > 0 {
        return;
    }
    let mut triangles = 0;
    let mut visible = 0;
    let seen = view.meshes();
    for (entity, mesh) in &primitives {
        if seen.contains(&entity) {
            visible += 1;
            if let Some(m) = meshes.get(mesh) {
                triangles += m.indices().map_or_else(|| m.count_vertices(), |i| i.len()) / 3;
            }
        }
    }
    let bound = actors.iter().filter(|(a, b)| Some(&a.cut) == state.cut_name.as_ref() && b.is_some_and(|b| !b.players.is_empty())).count();
    let lod: Vec<_> = details
        .iter()
        .map(|(name, d)| json!({"name":name.as_str(),"level":d.current,"desired":d.wanted,"ready":d.ready,"pixels":d.pixels,"error":d.error}))
        .collect();
    let warmup = probe.warmup;
    let samples = probe.samples.split_off(warmup);
    let data = json!({"lod":lod,"warmup_frames":warmup,"frame_ms":summary(samples.iter().map(|s| s[0])),"animation_ms":summary(samples.iter().map(|s| s[1])),"version":env!("CARGO_PKG_VERSION"),"frames_ms_animation_ms":samples,"cut":state.cut_name,"t":state.t,
        "bound":bound,"suspended":suspended.iter().count(),"rigs":rigs.iter().count(),"clips":clips.len(),"sheen_materials":sheens.map_or(0, |s| s.len()),
        "players":players.iter().count(),"graphs":graphs.len(),"meshes":meshes.len(),"materials":materials.len(),
        "images":images.len(),"visible_skinned_primitives":visible,"visible_triangles":triangles});
    let tmp = format!("{}.part", probe.path);
    if let Err(e) = std::fs::write(&tmp, data.to_string()).and_then(|_| std::fs::rename(tmp, &probe.path)) {
        error!("sample: {e}");
    }
}

/// The size of a texture on the graphics card, with all its levels.
fn texture_bytes(image: &Image) -> u64 {
    let d = &image.texture_descriptor;
    let (w, h) = d.format.block_dimensions();
    let block = u64::from(d.format.block_copy_size(None).unwrap_or(4));
    let level = |i: u32| u64::from((d.size.width >> i).max(1).div_ceil(w)) * u64::from((d.size.height >> i).max(1).div_ceil(h));
    (0..d.mip_level_count).map(level).sum::<u64>() * block * u64::from(d.size.depth_or_array_layers)
}
fn mesh_bytes(mesh: &Mesh) -> u64 {
    let indices = mesh.indices().map_or(0, |i| i.len() * if matches!(i, bevy::mesh::Indices::U16(_)) { 2 } else { 4 });
    let morphs = mesh.try_morph_targets().map_or(0, |m| std::mem::size_of_val(m.as_slice()));
    (mesh.get_vertex_buffer_size() + indices + morphs) as u64
}
#[operator(
    id = "il_teatrino.performance.memory",
    allows_undo = false,
    label = "Measure memory",
    params(path(String, doc = "Output file path, ending in .json")),
    writes_disk,
    description = "Write what the meshes, textures and clips of each actor take, in bytes, and how much of that it shares with others. Actors of cuts that are not shown keep their meshes and textures, but no clips."
)]
pub fn memory(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    use bevy::{asset::UntypedAssetId, platform::collections::HashMap};
    let mut actors = world.query_filtered::<(Entity, Option<&Name>), With<humanoid::IlTeatrinoCharacter>>();
    let actors: Vec<_> = actors.iter(world).map(|(e, n)| (e, n.map_or_else(String::new, |n| n.to_string()))).collect();
    let mut nodes = world.query::<&Children>();
    // The kind of each asset, and its size.
    type Used = HashMap<UntypedAssetId, (&'static str, u64)>;
    let mut used: Vec<(String, Used)> = vec![];
    for (root, name) in actors {
        let mut found = HashMap::default();
        let below: Vec<Entity> = nodes.query(world).iter_descendants(root).collect();
        for e in std::iter::once(root).chain(below) {
            if let Some(id) = world.get::<Mesh3d>(e).map(|m| m.0.id())
                && let Some(mesh) = world.resource::<Assets<Mesh>>().get(id)
            {
                found.insert(id.untyped(), ("meshes", mesh_bytes(mesh)));
            }
            let sheen = world
                .get::<MeshMaterial3d<sheen::SheenMaterial>>(e)
                .and_then(|m| world.get_resource::<Assets<sheen::SheenMaterial>>()?.get(&m.0))
                .map(|m| &m.base);
            let plain = world.get::<MeshMaterial3d<StandardMaterial>>(e).and_then(|m| world.resource::<Assets<StandardMaterial>>().get(&m.0));
            for m in plain.into_iter().chain(sheen) {
                let all = [&m.base_color_texture, &m.normal_map_texture, &m.metallic_roughness_texture, &m.occlusion_texture, &m.emissive_texture];
                for id in all.into_iter().flatten().map(|h| h.id()) {
                    if let Some(image) = world.resource::<Assets<Image>>().get(id) {
                        found.insert(id.untyped(), ("textures", texture_bytes(image)));
                    }
                }
            }
            if let Some(graph) = world
                .get::<AnimationGraphHandle>(e)
                .map(|g| &g.0)
                .or_else(|| world.get::<BoundTrack>(e)?.graph.as_ref())
                .and_then(|g| world.resource::<Assets<AnimationGraph>>().get(g))
            {
                for node in graph.graph.node_weights() {
                    if let bevy::animation::graph::AnimationNodeType::Clip(clip) = &node.node_type
                        && let Some(clip) = world.resource::<Assets<AnimationClip>>().get(clip).map(|c| (clip.id(), c))
                    {
                        // A curve does not say how large it is, so this counts them.
                        found.insert(clip.0.untyped(), ("clip_curves", clip.1.curves().values().map(Vec::len).sum::<usize>() as u64));
                    }
                }
            }
        }
        used.push((name, found));
    }
    let mut users: HashMap<UntypedAssetId, u32> = HashMap::default();
    used.iter().flat_map(|(_, f)| f.keys()).for_each(|id| *users.entry(*id).or_default() += 1);
    let actors: Vec<_> = used
        .iter()
        .map(|(name, found)| {
            let sum = |kind: &str, shared: bool| {
                found.iter().filter(|(id, (k, _))| *k == kind && (!shared || users[*id] > 1)).map(|(_, (_, size))| size).sum::<u64>()
            };
            json!({"name": name, "mesh_bytes": sum("meshes", false), "texture_bytes": sum("textures", false), "clip_curves": sum("clip_curves", false),
                "shared_mesh_bytes": sum("meshes", true), "shared_texture_bytes": sum("textures", true)})
        })
        .collect();
    write_json(world, &params, "memory", &json!({"cut": world.resource::<ActiveCutState>().cut_name, "actors": actors}))
}

/// Nearest-rank percentiles, so every reported value is a frame that really happened.
fn summary(values: impl Iterator<Item = f64>) -> serde_json::Value {
    let mut sorted: Vec<f64> = values.collect();
    sorted.sort_by(f64::total_cmp);
    let rank = |p: f64| sorted[((p * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len()) - 1];
    json!({"count":sorted.len(),"mean":sorted.iter().sum::<f64>() / sorted.len() as f64,"p50":rank(0.5),"p95":rank(0.95),"p99":rank(0.99),"max":rank(1.)})
}

#[test]
fn sizes_count_every_level_and_morph() {
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let size = Extent3d { width: 8, height: 4, depth_or_array_layers: 1 };
    let mut image = Image::new_fill(size, TextureDimension::D2, &[0; 4], TextureFormat::Rgba8Unorm, default());
    assert_eq!(texture_bytes(&image), 8 * 4 * 4);
    image.texture_descriptor.mip_level_count = 4;
    assert_eq!(texture_bytes(&image), (32 + 8 + 2 + 1) * 4);
    image.texture_descriptor.format = TextureFormat::Bc7RgbaUnorm;
    // Blocks of 4 by 4 pixels, also where a level is smaller.
    assert_eq!(texture_bytes(&image), (2 + 1 + 1 + 1) * 16);
    let cube = Mesh::from(Cuboid::default());
    assert_eq!(mesh_bytes(&cube), 24 * 32 + 36 * 4);
}
#[test]
fn percentiles_use_nearest_rank() {
    let all = summary((1..=100).rev().map(f64::from));
    assert_eq!((&all["p50"], &all["p95"], &all["p99"], &all["max"], &all["mean"]), (&json!(50.), &json!(95.), &json!(99.), &json!(100.), &json!(50.5)));
    assert_eq!(summary([7.].into_iter())["p99"], 7.);
}
