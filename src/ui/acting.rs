//! The Acting window: face, eyes, hands and grips of the selected actor at the playhead. Every control calls an operator, so each
//! change is one undo step, and MCP can do the same.
use super::*;
use bevy::feathers::controls::{FeathersNumberInput, FeathersSelect, NumberInputValue, OptionIndex, list_rows_from_strings};
use bevy::mesh::morph::MorphWeights;
use humanoid::{IlTeatrinoCharacter, RigBindings};
use il_teatrino_core::Gesture;
use il_teatrino_model::channels::{EXPRESSIONS, VISEMES};
use il_teatrino_model::face;
use jackdaw_extension::op::{OperatorWarnings, with_history_span};
use jackdaw_extension::scene::{GltfSource, PropertyValue, SceneNodeId};
use jackdaw_extension::ui::spawn_inspector_field_row;
use kit::{card, text};
use std::collections::HashMap;

pub(super) mod actions;
use actions::Action;
pub(super) use actions::press;

/// What the person has set for the next press of a button. Sliders of the actor itself do not wait for one.
#[derive(Resource)]
pub(super) struct Form {
    numbers: HashMap<&'static str, f32>,
    /// The chosen entry of each list.
    choices: HashMap<&'static str, usize>,
    /// Entries of the lists that depend on the scene.
    targets: Vec<Look>,
    /// Models of the project, by name and path, and the clips of the selected actor.
    actors: Vec<(String, String)>,
    props: Vec<(String, String)>,
    clips: Vec<String>,
    /// The node of the selected actor, and the clip that it plays.
    node: Option<String>,
    playing: Option<String>,
    /// Why the last command did nothing.
    pub(super) note: String,
}
impl Default for Form {
    fn default() -> Self {
        let numbers = [("weight", 1.), ("viseme weight", 0.7), ("gesture weight", 1.), ("gesture ease", 10.), ("head", 0.5), ("ease", 4.), ("follow", 10.)];
        let more = [("approach", 15.), ("strength", 1.), ("release", 10.), ("overlap", 5.), ("frames", 20.)];
        Self { numbers: numbers.into_iter().chain(more).collect(), choices: HashMap::new(), ..Self::empty() }
    }
}
impl Form {
    fn empty() -> Self {
        Self {
            numbers: HashMap::new(),
            choices: HashMap::new(),
            targets: vec![],
            actors: vec![],
            props: vec![],
            clips: vec![],
            node: None,
            playing: None,
            note: String::new(),
        }
    }
    /// The entries of a list that depends on the project.
    fn entries(&self, key: &str) -> Vec<String> {
        let names = |all: &[(String, String)]| all.iter().map(|(name, _)| name.clone()).collect();
        match key {
            "avatar" => names(&self.actors),
            "prop" => names(&self.props),
            _ => self.clips.clone(),
        }
    }
    fn number(&self, key: &str) -> f32 {
        self.numbers.get(key).copied().unwrap_or(0.)
    }
    fn choice(&self, key: &str) -> usize {
        self.choices.get(key).copied().unwrap_or(0)
    }
}
/// An entry of the list of targets.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Look {
    label: String,
    kind: &'static str,
    name: Option<String>,
}

pub(super) const SIDES: [&str; 3] = ["right", "left", "both"];
/// Faces have too many shapes for one list.
const SHAPES: [(&str, &[&str]); 4] =
    [("Brows, lids and cheeks", &["Brow", "Eye", "Cheek", "Nose"]), ("Mouth", &["Mouth"]), ("Jaw and tongue", &["Jaw", "Tongue"]), ("Speech", &[])];

#[derive(Component)]
pub(crate) struct Panel;
#[derive(Component)]
pub(super) enum Line {
    Actor,
    Note,
    Missing,
    Prop,
    /// Whether the actor is in the cut, for a closed card.
    Cast,
    /// Whether the face plays everything, for the same.
    Face,
}
/// A slider or number that waits for a button.
#[derive(Component, Clone, Copy)]
pub(super) struct Number(&'static str);
#[derive(Component, Clone, Copy)]
pub(super) struct Choice(&'static str);
/// A slider that shows the actor and changes it when it is let go.
#[derive(Component, Clone, Debug, PartialEq)]
pub(super) enum Live {
    Channel(String),
    Track(&'static str),
    Limit(&'static str),
}
/// Where the sliders for the shapes of a face go.
#[derive(Component)]
pub(super) struct Shapes(usize);
#[derive(Component)]
pub(super) struct Targets;
/// Where a list of the project goes.
#[derive(Component)]
pub(super) struct Entries(&'static str);

pub(crate) fn window(window: &mut ChildSpawner) {
    kit::window(window, Panel);
}

fn range(commands: &mut Commands, body: Entity, label: &str, [min, max]: [f32; 2], tag: impl Component) {
    let slot = spawn_inspector_field_row(commands, body, label);
    let digits = if max - min > 10. { 0 } else { 2 };
    commands
        .spawn_scene(bsn! {
            @FeathersSlider { @min: {min}, @max: {max} }
            SliderValue(0.0)
            Node { flex_grow: 1.0, min_width: px(90) }
        })
        .insert((tag, SliderPrecision(digits), ChildOf(slot)));
}
fn numbers(commands: &mut Commands, body: Entity, label: &str, keys: &[&'static str], form: &Form) {
    let slot = spawn_inspector_field_row(commands, body, label);
    commands.entity(slot).entry::<Node>().and_modify(|mut node| node.column_gap = px(4));
    for key in keys {
        let value = form.number(key);
        commands.spawn_scene(bsn! { @FeathersNumberInput Node { flex_grow: 1.0, min_width: px(44) } }).insert((
            Number(key),
            NumberInputValue::F32(value),
            ChildOf(slot),
        ));
    }
}
fn select(commands: &mut Commands, slot: Entity, key: &'static str, options: &[String], chosen: usize) {
    let options = options.to_vec();
    commands
        .spawn_scene(bsn! {
            @FeathersSelect { @options: {list_rows_from_strings(options, Some(chosen))}, @max_visible: 10usize }
            Node { flex_grow: 1.0 }
        })
        .insert((Choice(key), ChildOf(slot)));
}
fn list(commands: &mut Commands, body: Entity, label: &str, key: &'static str, options: &[&str], form: &Form) {
    let slot = spawn_inspector_field_row(commands, body, label);
    select(commands, slot, key, &options.iter().map(|o| (*o).to_owned()).collect::<Vec<_>>(), form.choice(key));
}
/// A list whose entries come later, from the project.
fn entries(commands: &mut Commands, body: Entity, label: &str, key: &'static str) {
    let slot = spawn_inspector_field_row(commands, body, label);
    commands.entity(slot).insert(Entries(key));
}
/// The main button of each card.
const MAIN: [Action; 5] = [Action::AddActor, Action::Expression, Action::Look, Action::Gesture, Action::PickUp];
fn buttons(commands: &mut Commands, body: Entity, actions: &[(&str, Action)]) {
    let row = kit::row(commands, body);
    for (label, action) in actions {
        let props = ButtonProps::new(*label);
        if MAIN.contains(action) {
            commands.spawn((kit::main(props), *action, ChildOf(row)));
        } else {
            commands.spawn((kit::quiet(props), *action, ChildOf(row)));
        }
    }
}

/// Fill a new window.
pub(super) fn build(mut commands: Commands, panels: Query<Entity, Added<Panel>>, form: Res<Form>) {
    for panel in &panels {
        let c = &mut commands;
        let line = text(c, panel, "Select an actor");
        c.entity(line).insert(Line::Actor);

        let body = kit::card_with(c, panel, "Actor", false, "", Line::Cast);
        entries(c, body, "Avatar", "avatar");
        buttons(c, body, &[("Add actor", Action::AddActor)]);
        entries(c, body, "Clip", "clip");
        buttons(c, body, &[("Set clip", Action::Clip), ("Put in this cut", Action::Put), ("Take out of this cut", Action::TakeOut)]);

        let body = kit::card_with(c, panel, "Face", false, "", Line::Face);
        list(c, body, "Expression", "preset", &EXPRESSIONS.iter().map(|e| e.0).collect::<Vec<_>>(), &form);
        range(c, body, "Strength", [0., 1.], Number("weight"));
        list(c, body, "Speech", "viseme", &VISEMES, &form);
        range(c, body, "Strength", [0., 1.], Number("viseme weight"));
        buttons(c, body, &[("Key expression", Action::Expression), ("Key speech", Action::Viseme), ("Remove expression key", Action::NoExpression)]);
        kit::line(c, body, kit::WARNING, Line::Missing);
        for (i, (title, _)) in SHAPES.iter().enumerate() {
            let shapes = card(c, body, title, true);
            c.entity(shapes).insert(Shapes(i));
        }

        let body = card(c, panel, "Eyes and gaze", false);
        let slot = spawn_inspector_field_row(c, body, "Look at");
        c.entity(slot).insert(Targets);
        numbers(c, body, "Point", &["look x", "look y", "look z"], &form);
        range(c, body, "Head turns", [0., 1.], Number("head"));
        numbers(c, body, "Eyes, head", &["ease", "follow"], &form);
        buttons(c, body, &[("Key look", Action::Look), ("Remove look key", Action::NoLook)]);
        let eyes = card(c, body, "Move the eyes from there", true);
        text(c, eyes, "From -1 to 1 of their range");
        for (label, track) in [
            ("Both, side", "gazeX"),
            ("Both, up", "gazeY"),
            ("Left, side", "gazeXL"),
            ("Left, up", "gazeYL"),
            ("Right, side", "gazeXR"),
            ("Right, up", "gazeYR"),
        ] {
            range(c, eyes, label, [-1., 1.], Live::Track(track));
        }
        let limits = card(c, body, "Limits in degrees", true);
        for (label, key) in [("Inward", "inward"), ("Outward", "outward"), ("Up", "up"), ("Down", "down")] {
            range(c, limits, label, [0., 60.], Live::Limit(key));
        }
        range(c, limits, "Converge", [0., 1.], Live::Limit("converge"));

        let body = card(c, panel, "Hands", true);
        list(c, body, "Hand", "hand", &SIDES, &form);
        list(c, body, "Gesture", "gesture", &Gesture::ALL.map(Gesture::name), &form);
        range(c, body, "Strength", [0., 1.], Number("gesture weight"));
        numbers(c, body, "Frames", &["gesture ease"], &form);
        buttons(c, body, &[("Key gesture", Action::Gesture), ("Remove gesture key", Action::NoGesture)]);
        let fingers = card(c, body, "Single fingers and wrist", true);
        list(c, fingers, "Finger", "finger", &il_teatrino_model::rig::DIGITS, &form);
        numbers(c, fingers, "Bend", &["base", "middle", "tip"], &form);
        numbers(c, fingers, "Spread, oppose", &["spread", "oppose"], &form);
        buttons(c, fingers, &[("Set finger", Action::Finger)]);
        numbers(c, fingers, "Wrist", &["flexion", "deviation", "twist"], &form);
        buttons(c, fingers, &[("Set wrist", Action::Wrist)]);

        let body = kit::card_with(c, panel, "Grips", true, "", Line::Prop);
        entries(c, body, "Prop", "prop");
        buttons(c, body, &[("Add prop", Action::AddProp), ("Remove prop", Action::NoProp)]);
        list(c, body, "Hand", "grip hand", &SIDES[..2], &form);
        range(c, body, "Strength", [0., 1.], Number("strength"));
        numbers(c, body, "Approach, leave", &["approach", "release"], &form);
        buttons(c, body, &[("Pick up", Action::PickUp), ("Hold", Action::Hold), ("Release", Action::Release), ("Hand over", Action::HandOver)]);
        text(c, body, "Lift the prop in front of the chest for the other hand");
        buttons(c, body, &[("Hold in front", Action::HoldUp), ("Hand over in front", Action::HandOverUp)]);
        numbers(c, body, "Move to", &["prop x", "prop y", "prop z"], &form);
        numbers(c, body, "Frames", &["frames"], &form);
        buttons(c, body, &[("Move prop", Action::Move)]);
    }
}

/// The channels that the face of an actor has, in the groups of the window.
fn shapes(channels: impl IntoIterator<Item = String>) -> [Vec<String>; 4] {
    let all: std::collections::BTreeSet<_> = channels.into_iter().collect();
    let mut out = [const { vec![] }; 4];
    for channel in all {
        let speech = VISEMES.contains(&channel.as_str());
        // The eyes have their own card.
        if channel.starts_with("EyeLook") || (!speech && face::known(&channel).is_none_or(|(_, k)| k != channel)) {
            continue;
        }
        if let Some(i) = if speech { Some(3) } else { SHAPES.iter().position(|(_, start)| start.iter().any(|s| channel.starts_with(s))) } {
            out[i].push(channel);
        }
    }
    out
}

/// Rebuild the sliders of the face and the list of targets when the actor or the scene changes.
#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub(super) fn arrange(
    mut commands: Commands,
    mut form: ResMut<Form>,
    actor: Query<(Entity, &RigBindings, Option<&RigProfile>), (With<Selected>, With<IlTeatrinoCharacter>)>,
    names: Query<(Entity, &Name, Has<IlTeatrinoCharacter>, Has<SceneNodeId>, Has<IlTeatrinoCut>)>,
    holders: Query<&MorphWeights>,
    meshes: Res<Assets<Mesh>>,
    groups: Query<(Entity, Ref<Shapes>)>,
    lists: Query<(Entity, Ref<Targets>)>,
    mut shown: Local<[Vec<String>; 4]>,
) {
    if groups.is_empty() {
        return;
    }
    let actor = actor.single().ok();
    let found = actor.map_or_else(Default::default, |(_, rig, profile)| {
        let profile = RigProfile::or_empty(profile);
        let faces = rig.faces.iter().filter_map(|e| meshes.get(holders.get(*e).ok()?.first_mesh()?)?.try_morph_target_names().ok()?);
        shapes(faces.flatten().map(|n| profile.channel(n).to_owned()))
    });
    for (e, group) in &groups {
        if shown[group.0] != found[group.0] || group.is_added() {
            commands.entity(e).despawn_children();
            for channel in &found[group.0] {
                range(&mut commands, e, channel, [0., 1.], Live::Channel(channel.clone()));
            }
        }
    }
    *shown = found;

    let own = actor.map(|a| a.0);
    let unique = |name: &str| names.iter().filter(|(_, n, ..)| n.as_str() == name).count() == 1;
    let mut others: Vec<_> = names
        .iter()
        .filter(|(e, n, person, node, cut)| (*person || *node) && !cut && Some(*e) != own && unique(n))
        .map(|(_, n, person, ..)| (!person, n.to_string()))
        .collect();
    others.sort();
    let entry = |label: String, kind, name: Option<&String>| Look { label, kind, name: name.cloned() };
    let mut targets = vec![entry("Camera".into(), "camera", None), entry("Own prop".into(), "prop", None)];
    for (object, name) in &others {
        if *object {
            targets.push(entry(name.clone(), "object", Some(name)));
        } else {
            targets.push(entry(format!("{name}: eyes"), "eyes", Some(name)));
            targets.push(entry(format!("{name}: prop"), "prop", Some(name)));
        }
    }
    targets.extend([entry("Point below".into(), "point", None), entry("Nothing (clip)".into(), "none", None)]);
    let changed = targets != form.targets;
    if changed {
        // The same entry stays chosen.
        let kept = form.targets.get(form.choice("target")).and_then(|old| targets.iter().position(|t| t == old)).unwrap_or(0);
        form.choices.insert("target", kept);
        form.targets = targets;
    }
    for (e, list) in &lists {
        if changed || list.is_added() {
            commands.entity(e).despawn_children();
            let labels: Vec<_> = form.targets.iter().map(|t| t.label.clone()).collect();
            select(&mut commands, e, "target", &labels, form.choice("target"));
        }
    }
}

/// Fill the lists with the models of the project and the clips of the actor.
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub(super) fn shelves(
    mut commands: Commands,
    mut form: ResMut<Form>,
    library: Res<cast::Library>,
    actor: Query<(&SceneNodeId, &IlTeatrinoCharacter, Option<&Shown<IlTeatrinoCharacter>>, Option<&RigBindings>, Option<&GltfSource>), With<Selected>>,
    lists: Query<(Entity, Ref<Entries>)>,
) {
    if lists.is_empty() {
        return;
    }
    let actor = actor.single().ok();
    let node = actor.map(|a| cuts::key(a.0));
    let shelf = &library.shelf;
    // The model can also be on a child of the actor. Its bindings know the folder.
    let clips = actor.map(|(_, c, _, rig, source)| {
        let model = source.map(|s| s.path.as_str());
        let folder = rig.map_or_else(|| model.map_or("", crate::asset_paths::directory), |r| &r.asset_dir);
        shelf.clips_of(folder, model, &c.family)
    });
    let clips = clips.unwrap_or_default();
    let playing = actor.map(|(_, own, shown, ..)| shown.map_or(&own.clip, |s| &s.clip).clone());
    // A choice that waits for its button stays, until undo, another cut or another command changes what plays.
    let other = form.node != node || form.playing != playing;
    let changed = [("avatar", form.actors != shelf.actors), ("prop", form.props != shelf.props), ("clip", form.clips != clips || other)];
    if changed.iter().any(|c| c.1) {
        // Names change when another model gets the same one, so models are found again by their files.
        let models = |form: &Form, key| if key == "avatar" { form.actors.clone() } else { form.props.clone() };
        let old = ["avatar", "prop"].map(|key| (key, models(&form, key).get(form.choice(key)).map(|m| m.1.clone())));
        // Another actor starts with its own clip, and a new file does not touch a choice that waits.
        let clip = form.clips.get(form.choice("clip")).filter(|c| !other && clips.contains(c)).cloned().or_else(|| playing.clone());
        form.actors.clone_from(&shelf.actors);
        form.props.clone_from(&shelf.props);
        form.clips = clips;
        form.node = node;
        form.playing = playing;
        for (key, value) in old.into_iter().chain([("clip", clip)]) {
            if changed.contains(&(key, true)) {
                let all = if key == "clip" { form.clips.clone() } else { models(&form, key).into_iter().map(|m| m.1).collect() };
                let at = all.iter().position(|e| Some(e) == value.as_ref()).unwrap_or(0);
                form.choices.insert(key, at);
            }
        }
    }
    for (e, list) in &lists {
        if changed.contains(&(list.0, true)) || list.is_added() {
            commands.entity(e).despawn_children();
            let names = form.entries(list.0);
            if names.is_empty() {
                let words = match list.0 {
                    "clip" => "No clips. Choose an actor that has some beside its model",
                    "prop" => "No props in the project",
                    _ => "No actors in the project",
                };
                text(&mut commands, e, words);
            } else {
                select(&mut commands, e, list.0, &names, form.choice(list.0));
            }
        }
    }
}

/// Show the actor at the playhead.
#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub(super) fn refresh(
    mut commands: Commands,
    form: Res<Form>,
    actor: Query<
        (&Name, Option<&performance::Score>, Option<&Shown<IlTeatrinoTrack>>, Option<&IlTeatrinoTrack>, Option<&SceneNodeId>),
        (With<Selected>, With<IlTeatrinoCharacter>),
    >,
    cuts: Query<&IlTeatrinoCut>,
    state: Res<ActiveCutState>,
    stage: Res<cuts::OnStage>,
    mut lines: Query<(&Line, &mut Text)>,
    waiting: Query<(Entity, &Number, &SliderValue, &SliderDragState)>,
    live: Query<(Entity, &Live, &SliderValue, &SliderDragState)>,
) {
    if lines.is_empty() {
        return;
    }
    let actor = actor.single().ok();
    let last = cuts.iter().find(|c| Some(&c.name) == state.cut_name.as_ref()).map(|c| c.duration_frames.saturating_sub(1));
    let frame = (state.t * last.unwrap_or(0) as f32).round();
    // The actor plays only in its own cut.
    let score = actor.filter(|a| a.2.is_some_and(|t| Some(&t.cut) == state.cut_name.as_ref())).and_then(|a| a.1);
    let here = |track: Option<&Shown<IlTeatrinoTrack>>| track.is_some_and(|t| Some(&t.cut) == state.cut_name.as_ref());
    for (line, mut text) in &mut lines {
        let words = match line {
            Line::Cast => match (actor, last) {
                (Some(a), Some(_)) if here(a.2) => "in this cut".into(),
                (Some(_), Some(_)) => "does not play in this cut".into(),
                _ => String::new(),
            },
            Line::Actor => match (actor, last) {
                (None, _) => "Select an actor".into(),
                (Some(_), None) => "Choose a cut".into(),
                (Some((name, _, None, Some(own), id)), Some(_)) if own.cut == cuts::EVERYWHERE && stage.value(id, cuts::SHOWN) != Some(false.into()) => {
                    format!("{name} stands still in this cut. Press Put in this cut to let it play")
                }
                (Some((name, _, track, ..)), Some(_)) if track.is_none_or(|t| Some(&t.cut) != state.cut_name.as_ref()) => {
                    format!("{name} is not in this cut. Press Put in this cut")
                }
                (Some((name, ..)), Some(last)) => format!("{name}, frame {frame} of {last}"),
            },
            Line::Note => form.note.clone(),
            Line::Prop => match score.and_then(|s| s.grip.as_ref()) {
                Some(grip) => grip.path.rsplit('/').next().unwrap_or_default().to_owned(),
                None => "No prop. Choose one and press Add prop".into(),
            },
            Line::Missing | Line::Face => continue,
        };
        text.set_if_neq(Text(words));
    }
    for (e, key, now, drag) in &waiting {
        let to = form.number(key.0);
        if !drag.dragging && now.0 != to {
            commands.entity(e).insert(SliderValue(to));
        }
    }
    for (e, key, now, drag) in &live {
        let to = match key {
            Live::Channel(k) => score.map_or(0., |s| s.get(k, frame)),
            Live::Track(k) => score.map_or(0., |s| s.get(k, frame)),
            Live::Limit(k) => score.map_or_else(Default::default, performance::Score::gaze_limits).get(k),
        };
        if !drag.dragging && now.0 != to {
            commands.entity(e).insert(SliderValue(to));
        }
    }
}
/// Say what the face cannot play, when the actor or its performance changes.
pub(super) fn missing(w: &mut World, mut shown: Local<Option<Entity>>) {
    let mut lines = w.query::<(&Line, Entity)>();
    let mut of = |wanted: fn(&Line) -> bool| lines.iter(w).find(|(l, _)| wanted(l)).map(|l| l.1);
    let [Some(line), Some(short)] = [of(|l| matches!(l, Line::Missing)), of(|l| matches!(l, Line::Face))] else { return };
    let mut actors = w.query_filtered::<(Entity, Ref<Shown<IlTeatrinoCharacter>>, Ref<RigBindings>, Option<Ref<performance::Score>>), With<Selected>>();
    let found = actors.single(w).ok().map(|(e, c, rig, score)| (e, c.is_changed() || rig.is_changed() || score.is_some_and(|s| s.is_changed())));
    let now = found.map(|f| f.0);
    let same = std::mem::replace(&mut *shown, now) == now;
    if same && found.is_some_and(|(_, changed)| !changed) && w.get::<Text>(short).is_some_and(|t| !t.0.is_empty()) {
        return;
    }
    let missing = found.map(|(e, _)| performance::missing(w, e));
    let words = missing.as_ref().filter(|m| !m.is_empty()).map(|m| format!("Cannot play: {}", m.join("; "))).unwrap_or_default();
    let brief = match missing {
        None => "",
        Some(m) if m.is_empty() => "plays everything that is keyed",
        Some(_) => "cannot play everything that is keyed",
    };
    for (line, words) in [(line, words), (short, brief.into())] {
        if let Some(mut text) = w.get_mut::<Text>(line) {
            text.set_if_neq(Text(words));
        }
    }
}

/// A slider or number has moved.
pub(super) fn moved(
    event: On<ValueChange<f32>>,
    waiting: Query<(&Number, Has<SliderValue>)>,
    live: Query<&Live>,
    mut form: ResMut<Form>,
    mut commands: Commands,
) {
    if let Ok((key, slider)) = waiting.get(event.source) {
        form.numbers.insert(key.0, event.value);
        // Neither control changes its own value.
        if slider {
            commands.entity(event.source).insert(SliderValue(event.value));
        } else {
            commands.entity(event.source).insert(NumberInputValue::F32(event.value));
        }
        return;
    }
    let Ok(live) = live.get(event.source).cloned() else { return };
    commands.entity(event.source).insert(SliderValue(event.value));
    // One change for each drag.
    if event.is_final {
        let value = f64::from(event.value);
        commands.queue(move |w: &mut World| actions::run(w, "Acting", actions::live(&live, value)));
    }
}
pub(super) fn chosen(event: On<ValueChange<Entity>>, lists: Query<&Choice>, rows: Query<&OptionIndex>, mut form: ResMut<Form>) {
    if let (Ok(list), Ok(row)) = (lists.get(event.source), rows.get(event.value)) {
        form.choices.insert(list.0, row.0);
    }
}

#[cfg(test)]
mod tests;
