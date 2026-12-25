//! Fits both hands to a handle on their own skin.
use super::*;
use bevy::mesh::{
    VertexAttributeValues,
    skinning::{SkinnedMesh, SkinnedMeshInverseBindposes},
};
use il_teatrino_core::Skin;
use il_teatrino_core::grasp::{Joint, Vertex};

/// The meshes of an actor and what binds them to its joints. Each detail level has its own.
pub type Parts = Vec<(AssetId<Mesh>, AssetId<SkinnedMeshInverseBindposes>)>;
/// A hand, its joints and its skin, as the solver gets them.
type Hand = (HandProfile, [[Mat4; 3]; 5], Vec<Vertex>, Vec<[usize; 3]>);
/// Grips by hand and prop size, because one takes up to 0.1 s. A crowd shares its hands, and so do most detail levels.
type Solved = Vec<(Hand, Vec<(Vec3, Option<Grasp>)>)>;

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
    mut solved: Local<Solved>,
) {
    for (root, score, rig, profile, detail, mut hands) in &mut actors {
        let Some(half) = score.grip.as_ref().filter(|g| g.handle(&hands)).map(|g| g.half) else { continue };
        let mut found: Vec<_> = children.iter_descendants(root).filter_map(|e| skins.get(e).ok()).collect();
        found.sort_by_key(|(mesh, _)| mesh.id());
        let parts: Parts = found.iter().map(|(mesh, skin)| (mesh.id(), skin.inverse_bindposes.id())).collect();
        // The triangles of the lowest level are as long as parts of a finger, so a grip from another level fits it better.
        let rough = detail.is_some_and(|d| d.current == "low");
        if hands.grasps.as_ref().is_some_and(|(h, p, _)| *h == half && (rough || *p == parts)) {
            continue;
        }
        // Try again next frame if a part is still loading.
        if found.iter().any(|(mesh, skin)| !meshes.contains(&mesh.0) || !binds.contains(&skin.inverse_bindposes)) {
            continue;
        }
        let profile = RigProfile::or_empty(profile);
        let grasps = [0, 1].map(|i| {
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
            let hand = (hands.hands[i], joints, vertices, faces);
            let known = solved.iter().position(|(h, _)| *h == hand).unwrap_or_else(|| {
                // A hand takes about 0.2 MB, so only the last 64 stay. Actors keep their own grips.
                if solved.len() == 64 {
                    solved.remove(0);
                }
                solved.push((hand, vec![]));
                solved.len() - 1
            });
            let ((profile, joints, vertices, faces), sizes) = &mut solved[known];
            if let Some((_, grasp)) = sizes.iter().find(|(size, _)| *size == half) {
                return *grasp;
            }
            let grasp = Skin::new(*profile, *joints, vertices, faces.iter().copied()).grasp(half);
            sizes.push((half, grasp));
            grasp
        });
        hands.grasps = Some((half, parts, grasps));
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
        app.world_mut().get_mut::<HandRig>(root).unwrap().grasps.as_mut().unwrap().2 = [Some(marked); 2];
        change(app.world_mut());
        app.update();
        app.world().get::<HandRig>(root).unwrap().grasps.as_ref().unwrap().2[0].is_some()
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

#[test]
fn two_hands_hold_a_bar_palm_first() {
    let grip = |half: [f32; 3], more: serde_json::Value| {
        let mut g = json!({"path":"props/test.glb","L":[0,0,0.1],"R":[0,0,-0.1],"half":half,"position":[0,1,0.3],"rotation":[0,90,0]});
        g.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        parse(&g).unwrap()
    };
    let mut hands = plain_hands();
    let bar = grip([0.015, 0.015, 0.2], json!({}));
    assert!(!bar.handle(&hands), "the size of the hand is unknown");
    for hand in &mut hands.hands {
        hand.measured = true;
    }
    assert!(bar.handle(&hands));
    for (half, more) in [([0.036, 0.006, 0.073], json!({})), ([0.2, 0.015, 0.015], json!({})), ([0.015, 0.015, 0.2], json!({"driver":"L"}))] {
        assert!(!grip(half, more).handle(&hands), "{half:?}");
    }
    // The solver has the palm below the handle and the thumb at its head.
    let turns = [[Quat::from_rotation_z(0.5); 3]; 5];
    let handle =
        |side: f32| Quat::from_mat3(&Mat3::from_cols(Vec3::X * side, Vec3::NEG_Y, Vec3::NEG_Z * side)) * Quat::from_rotation_y(if side > 0. { PI } else { 0. });
    hands.grasps = Some((bar.half, vec![], [1., -1.].map(|side| Some(Grasp { handle: handle(side), middle: Vec3::new(0.05 * side, -0.04, 0.), turns }))));
    for (i, side) in [(0, 1.), (1, -1.)] {
        let (p, q) = bar.target(&mut hands, i, None).unwrap();
        // The handle's middle is on the grip point, the palm looks down and the thumb points to the other hand.
        assert!((p + q * Vec3::new(0.05 * side, -0.04, 0.)).distance(Vec3::new(0.1 * side, 1., 0.3)) < 1e-5);
        assert!((q * Vec3::NEG_Y).distance(Vec3::NEG_Y) < 1e-5, "{}", q * Vec3::NEG_Y);
        assert!((q * Vec3::Z).distance(Vec3::NEG_X * side) < 1e-5, "{}", q * Vec3::Z);
        assert_eq!(hands.hold(i, 0, 0), turns[0][0]);
    }
    // Another grip does not keep those fingers.
    grip([0.036, 0.006, 0.073], json!({})).target(&mut hands, 0, None);
    assert_ne!(hands.hold(0, 0, 0), turns[0][0]);
}
