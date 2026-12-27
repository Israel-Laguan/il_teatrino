//! What the three windows are made of: a column that scrolls, a line for refusals below it, cards, and loud and quiet buttons.
use super::*;
use bevy::text::LineBreak;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::ToggleChecked;
use jackdaw_extension::op::OperatorWarnings;
use jackdaw_extension::ui::{ButtonVariant, InspectorCardOpts, spawn_inspector_card};

/// Jackdaw does not hand its theme colours to extensions, so these are copies of them.
pub(super) const MUTED: Color = Color::srgb(0.659, 0.659, 0.659);
pub(super) const WARNING: Color = Color::srgb(0.92, 0.75, 0.28);
const ON: Color = Color::srgb(0.894, 0.894, 0.906);
const OFF: Color = Color::srgb(0.4, 0.4, 0.42);
const BORDER: Color = Color::srgb(0.275, 0.278, 0.298);
const REFUSED: [Color; 2] = [Color::srgb(0.353, 0.153, 0.188), Color::srgb(1., 0.702, 0.741)];

/// A window: `column` goes on the part that scrolls. What the last command refused stands below it, where it moves no button.
pub(super) fn window(window: &mut ChildSpawner, column: impl Bundle) {
    let column_node =
        Node { flex_direction: FlexDirection::Column, row_gap: px(6), padding: UiRect::all(px(8)), width: percent(100), flex_grow: 1., ..default() };
    window.spawn(Node { flex_direction: FlexDirection::Column, width: percent(100), height: percent(100), ..default() }).with_children(|all| {
        all.spawn((column, Node { flex_basis: px(0), min_height: px(0), overflow: Overflow::scroll_y(), ..column_node }));
        all.spawn((Band, Node { display: Display::None, flex_shrink: 0., padding: UiRect::axes(px(8), px(4)), ..default() }, BackgroundColor(REFUSED[0])))
            .with_child((Text::new(""), small(), TextColor(REFUSED[1]), acting::Line::Note));
    });
}
/// The line for refusals. It is only there if it says something.
#[derive(Component)]
pub(super) struct Band;
/// A text that takes no room while it is empty.
#[derive(Component)]
pub(super) struct Gap;
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub(super) fn close_gaps(
    changed: Query<(Entity, &Text, Has<Gap>, Option<&ChildOf>), Changed<Text>>,
    bands: Query<(), With<Band>>,
    mut nodes: Query<&mut Node, Or<(With<Gap>, With<Band>)>>,
) {
    for (text, words, gap, parent) in &changed {
        let of = if gap { Some(text) } else { parent.map(ChildOf::parent).filter(|p| bands.contains(*p)) };
        let Some(of) = of else { continue };
        let display = if words.0.is_empty() { Display::None } else { Display::Flex };
        if let Ok(mut node) = nodes.get_mut(of)
            && node.display != display
        {
            node.display = display;
        }
    }
}

pub(super) fn small() -> TextFont {
    TextFont { font_size: FontSize::Px(12.), ..default() }
}
pub(super) fn text(commands: &mut Commands, parent: Entity, words: &str) -> Entity {
    commands.spawn((Text::new(words), small(), ChildOf(parent))).id()
}
/// A line that a system fills. It is gone while it is empty.
pub(super) fn line(commands: &mut Commands, parent: Entity, color: Color, tag: impl Bundle) {
    commands.spawn((Text::new(""), small(), TextColor(color), Gap, Node { display: Display::None, ..default() }, tag, ChildOf(parent)));
}
pub(super) fn wrapping() -> Node {
    Node { flex_wrap: FlexWrap::Wrap, align_items: AlignItems::Center, column_gap: px(4), row_gap: px(4), ..default() }
}
pub(super) fn row(commands: &mut Commands, parent: Entity) -> Entity {
    commands.spawn((wrapping(), ChildOf(parent))).id()
}
/// The name of a row, as wide as those of Jackdaw's own fields.
pub(super) fn label(commands: &mut Commands, parent: Entity, words: &str) {
    commands.spawn((
        Text::new(words),
        TextFont { font_size: FontSize::Px(11.), ..default() },
        TextColor(MUTED),
        Node { min_width: px(64), flex_shrink: 0., ..default() },
        ChildOf(parent),
    ));
}

/// A card that opens and closes. Returns what goes in it.
pub(super) fn card(commands: &mut Commands, parent: Entity, title: &str, collapsed: bool) -> Entity {
    build(commands, parent, title, collapsed).body
}
/// The same with words at the right end of its header, which `status` marks. They are seen while the card is closed too.
pub(super) fn card_with(commands: &mut Commands, parent: Entity, title: &str, collapsed: bool, words: &str, status: impl Bundle) -> Entity {
    let card = build(commands, parent, title, collapsed);
    // The title keeps its room. What does not fit of the words is cut off.
    let node = Node { flex_grow: 1000., flex_basis: px(0), min_width: px(0), justify_content: JustifyContent::End, overflow: Overflow::clip_x(), ..default() };
    let slot = commands.spawn((node, ChildOf(card.header))).id();
    let font = TextFont { font_size: FontSize::Px(11.), ..default() };
    commands.spawn((Text::new(words), font, TextLayout { linebreak: LineBreak::NoWrap, ..default() }, TextColor(MUTED), status, ChildOf(slot)));
    if let Some(disclosure) = card.disclosure {
        // Jackdaw opens it by its title only.
        commands.entity(slot).observe(move |_: On<PointerClick>, mut commands: Commands| commands.trigger(ToggleChecked { entity: disclosure }));
    }
    card.body
}
fn build(commands: &mut Commands, parent: Entity, title: &str, collapsed: bool) -> jackdaw_extension::ui::InspectorCardEntities {
    let opts = InspectorCardOpts { icon: None, removable: false, collapsible: true, collapsed };
    let card = spawn_inspector_card(commands, parent, title, &Handle::default(), opts);
    // In a column that scrolls, a card would rather be squeezed than leave the window.
    commands.entity(card.section).entry::<Node>().and_modify(|mut node| node.flex_shrink = 0.);
    commands.entity(card.body).entry::<Node>().and_modify(|mut node| node.row_gap = px(4));
    card
}

/// The one button of a card that most people want.
pub(super) fn main(props: ButtonProps) -> impl Bundle {
    button(props.with_variant(ButtonVariant::Primary))
}
/// Every other button that does something. Those that show a choice are plain buttons with a mark.
pub(super) fn quiet(props: ButtonProps) -> impl Bundle {
    (button(props.with_variant(ButtonVariant::Ghost)), Quiet, BorderColor::all(BORDER))
}
#[derive(Component)]
pub(super) struct Quiet;
pub(super) fn outline(add: On<Add<Quiet>>, mut nodes: Query<&mut Node>) {
    if let Ok(mut node) = nodes.get_mut(add.entity) {
        node.border = UiRect::all(px(1));
    }
}
/// A button that cannot be pressed all the time.
#[derive(Component, Default)]
pub(super) struct Dims;
/// Let such a button be pressed only while this is true.
pub(super) fn enable(commands: &mut Commands, button: Entity, off: bool, on: bool) {
    if off && on {
        commands.entity(button).remove::<InteractionDisabled>();
    } else if !off && !on {
        commands.entity(button).insert(InteractionDisabled);
    }
}
/// Jackdaw's look for that is brighter than a quiet button, so only the words get dark here.
pub(super) fn dim(buttons: Query<(Entity, Has<InteractionDisabled>), With<Dims>>, below: Query<&Children>, mut words: Query<&mut TextColor>) {
    for (button, off) in &buttons {
        let color = TextColor(if off { OFF } else { ON });
        for e in below.iter_descendants(button) {
            if let Ok(mut now) = words.get_mut(e) {
                now.set_if_neq(color);
            }
        }
    }
}
/// Buttons for operators that need nothing but the selection and the active cut.
macro_rules! operators {
    ($commands:expr, $row:expr, $($op:ty),+ $(,)?) => {
        $( $commands.spawn((kit::quiet(ButtonProps::from_operator::<$op>()), kit::Listens, ChildOf($row))); )+
    };
}
pub(super) use operators;

/// Jackdaw calls the operator of such a button, and only the log has its reason. So the window listens for it.
#[derive(Component)]
pub(super) struct Listens;
/// For how many more frames the window listens.
#[derive(Resource, Default)]
pub(super) struct Listening(u8);
pub(super) fn listen(
    event: On<Activate>,
    buttons: Query<(), With<Listens>>,
    warnings: Option<ResMut<OperatorWarnings>>,
    mut left: ResMut<Listening>,
    mut form: ResMut<acting::Form>,
) {
    if buttons.contains(event.entity) {
        // The operator runs after this. What is there now is from an earlier one.
        warnings.into_iter().for_each(|mut w| w.0.clear());
        form.note.clear();
        left.0 = 4;
    }
}
pub(super) fn hear(warnings: Option<ResMut<OperatorWarnings>>, mut left: ResMut<Listening>, mut form: ResMut<acting::Form>) {
    let Some(mut warnings) = warnings else { return };
    if left.0 == 0 {
        return;
    }
    left.0 -= 1;
    if !warnings.0.is_empty() {
        form.note = acting::actions::note(true, &std::mem::take(&mut warnings.0));
        left.0 = 0;
    }
}

/// A name for a button. The end of a long one often tells two of them apart, so its middle is left out.
pub(super) fn short(name: &str) -> String {
    const LONG: usize = 44;
    let count = name.chars().count();
    if count <= LONG {
        return name.to_owned();
    }
    let part = |from: usize, len: usize| name.chars().skip(from).take(len).collect::<String>();
    format!("{}...{}", part(0, 28).trim_end(), part(count - 13, 13).trim_start())
}
/// Words with the files of the project named from its folder, because a whole path fills several lines.
pub(super) fn near(words: &str, scene: Option<&str>) -> String {
    let photos = scene.and_then(|s| capture::project_folder(s, "photos"));
    let project = photos.as_deref().and_then(std::path::Path::parent).and_then(std::path::Path::parent);
    match project.map(|p| p.display().to_string()).filter(|p| !p.is_empty()) {
        Some(project) => words.replace(&format!("{project}{}", std::path::MAIN_SEPARATOR), ""),
        None => words.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_keep_both_ends_and_files_lose_the_project() {
        let name = "A very long name of a cut in which the old friend walks slowly to the window";
        assert_eq!(short(name), "A very long name of a cut in...to the window");
        assert_eq!(short(&"é".repeat(44)), "é".repeat(44));
        assert_eq!(short(&"é".repeat(45)).chars().count(), 44);
        let scene = std::path::Path::new("/films/one/assets/scenes/a.bsn").to_string_lossy().into_owned();
        assert_eq!(near("It is in /films/one/photos/a/a-1.png", Some(&scene)), "It is in photos/a/a-1.png");
        assert_eq!(near("It is in /tmp/a.png", Some(&scene)), "It is in /tmp/a.png");
        assert_eq!(near("/films/one/a.png", None), "/films/one/a.png");
    }

    #[test]
    fn empty_lines_take_no_room() {
        let mut app = App::new();
        app.add_systems(Update, close_gaps);
        let w = app.world_mut();
        let line = w.spawn((Text::new(""), Gap, Node::default())).id();
        let band = w.spawn((Band, Node::default())).id();
        let words = w.spawn((Text::new(""), ChildOf(band))).id();
        let other = w.spawn((Text::new(""), Node::default(), ChildOf(line))).id();
        let shown = |app: &App| [line, band, other].map(|e| app.world().get::<Node>(e).unwrap().display == Display::Flex);
        app.update();
        assert_eq!(shown(&app), [false, false, true]);
        for e in [line, words] {
            app.world_mut().get_mut::<Text>(e).unwrap().0 = "x".into();
        }
        app.update();
        assert_eq!(shown(&app), [true; 3]);
    }

    #[test]
    fn a_refusal_of_a_jackdaw_button_is_shown_once() {
        let mut app = App::new();
        app.init_resource::<Listening>().init_resource::<acting::Form>().init_resource::<OperatorWarnings>().add_systems(Update, hear);
        let say = |app: &mut App| app.world_mut().resource_mut::<OperatorWarnings>().0.push("il-teatrino wave: no actor".into());
        let note = |app: &App| app.world().resource::<acting::Form>().note.clone();
        say(&mut app);
        app.update();
        assert_eq!(note(&app), "");
        app.world_mut().resource_mut::<Listening>().0 = 4;
        app.update();
        assert_eq!(note(&app), "no actor");
        say(&mut app);
        app.update();
        assert_eq!(note(&app), "no actor");
        assert_eq!(app.world().resource::<OperatorWarnings>().0.len(), 1);
    }
}
