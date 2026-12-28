//! Find a cut in this scene or in all saved ones, choose it, and give it another name.
use super::*;
use acting::actions::run;
use bevy::feathers::controls::{FeathersTextInput, FeathersTextInputContainer};
use bevy::input_focus::InputFocus;
use bevy::tasks::{IoTaskPool, Task, block_on, poll_once};
use bevy::text::EditableText;
use bevy::ui::{InteractionDisabled, ScrollPosition, ui_transform::UiGlobalTransform};
use cuts::labels::Search;
use cuts::scenes::{self, Library};
use jackdaw_extension::document::SceneFilePath;
use jackdaw_extension::scene::{PropertyValue, SceneNodeId, Tags};
use std::collections::HashSet;
use std::path::PathBuf;
use takes::{AboutCut, Of};

/// Someone reads no more buttons than this. MCP has all of them.
const MANY: usize = 60;

/// The buttons of the cuts, and what they were made from.
#[derive(Component, Default)]
pub(super) struct CutList(Vec<Entry>);
#[derive(Clone, PartialEq, Debug)]
pub(super) enum Entry {
    /// A cut of this scene, and whether it is the active one.
    Cut(String, bool),
    Scene(String),
    Hit(Hit),
}
/// A cut in a saved scene.
#[derive(Component, Clone, PartialEq, Debug)]
pub(super) struct Hit {
    file: PathBuf,
    id: Option<String>,
    name: String,
}
/// How many cuts there are, and how many the search leaves.
#[derive(Component)]
pub(super) struct Found;
/// What was searched in all scenes, and which files could not be.
#[derive(Component)]
pub(super) struct Looked;
#[derive(Component)]
pub(super) struct Unread;
/// What is typed above the cuts.
#[derive(Resource, Default)]
pub(super) struct Wanted(pub String);
/// The two buttons beside the search, with what they show.
#[derive(Component, Default)]
pub(super) struct ScopeRow(Option<bool>);
#[derive(Component)]
pub(super) struct Scope(bool);

#[derive(Component)]
pub(super) struct Choice(String);

/// The search in all saved scenes.
#[derive(Resource, Default)]
pub(super) struct Everywhere {
    on: bool,
    /// Nothing until the files of this project were looked at.
    library: Option<Library>,
    task: Option<Task<Library>>,
    project: Option<Result<PathBuf, String>>,
    /// The scene that the project was found by.
    front: Option<String>,
    /// Counts the times that the files were looked at.
    version: u32,
    /// When to look at the files again, in seconds.
    next: f32,
    /// The cut that was clicked, while its scene opens, and when to give up.
    going: Option<(Hit, f32)>,
}
/// Look at the files in the background, and again every few seconds while the search is on.
pub(super) fn look(lists: Query<(), With<CutList>>, scene: Option<Res<SceneFilePath>>, time: Option<Res<Time<Real>>>, mut all: ResMut<Everywhere>) {
    let (Some(time), false) = (time, lists.is_empty() || !all.on) else { return };
    let front = scene.as_ref().and_then(|s| s.path.clone());
    if all.project.is_none() || all.front != front {
        let project = scenes::project(front.as_deref());
        all.front = front;
        if all.project.as_ref() != Some(&project) {
            // Another project has other files, and what was read of the one before must not arrive any more.
            all.library = None;
            all.task = None;
            all.project = Some(project);
            all.version += 1;
        }
        all.next = 0.;
    }
    if let Some(library) = all.task.as_mut().and_then(|t| block_on(poll_once(t))) {
        all.task = None;
        all.library = Some(library);
        all.version += 1;
    }
    let now = time.elapsed_secs();
    if all.task.is_some() || now < all.next {
        return;
    }
    all.next = now + 3.;
    if let Some(Ok(project)) = &all.project {
        let (library, project) = (all.library.clone().unwrap_or_default(), project.clone());
        all.task = Some(IoTaskPool::get().spawn(async move { library.look(&project) }));
    }
}

/// What was asked, and the answer.
type Searched = ((u32, String), (Vec<Entry>, String, String));
/// The words below the search, and one row for each scene.
fn everywhere(all: &Everywhere, search: &Search) -> (Vec<Entry>, String, String) {
    let project = match &all.project {
        Some(Ok(project)) => project,
        Some(Err(reason)) => return (vec![], String::new(), reason.clone()),
        None => return (vec![], "Looking".into(), String::new()),
    };
    let Some(library) = &all.library else { return (vec![], "Looking".into(), String::new()) };
    let found = library.find(search);
    let count: usize = found.iter().map(|f| f.cuts.len()).sum();
    let (mut out, mut left) = (vec![], MANY);
    for scene in &found {
        if left == 0 {
            break;
        }
        let name = scenes::inside(project, &scene.path);
        let name = name.strip_prefix("assets/").unwrap_or(&name);
        out.push(Entry::Scene(name.strip_prefix("scenes/").unwrap_or(name).trim_end_matches(".bsn").to_owned()));
        for (_, saved) in scene.cuts.iter().take(left) {
            left -= 1;
            out.push(Entry::Hit(Hit { file: scene.path.clone(), id: saved.id.clone(), name: saved.cut.name.clone() }));
        }
    }
    let plural = |n: usize, what: &str| if n == 1 { format!("1 {what}") } else { format!("{n} {what}s") };
    let files = plural(library.count(), "saved file");
    let mut words = format!("{} in {}. Searched {files}, without changes that are not saved", plural(count, "cut"), plural(found.len(), "scene"));
    if count > MANY {
        words += &format!(". Only the first {MANY} are here, so search for more letters");
    }
    let unread: Vec<_> = library.problems().map(|(path, why)| format!("{} cannot be read: {why}", scenes::inside(project, path))).collect();
    (out, words, unread.join("\n"))
}

#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub(super) fn refresh(
    mut commands: Commands,
    mut lists: Query<(Entity, &mut CutList)>,
    mut texts: Query<(&mut Text, Has<Looked>, Has<Unread>), Or<(With<Found>, With<Looked>, With<Unread>)>>,
    order: cuts::order::Order,
    cuts: Query<(&IlTeatrinoCut, Option<&Tags>)>,
    wanted: Res<Wanted>,
    active: Res<ActiveCutState>,
    all: Res<Everywhere>,
    mut last: Local<Option<Searched>>,
) {
    if lists.is_empty() {
        return;
    }
    let search = Search { label: None, text: wanted.0.clone() };
    let names = order.names();
    let count = names.len();
    let is_active = |name: &String| active.cut_name.as_ref() == Some(name);
    let mut found = if all.on {
        // The line below the search says how many.
        "all scenes".into()
    } else if count == 1 {
        "1 cut".into()
    } else {
        format!("{count} cuts")
    };
    let (current, looked, unread) = if all.on {
        // Reading all notes again in every frame would be slow in a large project.
        let asked = (all.version, search.text.clone());
        if last.as_ref().is_none_or(|l| l.0 != asked) {
            *last = Some((asked, everywhere(&all, &search)));
        }
        last.as_ref().map(|l| l.1.clone()).unwrap_or_default()
    } else {
        // Without a search, there is nothing to look for.
        let everything = search.text.trim().is_empty();
        let found_names: HashSet<&str> =
            if everything { default() } else { cuts.iter().filter(|(c, tags)| search.finds(c, *tags)).map(|(c, _)| c.name.as_str()).collect() };
        // The active one stays, because all other controls are about it.
        let fits = |name: &String| everything || is_active(name) || found_names.contains(name.as_str());
        let current: Vec<_> = names.into_iter().filter(fits).map(|name| (name.clone(), is_active(&name))).map(|(n, a)| Entry::Cut(n, a)).collect();
        if current.len() != count {
            found = format!("{} of {count} cuts", current.len());
        }
        (current, String::new(), String::new())
    };
    for (mut text, is_looked, is_unread) in &mut texts {
        let words = if is_looked {
            &looked
        } else if is_unread {
            &unread
        } else {
            &found
        };
        text.set_if_neq(Text(words.clone()));
    }
    for (entity, mut list) in &mut lists {
        if list.0 == current {
            continue;
        }
        list.0.clone_from(&current);
        commands.entity(entity).despawn_children();
        let mut row = entity;
        for entry in &current {
            match entry {
                Entry::Cut(name, selected) => {
                    let props = ButtonProps::new(kit::short(name)).with_left_radio(*selected);
                    commands.spawn((button(props), Choice(name.clone()), kit::Listens, ChildOf(entity)));
                }
                Entry::Scene(name) => {
                    row = commands.spawn((Node { width: percent(100), ..kit::wrapping() }, ChildOf(entity))).id();
                    kit::label(&mut commands, row, name);
                }
                Entry::Hit(hit) => _ = commands.spawn((button(ButtonProps::new(kit::short(&hit.name))), hit.clone(), ChildOf(row))),
            }
        }
    }
}
/// The mark of a button is made with it, so the two are made again when the other one is chosen.
pub(super) fn scope(mut commands: Commands, mut rows: Query<(Entity, &mut ScopeRow)>, all: Res<Everywhere>) {
    for (entity, mut row) in &mut rows {
        if row.0 != Some(all.on) {
            row.0 = Some(all.on);
            commands.entity(entity).despawn_children();
            for (label, on) in [("This scene", false), ("All scenes", true)] {
                commands.spawn((button(ButtonProps::new(label).with_left_radio(on == all.on)), Scope(on), kit::Listens, ChildOf(entity)));
            }
        }
    }
}
/// The list of a scene with many cuts scrolls, and the active one is not left out of sight.
pub(super) fn keep_in_view(
    active: Res<ActiveCutState>,
    choices: Query<(&Choice, &ChildOf, &ComputedNode, &UiGlobalTransform)>,
    mut lists: Query<(&ComputedNode, &UiGlobalTransform, &mut ScrollPosition), With<CutList>>,
    mut done: Local<Option<String>>,
) {
    if *done == active.cut_name {
        return;
    }
    let Some((_, parent, own, at)) = choices.iter().find(|c| Some(&c.0.0) == active.cut_name.as_ref()).filter(|c| c.2.size().y > 0.) else { return };
    let Ok((list, middle, mut scroll)) = lists.get_mut(parent.parent()) else { return };
    let (half, room) = (own.size().y / 2., list.size().y / 2.);
    let off = at.translation.y - middle.translation.y;
    let by = if off + half > room { off + half - room } else { (off - half + room).min(0.) };
    if by != 0. {
        scroll.0.y = (scroll.0.y + by * list.inverse_scale_factor()).max(0.);
    }
    done.clone_from(&active.cut_name);
}

pub(super) fn select(event: On<Activate>, choices: Query<&Choice>, mut commands: Commands, mut transport: ResMut<humanoid::Transport>) {
    let Ok(choice) = choices.get(event.entity) else { return };
    transport.0 = false;
    commands.operator(ApplyCutOp::ID).param("name", choice.0.clone()).param("frame", 0_i64).call();
}
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub(super) fn press(
    event: On<Activate>,
    buttons: Query<(Option<&Scope>, Option<&Hit>, Has<Rename>), Or<(With<Scope>, With<Hit>, With<Rename>)>>,
    names: Query<(&NameField, &EditableText)>,
    mut commands: Commands,
    mut all: ResMut<Everywhere>,
) {
    let Ok((scope, hit, rename)) = buttons.get(event.entity) else { return };
    if let Some(scope) = scope {
        all.on = scope.0;
        all.next = 0.;
    }
    if let Some(hit) = hit.cloned() {
        commands.queue(|w: &mut World| go(w, hit));
    }
    if rename && let Ok((field, text)) = names.single() {
        give_name(&mut commands, field, &text.value().to_string());
    }
}

fn front(w: &World) -> Option<&str> {
    w.get_resource::<SceneFilePath>()?.path.as_deref()
}
/// Open the scene of a cut in its own tab, or go to the tab that it has. What is not saved in another one stays there.
fn go(w: &mut World, hit: Hit) {
    if w.get_resource::<capture::export::Exporting>().is_some_and(capture::export::Exporting::running) {
        w.resource_mut::<acting::Form>().note = capture::export::RUNNING.into();
        return;
    }
    w.resource_mut::<humanoid::Transport>().0 = false;
    if !scenes::same(front(w), &hit.file) {
        run(w, "Open scene", vec![("scene.open", vec![("path", PropertyValue::String(hit.file.to_string_lossy().into_owned().into()))])]);
    }
    let until = w.resource::<Time<Real>>().elapsed_secs() + 20.;
    w.resource_mut::<Everywhere>().going = Some((hit, until));
}
/// Show the cut once its scene is there.
pub(super) fn arrive(w: &mut World) {
    let Some((hit, until)) = w.resource::<Everywhere>().going.clone() else { return };
    let here = scenes::same(front(w), &hit.file);
    let cut = if here { w.query::<(&IlTeatrinoCut, Option<&SceneNodeId>)>().iter(w).find_map(|c| hit.name_of(c)) } else { None };
    if let Some(cut) = cut {
        w.resource_mut::<Everywhere>().going = None;
        run(w, "Cuts", vec![(ApplyCutOp::ID, vec![("name", PropertyValue::String(cut.into())), ("frame", PropertyValue::Int(0))])]);
    } else if w.resource::<Time<Real>>().elapsed_secs() > until {
        w.resource_mut::<Everywhere>().going = None;
        let file = hit.file.file_name().unwrap_or_default().to_string_lossy();
        w.resource_mut::<acting::Form>().note = if here {
            format!("{file} is open, but {} is not in it. The open scene has changes that are not saved", hit.name)
        } else {
            format!("{file} could not be opened. The log says why")
        };
    }
}
impl Hit {
    /// How `cut.apply` finds this cut, if the other one is it. Its id counts, because its name can have changed in the open scene.
    fn name_of(&self, (cut, id): (&IlTeatrinoCut, Option<&SceneNodeId>)) -> Option<String> {
        match &self.id {
            Some(own) => id.map(cuts::key).filter(|id| id == own),
            // Its name could be the id of another cut.
            None => (cut.name == self.name).then(|| id.map_or_else(|| cut.name.clone(), cuts::key)),
        }
    }
}

#[derive(Component)]
pub(super) struct NameRow;
#[derive(Component)]
#[require(kit::Dims)]
pub(super) struct Rename;
/// The field with the name of a cut: which cut, and the name that it has.
#[derive(Component, Default)]
pub(super) struct NameField {
    of: Of,
    name: String,
}
fn give_name(commands: &mut Commands, field: &NameField, typed: &str) {
    let (of, changes) = (field.of.clone(), json!({"cut": {"name": typed.trim()}}).to_string());
    let call = (cuts::change::CutChangeOp::ID, vec![("changes", PropertyValue::String(changes.into()))]);
    commands.queue(move |w: &mut World| takes::run_for(w, &of, "cut", call));
}
/// Keep the field at the name of the active cut. Enter or the button renames it, and leaving the field does nothing.
#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
pub(super) fn name(
    mut commands: Commands,
    rows: Query<Entity, Added<NameRow>>,
    mut fields: Query<(Entity, &mut NameField, &mut EditableText)>,
    buttons: Query<(Entity, Has<InteractionDisabled>), With<Rename>>,
    cuts: Query<AboutCut>,
    active: Res<ActiveCutState>,
    focus: Option<Res<InputFocus>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
) {
    for row in &rows {
        let frame = commands.spawn_scene(bsn! { @FeathersTextInputContainer }).insert(ChildOf(row)).id();
        commands.spawn_scene(bsn! { @FeathersTextInput }).insert((NameField::default(), ChildOf(frame)));
    }
    let (of, now) = (Of::active(&cuts, &active), takes::active_cut(&cuts, &active).map_or("", |c| c.0.name.as_str()));
    for (e, mut field, mut text) in &mut fields {
        let typed = text.value().to_string();
        let focused = focus.as_ref().is_some_and(|f| f.get() == Some(e));
        let edited = typed != field.name;
        // What someone types stays, also if another cut comes on screen. Then it is still for the first one.
        if field.of != of && !(focused && edited) || field.of == of && field.name != now && (!edited || typed == now) {
            if typed != now {
                takes::replace(&mut text, now);
            }
            field.of = of.clone();
            field.name = now.to_owned();
            continue;
        }
        let usable = edited && !typed.trim().is_empty() && field.of != Of::default();
        if usable && focused && keys.as_ref().is_some_and(|k| k.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])) {
            give_name(&mut commands, &field, &typed);
        }
        for (button, off) in &buttons {
            kit::enable(&mut commands, button, off, usable);
        }
    }
}
/// The active cut stays the same one when undo or the inspector gives it another name.
pub(super) fn rename_follows(cuts: Query<(Entity, &IlTeatrinoCut)>, mut active: ResMut<ActiveCutState>, mut last: Local<Option<(Entity, String)>>) {
    if let Some((cut, about)) = cuts.iter().find(|(_, c)| Some(&c.name) == active.cut_name.as_ref()) {
        if last.as_ref().is_none_or(|l| (l.0, &l.1) != (cut, &about.name)) {
            *last = Some((cut, about.name.clone()));
        }
    } else if let Some((_, now)) = last.take_if(|l| active.cut_name.as_ref() == Some(&l.1)).and_then(|l| cuts.get(l.0).ok()) {
        active.cut_name = Some(now.name.clone());
    }
}

/// What was refused was for the cut before.
pub(super) fn forget(active: Res<ActiveCutState>, mut form: ResMut<acting::Form>, mut last: Local<Option<String>>) {
    if *last != active.cut_name {
        last.clone_from(&active.cut_name);
        form.note.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_active_cut_is_followed_through_undo_of_its_name() {
        let mut app = App::new();
        app.insert_resource(ActiveCutState { cut_name: Some("a".into()), t: 0.5 }).add_systems(Update, rename_follows);
        let cut = |name: &str| IlTeatrinoCut { name: name.into(), ..default() };
        let [a, b] = ["a", "b"].map(|n| app.world_mut().spawn(cut(n)).id());
        app.update();
        let active = |app: &App| app.world().resource::<ActiveCutState>().cut_name.clone();
        app.world_mut().entity_mut(a).insert(cut("c"));
        app.update();
        assert_eq!(active(&app).as_deref(), Some("c"));
        // One that is erased is not followed.
        app.world_mut().despawn(a);
        app.update();
        assert_eq!(active(&app).as_deref(), Some("c"));
        app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some("b".into());
        app.update();
        app.world_mut().entity_mut(b).insert(cut("d"));
        app.update();
        assert_eq!((active(&app).as_deref(), app.world().resource::<ActiveCutState>().t), (Some("d"), 0.5));
    }

    #[test]
    fn a_clicked_cut_is_found_by_its_id() {
        let hit = |id: Option<&str>| Hit { file: "a.bsn".into(), id: id.map(str::to_owned), name: "old".into() };
        let cut = |name: &str| IlTeatrinoCut { name: name.into(), ..default() };
        let id = SceneNodeId(7);
        // Renamed in the open scene, and another cut that has the old name now.
        assert_eq!(hit(Some("7")).name_of((&cut("new"), Some(&id))), Some("7".into()));
        assert_eq!(hit(Some("8")).name_of((&cut("old"), Some(&id))), None);
        // A file from a tool without ids.
        assert_eq!(hit(None).name_of((&cut("old"), Some(&id))), Some("7".into()));
        assert_eq!(hit(None).name_of((&cut("old"), None)), Some("old".into()));
        assert_eq!(hit(None).name_of((&cut("new"), None)), None);
    }

    #[test]
    fn another_project_does_not_show_the_cuts_of_the_one_before() {
        IoTaskPool::get_or_init(Default::default);
        let mut app = App::new();
        let mut old = Everywhere {
            on: true,
            library: Some(Library::default()),
            project: Some(Ok("/films/one".into())),
            front: Some("/films/one/assets/scenes/a.bsn".into()),
            next: 1e9,
            ..default()
        };
        // Files of the old one that are still being read.
        old.task = Some(IoTaskPool::get().spawn(async { Library::default() }));
        app.insert_resource(old).init_resource::<Time<Real>>().add_systems(Update, look);
        app.insert_resource(SceneFilePath { path: Some("/films/two/assets/scenes/a.bsn".into()), ..default() });
        app.world_mut().spawn(CutList::default());
        app.update();
        let all = app.world().resource::<Everywhere>();
        assert_eq!((&all.project, all.library.is_none(), all.version), (&Some(scenes::project(Some("/films/two/assets/scenes/a.bsn"))), true, 1));
    }

    #[test]
    fn all_scenes_say_what_was_searched_and_what_was_not() {
        let dir = std::env::temp_dir().join(format!("il-teatrino-everywhere-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("assets/scenes")).unwrap();
        let cuts = |n: usize| (0..n).map(|i| format!("#C{i}\nil_teatrino::IlTeatrinoCut {{ name: \"cut {i:02}\" }}")).collect::<Vec<_>>().join("\n--\n");
        for (name, text) in [("a", cuts(2)), ("b", cuts(70)), ("bad", "{".into())] {
            std::fs::write(dir.join(format!("assets/scenes/{name}.bsn")), text).unwrap();
        }
        let mut all = Everywhere { on: true, ..default() };
        let search = |text: &str| Search { label: None, text: text.into() };
        assert_eq!(everywhere(&all, &search("")).1, "Looking");
        all.project = Some(Err("save the scene first".into()));
        assert_eq!(everywhere(&all, &search("")).2, "save the scene first");
        all.project = Some(Ok(dir.clone()));
        assert_eq!(everywhere(&all, &search("")).1, "Looking");
        all.library = Some(Library::default().look(&dir));
        let (entries, words, unread) = everywhere(&all, &search("cut 01"));
        let hit = |file: &str| Entry::Hit(Hit { file: dir.join(format!("assets/scenes/{file}.bsn")), id: None, name: "cut 01".into() });
        assert_eq!(entries, [Entry::Scene("a".into()), hit("a"), Entry::Scene("b".into()), hit("b")]);
        assert_eq!(words, "2 cuts in 2 scenes. Searched 2 saved files, without changes that are not saved");
        assert_eq!(unread, "assets/scenes/bad.bsn cannot be read: line 1: a name is missing");
        let (entries, words, _) = everywhere(&all, &search(""));
        assert_eq!(entries.iter().filter(|e| matches!(e, Entry::Hit(_))).count(), MANY);
        assert!(words.starts_with("72 cuts in 2 scenes.") && words.ends_with("search for more letters"), "{words}");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_name_field_follows_the_cut_and_keeps_what_is_typed() {
        use bevy::input_focus::FocusCause;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::world_serialization::WorldSerializationPlugin, bevy::scene::ScenePlugin))
            .init_asset::<Font>()
            .init_asset::<Image>()
            .init_resource::<InputFocus>()
            .insert_resource(ActiveCutState { cut_name: Some("a".into()), t: 0. })
            .add_systems(Update, name);
        let w = app.world_mut();
        for (name, id) in [("a", 5), ("b", 6)] {
            w.spawn((SceneNodeId(id), IlTeatrinoCut { name: name.into(), ..default() }));
        }
        w.spawn((NameRow, Node::default()));
        let button = w.spawn(Rename).id();
        (0..3).for_each(|_| app.update());
        let field = app.world_mut().query_filtered::<Entity, With<NameField>>().single(app.world()).unwrap();
        let state = |app: &App| {
            let w = app.world();
            let id = w.get::<NameField>(field).unwrap().of.clone();
            (w.get::<EditableText>(field).unwrap().value().to_string(), id, w.get::<InteractionDisabled>(button).is_none())
        };
        let of = |app: &mut App, name: &str| {
            app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some(name.into());
            app.update();
            app.update();
            state(app)
        };
        let [a, b] = [of(&mut app, "a"), of(&mut app, "b")];
        assert_eq!((a.0.as_str(), b.0.as_str(), a.2, b.2), ("a", "b", false, false));
        assert_ne!(a.1, b.1);
        app.world_mut().resource_mut::<InputFocus>().set(field, FocusCause::Navigated);
        app.world_mut().get_mut::<EditableText>(field).unwrap().editor_mut().set_text("new");
        app.update();
        app.update();
        assert_eq!(state(&app), ("new".into(), b.1.clone(), true));
        assert_eq!(of(&mut app, "a"), ("new".into(), b.1.clone(), true));
        // Without the keyboard, the field goes to the cut on screen.
        app.world_mut().resource_mut::<InputFocus>().clear();
        assert_eq!(of(&mut app, "a"), a);
    }
}
