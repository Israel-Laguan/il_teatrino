use super::*;

#[derive(Component, Default)]
pub(super) struct CutList(Vec<(String, bool)>);

#[derive(Component)]
pub(super) struct Choice(String);

pub(super) fn refresh(mut commands: Commands, mut lists: Query<(Entity, &mut CutList)>, cuts: cuts::order::Order, active: Res<ActiveCutState>) {
    if lists.is_empty() {
        return;
    }
    let current: Vec<_> = cuts.names().into_iter().map(|name| (name.clone(), active.cut_name.as_ref() == Some(&name))).collect();
    for (entity, mut list) in &mut lists {
        if list.0 == current {
            continue;
        }
        list.0.clone_from(&current);
        commands.entity(entity).despawn_children().with_children(|row| {
            for (name, selected) in &current {
                row.spawn((button(ButtonProps::new(name).with_left_radio(*selected)), Choice(name.clone())));
            }
        });
    }
}

pub(super) fn select(event: On<Activate>, choices: Query<&Choice>, mut commands: Commands, mut transport: ResMut<humanoid::Transport>) {
    let Ok(choice) = choices.get(event.entity) else { return };
    transport.0 = false;
    commands.operator(ApplyCutOp::ID).param("name", choice.0.clone()).param("frame", 0_i64).call();
}
