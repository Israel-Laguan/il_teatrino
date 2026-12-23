//! Dependency-ordered rig constraints: sockets, `LookAt`, `AimAt`, and 2-bone IK contacts with residuals.
use super::*;
use humanoid::{IlTeatrinoCharacter, RigBindings};
use il_teatrino_core::{AimAt, LookAt, Placement, RigTarget, Socket, SocketOffsetMode};
use std::collections::HashMap;

#[derive(Component)]
pub struct BeforeContact(Transform);

/// Authored or core-evaluated constraint set for an actor entity (evaluated in `il_teatrino_core::rig::order`).
#[derive(Component, Clone, Debug, Default)]
pub struct ConstraintRig {
    pub id: String,
    pub sockets: Vec<Socket>,
    pub look_at: Option<LookAt>,
    pub aim_at: Option<AimAt>,
    pub head_size_m: f32,
    pub bone_lengths_m: HashMap<String, f32>,
}

/// Exact world-space residual for one solved contact constraint.
#[derive(Clone, Debug, serde::Serialize)]
pub struct ContactResidual {
    pub limb: String,
    pub target_pos: [f32; 3],
    pub actual_pos: [f32; 3],
    pub residual_m: f32,
    pub clamped: bool,
    pub degenerate: bool,
}

/// Per-actor diagnostics populated after constraint evaluation (reported in panel & provenance).
#[derive(Component, Clone, Debug, Default, serde::Serialize)]
pub struct ConstraintDiagnostics {
    pub socket_gaps_m: Vec<(String, f32)>,
    pub contact_residuals: Vec<ContactResidual>,
    /// Authored targets that could not be solved, as `target: reason`.
    pub contact_problems: Vec<String>,
    pub look_at_error_deg: Option<f32>,
    pub aim_at_error_deg: Option<f32>,
    pub cycle_error: Option<String>,
}

pub fn restore(mut commands: Commands, mut bones: Query<(Entity, &mut Transform, &BeforeContact)>) {
    for (e, mut transform, base) in &mut bones {
        *transform = base.0;
        commands.entity(e).remove::<BeforeContact>();
    }
}

// Return joint and reachable end positions using the guided bend plane.
fn solve_bend(a: Vec3, b: Vec3, c: Vec3, target: Vec3, pole: Vec3, guide: Vec3) -> Option<(Vec3, Vec3, bool)> {
    let u = b.distance(a);
    let v = c.distance(b);
    let dir = (target - a).try_normalize()?;
    if u.min(v) < 1e-5 {
        return None;
    }
    let raw_d = a.distance(target);
    let min_r = (u - v).abs() + 1e-6;
    let max_r = u + v - 1e-6;
    let d = raw_d.clamp(min_r, max_r);
    let clamped = (raw_d - d).abs() > 1e-5;
    let x = (u * u + d * d - v * v) / (2. * d);
    let bend = (guide - a).reject_from_normalized(dir);
    let normal = if bend.length_squared() > 1e-6 {
        bend.normalize()
    } else {
        pole.reject_from_normalized(dir).try_normalize().unwrap_or_else(|| dir.any_orthonormal_vector())
    };
    Some((a + dir * x + normal * (u * u - x * x).max(0.).sqrt(), a + dir * d, clamped))
}

fn world_pose(e: Entity, stop_before: Option<Entity>, parents: &Query<&ChildOf>, bones: &Query<&mut Transform>) -> Option<Transform> {
    let mut t = *bones.get(e).ok()?;
    let mut cur = e;
    while let Ok(p) = parents.get(cur) {
        let parent = p.parent();
        if stop_before == Some(parent) {
            break;
        }
        if let Ok(tf) = bones.get(parent) {
            t = tf.mul_transform(t);
        }
        cur = parent;
    }
    Some(t)
}

fn compute_socket_world(joint_world: Transform, socket: &Socket, constraint_rig: &ConstraintRig) -> Transform {
    let scale = match socket.offset_mode {
        SocketOffsetMode::Metric => 1.0,
        SocketOffsetMode::BoneLength => constraint_rig.bone_lengths_m.get(&socket.joint).copied().unwrap_or(1.0),
        SocketOffsetMode::HeadSize => {
            if constraint_rig.head_size_m > 0.0 {
                constraint_rig.head_size_m
            } else {
                0.22
            }
        }
    };
    let offset = Vec3::from_array(socket.offset_m) * scale;
    let local_rot = Quat::from_euler(EulerRot::XYZ, socket.rot_deg[0].to_radians(), socket.rot_deg[1].to_radians(), socket.rot_deg[2].to_radians());
    Transform {
        translation: joint_world.translation + joint_world.rotation * offset,
        rotation: (joint_world.rotation * local_rot).normalize(),
        scale: Vec3::ONE,
    }
}

fn resolve_target_pos(
    target: &RigTarget,
    by_id: &HashMap<String, Entity>,
    rigs: &Query<&RigBindings>,
    parents: &Query<&ChildOf>,
    bones: &Query<&mut Transform>,
) -> Option<Vec3> {
    match target {
        RigTarget::Point(p) => Some(Vec3::from_array(*p)),
        RigTarget::Bone(_) => {
            let (pid, bone) = target.bone()?;
            let &entity = by_id.get(pid)?;
            let joint = rigs.get(entity).ok().and_then(|r| r.bones.get(bone).copied()).unwrap_or(entity);
            world_pose(joint, None, parents, bones).map(|t| t.translation)
        }
    }
}

fn apply_aim_at(
    commands: &mut Commands,
    entity: Entity,
    target_pos: Vec3,
    axis: Vec3,
    parents: &Query<&ChildOf>,
    bones: &mut Query<&mut Transform>,
) -> Option<f32> {
    let tf = *bones.get(entity).ok()?;
    let current_world = world_pose(entity, None, parents, bones)?;
    let to_target = (target_pos - current_world.translation).try_normalize()?;
    let parent_rot = current_world.rotation * tf.rotation.inverse();
    let current_dir = (current_world.rotation * axis).try_normalize()?;
    let delta = Quat::from_rotation_arc(current_dir, to_target);
    let desired_world = (delta * current_world.rotation).normalize();
    let mut tr = bones.get_mut(entity).ok()?;
    commands.entity(entity).insert_if_new(BeforeContact(*tr));
    tr.rotation = (parent_rot.inverse() * desired_world).normalize();
    let after_dir = (desired_world * axis).normalize();
    Some(after_dir.dot(to_target).clamp(-1.0, 1.0).acos().to_degrees())
}

/// A contact can be held for the entire shot or a closed normalized interval.
pub fn window(key: &str) -> Option<(&str, f32, f32)> {
    let (name, start, end) = if let Some((name, times)) = key.split_once('@') {
        let (first, last) = times.split_once(':')?;
        (name, first.parse().ok()?, last.parse().ok()?)
    } else {
        (key, 0., 1.)
    };
    (matches!(name, "foot.L" | "foot.R" | "hand.L" | "hand.R" | "pelvis") && 0. <= start && start <= end && end <= 1.).then_some((name, start, end))
}

#[expect(clippy::type_complexity, clippy::too_many_arguments, reason = "Bevy system parameters")]
pub fn apply(
    mut commands: Commands,
    state: Res<ActiveCutState>,
    actors: Query<
        (
            Entity,
            Option<&Name>,
            Option<&IlTeatrinoCharacter>,
            Option<&RigBindings>,
            Option<&performance::Score>,
            Option<&IlTeatrinoTrack>,
            Option<&ConstraintRig>,
            Has<stage::suspend::Suspended>,
        ),
        Or<(With<IlTeatrinoCharacter>, With<IlTeatrinoTrack>, With<ConstraintRig>)>,
    >,
    named_targets: Query<(Entity, &Name), With<Transform>>,
    rigs_only: Query<&RigBindings>,
    cuts: Query<&IlTeatrinoCut>,
    parents: Query<&ChildOf>,
    mut bones: Query<&mut Transform>,
) {
    let frame = cuts.iter().find(|c| Some(&c.name) == state.cut_name.as_ref()).map_or(0., |c| state.t * c.duration_frames.saturating_sub(1) as f32);

    // Map stable constraint IDs (or entity Names) to Entities for topological evaluation.
    let mut by_id: HashMap<String, Entity> = HashMap::new();
    for (entity, name) in &named_targets {
        by_id.insert(name.as_str().to_owned(), entity);
    }
    let mut placements: Vec<Placement> = Vec::new();
    for (root, name, _, _, _, _, c_rig, _) in &actors {
        let id = c_rig.filter(|r| !r.id.is_empty()).map(|r| r.id.clone()).or_else(|| name.map(|n| n.as_str().to_owned()));
        if let Some(id) = id {
            by_id.insert(id.clone(), root);
            if let Some(c_rig) = c_rig {
                placements.push(Placement {
                    id,
                    asset_id: String::new(),
                    character_id: None,
                    name: String::new(),
                    transform: Default::default(),
                    pose_or_anim: None,
                    anim_time_sec: None,
                    visible: true,
                    material_overrides: Default::default(),
                    assembly_choices: Default::default(),
                    morph_weights: Default::default(),
                    active_tags: vec![],
                    group: None,
                    pose_variation: None,
                    sockets: c_rig.sockets.clone(),
                    look_at: c_rig.look_at.clone(),
                    aim_at: c_rig.aim_at.clone(),
                    contacts: vec![],
                });
            }
        }
    }

    // Determine topological evaluation order from `il_teatrino_core::rig::order`.
    let (eval_order, cycle_error): (Vec<Entity>, Option<String>) = match il_teatrino_core::rig::order(placements.iter()) {
        Ok(ids) => {
            let mut ordered: Vec<Entity> = ids.into_iter().filter_map(|id| by_id.get(id).copied()).collect();
            for (root, ..) in &actors {
                if !ordered.contains(&root) {
                    ordered.push(root);
                }
            }
            (ordered, None)
        }
        Err(err) => {
            warn!("il-teatrino constraints: {err}");
            (actors.iter().map(|(e, ..)| e).collect(), Some(err))
        }
    };

    for root in eval_order {
        let Ok((_, _, c_opt, rig_opt, score, track, c_rig_opt, suspended)) = actors.get(root) else { continue };
        if suspended {
            continue;
        }
        let mut diag = ConstraintDiagnostics { cycle_error: cycle_error.clone(), ..default() };

        // 2. LookAt (head/neck chain turns toward world point or placement:bone).
        if let (Some(c_rig), Some(rig)) = (c_rig_opt, rig_opt)
            && let Some(look) = &c_rig.look_at
            && cycle_error.is_none()
            && look.weight > 0.0
            && let Some(target_pos) = resolve_target_pos(&look.target, &by_id, &rigs_only, &parents, &bones)
        {
            let joints: Vec<Entity> = look.joints.iter().filter_map(|name| rig.bones.get(name).copied()).collect();
            let count = joints.len();
            let mut last_err = None;
            for (index, joint_e) in joints.into_iter().enumerate() {
                let share = look.weight.clamp(0.0, 1.0) / (count - index) as f32;
                let Ok(tf) = bones.get(joint_e).copied() else { continue };
                let Some(world) = world_pose(joint_e, None, &parents, &bones) else { continue };
                let Some(to_target) = (target_pos - world.translation).try_normalize() else { continue };
                let fwd = (world.rotation * Vec3::Z).try_normalize().unwrap_or(Vec3::Z);
                let full_delta = Quat::from_rotation_arc(fwd, to_target);
                let partial = Quat::IDENTITY.slerp(full_delta, share);
                let parent_rot = world.rotation * tf.rotation.inverse();
                let new_world = (partial * world.rotation).normalize();
                if let Ok(mut tr) = bones.get_mut(joint_e) {
                    commands.entity(joint_e).insert_if_new(BeforeContact(*tr));
                    tr.rotation = (parent_rot.inverse() * new_world).normalize();
                }
                let new_fwd = (new_world * Vec3::Z).normalize();
                last_err = Some(new_fwd.dot(to_target).clamp(-1.0, 1.0).acos().to_degrees());
            }
            diag.look_at_error_deg = last_err;
        }

        // 3. AimAt (single bone aligns local axis toward target).
        if let (Some(c_rig), Some(rig)) = (c_rig_opt, rig_opt)
            && let Some(aim) = &c_rig.aim_at
            && cycle_error.is_none()
            && let Some(axis_arr) = il_teatrino_core::rig::axis_vec(&aim.axis)
            && let Some(&joint_e) = rig.bones.get(&aim.joint)
            && let Some(target_pos) = resolve_target_pos(&aim.target, &by_id, &rigs_only, &parents, &bones)
        {
            diag.aim_at_error_deg = apply_aim_at(&mut commands, joint_e, target_pos, Vec3::from_array(axis_arr), &parents, &mut bones);
        }

        // 4. Actor-local 2-bone IK contacts + grip targets + exact residual reporting.
        if let (Some(c), Some(rig)) = (c_opt, rig_opt) {
            let grip = score.and_then(|s| s.grip.as_ref()).filter(|_| track.is_some_and(|t| Some(&t.cut) == state.cut_name.as_ref()));
            if !c.contacts.is_empty() || grip.is_some() {
                let mut targets = std::collections::BTreeMap::new();
                for entry in c.contacts.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                    let parsed = parse_bone_overrides(entry).pop().filter(|(_, p)| p.iter().all(|v| v.is_finite()));
                    let Some((key, p)) = parsed else {
                        diag.contact_problems.push(format!("{entry}: expected a target as x,y,z"));
                        continue;
                    };
                    let Some((name, start, end)) = window(key) else {
                        diag.contact_problems.push(format!("{key}: unsupported limb or time window"));
                        continue;
                    };
                    if (start..=end).contains(&state.t) {
                        targets.insert(name, p);
                    }
                }
                if let Some(pos) = targets.remove("pelvis") {
                    if let Some(&id) = rig.bones.get("pelvis")
                        && let Ok(mut tr) = bones.get_mut(id)
                    {
                        commands.entity(id).insert_if_new(BeforeContact(*tr));
                        tr.translation = Vec3::from_array(pos);
                    } else {
                        diag.contact_problems.push("pelvis: missing joint".into());
                    }
                }
                let mut wrists = [None; 2];
                if let (Some(g), Some(s)) = (grip, score) {
                    let primary = g.driver.and_then(|i| rig.bones.get(["hand.L", "hand.R"][i])).and_then(|e| world_pose(*e, Some(root), &parents, &bones));
                    for (i, name) in ["hand.L", "hand.R"].into_iter().enumerate() {
                        let weight = s.get(["gripL", "gripR"][i], frame).clamp(0., 1.);
                        if weight > 0.
                            && let Some((pos, q)) = g.target(i, primary)
                            && let Some(base) = rig.bones.get(name).and_then(|e| world_pose(*e, Some(root), &parents, &bones))
                        {
                            targets.insert(name, base.translation.lerp(pos, weight).to_array());
                            wrists[i] = Some(base.rotation.slerp(q, weight));
                        }
                    }
                }
                for (end, xyz) in targets {
                    let actor_world = world_pose(root, None, &parents, &bones).unwrap_or(Transform::IDENTITY);
                    let target_world = actor_world.transform_point(Vec3::from_array(xyz));
                    let Some((part, side)) = end.split_once('.') else { continue };
                    let (upper, lower, pole) = match part {
                        "hand" => ("upper_arm", "forearm", Vec3::NEG_Z),
                        "foot" => ("thigh", "shin", Vec3::Z),
                        _ => continue,
                    };
                    let chain = [format!("{upper}.{side}"), format!("{lower}.{side}"), end.to_owned()];
                    let [Some(&a), Some(&b), Some(&tip)] = chain.each_ref().map(|n| rig.bones.get(n)) else {
                        let absent: Vec<_> = chain.iter().filter(|n| !rig.bones.contains_key(*n)).map(String::as_str).collect();
                        diag.contact_problems.push(format!("{end}: missing joint {}", absent.join(", ")));
                        continue;
                    };
                    if !parents.get(b).is_ok_and(|p| p.parent() == a) || !parents.get(tip).is_ok_and(|p| p.parent() == b) {
                        diag.contact_problems.push(format!("{end}: {} is not a direct joint chain", chain.join(" > ")));
                        continue;
                    }
                    let [Some(ta), Some(tb), Some(tc)] = [a, b, tip].map(|e| world_pose(e, Some(root), &parents, &bones)) else { continue };
                    let bend = if part == "hand" && wrists[usize::from(side == "R")].is_some() {
                        ta.translation + Vec3::new(if side == "R" { -0.15 } else { 0.15 }, -0.3, 0.)
                    } else {
                        tb.translation
                    };
                    let Some((joint, goal, clamped)) = solve_bend(ta.translation, tb.translation, tc.translation, xyz.into(), pole, bend) else {
                        diag.contact_residuals.push(ContactResidual {
                            limb: end.to_owned(),
                            target_pos: target_world.to_array(),
                            actual_pos: actor_world.transform_point(tc.translation).to_array(),
                            residual_m: actor_world.transform_point(tc.translation).distance(target_world),
                            clamped: false,
                            degenerate: true,
                        });
                        continue;
                    };
                    let first = Quat::from_rotation_arc((tb.translation - ta.translation).normalize(), (joint - ta.translation).normalize());
                    let second = Quat::from_rotation_arc(first * (tc.translation - tb.translation).normalize(), (goal - joint).normalize());
                    let mut tr = bones.get_mut(a).unwrap();
                    commands.entity(a).insert_if_new(BeforeContact(*tr));
                    let parent = ta.rotation * tr.rotation.inverse();
                    tr.rotation = (parent.inverse() * first * ta.rotation).normalize();
                    let mut tr = bones.get_mut(b).unwrap();
                    commands.entity(b).insert_if_new(BeforeContact(*tr));
                    tr.rotation = ((first * ta.rotation).inverse() * second * first * tb.rotation).normalize();
                    let mut tr = bones.get_mut(tip).unwrap();
                    commands.entity(tip).insert_if_new(BeforeContact(*tr));
                    tr.rotation = ((second * first * tb.rotation).inverse()
                        * (if part == "hand" { wrists[usize::from(side == "R")].unwrap_or(tc.rotation) } else { tc.rotation }))
                    .normalize();
                    let solved_end = world_pose(tip, Some(root), &parents, &bones).map_or(goal, |t| t.translation);
                    diag.contact_residuals.push(ContactResidual {
                        limb: end.to_owned(),
                        target_pos: target_world.to_array(),
                        actual_pos: actor_world.transform_point(solved_end).to_array(),
                        residual_m: actor_world.transform_point(solved_end).distance(target_world),
                        clamped,
                        degenerate: false,
                    });
                }
            }
        }

        // 1. Socket attachments (parent joint -> child root with zero gap).
        if let (Some(c_rig), Some(rig)) = (c_rig_opt, rig_opt)
            && cycle_error.is_none()
        {
            for socket in &c_rig.sockets {
                let Some(&joint_e) = rig.bones.get(&socket.joint) else { continue };
                let Some(&child_e) = by_id.get(&socket.placement_id) else { continue };
                let Some(joint_world) = world_pose(joint_e, None, &parents, &bones) else { continue };
                let desired_world = compute_socket_world(joint_world, socket, c_rig);
                let parent_world = parents.get(child_e).ok().and_then(|p| world_pose(p.parent(), None, &parents, &bones)).unwrap_or(Transform::IDENTITY);
                let local_tf = Transform {
                    translation: parent_world.rotation.inverse() * (desired_world.translation - parent_world.translation) / parent_world.scale,
                    rotation: (parent_world.rotation.inverse() * desired_world.rotation).normalize(),
                    scale: Vec3::ONE,
                };
                if let Ok(mut child_tf) = bones.get_mut(child_e) {
                    commands.entity(child_e).insert_if_new(BeforeContact(*child_tf));
                    let scale = child_tf.scale;
                    *child_tf = Transform { scale, ..local_tf };
                }
                let actual_world = world_pose(child_e, None, &parents, &bones).unwrap_or(desired_world);
                diag.socket_gaps_m.push((socket.placement_id.clone(), actual_world.translation.distance(desired_world.translation)));
            }
        }

        if c_rig_opt.is_some() || !diag.contact_residuals.is_empty() || !diag.contact_problems.is_empty() || diag.cycle_error.is_some() {
            commands.entity(root).insert(diag);
        } else {
            commands.entity(root).remove::<ConstraintDiagnostics>();
        }
    }
}

#[test]
fn contact_preserves_lengths_and_clamps_reach() {
    for goal in [Vec3::new(0., -1.4, 0.3), Vec3::new(0., -4., 0.)] {
        let (joint, end, clamped) = solve_bend(Vec3::ZERO, -Vec3::Y, -2. * Vec3::Y, goal, Vec3::Z, -Vec3::Y).unwrap();
        assert!((joint.length() - 1.).abs() < 1e-5 && (joint.distance(end) - 1.).abs() < 1e-5);
        assert!(end.distance(goal.clamp_length_max(2.)) < 1e-5);
        assert_eq!(clamped, goal.length() > 2.0);
    }
}

#[test]
fn windows_validate_intervals() {
    assert_eq!(window("foot.R@0.1:0.8"), Some(("foot.R", 0.1, 0.8)));
    assert!(window("hand.L@0.9:0.2").is_none());
    assert!(window("head").is_none());
}

#[test]
fn socket_attaches_gun_proxy_with_zero_gap_and_look_at_aim_at_order() {
    let mut app = App::new();
    app.init_resource::<ActiveCutState>();
    app.add_systems(PostUpdate, restore.before(bevy::app::AnimationSystems));
    app.add_systems(PostUpdate, apply.after(bevy::app::AnimationSystems));

    // Agent holding a gun proxy on hand.R (`AGENT-3SHOT`).
    let agent = app.world_mut().spawn((Name::new("agent"), Transform::from_xyz(1.0, 0.0, 2.0))).id();
    let hand_r = app.world_mut().spawn((Name::new("hand.R"), Transform::from_xyz(0.3, 1.2, 0.4), ChildOf(agent))).id();
    let head_a = app.world_mut().spawn((Name::new("head"), Transform::from_xyz(0.0, 1.6, 0.0), ChildOf(agent))).id();
    let gun = app.world_mut().spawn((Name::new("gun"), Transform::IDENTITY)).id();

    let mut rig_a = RigBindings::default();
    rig_a.bones.insert("hand.R".into(), hand_r);
    rig_a.bones.insert("head".into(), head_a);
    app.world_mut().entity_mut(agent).insert((
        rig_a,
        ConstraintRig {
            id: "agent".into(),
            sockets: vec![Socket {
                joint: "hand.R".into(),
                placement_id: "gun".into(),
                offset_m: [0.0, 0.0, 0.05],
                rot_deg: [0.0, 0.0, 0.0],
                offset_mode: SocketOffsetMode::Metric,
            }],
            look_at: None,
            aim_at: None,
            head_size_m: 0.22,
            bone_lengths_m: HashMap::new(),
        },
    ));

    // Watcher looking at agent:head and aiming right arm toward the gun socket.
    let watcher = app.world_mut().spawn((Name::new("watcher"), Transform::from_xyz(1.0, 0.0, 6.0))).id();
    let head_b = app.world_mut().spawn((Name::new("head"), Transform::from_xyz(0.0, 1.6, 0.0), ChildOf(watcher))).id();
    let arm_b = app.world_mut().spawn((Name::new("upper_arm.R"), Transform::from_xyz(-0.2, 1.3, 0.0), ChildOf(watcher))).id();
    let mut rig_b = RigBindings::default();
    rig_b.bones.insert("head".into(), head_b);
    rig_b.bones.insert("upper_arm.R".into(), arm_b);
    app.world_mut().entity_mut(watcher).insert((
        rig_b,
        ConstraintRig {
            id: "watcher".into(),
            sockets: vec![],
            look_at: Some(LookAt { target: RigTarget::Bone("agent:head".into()), joints: vec!["head".into()], weight: 1.0 }),
            aim_at: Some(AimAt { joint: "upper_arm.R".into(), target: RigTarget::Point([1.3, 1.2, 2.45]), axis: "+Z".into() }),
            head_size_m: 0.22,
            bone_lengths_m: HashMap::new(),
        },
    ));

    app.update();

    // Gun proxy attaches with zero gap at hand.R world position + [0, 0, 0.05].
    let gun_pos = app.world().get::<Transform>(gun).unwrap().translation;
    let expected_gun_pos = Vec3::new(1.3, 1.2, 2.45);
    assert!(gun_pos.distance(expected_gun_pos) < 1e-5, "gun gap too large: {gun_pos:?} vs {expected_gun_pos:?}");
    let diag_a = app.world().get::<ConstraintDiagnostics>(agent).unwrap();
    assert_eq!(diag_a.socket_gaps_m.len(), 1);
    assert!(diag_a.socket_gaps_m[0].1 < 1e-5);

    // Watcher LookAt and AimAt converged with near-zero angular error.
    let diag_b = app.world().get::<ConstraintDiagnostics>(watcher).unwrap();
    assert!(diag_b.look_at_error_deg.unwrap() < 0.05);
    assert!(diag_b.aim_at_error_deg.unwrap() < 0.05);
}

#[test]
fn contact_residual_reports_exact_error_for_reachable_and_clamped_targets() {
    let mut app = App::new();
    app.insert_resource(ActiveCutState { cut_name: Some("c".into()), t: 0.5 });
    app.add_systems(PostUpdate, apply);

    let root = app.world_mut().spawn((Name::new("actor"), Transform::IDENTITY, IlTeatrinoCharacter { contacts: "foot.R=0,-3,0".into(), ..default() })).id();
    let thigh = app.world_mut().spawn((Name::new("thigh.R"), Transform::IDENTITY, ChildOf(root))).id();
    let shin = app.world_mut().spawn((Name::new("shin.R"), Transform::from_xyz(0.0, -1.0, 0.0), ChildOf(thigh))).id();
    let foot = app.world_mut().spawn((Name::new("foot.R"), Transform::from_xyz(0.0, -1.0, 0.0), ChildOf(shin))).id();
    let mut rig = RigBindings::default();
    rig.bones.insert("thigh.R".into(), thigh);
    rig.bones.insert("shin.R".into(), shin);
    rig.bones.insert("foot.R".into(), foot);
    app.world_mut().entity_mut(root).insert(rig);

    app.update();
    let diag = app.world().get::<ConstraintDiagnostics>(root).unwrap();
    assert_eq!(diag.contact_residuals.len(), 1);
    let r = &diag.contact_residuals[0];
    assert_eq!(r.limb, "foot.R");
    assert!(r.clamped);
    assert!((r.residual_m - 1.0).abs() < 1e-3, "expected ~1.0m clamped residual, got {}", r.residual_m);
}

#[test]
fn contacts_follow_their_window_and_name_unsupported_anatomy() {
    let mut app = App::new();
    app.insert_resource(ActiveCutState { cut_name: Some("c".into()), t: 0.2 });
    app.add_systems(PostUpdate, (restore, apply).chain());
    let contacts = "foot.R@0:0.5=0,-1.5,0.4;hand.L=0,0,0;hand.R=0.1,0,0;head=0,0,0;foot.L=1,2;foot.L=0,NaN,0";
    let root = app.world_mut().spawn((Name::new("actor"), Transform::IDENTITY, IlTeatrinoCharacter { contacts: contacts.into(), ..default() })).id();
    let mut rig = RigBindings::default();
    let mut joint = |name: &str, y: f32, parent: Entity| {
        let e = app.world_mut().spawn((Name::new(name.to_owned()), Transform::from_xyz(0., y, 0.), ChildOf(parent))).id();
        rig.bones.insert(name.into(), e);
        e
    };
    let thigh = joint("thigh.R", 0., root);
    let shin = joint("shin.R", -1., thigh);
    joint("foot.R", -1., shin);
    // A native twist joint between the mapped joints would make the two-bone solution wrong.
    let arm = joint("upper_arm.R", 0., root);
    let twist = joint("twist", -0.5, arm);
    let forearm = joint("forearm.R", -0.5, twist);
    joint("hand.R", -1., forearm);
    joint("hand.L", 0., root);
    app.world_mut().entity_mut(root).insert(rig);

    app.update();
    let diag = app.world().get::<ConstraintDiagnostics>(root).unwrap();
    assert_eq!(diag.contact_residuals.len(), 1);
    assert!(!diag.contact_residuals[0].clamped && diag.contact_residuals[0].residual_m < 1e-4);
    let problems = [
        "head: unsupported limb or time window",
        "foot.L=1,2: expected a target as x,y,z",
        "foot.L=0,NaN,0: expected a target as x,y,z",
        "hand.L: missing joint upper_arm.L, forearm.L",
        "hand.R: upper_arm.R > forearm.R > hand.R is not a direct joint chain",
    ];
    assert_eq!(diag.contact_problems, problems);
    assert_ne!(app.world().get::<Transform>(thigh).unwrap().rotation, Quat::IDENTITY);

    app.world_mut().resource_mut::<ActiveCutState>().t = 0.6;
    app.update();
    let diag = app.world().get::<ConstraintDiagnostics>(root).unwrap();
    assert!(diag.contact_residuals.is_empty());
    assert_eq!(app.world().get::<Transform>(thigh).unwrap().rotation, Quat::IDENTITY);
}
