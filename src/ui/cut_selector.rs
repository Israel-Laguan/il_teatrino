use super::*;
use cuts::labels::Search;
use jackdaw_extension::scene::Tags;
use std::collections::HashSet;

#[derive(Component, Default)]
pub(super) struct CutList(Vec<(String, bool)>);
/// How many cuts the search leaves out.
#[derive(Component)]
pub(super) struct Found;
/// What is typed above the cuts.
#[derive(Resource, Default)]
pub(super) struct Wanted(pub String);

#[derive(Component)]
pub(super) struct Choice(String);

pub(super) fn refresh(
    mut commands: Commands,
    mut lists: Query<(Entity, &mut CutList)>,
    mut found: Query<&mut Text, With<Found>>,
    order: cuts::order::Order,
    cuts: Query<(&IlTeatrinoCut, Option<&Tags>)>,
    wanted: Res<Wanted>,
    active: Res<ActiveCutState>,
) {
    if lists.is_empty() {
        return;
    }
    let search = Search { label: None, text: wanted.0.clone() };
    let all = order.names();
    let count = all.len();
    let is_active = |name: &String| active.cut_name.as_ref() == Some(name);
    // Without a search, there is nothing to look for.
    let everything = search.text.trim().is_empty();
    let found_names: HashSet<&str> =
        if everything { default() } else { cuts.iter().filter(|(c, tags)| search.finds(c, *tags)).map(|(c, _)| c.name.as_str()).collect() };
    // The active one stays, because all other controls are about it.
    let fits = |name: &String| everything || is_active(name) || found_names.contains(name.as_str());
    let current: Vec<_> = all.into_iter().filter(fits).map(|name| (name.clone(), is_active(&name))).collect();
    let words = if current.len() == count { String::new() } else { format!("{} of {count} cuts", current.len()) };
    for mut text in &mut found {
        text.set_if_neq(Text(words.clone()));
    }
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
