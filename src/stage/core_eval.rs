//! Integration between editor preview and `il_teatrino_core::state_at`.
//!
//! Keeps one authored cast plus sparse per-cut overrides inside [`CoreSceneSource`],
//! evaluates the active `(cut, frame)` without mutating the source state, and
//! applies keyed lights and seeded pose variations deterministically.

use super::*;
use il_teatrino_core::{AppState, CutDef, LightDef, Placement, PoseVariation};
use std::collections::BTreeMap;

/// Authoritative Ragatta/core scene document loaded for sparse per-cut preview.
#[derive(Resource, Default, Clone)]
pub struct CoreSceneSource {
    pub state: Option<AppState>,
}

/// Evaluated frame produced by `il_teatrino_core::state_at` for the active `(cut, t)`.
#[derive(Resource, Default, Clone)]
pub struct CoreFrameState {
    pub cut_id: Option<String>,
    pub frame: u32,
    pub state: Option<AppState>,
    /// The same cut at its first and last frame. It stays while the cut plays.
    pub ends: Option<[AppState; 2]>,
    pub error: Option<String>,
}

impl CoreSceneSource {
    /// All that the manifest says about a cut, as a short text that changes with it.
    pub fn print(&self, cut: &str) -> Option<String> {
        let mut scene = self.state.as_ref()?.active_scene()?.clone();
        scene.cuts.retain(|c| c.id == cut || c.name == cut);
        (!scene.cuts.is_empty()).then(|| cuts::state::short(&serde_json::to_string(&scene).unwrap_or_default()))
    }
}

/// Binds an editor entity to a placement id inside [`CoreSceneSource`].
#[derive(Component, Reflect, Default, Clone)]
#[reflect(Component, Default)]
pub struct CorePlacementBinding {
    pub placement_id: String,
}

/// Binds an editor light entity to a light id inside [`CoreSceneSource`].
#[derive(Component, Reflect, Default, Clone)]
#[reflect(Component, Default)]
pub struct CoreLightBinding {
    pub light_id: String,
}

/// Authored per-cut light keyframe for `.bsn` scenes (independent of `CoreSceneSource`).
#[derive(Component, Reflect, Clone, Debug)]
#[reflect(Component, Default)]
pub struct IlTeatrinoLightKey {
    pub cut: String,
    pub light_id: String,
    pub start_intensity: f32,
    pub end_intensity: f32,
    pub start_color: String,
    pub end_color: String,
}

impl Default for IlTeatrinoLightKey {
    fn default() -> Self {
        Self {
            cut: String::new(),
            light_id: String::new(),
            start_intensity: 1000.0,
            end_intensity: 1000.0,
            start_color: "#ffffff".into(),
            end_color: "#ffffff".into(),
        }
    }
}

/// Deterministic seeded pose variation attached to a character root.
#[derive(Component, Reflect, Default, Clone, Debug, PartialEq)]
#[reflect(Component, Default)]
#[component(on_insert = crate::cuts::show::<Self>, on_remove = crate::cuts::hide::<Self>)]
pub struct IlTeatrinoPoseVariation {
    pub seed: u64,
    pub max_deg: f32,
    /// Comma-separated canonical joint names.
    pub joints: String,
    pub placement_id: String,
    /// Optional group-level variation seed applied additively before the placement variation.
    pub group_seed: u64,
    pub group_max_deg: f32,
}

impl IlTeatrinoPoseVariation {
    pub fn offsets(&self, fallback_id: &str) -> BTreeMap<String, [f32; 3]> {
        let id = if self.placement_id.is_empty() { fallback_id } else { self.placement_id.as_str() };
        let joints: Vec<String> = self.joints.split(',').map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned).collect();
        if joints.is_empty() {
            return BTreeMap::new();
        }
        let mut out = BTreeMap::new();
        if self.group_max_deg > 0.0 && self.group_max_deg.is_finite() {
            let group_var =
                PoseVariation { seed: self.group_seed, max_deg: self.group_max_deg.min(il_teatrino_core::pose::MAX_VARIATION_DEG), joints: joints.clone() };
            for (k, v) in group_var.offsets("group", id) {
                out.insert(k, v);
            }
        }
        if self.max_deg > 0.0 && self.max_deg.is_finite() {
            let own_var = PoseVariation { seed: self.seed, max_deg: self.max_deg.min(il_teatrino_core::pose::MAX_VARIATION_DEG), joints };
            for (k, v) in own_var.offsets("placement", id) {
                let entry = out.entry(k).or_insert([0.0; 3]);
                for i in 0..3 {
                    entry[i] += v[i];
                }
            }
        }
        out
    }
}

/// Evaluate the active cut through `il_teatrino_core::state_at` whenever [`CoreSceneSource`] is populated.
pub fn evaluate_active_cut(source: Res<CoreSceneSource>, active: Res<ActiveCutState>, mut out: ResMut<CoreFrameState>) {
    let Some(app_state) = source.state.as_ref() else {
        if out.state.is_some() || out.cut_id.is_some() {
            *out = CoreFrameState::default();
        }
        return;
    };
    let Some(cut_name) = active.cut_name.as_deref() else {
        out.cut_id = None;
        out.state = None;
        out.error = None;
        return;
    };
    let Some(cut) = app_state.active_scene().and_then(|s| s.cuts.iter().find(|c| c.id == cut_name || c.name == cut_name)) else {
        out.cut_id = Some(cut_name.to_owned());
        out.state = None;
        out.error = Some(format!("Cut `{cut_name}` not found in CoreSceneSource"));
        return;
    };
    let last = cut.duration_frames.saturating_sub(1);
    let frame = (active.t.clamp(0.0, 1.0) * last as f32).round() as u32;
    if !source.is_changed() && out.cut_id.as_deref() == Some(cut.id.as_str()) && out.frame == frame && out.state.is_some() {
        return;
    }
    if source.is_changed() || out.ends.is_none() || out.cut_id.as_deref() != Some(cut.id.as_str()) {
        out.ends = cut_ends(app_state, &cut.id);
    }
    match crate::ragatta::evaluate_cut(app_state, &cut.id, frame) {
        Ok(evaluated) => {
            out.cut_id = Some(cut.id.clone());
            out.frame = frame;
            out.state = Some(evaluated);
            out.error = None;
        }
        Err(err) => {
            out.cut_id = Some(cut.id.clone());
            out.frame = frame;
            out.state = None;
            out.error = Some(err.to_string());
        }
    }
}

/// Apply evaluated core placements into [`super::preview::PreviewPose`] without modifying authored transforms.
#[derive(Component)]
pub struct CorePreview;

pub fn sync_core_placements(
    mut commands: Commands,
    core_frame: Res<CoreFrameState>,
    active: Res<ActiveCutState>,
    on_stage: Option<Res<cuts::OnStage>>,
    bindings: Query<(Entity, &CorePlacementBinding, Option<&jackdaw_extension::scene::SceneNodeId>, Has<CorePreview>)>,
) {
    let scene = core_frame.state.as_ref().and_then(AppState::active_scene);
    let (Some(cut_name), Some(scene)) = (active.cut_name.as_deref(), scene) else {
        for (entity, _, _, owned) in &bindings {
            if owned {
                commands.entity(entity).remove::<(super::preview::PreviewPose, CorePreview)>();
            }
        }
        return;
    };
    let placements: BTreeMap<&str, &Placement> = scene.placements.iter().map(|(k, v)| (k.as_str(), v)).collect();
    for (entity, binding, node_id, owned) in &bindings {
        let Some(p) = placements.get(binding.placement_id.as_str()) else {
            if owned {
                commands.entity(entity).remove::<(super::preview::PreviewPose, CorePreview)>();
            }
            continue;
        };
        let tf = scene.world_transform(&p.id).unwrap_or_else(|| p.transform.clone());
        let rot = Quat::from_euler(EulerRot::XYZ, tf.rot[0], tf.rot[1], tf.rot[2]).normalize();
        // What the cut in the document sets wins, field by field.
        let mut place = Vec3::from_array(tf.pos);
        let on_the_way = |v: &&cuts::Values| ["track.start", "track.via", "track.end"].iter().any(|k| v.contains_key(*k));
        if let Some(set) = on_stage.as_ref().and_then(|s| s.values(node_id)).filter(on_the_way) {
            // The manifest at this frame can have any course. An end that the cut leaves out is that of the manifest.
            let (mut start, mut end) = (place, place);
            if let Some(both) = &core_frame.ends {
                let at = |state: &AppState| Some(Vec3::from_array(state.active_scene()?.world_transform(&p.id)?.pos));
                (start, end) = (at(&both[0]).unwrap_or(place), at(&both[1]).unwrap_or(place));
            }
            place = cuts::over(&IlTeatrinoTrack { start, end, ..default() }, Some(set)).sample(active.t);
        }
        commands.entity(entity).insert((
            CorePreview,
            super::preview::PreviewPose {
                node_id: node_id.copied(),
                cut: cut_name.to_owned(),
                t: active.t,
                translation: Some(place),
                rotation: Some(rot),
                scale: Some(Vec3::from_array(tf.scale)),
                visible: Some(if p.visible { Visibility::Inherited } else { Visibility::Hidden }),
            },
        ));
    }
}

/// Evaluate keyed lights (either from `CoreFrameState` or local [`IlTeatrinoLightKey`] components).
pub fn evaluate_light_key(key: &IlTeatrinoLightKey, t: f32) -> (f32, Option<Color>) {
    let t = t.clamp(0.0, 1.0);
    let intensity = key.start_intensity + (key.end_intensity - key.start_intensity) * t;
    let color = match (Srgba::hex(&key.start_color).ok(), Srgba::hex(&key.end_color).ok()) {
        (Some(a), Some(b)) => Some(Color::Srgba(Srgba::new(
            a.red + (b.red - a.red) * t,
            a.green + (b.green - a.green) * t,
            a.blue + (b.blue - a.blue) * t,
            a.alpha + (b.alpha - a.alpha) * t,
        ))),
        (Some(a), None) => Some(Color::Srgba(a)),
        _ => None,
    };
    (intensity, color)
}

#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub fn apply_keyed_lights(
    core_frame: Res<CoreFrameState>,
    active: Res<ActiveCutState>,
    mut core_lights: Query<(&CoreLightBinding, Option<&mut DirectionalLight>, Option<&mut PointLight>, Option<&mut SpotLight>)>,
    mut keyed_lights: Query<(&IlTeatrinoLightKey, Option<&mut DirectionalLight>, Option<&mut PointLight>, Option<&mut SpotLight>), Without<CoreLightBinding>>,
) {
    let Some(cut_name) = active.cut_name.as_deref() else { return };
    if let Some(scene) = core_frame.state.as_ref().and_then(AppState::active_scene) {
        for (binding, dir, point, spot) in &mut core_lights {
            let Some(light) = scene.lights.get(&binding.light_id) else { continue };
            write_light(light.intensity, Srgba::hex(&light.color_hex).ok().map(Color::Srgba), dir, point, spot);
        }
    }
    for (key, dir, point, spot) in &mut keyed_lights {
        if key.cut != cut_name {
            continue;
        }
        let (intensity, color) = evaluate_light_key(key, active.t);
        write_light(intensity, color, dir, point, spot);
    }
}
/// The manifest at the first and the last frame of a cut.
fn cut_ends(source: &AppState, cut: &str) -> Option<[AppState; 2]> {
    let cut = source.active_scene()?.cuts.iter().find(|c| c.id == cut || c.name == cut)?;
    let at = |frame| crate::ragatta::evaluate_cut(source, &cut.id, frame).ok();
    Some([at(0)?, at(cut.duration_frames.saturating_sub(1))?])
}
fn light_ends(ends: &[AppState; 2], light: &CoreLightBinding) -> Option<[IlTeatrinoLightKey; 2]> {
    let at = |state: &AppState| state.active_scene()?.lights.get(&light.light_id).map(steady);
    Some([at(&ends[0])?, at(&ends[1])?])
}
/// A light that stays as it is.
fn steady(light: &LightDef) -> IlTeatrinoLightKey {
    let color = || light.color_hex.clone();
    IlTeatrinoLightKey { start_intensity: light.intensity, end_intensity: light.intensity, start_color: color(), end_color: color(), ..default() }
}
/// What a light has itself while a cut changes it. Only for a light without a key or a manifest, which no cut could change before.
#[derive(Component, Clone, Copy)]
pub struct OwnLight {
    own: (f32, Color),
    written: (f32, Color),
}
fn key_of((intensity, color): (f32, Color)) -> IlTeatrinoLightKey {
    let color = Srgba::from(color).to_hex();
    IlTeatrinoLightKey { start_intensity: intensity, end_intensity: intensity, start_color: color.clone(), end_color: color, ..default() }
}
/// Whether a node is a light that has no light key of an older scene.
pub fn is_plain(world: &World, e: Entity) -> bool {
    world.get::<IlTeatrinoLightKey>(e).is_none() && lit(world.get(e), world.get(e), world.get(e)).is_some()
}
fn lit(dir: Option<&DirectionalLight>, point: Option<&PointLight>, spot: Option<&SpotLight>) -> Option<(f32, Color)> {
    let dir = dir.map(|l| (l.illuminance, l.color));
    dir.or(point.map(|l| (l.intensity, l.color))).or(spot.map(|l| (l.intensity, l.color)))
}
/// A light in a cut that sets nothing for it, on screen or not: the manifest at the first and the last frame, or what the light has.
pub fn light_in(world: &World, light: Entity, cut: &str) -> IlTeatrinoLightKey {
    let (own, binding) = (world.get::<IlTeatrinoLightKey>(light), world.get::<CoreLightBinding>(light));
    let ends = binding.and_then(|b| light_ends(&cut_ends(world.get_resource::<CoreSceneSource>()?.state.as_ref()?, cut)?, b));
    if let Some([start, end]) = ends {
        let (end_intensity, end_color) = (end.end_intensity, end.end_color);
        return IlTeatrinoLightKey { end_intensity, end_color, ..start };
    }
    let now = || world.get::<OwnLight>(light).map(|l| l.own).or_else(|| lit(world.get(light), world.get(light), world.get(light)));
    own.cloned().or_else(|| now().map(key_of)).unwrap_or_default()
}
/// Lights that the active cut sets itself.
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub fn apply_cut_lights(
    mut commands: Commands,
    on_stage: Res<cuts::OnStage>,
    active: Res<ActiveCutState>,
    core: Option<Res<CoreFrameState>>,
    mut lights: Query<
        (
            Entity,
            Option<&SceneNodeId>,
            Option<&IlTeatrinoLightKey>,
            Option<&CoreLightBinding>,
            Option<&OwnLight>,
            Option<&mut DirectionalLight>,
            Option<&mut PointLight>,
            Option<&mut SpotLight>,
        ),
        Or<(With<DirectionalLight>, With<PointLight>, With<SpotLight>)>,
    >,
) {
    let scene = core.as_ref().and_then(|c| c.state.as_ref()?.active_scene());
    for (e, id, key, binding, before, dir, point, spot) in &mut lights {
        let values = on_stage.values(id).filter(|v| v.keys().any(|k| k.starts_with("light.")));
        let Some(now) = lit(dir.as_deref(), point.as_deref(), spot.as_deref()) else { continue };
        // Someone who changes the light meanwhile changes the light itself.
        let own = before.map_or(now, |b| (if now.0 == b.written.0 { b.own.0 } else { now.0 }, if now.1 == b.written.1 { b.own.1 } else { now.1 }));
        let Some(values) = values else {
            if before.is_some() {
                write_light(own.0, Some(own.1), dir, point, spot);
                commands.entity(e).remove::<OwnLight>();
            }
            continue;
        };
        let set = |name: &str| values.contains_key(&format!("light.{name}"));
        let mut rest = key.cloned().unwrap_or_else(|| key_of(own));
        if let Some(light) = binding.and_then(|b| scene?.lights.get(&b.light_id)) {
            // The manifest at this frame can have any course. If the cut sets one end, the other is that of the manifest.
            rest = steady(light);
            let (intensity, color) = (set("start_intensity") != set("end_intensity"), set("start_color") != set("end_color"));
            if (intensity || color)
                && let Some([start, end]) = core.as_ref().and_then(|c| light_ends(c.ends.as_ref()?, binding?))
            {
                if intensity {
                    (rest.start_intensity, rest.end_intensity) = (start.start_intensity, end.end_intensity);
                }
                if color {
                    (rest.start_color, rest.end_color) = (start.start_color, end.end_color);
                }
            }
        }
        let (intensity, mut color) = evaluate_light_key(&cuts::over(&rest, Some(values)), active.t);
        if key.is_none() && binding.is_none() {
            // As text, a colour is rounded.
            color = color.filter(|_| set("start_color") || set("end_color")).or(Some(own.1));
            commands.entity(e).insert(OwnLight { own, written: (intensity, color.unwrap_or(own.1)) });
        }
        write_light(intensity, color, dir, point, spot);
    }
}

fn write_light(
    intensity: f32,
    color: Option<Color>,
    dir: Option<Mut<'_, DirectionalLight>>,
    point: Option<Mut<'_, PointLight>>,
    spot: Option<Mut<'_, SpotLight>>,
) {
    if let Some(mut d) = dir {
        d.illuminance = intensity;
        if let Some(c) = color {
            d.color = c;
        }
    }
    if let Some(mut p) = point {
        p.intensity = intensity;
        if let Some(c) = color {
            p.color = c;
        }
    }
    if let Some(mut s) = spot {
        s.intensity = intensity;
        if let Some(c) = color {
            s.color = c;
        }
    }
}

/// Convert a [`CutDef`] into an [`IlTeatrinoCut`] and [`crate::camera::IlTeatrinoLens`].
#[allow(dead_code)]
pub fn cut_components_from_core(cut: &CutDef) -> (IlTeatrinoCut, crate::camera::IlTeatrinoLens) {
    let (sc, ec) = (&cut.start.camera, &cut.end.camera);
    let il_cut = IlTeatrinoCut {
        name: cut.id.clone(),
        beat: cut.name.clone(),
        duration_frames: cut.duration_frames,
        notes: String::new(),
        start_eye: Vec3::from_array(sc.pos),
        start_target: Vec3::from_array(sc.target),
        start_fov: sc.vertical_fov_rad().to_degrees(),
        end_eye: Vec3::from_array(ec.pos),
        end_target: Vec3::from_array(ec.target),
        end_fov: ec.vertical_fov_rad().to_degrees(),
    };
    let lens = crate::camera::IlTeatrinoLens {
        start_focal_length_mm: sc.focal_length_mm,
        end_focal_length_mm: ec.focal_length_mm,
        start_sensor_height_mm: sc.sensor_height_mm,
        end_sensor_height_mm: ec.sensor_height_mm,
        start_roll_deg: sc.roll_deg,
        end_roll_deg: ec.roll_deg,
        seed: cut.deterministic_seed,
        ..default()
    };
    (il_cut, lens)
}

/// Keep the ownership marker with the camera if an editor serializes imported cuts.
#[derive(Component, Reflect, Default)]
#[reflect(Component, Default)]
pub struct ImportedCut;

/// Show each cut of the core scene once. A cut in the document with the same name wins, and after its undo the imported one is back.
pub fn sync_cuts(mut commands: Commands, source: Res<CoreSceneSource>, cuts: Query<(Entity, &IlTeatrinoCut, Has<ImportedCut>)>) {
    let Some(scene) = source.state.as_ref().and_then(AppState::active_scene) else { return };
    for cut in &scene.cuts {
        let mut same = cuts.iter().filter(|(_, c, _)| c.name == cut.id).peekable();
        if same.peek().is_none() {
            commands.spawn((jackdaw_extension::EditorEntity, ImportedCut, cut_components_from_core(cut)));
        } else if same.clone().any(|(.., imported)| !imported) {
            same.filter(|(.., imported)| *imported).for_each(|(e, ..)| commands.entity(e).despawn());
        }
    }
}

/// Load a Ragatta/core `scene.json` manifest into [`CoreSceneSource`].
#[operator(
    id = "il_teatrino.core.load_scene",
    allows_undo = false,
    label = "Load Core Scene Manifest",
    params(path(String, doc = "Scene manifest path"), cut(String, doc = "Cut name or ID")),
    description = "Load a core scene.json manifest with one cast and sparse per-cut overrides for state_at evaluation."
)]
pub fn load_core_scene(
    In(params): In<OperatorParameters>,
    mut source: ResMut<CoreSceneSource>,
    mut active: ResMut<ActiveCutState>,
    mut commands: Commands,
    cuts: Query<(Entity, &IlTeatrinoCut, Has<ImportedCut>)>,
    pending: Query<Entity, With<capture::Still>>,
) -> OperatorResult {
    let Some(path) = params.as_str("path") else { return cannot(&mut commands, "core scene", "path is missing") };
    let scene = match il_teatrino_core::load_scene_file(std::path::Path::new(path)) {
        Ok(scene) => scene,
        Err(e) => return cannot(&mut commands, "core scene", &format!("{path} cannot be loaded: {e}")),
    };
    let scene_id = scene.id.clone();
    let first_cut = match params.as_str("cut") {
        Some(name) => {
            let Some(cut) = scene.cuts.iter().find(|c| c.id == name || c.name == name) else {
                return cannot(&mut commands, "core scene", &format!("the manifest has no cut {name}"));
            };
            Some(cut.id.clone())
        }
        None => scene.cuts.first().map(|c| c.id.clone()),
    };
    // Invalidate the request entity checked by every screenshot callback, even when
    // the replacement scene has the same cut and frame. Failed loads leave it intact.
    for still in &pending {
        commands.entity(still).try_despawn();
    }
    // Expose core cameras to the same selector, scrubber and capture path as document cuts.
    for (entity, _, imported) in &cuts {
        if imported {
            commands.entity(entity).despawn();
        }
    }
    for cut in &scene.cuts {
        if !cuts.iter().any(|(_, c, imported)| !imported && c.name == cut.id) {
            commands.spawn((jackdaw_extension::EditorEntity, ImportedCut, cut_components_from_core(cut)));
        }
    }
    let mut state = AppState { active_scene_id: Some(scene_id.clone()), ..Default::default() };
    state.scenes.insert(scene_id, scene);
    source.state = Some(state);
    active.cut_name = first_cut;
    active.t = 0.0;
    OperatorResult::Finished
}

#[operator(
    id = "il_teatrino.cut.set_light_key",
    allows_undo = false,
    label = "Set Light Key",
    params(
        entity(String, doc = "Unique light name. Omit to use the single selected light."),
        cut(String, doc = "Cut name or ID"),
        light_id(String, doc = "Scene light ID"),
        start_intensity(f64, doc = "Start intensity"),
        end_intensity(f64, doc = "End intensity"),
        start_color(String, doc = "Starting light colour in hex"),
        end_color(String, doc = "Ending light colour in hex")
    ),
    description = "Attach or update a per-cut keyed light intensity and color ramp on a light entity."
)]
pub fn set_light_key(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(entity) = light_target(world, params.as_str("entity")) else {
        return refused(world, "light", "there is no single light with this name, or none is selected");
    };
    cuts::aim(world, &params);
    if world.resource::<ActiveCutState>().cut_name.is_none() && params.as_str("cut").is_none() {
        return refused(world, "light", NO_CUT);
    }
    for name in ["start_color", "end_color"] {
        if params.as_str(name).is_some_and(|v| Srgba::hex(v).is_err()) {
            return refused(world, "light", &format!("{name} must be a colour as #RRGGBB"));
        }
    }
    // What a cut does not say comes from the light. One without a key starts with the defaults, as it always did.
    let mut key = match cuts::target(world, entity) {
        Ok(cuts::Target::Cut(cut)) => {
            let name = world.get::<IlTeatrinoCut>(cut).map(|c| c.name.clone()).unwrap_or_default();
            let plain = world.get::<IlTeatrinoLightKey>(entity).is_none() && world.get::<CoreLightBinding>(entity).is_none();
            let rest = if plain { default() } else { light_in(world, entity, &name) };
            cuts::over(&rest, cuts::values(world, cut, entity).as_ref())
        }
        Ok(cuts::Target::Scene) => return refused(world, "light", "a light follows a cut. Change the light itself for all other cuts"),
        Err(reason) => return refused(world, "light", &reason),
    };
    if let Some(id) = params.as_str("light_id") {
        key.light_id = id.to_owned();
    }
    if let Some(v) = params.as_float("start_intensity") {
        key.start_intensity = v as f32;
    }
    if let Some(v) = params.as_float("end_intensity") {
        key.end_intensity = v as f32;
    }
    if let Some(v) = params.as_str("start_color") {
        key.start_color = v.to_owned();
    }
    if let Some(v) = params.as_str("end_color") {
        key.end_color = v.to_owned();
    }
    cuts::write_all(world, entity, &key)
}

/// The light with this name, or the selected one. None if several match.
fn light_target(world: &mut World, target: Option<&str>) -> Option<Entity> {
    let mut lights = world.query_filtered::<(Entity, Option<&Name>, Has<Selected>), Or<(With<DirectionalLight>, With<PointLight>, With<SpotLight>)>>();
    let mut matches = lights.iter(world).filter(|(_, name, selected)| target.map_or(*selected, |t| name.is_some_and(|n| n.as_str() == t)));
    let (entity, ..) = matches.next()?;
    matches.next().is_none().then_some(entity)
}

#[operator(
    id = "il_teatrino.pose.set_variation",
    allows_undo = false,
    label = "Set Pose Variation",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        seed(i64, default = 0, doc = "Deterministic seed"),
        max_deg(f64, default = 0.0, doc = "Maximum joint offset in degrees"),
        joints(String, default = "neck,head", doc = "Comma-separated joint names"),
        group_seed(i64, default = 0, doc = "Shared variation seed"),
        group_max_deg(f64, default = 0.0, doc = "Maximum group offset in degrees")
    ),
    description = "Attach deterministic seeded joint offsets to a character root."
)]
pub fn set_variation(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(entity) = one_actor(world, &params, "variation") else { return OperatorResult::Cancelled };
    let name = world.get::<Name>(entity).cloned();
    let max_deg = param_f32(&params, "max_deg", 0.0);
    let group_max_deg = param_f32(&params, "group_max_deg", 0.0);
    if !(0.0..=il_teatrino_core::pose::MAX_VARIATION_DEG).contains(&max_deg) {
        return refused(world, "variation", &format!("max_deg must be from 0 to {}", il_teatrino_core::pose::MAX_VARIATION_DEG));
    }
    let var = IlTeatrinoPoseVariation {
        seed: params.as_int("seed").unwrap_or(0) as u64,
        max_deg,
        joints: params.as_str("joints").unwrap_or("neck,head").to_owned(),
        placement_id: name.map(|n| n.as_str().to_owned()).unwrap_or_default(),
        group_seed: params.as_int("group_seed").unwrap_or(0) as u64,
        group_max_deg,
    };
    set_component(world, entity, &var)
}

/// Read the evaluated `LightDef` for a bound light if available.
#[allow(dead_code)]
pub fn light_def<'a>(frame: &'a CoreFrameState, id: &str) -> Option<&'a LightDef> {
    frame.state.as_ref()?.active_scene()?.lights.get(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use il_teatrino_core::{CameraDef, CutAnchor, LightOverride, PlacementOverride, SceneDoc, Transform3D};

    #[test]
    fn light_key_requires_an_unambiguous_selection_or_name() {
        let mut world = World::new();
        let first = world.spawn((Name::new("fill"), PointLight::default())).id();
        let second = world.spawn((Name::new("key"), PointLight::default())).id();
        assert_eq!(light_target(&mut world, None), None);
        world.entity_mut(second).insert(Selected);
        assert_eq!(light_target(&mut world, None), Some(second));
        world.entity_mut(first).insert(Selected);
        assert_eq!(light_target(&mut world, None), None);
        assert_eq!(light_target(&mut world, Some("fill")), Some(first));
    }

    #[test]
    fn successful_scene_reload_cancels_stills_even_at_the_same_cut_and_frame() {
        let mut world = World::new();
        world.init_resource::<CoreSceneSource>();
        world.init_resource::<ActiveCutState>();
        let op = LoadCoreSceneOp::register_execute(&mut world.commands());
        world.flush();
        let path = std::env::temp_dir().join(format!("teatrino-reload-{}.json", std::process::id()));
        let anchor = json!({"camera":CameraDef::default()});
        let scene = json!({"schemaVersion":1,"id":"s","name":"s","cuts":[{
            "id":"shot","name":"shot","durationFrames":10,"order":0,"deterministicSeed":0,"start":anchor,"end":anchor
        }]});
        std::fs::write(&path, scene.to_string()).unwrap();
        let mut params = OperatorParameters::default();
        params.0.insert("path".into(), path.to_string_lossy().into_owned().into());
        assert!(world.run_system_with(op, params.clone()).unwrap().is_finished());
        for dispatched in [false, true] {
            let old_cut = world.query_filtered::<Entity, With<ImportedCut>>().single(&world).unwrap();
            let mut still = capture::Still::new("shot".into(), 0., 1, 1, "unused.png".into(), json!({}));
            still.dispatched = dispatched;
            let camera = world.spawn(still).id();
            let mut invalid = params.clone();
            invalid.0.insert("cut".into(), "missing".to_string().into());
            assert!(!world.run_system_with(op, invalid).unwrap().is_finished());
            assert!(world.get::<capture::Still>(camera).is_some());
            assert!(world.run_system_with(op, params.clone()).unwrap().is_finished());
            assert!(world.get_entity(camera).is_err());
            assert!(world.get_entity(old_cut).is_err());
            assert_eq!(world.resource::<ActiveCutState>().cut_name.as_deref(), Some("shot"));
            assert_eq!(world.resource::<ActiveCutState>().t, 0.);
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_cut_in_the_document_replaces_the_imported_one_until_undo() {
        let anchor = json!({"camera":CameraDef::default()});
        let cut = |id: &str| json!({"id":id,"name":id,"durationFrames":10,"order":0,"deterministicSeed":0,"start":anchor,"end":anchor});
        let scene: SceneDoc = serde_json::from_value(json!({"schemaVersion":1,"id":"s","name":"s","cuts":[cut("a"),cut("b")]})).unwrap();
        let mut state = AppState { active_scene_id: Some("s".into()), ..default() };
        state.scenes.insert("s".into(), scene);
        let mut app = App::new();
        app.insert_resource(CoreSceneSource { state: Some(state) }).add_systems(Update, sync_cuts);
        let seen = |app: &mut App| {
            app.update();
            let mut all: Vec<_> = app.world_mut().query::<(&IlTeatrinoCut, Has<ImportedCut>)>().iter(app.world()).map(|(c, i)| (c.name.clone(), i)).collect();
            all.sort();
            all
        };
        let imported = [("a".to_owned(), true), ("b".to_owned(), true)];
        assert_eq!(seen(&mut app), imported);
        let mine = app.world_mut().spawn(IlTeatrinoCut { name: "a".into(), ..default() }).id();
        assert_eq!(seen(&mut app), [("a".to_owned(), false), ("b".to_owned(), true)]);
        // Undo removes the node.
        app.world_mut().entity_mut(mine).despawn();
        assert_eq!(seen(&mut app), imported);
        assert_eq!(seen(&mut app), imported);
        // Without a core scene, nothing is touched.
        app.world_mut().resource_mut::<CoreSceneSource>().state = None;
        assert_eq!(seen(&mut app), imported);
    }

    #[test]
    fn a_cut_wins_over_the_manifest_field_by_field() {
        let anchor = |x: f32| json!({"camera":CameraDef::default(),"placements":{"hero":{"transform":{"pos":[x,0,0],"rot":[0,1,0],"scale":[2,2,2]}}},"lights":{"key":{"intensity":100.0}}});
        let doc = json!({"schemaVersion":1,"id":"s","name":"s","placements":{"hero":{"id":"hero","assetId":"a","transform":{"pos":[0,0,0],"rot":[0,0,0],"scale":[1,1,1]}}},
            "lights":{"key":{"id":"key","kind":"point","colorHex":"#ffffff","intensity":1.0,"pos":[0,0,0]}},
            "cuts":[{"id":"c1","name":"c1","durationFrames":5,"order":0,"deterministicSeed":0,"start":anchor(0.),"end":anchor(4.)},
                {"id":"c2","name":"c2","durationFrames":5,"order":1,"deterministicSeed":0,"start":{"camera":CameraDef::default(),"lights":{"key":{"intensity":10.0}}},
                    "end":{"camera":CameraDef::default(),"lights":{"key":{"intensity":20.0}}}}]});
        let mut state = AppState { active_scene_id: Some("s".into()), ..default() };
        state.scenes.insert("s".into(), serde_json::from_value(doc).unwrap());
        let mut app = App::new();
        app.insert_resource(CoreSceneSource { state: Some(state) })
            .init_resource::<CoreFrameState>()
            .insert_resource(ActiveCutState { cut_name: Some("c1".into()), t: 0.5 });
        cuts::resolve_in(&mut app, PreUpdate);
        app.add_systems(Update, (evaluate_active_cut, sync_core_placements, apply_keyed_lights, apply_cut_lights).chain());
        let hero = app.world_mut().spawn((SceneNodeId(9), CorePlacementBinding { placement_id: "hero".into() }, Transform::IDENTITY)).id();
        let light = app.world_mut().spawn((SceneNodeId(10), CoreLightBinding { light_id: "key".into() }, PointLight::default())).id();
        let cut = app.world_mut().spawn(IlTeatrinoCut { name: "c1".into(), duration_frames: 5, ..default() }).id();
        app.update();
        let seen =
            |app: &App| (app.world().get::<super::super::preview::PreviewPose>(hero).unwrap().clone(), app.world().get::<PointLight>(light).unwrap().intensity);
        let (from_manifest, lit) = seen(&app);
        assert_eq!((from_manifest.translation, lit), (Some(Vec3::X * 2.), 100.));
        let values = |all: &[(&str, &str)]| all.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let nodes = [
            ("9".to_owned(), values(&[("track.end", "[0.0,6.0,0.0]"), ("track.start", "[0.0,2.0,0.0]")])),
            ("10".to_owned(), values(&[("light.start_intensity", "5.0"), ("light.end_intensity", "7.0")])),
        ];
        app.world_mut().entity_mut(cut).insert(cuts::CutSettings { nodes: nodes.into() });
        app.update();
        let (own, lit) = seen(&app);
        assert_eq!((own.translation, lit), (Some(Vec3::Y * 4.), 6.));
        // With one end of its own, the other is the end of the manifest: from 0 to 6, and not from 2, which it is now.
        app.world_mut().get_mut::<cuts::CutSettings>(cut).unwrap().nodes.insert("9".into(), values(&[("track.end", "[6.0,0.0,0.0]")]));
        app.update();
        assert_eq!(seen(&app).0.translation, Some(Vec3::X * 3.));
        // A clip is no way, so the manifest still leads.
        app.world_mut().get_mut::<cuts::CutSettings>(cut).unwrap().nodes.insert("9".into(), values(&[("track.clip", "\"walk\"")]));
        app.update();
        assert_eq!(seen(&app).0.translation, Some(Vec3::X * 2.));
        // Only the colour is set, so the brightness is the one of the manifest.
        app.world_mut().get_mut::<cuts::CutSettings>(cut).unwrap().nodes.insert("10".into(), values(&[("light.start_color", "\"#ff0000\"")]));
        app.update();
        assert_eq!(seen(&app).1, 100.);
        // A cut that is not on screen has its own manifest, from its first frame to its last.
        let other = app.world_mut().spawn((SceneNodeId(2), IlTeatrinoCut { name: "c2".into(), duration_frames: 5, ..default() })).id();
        app.world_mut().entity_mut(other).insert(cuts::CutSettings { nodes: [("10".to_owned(), values(&[("light.end_color", "\"#ff0000\"")]))].into() });
        let state = cuts::state::read(app.world_mut(), other);
        let lit = &state["nodes"].as_array().unwrap().iter().find(|n| n["id"] == "10").unwrap()["now"]["light"];
        assert_eq!(*lit, json!({"start_intensity":10.0,"end_intensity":20.0,"start_color":"#ffffff","end_color":"#ff0000"}));
        // With one end of its own, the other is the end of the manifest, and not its value at this frame.
        app.world_mut().get_mut::<cuts::CutSettings>(other).unwrap().nodes.insert("10".into(), values(&[("light.start_intensity", "0.0")]));
        app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some("c2".into());
        app.update();
        assert_eq!(app.world().get::<PointLight>(light).unwrap().intensity, 10.);
        // The cast of the manifest is part of the picture.
        let before = cuts::state::read(app.world_mut(), other)["fingerprint"].clone();
        let mut source = app.world_mut().resource_mut::<CoreSceneSource>();
        source.state.as_mut().unwrap().scenes.get_mut("s").unwrap().placements.get_mut("hero").unwrap().transform.pos[0] = 9.;
        assert_ne!(cuts::state::read(app.world_mut(), other)["fingerprint"], before);
        // Another manifest with the same cut and frame has other ends.
        let mut source = app.world_mut().resource_mut::<CoreSceneSource>();
        let cuts = &mut source.state.as_mut().unwrap().scenes.get_mut("s").unwrap().cuts;
        cuts[1].end.lights.get_mut("key").unwrap().intensity = Some(40.);
        app.update();
        assert_eq!(app.world().get::<PointLight>(light).unwrap().intensity, 20.);
        // Turn and size still come from the manifest.
        assert_eq!((own.rotation, own.scale), (from_manifest.rotation, Some(Vec3::splat(2.))));
    }

    #[test]
    fn sparse_overrides_keyed_lights_and_seeded_variations_match_core() {
        let mut scene: SceneDoc = serde_json::from_str(r#"{"schemaVersion":1,"id":"s","name":"s"}"#).unwrap();
        let placement: Placement = serde_json::from_str(r#"{"id":"hero","assetId":"a","transform":{"pos":[0,0,0],"rot":[0,0,0],"scale":[1,1,1]}}"#).unwrap();
        scene.placements.insert("hero".into(), placement);
        scene.lights.insert(
            "key".into(),
            LightDef {
                id: "key".into(),
                kind: "directional".into(),
                color_hex: "#000000".into(),
                intensity: 100.0,
                pos: [0.0; 3],
                target: [0.0; 3],
                cast_shadow: false,
            },
        );
        let start = CutAnchor {
            camera: CameraDef::default(),
            placements: BTreeMap::new(),
            lights: [("key".into(), LightOverride { intensity: Some(100.0), color_hex: Some("#ff0000".into()) })].into(),
        };
        let end = CutAnchor {
            camera: CameraDef { focal_length_mm: 35.0, ..Default::default() },
            placements: [(
                "hero".into(),
                PlacementOverride { transform: Some(Transform3D { pos: [4.0, 0.0, -2.0], ..Default::default() }), ..Default::default() },
            )]
            .into(),
            lights: [("key".into(), LightOverride { intensity: Some(500.0), color_hex: Some("#0000ff".into()) })].into(),
        };
        scene.cuts.push(CutDef { id: "c1".into(), order: 0, name: "C1".into(), duration_frames: 5, deterministic_seed: 7, start, end, beats: vec![] });
        let mut source_state = AppState { active_scene_id: Some("s".into()), ..Default::default() };
        source_state.scenes.insert("s".into(), scene);

        let mut app = App::new();
        app.insert_resource(CoreSceneSource { state: Some(source_state) });
        app.init_resource::<CoreFrameState>();
        app.insert_resource(ActiveCutState { cut_name: Some("c1".into()), t: 0.5 });
        app.add_systems(Update, (evaluate_active_cut, sync_core_placements, apply_keyed_lights).chain());

        let hero = app.world_mut().spawn((CorePlacementBinding { placement_id: "hero".into() }, Transform::IDENTITY)).id();
        let light = app.world_mut().spawn((CoreLightBinding { light_id: "key".into() }, DirectionalLight::default())).id();
        app.update();

        let preview = app.world().get::<super::super::preview::PreviewPose>(hero).unwrap();
        assert_eq!(preview.translation, Some(Vec3::new(2.0, 0.0, -1.0)));
        // Authored transform stays untouched.
        assert_eq!(app.world().get::<Transform>(hero).unwrap().translation, Vec3::ZERO);
        let dir = app.world().get::<DirectionalLight>(light).unwrap();
        assert!((dir.illuminance - 300.0).abs() < 1e-3);

        // Replacing the source at the same cut and frame invalidates cached data
        // and removes a preview whose placement no longer exists.
        let mut replacement = app.world().resource::<CoreSceneSource>().state.clone().unwrap();
        replacement.scenes.get_mut("s").unwrap().placements.remove("hero");
        for cut in &mut replacement.scenes.get_mut("s").unwrap().cuts {
            cut.end.placements.remove("hero");
        }
        app.world_mut().resource_mut::<CoreSceneSource>().state = Some(replacement);
        app.update();
        assert!(!app.world().resource::<CoreFrameState>().state.as_ref().unwrap().active_scene().unwrap().placements.contains_key("hero"));
        assert!(app.world().get::<super::super::preview::PreviewPose>(hero).is_none());

        // Seeded pose variations are deterministic and match core PoseVariation.
        let v = IlTeatrinoPoseVariation { seed: 9, max_deg: 12.0, joints: "neck,head".into(), placement_id: "hero".into(), group_seed: 0, group_max_deg: 0.0 };
        let expected = PoseVariation { seed: 9, max_deg: 12.0, joints: vec!["neck".into(), "head".into()] }.offsets("placement", "hero");
        assert_eq!(v.offsets("ignored"), expected);
    }
}
