//! Optional in-process frame sampler. No file I/O during the measurement window.
use super::*;
use bevy::animation::graph::AnimationGraph;
use std::time::Instant;

#[derive(Resource, Default)]
struct Probe {
    start: Option<Instant>,
    last: Option<Instant>,
    animation_ms: f64,
    samples: Vec<[f64; 2]>,
    remaining: usize,
    advance: bool,
    path: String,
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
    label = "Measure frames",
    params(
        path(String, doc = "Output file path"),
        frames(i64, default = 1, doc = "Number of frames, 1 to 10000"),
        advance(bool, default = false, doc = "Advance the active cut at 30 fps")
    ),
    writes_disk,
    description = "Write frame and animation-system timings to a JSON path. frames=1..10000, advance=true advances the active cut at 30 Hz."
)]
pub fn sample(In(args): In<OperatorParameters>, mut probe: ResMut<Probe>) -> OperatorResult {
    let Some(path) = args.as_str("path").filter(|p| p.ends_with(".json")) else { return OperatorResult::Cancelled };
    let n = args.as_int("frames").unwrap_or(1);
    if !(1..=10000).contains(&n) || probe.remaining > 0 {
        return OperatorResult::Cancelled;
    }
    *probe = Probe { path: path.into(), remaining: n as usize + 1, advance: param_bool(&args, "advance", false), ..default() };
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
    actors: Query<(&IlTeatrinoTrack, Option<&BoundTrack>)>,
    state: Res<ActiveCutState>,
    details: Query<(&Name, &detail::Detail)>,
    graphs: Res<Assets<AnimationGraph>>,
    meshes: Res<Assets<Mesh>>,
    images: Res<Assets<Image>>,
    materials: Res<Assets<StandardMaterial>>,
    players: Query<&AnimationPlayer>,
    primitives: Query<(&Mesh3d, &bevy::mesh::skinning::SkinnedMesh, &ViewVisibility)>,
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
    for (mesh, _, v) in &primitives {
        if v.get() {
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
    let data = json!({"lod":lod,"version":env!("CARGO_PKG_VERSION"),"frames_ms_animation_ms":probe.samples,"cut":state.cut_name,"t":state.t,
        "bound":bound,"players":players.iter().count(),"graphs":graphs.len(),"meshes":meshes.len(),"materials":materials.len(),
        "images":images.len(),"visible_skinned_primitives":visible,"visible_triangles":triangles});
    let tmp = format!("{}.part", probe.path);
    if let Err(e) = std::fs::write(&tmp, data.to_string()).and_then(|_| std::fs::rename(tmp, &probe.path)) {
        error!("sample: {e}");
    }
}
