//! Fits both hands to props and gestures on their own skin.
use super::*;
use bevy::mesh::{
    VertexAttributeValues,
    skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
};
use il_teatrino_core::Skin;
use il_teatrino_core::gesture::Contact;
use il_teatrino_core::grasp::{Joint, Vertex};

/// The meshes of an actor and what binds them to its joints. Each detail level has its own.
pub type Parts = Vec<(AssetId<Mesh>, AssetId<SkinnedMeshInverseBindposes>)>;
/// A hand, its joints and its skin, as the solver gets them.
type Hand = (HandProfile, [[Mat4; 3]; 5], Vec<Vertex>, Vec<[usize; 3]>);
/// Grips by hand and prop, because one takes up to 0.1 s. A crowd shares its hands, and so do most detail levels.
type Known = Vec<Fits>;
pub struct Fits {
    hand: Hand,
    props: Vec<(grip::Bar, Option<Grasp>)>,
    gestures: Vec<(Gesture, [Bends; 5])>,
}

/// Solve the grips that need it. Hands without skin or finger joints keep the fit of `HandProfile::close`.
#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub fn fit(
    mut actors: Query<(Entity, &Score, &RigBindings, Option<&RigProfile>, Option<&detail::Detail>, &mut HandRig)>,
    children: Query<&Children>,
    parents: Query<&ChildOf>,
    transforms: Query<&Transform>,
    skins: Query<(&Mesh3d, &SkinnedMesh)>,
    meshes: Res<Assets<Mesh>>,
    binds: Res<Assets<SkinnedMeshInverseBindposes>>,
    mut known: Local<Known>,
) {
    let _time = metrics::clock(metrics::Part::Hands);
    for (root, score, rig, profile, detail, mut hands) in &mut actors {
        // Every beat of a hand is known beforehand, so all its gestures are fitted at once.
        let poses: [Vec<Gesture>; 2] = [0, 1].map(|i| {
            let mut all: Vec<_> = score.gestures[i].iter().flat_map(|b| &b.mix).map(|m| m.0).filter(|g| g.contact() != Contact::Free).collect();
            all.sort();
            all.dedup();
            all
        });
        if score.grip.is_none() && poses.iter().all(Vec::is_empty) {
            continue;
        }
        // The turn of the actor in the scene. Nothing above it is scaled unevenly.
        let scene = std::iter::successors(Some(root), |e| parents.get(*e).ok().map(ChildOf::parent))
            .filter_map(|e| transforms.get(e).ok())
            .fold(Quat::IDENTITY, |q, t| t.rotation * q);
        let bars = score.grip.as_ref().map(|grip| grip.bars(&hands, scene)).unwrap_or_default();
        if bars.iter().all(Option::is_none) && poses.iter().all(Vec::is_empty) {
            continue;
        }
        let mut found: Vec<_> = children.iter_descendants(root).filter_map(|e| skins.get(e).ok()).collect();
        found.sort_by_key(|(mesh, _)| mesh.id());
        let parts: Parts = found.iter().map(|(mesh, skin)| (mesh.id(), skin.inverse_bindposes.id())).collect();
        // The triangles of the lowest level are as long as parts of a finger, so a grip from another level fits it better.
        let rough = detail.is_some_and(|d| d.current == "low");
        let gripped = bars.iter().all(Option::is_none) || hands.solved.as_ref().is_some_and(|s| s.bars == bars && (rough || s.skin == parts));
        let posed = hands.posed.as_ref().is_some_and(|(skin, all)| *all == poses && (rough || *skin == parts));
        if gripped && (posed || poses.iter().all(Vec::is_empty)) {
            continue;
        }
        // Try again next frame if a part is still loading.
        if found.iter().any(|(mesh, skin)| !meshes.contains(&mesh.0) || !binds.contains(&skin.inverse_bindposes)) {
            continue;
        }
        let profile = RigProfile::or_empty(profile);
        // The hand's place in `known`.
        let look_up = |known: &mut Known, measured: HandProfile, i: usize| {
            let side = ["L", "R"][i];
            let hand = *rig.bones.get(&format!("hand.{side}"))?;
            let place = |e: Entity| rest_in(hand, e, rig, &parents, &transforms);
            let mut digits = [[Entity::PLACEHOLDER; 3]; 5];
            let mut joints = [[Mat4::IDENTITY; 3]; 5];
            for (d, digit) in DIGITS.iter().enumerate() {
                for (s, name) in profile.fingers.get(&format!("{digit}.{side}"))?.iter().enumerate() {
                    digits[d][s] = *rig.bones.get(name)?;
                    joints[d][s] = place(digits[d][s])?;
                }
            }
            // What a joint of the skin moves with, and its place in that frame.
            let moves = |mut e: Entity| -> Option<(Joint, Mat4)> {
                let at = place(e)?;
                loop {
                    if let Some((d, s)) = (0..5).flat_map(|d| (0..3).map(move |s| (d, s))).find(|(d, s)| digits[*d][*s] == e) {
                        return Some((Some((d, s)), joints[d][s].inverse() * at));
                    }
                    if e == hand {
                        return Some((None, at));
                    }
                    e = parents.get(e).ok()?.parent();
                }
            };
            let (mut vertices, mut faces) = (vec![], vec![]);
            for (mesh, skin) in &found {
                let (mesh, binds) = (meshes.get(&mesh.0)?, binds.get(&skin.inverse_bindposes)?);
                let joints: Vec<_> = skin.joints.iter().zip(binds.iter()).map(|(e, bind)| moves(*e).map(|(j, at)| (j, at * *bind))).collect();
                if joints.iter().any(Option::is_some) {
                    read(mesh, &joints, &mut vertices, &mut faces);
                }
            }
            let hand = (measured, joints, vertices, faces);
            Some(known.iter().position(|k| k.hand == hand).unwrap_or_else(|| {
                // A hand takes about 0.2 MB, so only the last 64 stay. Actors keep their own grips.
                if known.len() == 64 {
                    known.remove(0);
                }
                known.push(Fits { hand, props: vec![], gestures: vec![] });
                known.len() - 1
            }))
        };
        let skin = |(profile, joints, vertices, faces): &Hand| Skin::new(*profile, *joints, vertices, faces.iter().copied());
        if !gripped {
            let grip = score.grip.as_ref().expect("only a grip has bars");
            let mut solve = |hands: &HandRig, k: usize, bar: &grip::Bar| {
                let index = look_up(&mut known, hands.hands[grip.hand_of(k)], grip.hand_of(k))?;
                let Fits { hand, props, .. } = &mut known[index];
                if let Some((_, grasp)) = props.iter().find(|(b, _)| b.half == bar.half && b.shape == bar.shape && b.wide == bar.wide) {
                    return *grasp;
                }
                let skin = skin(hand);
                let grasp = match bar.wide {
                    Some((turn, at)) => skin.wrap(turn, at, &bar.shape),
                    None => skin.grasp(bar.half, &bar.shape),
                };
                if props.len() == 64 {
                    props.remove(0);
                }
                props.push((bar.clone(), grasp));
                grasp
            };
            // How one hand holds the prop can decide the side of the other, so look again once.
            let mut bars = bars;
            for _ in 0..2 {
                let grasps = bars.iter().enumerate().map(|(k, bar)| solve(&hands, k, bar.as_ref()?)).collect();
                hands.solved = Some(Solved { bars: bars.clone(), skin: parts.clone(), grasps });
                let now = grip.bars(&hands, scene);
                if now == bars {
                    break;
                }
                bars = now;
            }
        }
        if !posed && poses.iter().any(|p| !p.is_empty()) {
            for i in 0..2 {
                let Some(index) = (!poses[i].is_empty()).then(|| look_up(&mut known, hands.hands[i], i)).flatten() else { continue };
                let Fits { hand, gestures, .. } = &mut known[index];
                let mut ready = None;
                for gesture in &poses[i] {
                    if !gestures.iter().any(|(g, _)| g == gesture) {
                        let skin = ready.get_or_insert_with(|| skin(hand));
                        gestures.push((*gesture, skin.gesture(*gesture)));
                    }
                }
                hands.gestures[i] = gestures.clone();
            }
            hands.posed = Some((parts, poses));
        }
    }
}

/// Add the vertices and triangles of a mesh. `joints` are None for the rest of the body.
fn read(mesh: &Mesh, joints: &[Option<(Joint, Mat4)>], vertices: &mut Vec<Vertex>, faces: &mut Vec<[usize; 3]>) {
    let attribute = |id| mesh.try_attribute_option(id).ok().flatten();
    let (Some(points), Some(VertexAttributeValues::Uint16x4(indices)), Some(VertexAttributeValues::Float32x4(weights))) = (
        attribute(Mesh::ATTRIBUTE_POSITION).and_then(VertexAttributeValues::as_float3),
        attribute(Mesh::ATTRIBUTE_JOINT_INDEX),
        attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT),
    ) else {
        return;
    };
    let first = vertices.len();
    vertices.extend(points.iter().zip(indices).zip(weights).map(|((p, indices), weights)| {
        let moved = indices.iter().zip(weights).filter(|(_, w)| **w > 0.);
        moved.filter_map(|(j, w)| joints.get(usize::from(*j)).copied().flatten().map(|(joint, m)| (joint, m.transform_point3((*p).into()), *w))).collect()
    }));
    let Ok(Some(indices)) = mesh.try_indices_option() else { return };
    let corners: Vec<_> = indices.iter().map(|i| first + i).collect();
    // Most triangles are elsewhere on the body.
    faces.extend(corners.as_chunks::<3>().0.iter().filter(|face| face.iter().all(|i| vertices.get(*i).is_some_and(|v| !v.is_empty()))));
}

#[test]
fn only_the_hand_of_a_mesh_is_read() {
    use bevy::{asset::RenderAssetUsages, mesh::Indices, render::render_resource::PrimitiveTopology};
    let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.], [0., 0., 1.]])
        // The last vertex is on the forearm.
        .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(vec![[0, 1, 0, 0], [1, 0, 0, 0], [0; 4], [2, 0, 0, 0]]))
        .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[0.75, 0.25, 0., 0.], [1., 0., 0., 0.], [1., 0., 0., 0.], [1., 0., 0., 0.]])
        .with_inserted_indices(Indices::U16(vec![0, 1, 2, 1, 2, 3]));
    let joints = [Some((None, Mat4::IDENTITY)), Some((Some((1, 2)), Mat4::from_translation(Vec3::Y))), None];
    // Another part of the body comes first.
    let (mut vertices, mut faces) = (vec![vec![]], vec![]);
    read(&mesh, &joints, &mut vertices, &mut faces);
    assert_eq!(faces, [[1, 2, 3]]);
    assert_eq!(vertices[1], [(None, Vec3::ZERO, 0.75), (Some((1, 2)), Vec3::Y, 0.25)]);
    assert_eq!(vertices[2], [(Some((1, 2)), Vec3::new(1., 1., 0.), 1.)]);
    assert!(vertices[4].is_empty());
}

#[test]
fn another_skin_is_solved_again() {
    use bevy::{asset::RenderAssetUsages, render::render_resource::PrimitiveTopology};
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>().init_resource::<Assets<SkinnedMeshInverseBindposes>>().add_systems(Update, fit);
    let [low, high] =
        [(); 2].map(|_| app.world_mut().resource_mut::<Assets<Mesh>>().add(Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())));
    let inverse_bindposes = app.world_mut().resource_mut::<Assets<SkinnedMeshInverseBindposes>>().add(vec![]);
    let raw = json!({"version":2,"grip":{"path":"props/test.glb","L":[0,0,0.1],"R":[0,0,-0.1],"half":[0.015,0.015,0.2],"position":[0,1,0.3]},"tracks":{"gripL":[[0,1]]}});
    let score = performance::read_score(&raw.to_string(), &RigProfile::default()).unwrap().1;
    let mut hands = plain_hands();
    for hand in &mut hands.hands {
        hand.measured = true;
    }
    let body = app.world_mut().spawn((Mesh3d(low.clone()), SkinnedMesh { inverse_bindposes, joints: vec![] })).id();
    let root = app.world_mut().spawn((score, RigBindings::default(), hands)).add_child(body).id();
    app.update();
    // This actor has no joints, so only the mark below can be a grip.
    let mut kept_after = |change: &dyn Fn(&mut World)| {
        let marked = Grasp { handle: Quat::IDENTITY, middle: Vec3::ZERO, turns: [[Quat::IDENTITY; 3]; 5] };
        app.world_mut().get_mut::<HandRig>(root).unwrap().solved.as_mut().unwrap().grasps = vec![Some(marked); 2];
        change(app.world_mut());
        app.update();
        app.world().get::<HandRig>(root).unwrap().solved.as_ref().unwrap().grasps[0].is_some()
    };
    assert!(kept_after(&|_| {}));
    assert!(!kept_after(&|w| w.get_mut::<Mesh3d>(body).unwrap().0 = high.clone()), "the detail level changed");
    let distant = |w: &mut World| {
        let mut detail = detail::Detail::default();
        detail.current = "low".into();
        w.entity_mut(root).insert(detail);
        w.get_mut::<Mesh3d>(body).unwrap().0 = low.clone();
    };
    assert!(kept_after(&distant), "the lowest level keeps a better grip");
}

/// Two hands with skin on their palms and digits. The driver's grip decides from which side the other hand comes.
#[test]
fn both_hands_of_a_driven_prop_are_fitted_at_once() {
    use bevy::{asset::RenderAssetUsages, mesh::Indices, render::render_resource::PrimitiveTopology};
    let mut app = App::new();
    app.init_resource::<Assets<Mesh>>().init_resource::<Assets<SkinnedMeshInverseBindposes>>().add_systems(Update, (measure, fit).chain());
    let root = app.world_mut().spawn(Transform::default()).id();
    let (mut rig, mut fingers) = (RigBindings::default(), serde_json::Map::new());
    for (side, name) in [(1., "L"), (-1., "R")] {
        let place = Transform::from_xyz(0.7 * side, 1.4, 0.);
        let hand = app.world_mut().spawn((place, ChildOf(root))).id();
        rig.bones.insert(format!("hand.{name}"), hand);
        let (mut joints, mut worlds) = (vec![hand], vec![place.to_matrix()]);
        // X along the bone and curl towards the palm.
        let bone = Quat::from_mat3(&Mat3::from_cols(Vec3::X * side, Vec3::NEG_Y, Vec3::NEG_Z * side));
        for (digit, (x, z)) in DIGITS.iter().zip([(0.03, 0.045), (0.085, 0.03), (0.09, 0.01), (0.09, -0.01), (0.08, -0.03)]) {
            let turn = if *digit == "thumb" { Quat::from_rotation_y(-0.6 * side) * bone } else { bone };
            let steps = [Transform::from_xyz(x * side, -0.005, z).with_rotation(turn), Transform::from_xyz(0.04, 0., 0.), Transform::from_xyz(0.025, 0., 0.)];
            let (mut above, mut world) = (hand, place.to_matrix());
            let names = [0, 1, 2].map(|s| format!("{digit}{s}{name}"));
            for (step, name) in steps.into_iter().zip(&names) {
                above = app.world_mut().spawn((step, ChildOf(above))).id();
                world *= step.to_matrix();
                rig.bones.insert(name.clone(), above);
                rig.rest.insert(above, step.rotation);
                joints.push(above);
                worlds.push(world);
            }
            fingers.insert(format!("{digit}.{name}"), json!(names));
        }
        // A flat palm, and a ring around both ends of every segment.
        let (mut points, mut owners) = (vec![], vec![]);
        for (x, z) in (0..=16).flat_map(|x| (-6..=6).map(move |z| (x, z))) {
            points.push(worlds[0].transform_point3(Vec3::new(x as f32 * 0.005 * side, -0.02, z as f32 * 0.005)));
            owners.push([0u16, 0, 0, 0]);
        }
        for (j, x, around) in (1..16).flat_map(|j| [0., 0.012, 0.024].into_iter().flat_map(move |x| (0..8).map(move |a| (j, x, a)))) {
            points.push(worlds[j].transform_point3(Vec3::X * x + Quat::from_rotation_x(around as f32 * PI / 4.) * Vec3::Y * 0.008));
            owners.push([j as u16, 0, 0, 0]);
        }
        let count = points.len();
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_INDEX, VertexAttributeValues::Uint16x4(owners))
            .with_inserted_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, vec![[1f32, 0., 0., 0.]; count])
            .with_inserted_indices(Indices::U16(vec![]));
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(mesh);
        let binds: Vec<_> = worlds.iter().map(Mat4::inverse).collect();
        let inverse_bindposes = app.world_mut().resource_mut::<Assets<SkinnedMeshInverseBindposes>>().add(binds);
        app.world_mut().spawn((Mesh3d(mesh), SkinnedMesh { inverse_bindposes, joints }, ChildOf(root)));
    }
    // A hammer: the left hand takes the handle palm first, and the right one holds the head.
    let shapes = json!([{"type":"capsule","radius":0.012,"length":0.3},{"type":"box","half":[0.03,0.05,0.03],"position":[0,0,0.17]}]);
    let raw = json!({"version":3,"grip":{"path":"props/test.glb","shapes":shapes,"L":[0,0,-0.05],"R":[0,0,0.17],"position":[0,1,0.3],"driver":"L"},
        "tracks":{"gripL":[[0,1]],"gripR":[[0,1]]}});
    let profile = RigProfile::from_tag(&json!({"rig":{"fingers":fingers}})).unwrap();
    let score = performance::read_score(&raw.to_string(), &profile).unwrap().1;
    app.world_mut().entity_mut(root).insert((score, rig, profile));
    app.update();
    let actor = app.world().entity(root);
    let (hands, grip) = (actor.get::<HandRig>().unwrap(), actor.get::<Score>().unwrap().grip.as_ref().unwrap());
    let solved = hands.solved.as_ref().unwrap();
    assert!(solved.grasps.iter().all(Option::is_some), "a hand has no fit");
    assert!(solved.bars[0].as_ref().unwrap().wide.is_none() && solved.bars[1].as_ref().unwrap().wide.is_some());
    // What the first frame asks for is what was fitted, so no hand falls back to the length of its bones.
    assert!(grip.bars(hands, Quat::IDENTITY) == solved.bars, "the other hand was fitted for another side");
}
