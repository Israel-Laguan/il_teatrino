use super::*;

#[derive(Resource, Default)]
pub(super) struct JointSelection {
    actor: Option<Entity>,
    names: Vec<String>,
    index: usize,
}
#[derive(Component)]
pub(super) struct AxisRow(pub usize);
#[derive(Component)]
pub(super) struct Axis(usize);
#[derive(Component)]
pub(super) struct Step(pub isize);
#[derive(Component)]
pub(super) struct JointLabel;

pub(super) fn step(event: On<Activate>, buttons: Query<&Step>, mut selection: ResMut<JointSelection>) {
    if let Ok(step) = buttons.get(event.entity)
        && !selection.names.is_empty()
    {
        selection.index = (selection.index as isize + step.0).rem_euclid(selection.names.len() as isize) as usize;
    }
}

fn angles(pose: &IlTeatrinoPose, name: &str) -> [f32; 3] {
    parse_bone_overrides(&pose.bone_overrides).into_iter().find(|(n, _)| *n == name).map(|(_, v)| v).unwrap_or_default()
}

#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub(super) fn refresh(
    mut commands: Commands,
    mut selection: ResMut<JointSelection>,
    poses: Query<(Entity, &IlTeatrinoPose, Option<Ref<humanoid::RigBindings>>), With<Selected>>,
    bones: Query<&Name, With<Transform>>,
    children: Query<&Children>,
    boundaries: Query<(), Or<(With<IlTeatrinoPose>, With<canonical::GarmentSlotRoot>, With<canonical::PropSocketRoot>)>>,
    mut labels: Query<&mut Text, With<JointLabel>>,
    mut rows: Query<(Entity, Ref<AxisRow>, &mut Node)>,
    axes: Query<(Entity, &Axis, &SliderValue, &SliderDragState)>,
) {
    if rows.is_empty() {
        return;
    }
    let actor = poses.single().ok();
    let root = actor.as_ref().map(|a| a.0);
    if selection.actor != root || actor.as_ref().is_some_and(|(_, _, rig)| rig.as_ref().is_none_or(|r| r.is_changed())) {
        let mut names = Vec::new();
        if let Some((root, _, rig)) = &actor {
            if let Some(rig) = rig {
                for (name, e) in &rig.named_bones {
                    if *e != *root && bones.contains(*e) {
                        names.push(name.as_str());
                    }
                }
            } else {
                // Canonical actors can have a pose without an animation rig cache.
                let mut stack = vec![*root];
                while let Some(e) = stack.pop() {
                    if e != *root {
                        if boundaries.contains(e) {
                            continue;
                        }
                        if let Ok(name) = bones.get(e) {
                            names.push(name.as_str());
                        }
                    }
                    if let Ok(items) = children.get(e) {
                        stack.extend(items.iter());
                    }
                }
            }
        }
        names.sort_unstable();
        let unique: Vec<_> = names.chunk_by(|a, b| a == b).filter(|chunk| chunk.len() == 1 && !chunk[0].contains([';', '='])).map(|chunk| chunk[0]).collect();
        if selection.actor != root || !selection.names.iter().map(String::as_str).eq(unique.iter().copied()) {
            selection.index = unique.iter().position(|n| *n == "head").unwrap_or(0);
            selection.names = unique.into_iter().map(str::to_owned).collect();
            selection.actor = root;
        }
    }
    let name = selection.names.get(selection.index);
    for mut label in &mut labels {
        let text = name.map_or("Select a rigged pose actor", String::as_str);
        if label.0 != text {
            label.0 = text.into();
        }
    }
    for (entity, row, mut node) in &mut rows {
        if row.is_added() {
            slider(&mut commands, entity, ["X°", "Y°", "Z°"][row.0], -180., 180., Axis(row.0));
        }
        let display = if name.is_none() { Display::None } else { Display::Flex };
        if node.display != display {
            node.display = display;
        }
    }
    let (Some((_, pose, _)), Some(name)) = (actor, name) else { return };
    let values = angles(pose, name);
    for (entity, axis, current, drag) in &axes {
        if !drag.dragging && current.0 != values[axis.0] {
            commands.entity(entity).insert(SliderValue(values[axis.0]));
        }
    }
}

pub(super) fn edit(
    event: On<ValueChange<f32>>,
    axes: Query<&Axis>,
    selection: Res<JointSelection>,
    poses: Query<&IlTeatrinoPose, With<Selected>>,
    mut commands: Commands,
) {
    let Ok(axis) = axes.get(event.source) else { return };
    let (Some(root), Some(name)) = (selection.actor, selection.names.get(selection.index)) else { return };
    let Ok(pose) = poses.get(root) else { return };
    let value = event.value.clamp(-180., 180.);
    commands.entity(event.source).insert(SliderValue(value));
    // Commit a single document edit per drag, preserving the other axes and joints.
    if !event.is_final {
        return;
    }
    let mut values = angles(pose, name);
    values[axis.0] = value;
    let spec = crate::replace_joint(&pose.bone_overrides, name, values);
    commands
        .operator("component.set")
        .param("entity", root)
        .param("type_path", std::any::type_name::<IlTeatrinoPose>().to_owned())
        .param("field", String::new())
        .param("value", json!({"preset":pose.preset,"bone_overrides":spec}).to_string())
        .settings(CallOperatorSettings { creates_history_entry: true, ..default() })
        .call();
}
