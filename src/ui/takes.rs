//! Takes and the note of the active cut, and the buttons for whole cuts. Every button calls an operator, as MCP does.
use super::*;
use acting::actions::{Call, run};
use bevy::feathers::controls::{FeathersTextInput, FeathersTextInputContainer};
use bevy::input_focus::InputFocus;
use bevy::text::EditableText;
use cuts::takes::{self, Takes};
use jackdaw_extension::scene::PropertyValue;

#[derive(Component, Clone, Copy)]
pub(super) enum Do {
    Clone,
    Erase,
    /// Some places later in the order.
    Move(i32),
    Timeline,
    Photo,
    Export,
    StopExport,
    Choose,
    Hide,
    Retake,
    Check,
    /// Go back to this take.
    Take(u32),
    /// Go some frames on.
    Step(i32),
}
/// The same for one label, or one line of the note.
#[derive(Component, Clone, PartialEq, Debug)]
pub(super) enum One {
    Unlabel(String),
    Tick(usize),
    Remove(usize),
    /// Go to this frame.
    Frame(u32),
}
/// The cut that a button or the words in a field are for, and whether this is its id. Another one can be on screen or have its name by the time they are used.
#[derive(Component, Clone, Default, PartialEq, Debug)]
pub(super) struct Of(Option<String>, bool);
/// A field for a few words.
#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum Field {
    /// It works while someone types. The others wait for Enter.
    Search,
    Label,
    Tick,
}
#[derive(Component)]
pub(super) struct FieldRow(Field);
/// The labels and the ticks of the active cut, as they are on screen.
#[derive(Component, Default)]
pub(super) struct About(Option<(Of, Vec<String>, Vec<cuts::notes::Tick>)>);
/// The buttons of the takes, and what they were made from.
#[derive(Component, Default)]
pub(super) struct TakeList(Option<Vec<(u32, String, bool)>>);
/// Which take has what the cut shows now.
#[derive(Component)]
pub(super) struct Now;
/// How far the export of frames is.
#[derive(Component)]
pub(super) struct Progress;
#[derive(Component)]
pub(super) struct NoteRow;
/// The note field, with the cut and the note that it shows.
#[derive(Component, Default)]
pub(super) struct NoteField {
    cut: String,
    note: String,
    focused: bool,
}

pub(super) fn whole_cuts(c: &mut Commands, row: Entity) {
    for (label, what) in [("Clone cut", Do::Clone), ("Erase cut", Do::Erase), ("Earlier", Do::Move(-1)), ("Later", Do::Move(1))] {
        c.spawn((kit::quiet(ButtonProps::new(label)), what, ChildOf(row)));
    }
}
pub(super) fn step(c: &mut Commands, row: Entity, label: &str, frames: i32) {
    c.spawn((kit::quiet(ButtonProps::new(label)), Do::Step(frames), ChildOf(row)));
}
/// A field fills this from side to side.
pub(super) fn stretched() -> Node {
    Node { flex_direction: FlexDirection::Column, flex_grow: 1., flex_basis: px(0), min_width: px(160), ..default() }
}
pub(super) fn field(c: &mut Commands, row: Entity, label: &str, what: Field) {
    kit::label(c, row, label);
    c.spawn((FieldRow(what), stretched(), ChildOf(row)));
}
pub(super) fn card(c: &mut Commands, panel: Entity) {
    let body = kit::card_with(c, panel, "Takes and photo", false, "", Now);
    let row = kit::row(c, body);
    c.spawn((kit::main(ButtonProps::new("Take photo")), Do::Photo, ChildOf(row)));
    for (label, what) in [("Choose take", Do::Choose), ("Retake", Do::Retake), ("Hide take", Do::Hide), ("Check files", Do::Check)] {
        c.spawn((kit::quiet(ButtonProps::new(label)), what, ChildOf(row)));
    }
    c.spawn((TakeList::default(), Node { max_height: px(130), overflow: Overflow::scroll_y(), ..kit::wrapping() }, ChildOf(body)));
    kit::line(c, body, Color::WHITE, Checked);
    kit::line(c, body, kit::MUTED, panel::About::Photo);
}
pub(super) fn notes_card(c: &mut Commands, panel: Entity) {
    let body = kit::card_with(c, panel, "Notes and labels", true, "", panel::Status::Notes);
    kit::text(c, body, "Note of the cut");
    c.spawn((NoteRow, Node { flex_direction: FlexDirection::Column, ..default() }, ChildOf(body)));
    for (label, what) in [("New line to tick", Field::Tick), ("New label", Field::Label)] {
        let row = c.spawn((Node { align_items: AlignItems::Center, column_gap: px(8), ..default() }, ChildOf(body))).id();
        field(c, row, label, what);
    }
    c.spawn((About::default(), Node { flex_direction: FlexDirection::Column, row_gap: px(4), ..default() }, ChildOf(body)));
}

/// What a button says about a take.
fn label(take: u32, chosen: bool, photos: usize, changed: bool) -> String {
    let star = if chosen { "Chosen: " } else { "" };
    let scene = if changed { ", scene changed" } else { "" };
    match photos {
        0 => format!("{star}Take {take}, no photo{scene}"),
        1 => format!("{star}Take {take}{scene}"),
        n => format!("{star}Take {take}, {n} photos{scene}"),
    }
}
pub(super) fn refresh(
    mut commands: Commands,
    mut lists: Query<(Entity, &mut TakeList)>,
    cuts: Query<(Entity, &IlTeatrinoCut, Option<&Takes>, Has<stage::core_eval::ImportedCut>)>,
    active: Res<ActiveCutState>,
    marks: Option<Res<cuts::compare::Marks>>,
    mut last: Local<(Option<String>, Takes)>,
) {
    let cut = cuts.iter().filter(|c| Some(&c.1.name) == active.cut_name.as_ref()).min_by_key(|c| c.3);
    let now = cut.and_then(|c| c.2);
    // Reading the takes of a long cut every frame would be slow.
    let same = !marks.as_ref().is_some_and(DetectChanges::is_changed) && last.0 == active.cut_name && now.map_or(last.1 == Takes::default(), |t| last.1 == *t);
    if same && lists.iter().all(|(_, l)| l.0.is_some()) {
        return;
    }
    *last = (active.cut_name.clone(), now.cloned().unwrap_or_default());
    // They can still be those of the cut before.
    let changed = |n: u32| marks.as_ref().is_some_and(|m| m.cut == cut.map(|c| c.0) && m.all.get(&n).is_some_and(|c| !c.is_empty()));
    let shown = |(n, t): &(u32, serde_json::Value)| {
        (t["hidden"] != true).then(|| (*n, label(*n, *n == last.1.chosen, t["photos"].as_array().map_or(0, Vec::len), changed(*n)), *n == last.1.current))
    };
    let current: Vec<_> = last.1.all().iter().filter_map(shown).collect();
    for (entity, mut list) in &mut lists {
        if list.0.as_ref() == Some(&current) {
            continue;
        }
        commands.entity(entity).despawn_children().with_children(|row| {
            for (n, words, now) in &current {
                row.spawn((button(ButtonProps::new(words).with_left_radio(*now)), Do::Take(*n)));
            }
        });
        list.0 = Some(current.clone());
    }
}
/// Say whether the settings are in a take. That looks at the whole cut, so it is done twice a second at most, not while the
/// cut plays, and less often if it is slow, so that a crowd keeps its frame rate.
pub(super) fn saved(w: &mut World, mut next: Local<f32>) {
    let mut lines = w.query_filtered::<Entity, With<Now>>();
    let Some(line) = lines.iter(w).next() else { return };
    let now = w.resource::<Time>().elapsed_secs();
    if now < *next || w.resource::<humanoid::Transport>().0 {
        return;
    }
    let start = std::time::Instant::now();
    let words = match cuts::active(w) {
        Ok(Some(cut)) => {
            let print = takes::freeze(w, cut).map(|f| f["print"].clone()).unwrap_or_default();
            match w.get::<Takes>(cut).and_then(|t| t.with(&print)) {
                Some(n) => format!("The cut is as in take {n}"),
                None => "The settings are in no take yet".into(),
            }
        }
        Ok(None) => "Choose a cut".into(),
        Err(reason) => reason,
    };
    *next = now + (start.elapsed().as_secs_f32() * 50.).max(0.5);
    if let Some(mut text) = w.get_mut::<Text>(line) {
        text.set_if_neq(Text(words));
    }
}

/// Find out which takes are from an older scene. As above, this never costs more than a small part of the time.
pub(super) fn marks(w: &mut World, mut next: Local<f32>) {
    let now = w.resource::<Time>().elapsed_secs();
    let seen = w.query_filtered::<(), Or<(With<TakeList>, With<compare::Panel>)>>().iter(w).next().is_some();
    if !seen || now < *next || w.resource::<humanoid::Transport>().0 {
        return;
    }
    let start = std::time::Instant::now();
    if let Ok(Some(cut)) = cuts::active(w) {
        cuts::compare::Marks::look(w, cut, std::time::Duration::from_millis(5));
    }
    *next = now + (start.elapsed().as_secs_f32() * 50.).max(0.5);
}
/// What the last check of the files found.
#[derive(Component)]
pub(super) struct Checked;
pub(super) fn checked(w: &mut World) {
    let Some(line) = w.query_filtered::<Entity, With<Checked>>().iter(w).next() else { return };
    let cut = cuts::active(w).ok().flatten().map(|cut| cuts::compare::cut_id(w, cut));
    let words = w.get_resource_mut::<cuts::compare::Files>().map(|mut f| f.line(cut.as_deref())).unwrap_or_default();
    if let Some(mut text) = w.get_mut::<Text>(line) {
        text.set_if_neq(Text(words));
    }
}

/// What playing all cuts does.
#[derive(Component)]
pub(super) struct Playing;
pub(super) fn reel(reel: Option<Res<cuts::order::Reel>>, mut lines: Query<&mut Text, With<Playing>>) {
    let Some(reel) = reel else { return };
    for mut line in &mut lines {
        line.set_if_neq(Text(reel.line()));
    }
}

pub(super) fn progress(
    exporting: Option<Res<capture::export::Exporting>>,
    scene: Option<Res<jackdaw_extension::document::SceneFilePath>>,
    mut lines: Query<&mut Text, With<Progress>>,
) {
    let Some(exporting) = exporting else { return };
    for mut line in &mut lines {
        line.set_if_neq(Text(kit::near(&exporting.line(), scene.as_ref().and_then(|s| s.path.as_deref()))));
    }
}

pub(super) fn press(event: On<Activate>, buttons: Query<&Do>, mut commands: Commands, mut transport: ResMut<humanoid::Transport>) {
    let Ok(what) = buttons.get(event.entity).copied() else { return };
    // Which cut is active changes while all of them play.
    if let Do::Step(_) | Do::Move(_) = what {
        transport.0 = false;
    }
    commands.queue(move |w: &mut World| {
        let int = |n: u32| PropertyValue::Int(n.into());
        let call: Call = match what {
            Do::Clone => (cuts::copy::CutCloneOp::ID, vec![]),
            Do::Erase => (cuts::copy::CutEraseOp::ID, vec![]),
            Do::Move(by) => (cuts::order::CutMoveOp::ID, vec![("by", PropertyValue::Int(by.into()))]),
            Do::Timeline => (cuts::otio::ExportOtioOp::ID, vec![]),
            Do::Photo => (capture::CaptureOp::ID, vec![]),
            Do::Export => (capture::export::ExportOp::ID, vec![]),
            Do::StopExport => (capture::export::ExportStopOp::ID, vec![]),
            Do::Choose => (takes::TakeChooseOp::ID, vec![]),
            Do::Hide => (takes::TakeHideOp::ID, vec![]),
            Do::Check => (cuts::compare::TakeCheckOp::ID, vec![("files", PropertyValue::Bool(true))]),
            Do::Retake => (takes::TakeRetakeOp::ID, vec![]),
            // The work before is kept, so a wrong click loses nothing.
            Do::Take(n) => (takes::TakeRetakeOp::ID, vec![("take", int(n))]),
            Do::Step(by) => {
                let state = w.resource::<ActiveCutState>();
                let (name, t) = (state.cut_name.clone(), state.t);
                let last = w.query::<&IlTeatrinoCut>().iter(w).find(|c| Some(&c.name) == name.as_ref()).map_or(0, |c| c.duration_frames.saturating_sub(1));
                let frame = ((t * last as f32).round() as i64 + i64::from(by)).clamp(0, last.into());
                (ApplyCutOp::ID, vec![("frame", PropertyValue::Int(frame))])
            }
        };
        run(w, "Cuts", vec![call]);
    });
}

#[expect(clippy::too_many_arguments, reason = "Bevy system parameters")]
pub(super) fn fields(
    mut commands: Commands,
    rows: Query<(Entity, &FieldRow), Added<FieldRow>>,
    mut fields: Query<(Entity, &Field, &mut Of, &EditableText)>,
    cuts: Query<AboutCut>,
    active: Res<ActiveCutState>,
    mut wanted: ResMut<cut_selector::Wanted>,
    focus: Option<Res<InputFocus>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
) {
    for (row, what) in &rows {
        let frame = commands.spawn_scene(bsn! { @FeathersTextInputContainer }).insert(ChildOf(row)).id();
        commands.spawn_scene(bsn! { @FeathersTextInput }).insert((what.0, Of::default(), ChildOf(frame)));
        if what.0 == Field::Search {
            // A new field is empty.
            wanted.0.clear();
        }
    }
    let enter = keys.is_some_and(|k| k.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]));
    for (e, what, mut cut, text) in &mut fields {
        let typed = text.value().to_string();
        // The first letter decides.
        if typed.is_empty() {
            cut.set_if_neq(Of::active(&cuts, &active));
        }
        if *what == Field::Search {
            if wanted.0 != typed {
                wanted.0 = typed;
            }
            continue;
        }
        if !enter || typed.trim().is_empty() || focus.as_ref().is_none_or(|f| f.get() != Some(e)) {
            continue;
        }
        let id = if *what == Field::Label { cuts::labels::CutLabelOp::ID } else { cuts::notes::CutNoteOp::ID };
        let call: Call = (id, vec![("add", PropertyValue::String(typed.trim().to_owned().into()))]);
        let cut = cut.clone();
        commands.queue(move |w: &mut World| {
            run_for(w, &cut, "cut", call);
            // What was refused stays, so that it can be corrected.
            if w.resource::<acting::Form>().note.is_empty()
                && let Some(mut text) = w.get_mut::<EditableText>(e)
            {
                text.clear();
            }
        });
    }
}
/// A command for the cut that a button or field is for. Its parameter for that has another name in some commands.
pub(super) fn run_for(w: &mut World, of: &Of, key: &'static str, (id, mut params): Call) {
    if let Some(cut) = &of.0 {
        // The commands take ids and names, and another cut could have this id as its name.
        let gone = match cuts::find(w, cut) {
            Err(reason) => Some(reason),
            Ok(found) if of.1 => {
                (w.get::<jackdaw_extension::scene::SceneNodeId>(found).map(cuts::key).as_ref() != Some(cut)).then(|| "The cut that this was for is gone".into())
            }
            Ok(found) => {
                w.get::<IlTeatrinoCut>(found).is_none_or(|c| c.name != *cut).then(|| format!("{cut} is also the id of another cut, so rename one of them"))
            }
        };
        if let Some(reason) = gone {
            w.resource_mut::<acting::Form>().note = reason;
            return;
        }
        params.push((key, PropertyValue::String(cut.clone().into())));
    }
    run(w, "Cuts", vec![(id, params)]);
}
/// Show the labels and the ticks of the active cut.
pub(super) fn about(mut commands: Commands, mut rows: Query<(Entity, &mut About)>, cuts: Query<AboutCut>, active: Res<ActiveCutState>) {
    if rows.is_empty() {
        return;
    }
    let cut = active_cut(&cuts, &active);
    let labels = cut.and_then(|c| c.1).map(|t| t.0.clone()).unwrap_or_default();
    let now = Some((Of::active(&cuts, &active), labels, cut.map(|c| cuts::notes::ticks(&c.0.notes)).unwrap_or_default()));
    for (entity, mut shown) in &mut rows {
        if shown.0 == now {
            continue;
        }
        shown.0.clone_from(&now);
        let (of, labels, ticks) = now.clone().unwrap_or_default();
        commands.entity(entity).despawn_children().with_children(|col| {
            let line = kit::wrapping;
            for tick in ticks {
                col.spawn(line()).with_children(|row| {
                    let words = if tick.text.is_empty() { "(no words)" } else { &tick.text };
                    let words = format!("{} {words}", if tick.done { "[x]" } else { "[ ]" });
                    row.spawn((button(ButtonProps::new(words)), One::Tick(tick.line), of.clone()));
                    if let Some(frame) = tick.frame {
                        row.spawn((kit::quiet(ButtonProps::new(format!("@{frame}"))), One::Frame(frame), of.clone()));
                    }
                    row.spawn((kit::quiet(ButtonProps::new(format!("Remove line {}", tick.line))), One::Remove(tick.line), of.clone()));
                });
            }
            if !labels.is_empty() {
                col.spawn(line()).with_children(|row| {
                    for label in labels {
                        row.spawn((kit::quiet(ButtonProps::new(format!("Remove label {label}"))), One::Unlabel(label), of.clone()));
                    }
                });
            }
        });
    }
}
pub(super) type AboutCut = (
    &'static IlTeatrinoCut,
    Option<&'static jackdaw_extension::scene::Tags>,
    Has<stage::core_eval::ImportedCut>,
    Option<&'static jackdaw_extension::scene::SceneNodeId>,
);
pub(super) fn active_cut<'a>(
    cuts: &'a Query<AboutCut>,
    active: &ActiveCutState,
) -> Option<(&'a IlTeatrinoCut, Option<&'a jackdaw_extension::scene::Tags>, bool, Option<&'a jackdaw_extension::scene::SceneNodeId>)> {
    cuts.iter().filter(|c| Some(&c.0.name) == active.cut_name.as_ref()).min_by_key(|c| c.2)
}
impl Of {
    /// One that is not in the document yet has only its name.
    pub(super) fn active(cuts: &Query<AboutCut>, active: &ActiveCutState) -> Self {
        match active_cut(cuts, active) {
            Some((.., Some(id))) => Self(Some(cuts::key(id)), true),
            Some((cut, ..)) => Self(Some(cut.name.clone()), false),
            None => Self::default(),
        }
    }
}
pub(super) fn press_one(event: On<Activate>, buttons: Query<(&One, &Of)>, mut commands: Commands, mut transport: ResMut<humanoid::Transport>) {
    let Ok((what, of)) = buttons.get(event.entity) else { return };
    let (what, of) = (what.clone(), of.clone());
    let int = |n: usize| PropertyValue::Int(n as i64);
    let call: Call = match what {
        One::Unlabel(label) => (cuts::labels::CutLabelOp::ID, vec![("remove", PropertyValue::String(label.into()))]),
        One::Tick(line) => (cuts::notes::CutNoteOp::ID, vec![("tick", int(line))]),
        One::Remove(line) => (cuts::notes::CutNoteOp::ID, vec![("remove", int(line))]),
        One::Frame(frame) => {
            transport.0 = false;
            (ApplyCutOp::ID, vec![("frame", int(frame as usize))])
        }
    };
    let key = if call.0 == ApplyCutOp::ID { "name" } else { "cut" };
    commands.queue(move |w: &mut World| run_for(w, &of, key, call));
}

/// Another text in a field, from its first line on. The cursor has to go there too: behind the end of a shorter text, the next key would end the editor.
pub(super) fn replace(field: &mut EditableText, words: &str) {
    field.clear();
    field.editor_mut().set_text(words);
}
/// Keep the field at the note of the active cut, and write what was typed when the field is left or Enter is pressed.
pub(super) fn note(
    mut commands: Commands,
    rows: Query<Entity, Added<NoteRow>>,
    mut fields: Query<(Entity, &mut NoteField, &mut EditableText)>,
    cuts: Query<&IlTeatrinoCut>,
    active: Res<ActiveCutState>,
    focus: Option<Res<InputFocus>>,
    keys: Option<Res<ButtonInput<KeyCode>>>,
) {
    for row in &rows {
        let frame = commands.spawn_scene(bsn! { @FeathersTextInputContainer }).insert(ChildOf(row)).id();
        commands.spawn_scene(bsn! { @FeathersTextInput }).insert((NoteField::default(), ChildOf(frame)));
    }
    let cut = cuts.iter().find(|c| Some(&c.name) == active.cut_name.as_ref());
    for (e, mut field, mut text) in &mut fields {
        let focused = focus.as_ref().is_some_and(|f| f.get() == Some(e));
        let enter = focused && keys.as_ref().is_some_and(|k| k.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]));
        let left = field.focused && !focused;
        if field.focused != focused {
            field.focused = focused;
        }
        let typed = text.value().to_string();
        if (enter || left) && typed != field.note && !field.cut.is_empty() {
            // It goes to the cut that it was typed for, also if another one is on screen by now.
            field.note.clone_from(&typed);
            let changes = json!({"cut": {"notes": typed}}).to_string();
            let words = |s: &str| PropertyValue::String(s.to_owned().into());
            let call: Call = (cuts::change::CutChangeOp::ID, vec![("cut", words(&field.cut)), ("changes", words(&changes))]);
            commands.queue(move |w: &mut World| run(w, "Edit note", vec![call]));
            continue;
        }
        let (name, note) = cut.map_or(("", ""), |c| (&c.name, &c.notes));
        // What is typed stays until it is written, also if another cut comes on screen.
        let busy = focused && (field.cut == name || typed != field.note);
        if (field.cut != name || field.note != note) && !busy {
            replace(&mut text, note);
            field.cut = name.to_owned();
            field.note = note.to_owned();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_button_names_its_take() {
        assert_eq!(label(3, false, 1, false), "Take 3");
        assert_eq!(label(3, false, 1, true), "Take 3, scene changed");
        assert_eq!(label(3, true, 2, false), "Chosen: Take 3, 2 photos");
        assert_eq!(label(4, false, 0, false), "Take 4, no photo");
    }

    #[test]
    fn marks_belong_to_their_cut_and_not_to_its_name() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::world_serialization::WorldSerializationPlugin, bevy::scene::ScenePlugin))
            .init_asset::<Font>()
            .init_asset::<Image>()
            .insert_resource(ActiveCutState { cut_name: Some("a".into()), t: 0. })
            .add_systems(Update, refresh);
        let w = app.world_mut();
        let takes = Takes { takes: [("1".to_owned(), r#"{"photos":[{}]}"#.to_owned())].into(), ..default() };
        // It is found first, because its kind of entity is older.
        let imported = w.spawn((IlTeatrinoCut { name: "other".into(), ..default() }, stage::core_eval::ImportedCut)).id();
        let cut = w.spawn((IlTeatrinoCut { name: "a".into(), ..default() }, takes)).id();
        let gone = w.spawn_empty().id();
        let list = w.spawn((TakeList::default(), Node::default())).id();
        let shown = |app: &mut App, of: Entity| {
            app.insert_resource(cuts::compare::Marks { cut: Some(of), all: [(1, vec!["moved".into()])].into(), ..default() });
            app.update();
            app.world().get::<TakeList>(list).unwrap().0.as_ref().unwrap()[0].1.clone()
        };
        assert_eq!(shown(&mut app, gone), "Take 1");
        assert_eq!(shown(&mut app, cut), "Take 1, scene changed");
        // For a moment, there are two after the first change of a cut from a manifest. The one in the document counts.
        app.world_mut().entity_mut(imported).insert(IlTeatrinoCut { name: "a".into(), ..default() });
        assert_eq!(shown(&mut app, cut), "Take 1, scene changed");
    }

    #[test]
    fn a_shorter_text_takes_the_cursor_along() {
        use bevy::text::{FontCx, LayoutCx, TextEdit};
        let (mut fonts, mut layouts, mut clipboard) = (FontCx::default(), LayoutCx::default(), bevy::clipboard::Clipboard::default());
        let mut field = EditableText::new("a long note");
        let mut apply = |field: &mut EditableText| field.apply_pending_edits(&mut fonts, &mut layouts, &mut clipboard, |_| true);
        field.queue_edit(TextEdit::TextEnd(false));
        apply(&mut field);
        replace(&mut field, "é");
        field.queue_edit(TextEdit::Insert("b".into()));
        apply(&mut field);
        // Without a font, start and end are the same place.
        assert_eq!(field.value().to_string().chars().count(), 2);
    }

    #[test]
    fn words_and_buttons_are_for_the_cut_that_they_were_made_for() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::world_serialization::WorldSerializationPlugin, bevy::scene::ScenePlugin))
            .init_asset::<Font>()
            .init_asset::<Image>()
            .init_resource::<cut_selector::Wanted>()
            .insert_resource(ActiveCutState { cut_name: Some("a".into()), t: 0. })
            .add_systems(Update, (fields, about));
        let w = app.world_mut();
        for (name, id) in [("a", 5), ("b", 6)] {
            w.spawn((jackdaw_extension::scene::SceneNodeId(id), IlTeatrinoCut { name: name.into(), notes: format!("[ ] of {name} @3"), ..default() }));
        }
        let col = w.spawn(Node::default()).id();
        field(&mut w.commands(), col, "New", Field::Tick);
        w.spawn((About::default(), Node::default(), ChildOf(col)));
        w.flush();
        (0..3).for_each(|_| app.update());
        let field = app.world_mut().query_filtered::<Entity, With<Field>>().single(app.world()).unwrap();
        let typed_for = |app: &App| app.world().get::<Of>(field).unwrap().0.clone().unwrap();
        let buttons = |app: &mut App| app.world_mut().query_filtered::<&Of, With<One>>().iter(app.world()).map(|o| o.0.clone().unwrap()).collect::<Vec<_>>();
        assert_eq!((typed_for(&app), buttons(&mut app)), ("5".into(), vec!["5".to_owned(); 3]));
        app.world_mut().get_mut::<EditableText>(field).unwrap().editor_mut().set_text("fix");
        app.update();
        app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some("b".into());
        (0..2).for_each(|_| app.update());
        assert_eq!((typed_for(&app), buttons(&mut app)), ("5".into(), vec!["6".to_owned(); 3]));
        // An empty field is for the cut on screen.
        app.world_mut().get_mut::<EditableText>(field).unwrap().clear();
        app.update();
        assert_eq!(typed_for(&app), "6");
        // The first cut is gone, and another one has its id as its name.
        let w = app.world_mut();
        w.init_resource::<acting::Form>();
        let (a, b) = (w.query::<(Entity, &IlTeatrinoCut)>().iter(w).map(|(e, _)| e).collect::<Vec<_>>(), "5");
        w.despawn(a[0]);
        w.get_mut::<IlTeatrinoCut>(a[1]).unwrap().name = b.into();
        let tick = |w: &mut World, of: Of| {
            w.resource_mut::<acting::Form>().note.clear();
            run_for(w, &of, "cut", (cuts::notes::CutNoteOp::ID, vec![("tick", PropertyValue::Int(1))]));
            w.resource::<acting::Form>().note.clone()
        };
        let gone = "The cut that this was for is gone";
        assert_eq!(tick(w, Of(Some(b.into()), true)), gone);
        // The same for one of an imported scene, which has no id.
        w.entity_mut(a[1]).remove::<jackdaw_extension::scene::SceneNodeId>().insert(stage::core_eval::ImportedCut);
        assert_eq!(tick(w, Of(Some(b.into()), true)), gone);
        // And the other way round: a name that is the id of another cut by now.
        w.get_mut::<IlTeatrinoCut>(a[1]).unwrap().name = "c".into();
        w.entity_mut(a[1]).insert(jackdaw_extension::scene::SceneNodeId(5));
        assert_eq!(tick(w, Of(Some(b.into()), false)), "5 is also the id of another cut, so rename one of them");
        assert!(tick(w, Of(Some("x".into()), false)).contains("there is no cut x"));
        assert_eq!(w.get::<IlTeatrinoCut>(a[1]).unwrap().notes, "[ ] of b @3");
    }
}
