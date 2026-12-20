//! Absolute actor-local contacts evaluated from the current animated pose.
use super::*;
use humanoid::{IlTeatrinoCharacter, RigBindings};

#[derive(Component)]
pub struct BeforeContact(Transform);

pub fn restore(mut commands: Commands, mut bones: Query<(Entity, &mut Transform, &BeforeContact)>) {
    for (e, mut transform, base) in &mut bones {
        *transform = base.0;
        commands.entity(e).remove::<BeforeContact>();
    }
}

// Return joint and reachable end positions. Preserve the current bend plane.
fn solve(a: Vec3, b: Vec3, c: Vec3, target: Vec3, pole: Vec3) -> Option<(Vec3, Vec3)> {
    solve_bend(a, b, c, target, pole, b)
}
fn solve_bend(a: Vec3, b: Vec3, c: Vec3, target: Vec3, pole: Vec3, guide: Vec3) -> Option<(Vec3, Vec3)> {
    let u = b.distance(a);
    let v = c.distance(b);
    let dir = (target - a).try_normalize()?;
    if u.min(v) < 1e-5 {
        return None;
    }
    let d = a.distance(target).clamp((u - v).abs() + 1e-6, u + v - 1e-6);
    let x = (u * u + d * d - v * v) / (2. * d);
    let bend = (guide - a).reject_from_normalized(dir);
    let normal = if bend.length_squared() > 1e-6 {
        bend.normalize()
    } else {
        pole.reject_from_normalized(dir).try_normalize().unwrap_or_else(|| dir.any_orthonormal_vector())
    };
    Some((a + dir * x + normal * (u * u - x * x).max(0.).sqrt(), a + dir * d))
}

fn world_pose(e: Entity, root: Entity, parents: &Query<&ChildOf>, bones: &Query<&mut Transform>) -> Option<Transform> {
    let mut t = *bones.get(e).ok()?;
    let mut p = parents.get(e).ok()?.parent();
    while p != root {
        if let Ok(tf) = bones.get(p) {
            t = tf.mul_transform(t);
        }
        p = parents.get(p).ok()?.parent();
    }
    Some(t)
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
pub fn apply(
    mut commands: Commands,
    state: Res<ActiveCutState>,
    actors: Query<(Entity, &IlTeatrinoCharacter, &RigBindings, Option<&performance::Score>, Option<&IlTeatrinoTrack>)>,
    cuts: Query<&IlTeatrinoCut>,
    parents: Query<&ChildOf>,
    mut bones: Query<&mut Transform>,
) {
    let frame = cuts.iter().find(|c| Some(&c.name) == state.cut_name.as_ref()).map_or(0., |c| state.t * c.duration_frames.saturating_sub(1) as f32);
    for (root, c, rig, score, track) in &actors {
        let grip = score.and_then(|s| s.grip.as_ref()).filter(|_| track.is_some_and(|t| Some(&t.cut) == state.cut_name.as_ref()));
        if c.contacts.is_empty() && grip.is_none() {
            continue;
        }
        let mut targets = std::collections::BTreeMap::new();
        for (key, p) in parse_bone_overrides(&c.contacts) {
            if let Some((name, start, end)) = window(key)
                && (start..=end).contains(&state.t)
            {
                targets.insert(name, p);
            }
        }
        if let Some(pos) = targets.get("pelvis")
            && let Some(&id) = rig.bones.get("pelvis")
            && let Ok(mut tr) = bones.get_mut(id)
        {
            commands.entity(id).insert(BeforeContact(*tr));
            tr.translation = Vec3::from_array(*pos);
        }
        let mut wrists = [None; 2];
        if let (Some(g), Some(s)) = (grip, score) {
            let primary = g.driver.and_then(|i| rig.bones.get(["hand.L", "hand.R"][i])).and_then(|e| world_pose(*e, root, &parents, &bones));
            for (i, name) in ["hand.L", "hand.R"].into_iter().enumerate() {
                let weight = s.get(["gripL", "gripR"][i], frame).clamp(0., 1.);
                if weight > 0.
                    && let Some((pos, q)) = g.target(i, primary)
                    && let Some(base) = rig.bones.get(name).and_then(|e| world_pose(*e, root, &parents, &bones))
                {
                    targets.insert(name, base.translation.lerp(pos, weight).to_array());
                    wrists[i] = Some(base.rotation.slerp(q, weight));
                }
            }
        }
        for (end, xyz) in targets {
            let Some((part, side)) = end.split_once('.') else { continue };
            let (upper, lower, pole) = match part {
                "hand" => ("upper_arm", "forearm", Vec3::NEG_Z),
                "foot" => ("thigh", "shin", Vec3::Z),
                _ => continue,
            };
            let (Some(&a), Some(&b), Some(&tip)) = (rig.bones.get(&format!("{upper}.{side}")), rig.bones.get(&format!("{lower}.{side}")), rig.bones.get(end))
            else {
                continue;
            };
            if !parents.get(b).is_ok_and(|p| p.parent() == a) || !parents.get(tip).is_ok_and(|p| p.parent() == b) {
                continue;
            }
            let [Some(ta), Some(tb), Some(tc)] = [a, b, tip].map(|e| world_pose(e, root, &parents, &bones)) else { continue };
            let bend = if part == "hand" && wrists[usize::from(side == "R")].is_some() {
                ta.translation + Vec3::new(if side == "R" { -0.15 } else { 0.15 }, -0.3, 0.)
            } else {
                tb.translation
            };
            let Some((joint, goal)) = solve_bend(ta.translation, tb.translation, tc.translation, xyz.into(), pole, bend) else { continue };
            let first = Quat::from_rotation_arc((tb.translation - ta.translation).normalize(), (joint - ta.translation).normalize());
            let second = Quat::from_rotation_arc(first * (tc.translation - tb.translation).normalize(), (goal - joint).normalize());
            let mut tr = bones.get_mut(a).unwrap();
            commands.entity(a).insert(BeforeContact(*tr));
            let parent = ta.rotation * tr.rotation.inverse();
            tr.rotation = (parent.inverse() * first * ta.rotation).normalize();
            let mut tr = bones.get_mut(b).unwrap();
            commands.entity(b).insert(BeforeContact(*tr));
            tr.rotation = ((first * ta.rotation).inverse() * second * first * tb.rotation).normalize();
            let mut tr = bones.get_mut(tip).unwrap();
            commands.entity(tip).insert(BeforeContact(*tr));
            tr.rotation = ((second * first * tb.rotation).inverse()
                * (if part == "hand" { wrists[usize::from(side == "R")].unwrap_or(tc.rotation) } else { tc.rotation }))
            .normalize();
        }
    }
}

#[test]
fn contact_preserves_lengths_and_clamps_reach() {
    for goal in [Vec3::new(0., -1.4, 0.3), Vec3::new(0., -4., 0.)] {
        let (joint, end) = solve(Vec3::ZERO, -Vec3::Y, -2. * Vec3::Y, goal, Vec3::Z).unwrap();
        assert!((joint.length() - 1.).abs() < 1e-5 && (joint.distance(end) - 1.).abs() < 1e-5);
        assert!(end.distance(goal.clamp_length_max(2.)) < 1e-5);
    }
}

#[test]
fn windows_validate_intervals() {
    assert_eq!(window("foot.R@0.1:0.8"), Some(("foot.R", 0.1, 0.8)));
    assert!(window("hand.L@0.9:0.2").is_none());
    assert!(window("head").is_none());
}
