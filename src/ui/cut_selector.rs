use super::*;

#[derive(Component, Default)]
pub(super) struct CutList(Vec<(String, bool)>);

#[derive(Component)]
pub(super) struct Choice(String);

pub(super) fn refresh(mut commands: Commands, mut lists: Query<(Entity, &mut CutList)>, cuts: Query<&IlTeatrinoCut>, active: Res<ActiveCutState>) {
    if lists.is_empty() {
        return;
    }
    let mut current: Vec<_> = cuts.iter().map(|cut| (cut.name.clone(), active.cut_name.as_ref() == Some(&cut.name))).collect();
    current.sort();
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
