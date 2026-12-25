//! Swap render resources on a stable, already animated hierarchy.
use super::*;
use bevy::ecs::change_detection::Tick;
use bevy::mesh::morph::MorphWeights;
use humanoid::{IlTeatrinoCharacter as Character, RigBindings};
use std::collections::HashMap;

#[derive(Component, Default)]
pub struct Detail {
    pub current: String,
    pub wanted: String,
    pub skip: bool,
    pub ready: bool,
    pub pixels: f32,
    pub error: String,
    tint: String,
    needs_full: bool,
    checked: Option<(Tick, Option<Tick>)>,
    tick: u32,
    pending: Vec<(Entity, Handle<Mesh>, Handle<StandardMaterial>)>,
    prefetch: Option<Handle<bevy::gltf::Gltf>>,
    labels: Vec<(Entity, String, String)>,
}
const LEVELS: [&str; 4] = ["low", "mid", "high", "cinematic"];

fn select(c: &Character, pixels: f32, current: &str, capture: bool) -> String {
    if c.lod != "auto" {
        return c.lod.clone();
    }
    let prev = LEVELS.iter().position(|v| *v == current);
    let thresholds = [c.far, c.medium, c.near];
    let mut rank = 0;
    for (i, limit) in thresholds.into_iter().enumerate() {
        let h = match (capture, prev) {
            (true, _) | (_, None) => 0.,
            (_, Some(level)) if level > i => -c.hysteresis,
            _ => c.hysteresis,
        };
        if pixels >= limit * (1. + h) {
            rank = i + 1
        }
    }
    LEVELS[rank].into()
}

#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub fn update(
    mut cmds: Commands,
    server: Res<AssetServer>,
    meshes: Res<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut actors: Query<(
        Entity,
        Ref<Shown<Character>>,
        Ref<RigBindings>,
        &GlobalTransform,
        Option<&mut Detail>,
        Option<&Shown<IlTeatrinoTrack>>,
        Has<Selected>,
        Option<Ref<RigProfile>>,
    )>,
    views: Query<(&Transform, &Projection, &Camera), With<jackdaw_extension::viewport::MainViewportCamera>>,
    still: Query<(&Transform, &Projection, &capture::Still)>,
    mut primitives: Query<(&mut Mesh3d, &mut MeshMaterial3d<StandardMaterial>, &ChildOf, Option<&material_slots::AppliedSlot>)>,
    mut faces: Query<&mut MorphWeights>,
    view: stage::suspend::InView,
    state: Res<ActiveCutState>,
    mut tints: Local<HashMap<(AssetId<StandardMaterial>, String), AssetId<StandardMaterial>>>,
) {
    let capture = still.iter().next();
    let Some((camera, projection, height)) = capture
        .map(|(t, p, s)| (t, p, s.height as f32))
        .or_else(|| views.iter().next().map(|(t, p, v)| (t, p, v.physical_viewport_size().map_or(1080., |v| v.y as f32))))
    else {
        return;
    };
    tints.retain(|_, v| materials.contains(*v));
    let seen = view.meshes();
    for (root, c, rig, tf, old, track, selected, profile) in &mut actors {
        if c.avatar.is_empty() || track.is_some_and(|t| Some(&t.cut) != state.cut_name.as_ref()) {
            continue;
        }
        if old.is_none() || rig.is_changed() {
            let mut d = Detail::default();
            for &e in &rig.primitives {
                if let Ok((m, mat, _, slot)) = primitives.get(e)
                    && let Some(ml) = m.0.path().and_then(|p| p.label())
                    && let Some(al) = slot.map_or(&mat.0, |s| &s.source).path().and_then(|p| p.label())
                {
                    d.labels.push((e, ml.into(), al.into()));
                }
            }
            if d.labels.len() == rig.primitives.len() {
                cmds.entity(root).insert(d);
            }
            continue;
        }
        let mut d = old.unwrap();
        let pos = track.map_or(tf.translation(), |t| t.sample(state.t));
        let scale = tf.to_scale_rotation_translation().0.y.abs();
        // An actor can be edited while its cut is inactive.
        let revision = (c.last_changed(), profile.as_ref().map(|p| p.last_changed()));
        let profile = RigProfile::or_empty(profile.as_deref());
        let body = profile.height_m.filter(|h| h.is_finite() && *h > 0.).unwrap_or(1.75) * scale;
        let delta = pos + Vec3::Y * body * 0.5 - camera.translation;
        let depth = delta.dot(*camera.forward()).max(0.01);
        d.pixels = match projection {
            Projection::Perspective(p) => height * body / (2. * depth * (p.fov * 0.5).tan()),
            Projection::Orthographic(p) => height * body / p.area.height(),
            _ => height * body / delta.length().max(0.01),
        };
        let mut wanted = select(&c, d.pixels, &d.current, capture.is_some());
        if d.checked != Some(revision) {
            d.checked = Some(revision);
            d.needs_full = profile.needs_full(&c.face, &c.performance);
        }
        if d.needs_full {
            wanted = if wanted == "high" || wanted == "cinematic" { "cinematic" } else { "full" }.into();
        }
        d.tick = d.tick.wrapping_add(1);
        let visible = rig.primitives.iter().any(|e| seen.contains(e));
        let period = if !visible {
            12
        } else if d.pixels < c.far {
            4
        } else if d.pixels < c.medium {
            2
        } else {
            1
        };
        d.skip = !selected && capture.is_none() && !c.is_changed() && d.tick % period != 0;
        if d.wanted != wanted || d.tint != c.tint {
            d.ready = false;
            d.error.clear();
            d.wanted = wanted.clone();
            d.tint = c.tint.clone();
            let (geo, tex) = asset_paths::tier_paths(&rig.asset_dir, &c.avatar, &wanted);
            d.pending = d.labels.iter().map(|(e, m, a)| (*e, server.load(format!("{geo}#{m}")), server.load(format!("{tex}#{a}")))).collect();
            d.prefetch = None;
        }
        if d.ready {
            if c.lod == "auto" && capture.is_none() {
                let next = [(c.far, "low", "mid"), (c.medium, "mid", "high"), (c.near, "high", "full")]
                    .into_iter()
                    .find(|(p, _, _)| (d.pixels / p - 1.).abs() < c.hysteresis + 0.05)
                    .map(|(_, lo, hi)| if d.current == lo { hi } else { lo });
                d.prefetch = next.map(|tier| server.load(asset_paths::tier_paths(&rig.asset_dir, &c.avatar, tier).0));
            }
            continue;
        }
        if d.pending.iter().any(|(_, m, a)| server.load_state(m.id()).is_failed() || server.load_state(a.id()).is_failed()) {
            d.error = format!("Failed to load {} / {}", c.avatar, wanted);
            continue;
        }
        if d.pending.iter().any(|(e, m, a)| {
            !server.is_loaded_with_dependencies(m.id())
                || !server.is_loaded_with_dependencies(a.id())
                || !meshes.contains(m)
                || !materials.contains(a)
                || !primitives.contains(*e)
        }) {
            continue;
        }
        for (e, mesh, base) in &d.pending {
            let Ok((mut m, mut mat, parent, _)) = primitives.get_mut(*e) else { continue };
            m.0 = mesh.clone();
            mat.0 = if let Ok(tint) = Srgba::hex(&c.tint) {
                let key = (base.id(), c.tint.clone());
                if let Some(h) = tints.get(&key).and_then(|id| materials.get_strong_handle(*id)) {
                    h
                } else {
                    let mut material = materials.get(base).unwrap().clone();
                    material.base_color = Color::Srgba(tint.with_alpha(tint.alpha * material.base_color.alpha()));
                    let h = materials.add(material);
                    tints.insert(key, h.id());
                    h
                }
            } else {
                base.clone()
            };
            if let Ok(mut weights) = faces.get_mut(parent.parent())
                && let Some(names) = meshes.get(mesh).and_then(|m| m.try_morph_target_names().ok().flatten())
                && let Ok(next) = MorphWeights::new(vec![0.; names.len()], Some(mesh.clone()))
            {
                *weights = next;
            }
        }
        d.pending.clear();
        d.ready = true;
        d.current = wanted;
        d.skip = false;
    }
}

#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub fn expressions(
    actors: Query<(&Shown<Character>, &RigBindings, Option<&Shown<IlTeatrinoTrack>>, Option<&RigProfile>), Without<stage::suspend::Suspended>>,
    state: Res<ActiveCutState>,
    mut faces: Query<&mut MorphWeights>,
    meshes: Res<Assets<Mesh>>,
) {
    for (c, rig, track, profile) in &actors {
        let profile = RigProfile::or_empty(profile);
        let t = track.map_or(0., |tr| tr.seconds(state.t)) + c.phase() * 4.;
        let blink = if c.blink { (1. - ((t + 0.1).rem_euclid(3.7) - 0.2).abs() / 0.1).max(0.) } else { 0. };
        for &e in &rig.faces {
            let Ok(mut face) = faces.get_mut(e) else { continue };
            let Some(names) = face.first_mesh().and_then(|h| meshes.get(h)).and_then(|m| m.try_morph_target_names().ok().flatten()) else { continue };
            for (i, name) in names.iter().enumerate() {
                let alias = profile.channel(name);
                let mut value = match alias {
                    "EyeBlink" | "EyeBlinkLeft" | "EyeBlinkRight" => blink,
                    "EyeLookUp" | "EyeLookUpLeft" | "EyeLookUpRight" => c.gaze_y,
                    "EyeLookDown" | "EyeLookDownLeft" | "EyeLookDownRight" => -c.gaze_y,
                    "EyeLookLeft" | "EyeLookOutLeft" | "EyeLookInRight" => c.gaze_x,
                    "EyeLookRight" | "EyeLookInLeft" | "EyeLookOutRight" => -c.gaze_x,
                    _ => 0.,
                };
                let keyed = |on: &dyn Fn(&str) -> bool| {
                    c.face.split(';').filter_map(|item| item.split_once('=')).filter(|(k, _)| on(k)).filter_map(|(_, v)| v.parse::<f32>().ok()).last()
                };
                if let Some(x) = keyed(&|k| k == name || k.eq_ignore_ascii_case(alias)) {
                    value = x
                } else {
                    // A shape without a side takes the mean of both, as in a performance.
                    let sides = ["Left", "Right"].map(|side| keyed(&|k| k.strip_suffix(side) == Some(alias) && il_teatrino_model::face::base(k) == alias));
                    if sides != [None; 2] {
                        value = sides.map(|v| v.unwrap_or(0.)).iter().sum::<f32>() / 2.
                    }
                }
                if face.weights().get(i).is_some_and(|v| *v != value.clamp(0., 1.)) {
                    face.weights_mut()[i] = value.clamp(0., 1.);
                }
            }
        }
    }
}
#[test]
fn capture_has_no_lod_history() {
    let c = Character::default();
    assert_eq!(select(&c, 101., "", false), "mid");
    assert_eq!(select(&c, 101., "low", false), "low");
    assert_eq!(select(&c, 99., "mid", false), "mid");
    assert_eq!(select(&c, 101., "low", true), "mid");
    assert_eq!(select(&c, 720., "low", true), "cinematic");
}
