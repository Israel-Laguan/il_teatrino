//! The Compare window: two takes side by side, and settings of a cut for other cuts. Every button calls an operator, as MCP does.
use super::*;
use acting::actions::run;
use cuts::compare::{Files, Marks, TakeCompareOp};
use cuts::spread::{self, CutSpreadOp};
use cuts::takes::{TakeChooseOp, Takes};
use cuts::{CutSettings, key};
use jackdaw_extension::scene::{PropertyValue, SceneNodeId};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Settings that belong together get one button.
const CAMERA: [(&str, &str, &[&str]); 5] = [
    ("Camera at the start", "cut", &["start_eye", "start_target", "start_fov"]),
    ("Camera at the end", "cut", &["end_eye", "end_target", "end_fov"]),
    ("Length", "cut", &["duration_frames"]),
    ("Lens", "lens", &["start_focal_length_mm", "end_focal_length_mm", "start_sensor_height_mm", "end_sensor_height_mm", "start_roll_deg", "end_roll_deg"]),
    (
        "Camera that follows",
        "lens",
        &["follow_entity", "follow_offset", "follow_look_offset", "follow_look_entity", "shake_amplitude_m", "shake_roll_deg", "shake_frequency_hz", "seed"],
    ),
];
/// The most lines of one list. MCP has all of them.
const LINES: usize = 40;

#[derive(Component)]
pub(super) struct Panel;
pub(crate) fn window(window: &mut ChildSpawner) {
    kit::window(window, Panel);
}

/// The lines of a list and the code to confirm it, or why there is none.
type Listed = Result<(Vec<String>, String), String>;
/// What can be moved or deleted with the code, and what cannot because it is used again.
type FileList = Result<(Vec<String>, String, Vec<String>, u64), String>;
/// What someone chose in the window.
#[derive(Resource, Default)]
pub(super) struct View {
    cut: Option<Entity>,
    /// The takes on the left and on the right, if they were chosen here.
    sides: [Option<u32>; 2],
    /// Places in [`CAMERA`].
    camera: BTreeSet<usize>,
    /// Settings by the id of their node.
    nodes: BTreeSet<(String, String)>,
    to: BTreeSet<Entity>,
    /// What would change, with the code for it, or why nothing can.
    list: Option<Listed>,
    /// The file of the scene. Lists of files are about it.
    scene: Option<String>,
    /// Unused files and those in the trash, with the code for them, or why there is no list.
    files: [Option<FileList>; 2],
    drawn: Vec<Item>,
    /// The pictures on screen. None for one that cannot be read.
    pictures: BTreeMap<Photo, Option<Handle<Image>>>,
    /// The cards that are open or closed, by their key, if someone changed them.
    cards: BTreeMap<&'static str, bool>,
    /// The takes that are not hidden, and what they were read from. Reading many takes again and again would be slow.
    visible: (Takes, Vec<u32>),
    next: f32,
}
/// One row of the window. It is only built again if something in it is new.
#[derive(Clone, PartialEq, Debug)]
enum Item {
    /// What follows is in this card: its key, its title and the words in its header.
    Card(&'static str, String, String),
    Text(String),
    Warning(String),
    Buttons(Vec<(String, Option<bool>, Act)>),
    /// The same, with a name before them.
    Named(String, Vec<(String, Option<bool>, Act)>),
    /// The button of a card that most people want.
    Main(String, Act),
    Sides([Side; 2]),
    Picture(Photo),
}
/// Cards that start closed.
const CLOSED: [&str; 2] = ["sheet", "files"];
/// What a card has in it, to find out whether it is open before it is built again.
#[derive(Component)]
pub(super) struct Body(&'static str);
/// A photo as it is on the disk. Another program can put another one at the same path.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
struct Photo {
    path: String,
    bytes: u64,
    written: Option<std::time::SystemTime>,
}
impl Photo {
    fn at(path: &str) -> Option<Self> {
        let about = std::fs::metadata(path).ok()?;
        Some(Self { path: path.to_owned(), bytes: about.len(), written: about.modified().ok() })
    }
}
#[derive(Clone, PartialEq, Debug, Default)]
struct Side {
    take: u32,
    title: String,
    photo: Option<Photo>,
    lines: Vec<String>,
    /// All takes to choose from, and whether each is this one.
    takes: Vec<(u32, bool)>,
}
#[derive(Component, Clone, PartialEq, Debug)]
pub(super) enum Act {
    Take(usize, u32),
    Choose(u32),
    Save,
    Camera(usize),
    Setting(String, String),
    To(Entity),
    All,
    List,
    Apply,
    Sheet,
    /// List unused files, or what is in the trash.
    Files(bool),
    /// Move them there, or empty it.
    Clean(bool),
}

/// A value for people, on one short line.
fn plain(value: &Value) -> String {
    let words = match value {
        Value::Null => "nothing".into(),
        Value::String(s) if s.is_empty() => "nothing".into(),
        Value::String(s) => s.clone(),
        // 0.3 as a 32-bit number would have many digits.
        Value::Number(n) => n.as_f64().map_or_else(|| n.to_string(), |v| ((v * 1000.).round() / 1000.).to_string()),
        Value::Bool(true) => "yes".into(),
        Value::Bool(false) => "no".into(),
        Value::Array(all) => all.iter().map(plain).collect::<Vec<_>>().join(", "),
        Value::Object(_) => value.to_string(),
    };
    if words.chars().count() > 60 { words.chars().take(57).chain("...".chars()).collect() } else { words }
}
/// At most as many lines as someone reads.
fn short(mut lines: Vec<String>) -> Vec<String> {
    if lines.len() > LINES {
        let more = lines.len() - LINES;
        lines.truncate(LINES);
        lines.push(format!("and {more} more"));
    }
    lines
}
/// `Actor0 character.clip`, or `cut.start_fov`.
fn what(row: &Value) -> String {
    let setting = row["setting"].as_str().unwrap_or_default();
    row["node"].as_str().map_or_else(|| setting.to_owned(), |node| format!("{node} {setting}"))
}

/// The takes to compare: those that were chosen here, or the good one and the newest other one.
fn sides(view: &View, takes: &Takes, visible: &[u32]) -> Option<[u32; 2]> {
    let there = |n: Option<u32>| n.filter(|n| visible.contains(n));
    let left = there(view.sides[0]).or_else(|| there(Some(takes.chosen)).filter(|n| there(view.sides[1]) != Some(*n)));
    let left = left.or_else(|| visible.iter().copied().find(|n| there(view.sides[1]) != Some(*n)))?;
    let right = there(view.sides[1]).or_else(|| there(Some(takes.current)).filter(|n| *n != left));
    let right = right.or_else(|| visible.iter().rev().copied().find(|n| *n != left))?;
    Some([left, right])
}
fn takes_part(w: &mut World, view: &mut View, cut: Entity) -> Vec<Item> {
    let takes = w.get::<Takes>(cut).cloned().unwrap_or_default();
    if view.visible.0 != takes {
        let visible = takes.all().into_iter().filter(|(_, t)| t["hidden"] != true).map(|t| t.0).collect();
        view.visible = (takes.clone(), visible);
    }
    let visible = &view.visible.1;
    let Some(chosen) = sides(view, &takes, visible) else {
        return vec![Item::Text("Two takes are needed. Each photo of changed settings makes one".into())];
    };
    let mut out = vec![];
    let report = match cuts::compare::report(w, cut, chosen) {
        Ok(report) => report,
        // Another take can still be chosen.
        Err(reason) => {
            let side = |i: usize| Side {
                take: chosen[i],
                title: format!("Take {}", chosen[i]),
                takes: visible.iter().map(|n| (*n, *n == chosen[i])).collect(),
                ..default()
            };
            return vec![Item::Warning(reason), Item::Sides([side(0), side(1)])];
        }
    };
    let marks = w.resource::<Marks>();
    let both = [("a", chosen[0]), ("b", chosen[1])].map(|(key, own)| {
        let side = &report[key];
        let take = side["take"].as_u64().unwrap_or_default() as u32;
        let star = if takes.chosen == take { "Chosen: " } else { "" };
        let title = side["frame"].as_u64().map_or(format!("{star}Take {take}, no photo"), |f| format!("{star}Take {take}, frame {f}"));
        let since = marks.all.get(&take).filter(|_| marks.cut == Some(cut)).cloned().unwrap_or_default();
        Side {
            take,
            title,
            photo: side["photo"].as_str().and_then(Photo::at),
            lines: short(since.into_iter().map(|l| format!("Scene changed: {l}")).collect()),
            takes: visible.iter().map(|n| (*n, *n == own)).collect(),
        }
    });
    out.push(Item::Sides(both));
    let notes: Vec<_> = report["notes"].as_array().into_iter().flatten().filter_map(Value::as_str).map(sentence).collect();
    if !notes.is_empty() {
        out.push(Item::Warning(notes.join("\n")));
    }
    let rows = report["differences"].as_array().into_iter().flatten().map(|d| format!("{}: {} | {}", what(d), plain(&d["a"]), plain(&d["b"])));
    let lines = short(rows.collect());
    out.push(Item::Text(if lines.is_empty() { "The settings are the same".into() } else { lines.join("\n") }));
    out.push(Item::Main("Save side by side".into(), Act::Save));
    let said = w.resource::<Files>().said.clone();
    if !said.is_empty() {
        out.push(Item::Text(kit::near(&said, view.scene.as_deref())));
    }
    out
}
/// A note with a big first letter, as every other line has one.
fn sentence(words: &str) -> String {
    let mut rest = words.chars();
    rest.next().map(|first| first.to_uppercase().chain(rest).collect()).unwrap_or_default()
}
fn spread_part(w: &mut World, view: &View, cut: Entity, name: &str) -> Vec<Item> {
    let mut out = vec![Item::Card("spread", "Use settings in other cuts".into(), format!("from {}", kit::short(name)))];
    let others: Vec<_> = cuts::order::all(w).into_iter().filter(|c| c.0 != cut).collect();
    if others.is_empty() {
        out.push(Item::Text("There is no other cut".into()));
        return out;
    }
    out.push(Item::Named("Camera".into(), CAMERA.iter().enumerate().map(|(i, c)| (c.0.into(), Some(view.camera.contains(&i)), Act::Camera(i))).collect()));
    // What this cut or another one sets on the selected node. What is ticked stays, also if another node is selected.
    let mut rows = view.nodes.clone();
    let selected: Vec<String> = w.query_filtered::<&SceneNodeId, With<Selected>>().iter(w).map(key).collect();
    for settings in w.query::<&CutSettings>().iter(w) {
        for (id, values) in settings.nodes.iter().filter(|(id, _)| selected.contains(id)) {
            rows.extend(values.keys().map(|k| (id.clone(), k.clone())));
        }
    }
    let names: BTreeMap<_, _> = w.query::<(&SceneNodeId, &Name)>().iter(w).map(|(id, n)| (key(id), n.to_string())).collect();
    if rows.is_empty() {
        out.push(Item::Text("Select an actor, a light or an object to see what the cuts set on it".into()));
    } else {
        let label = |id: &String, setting: &String| format!("{} {setting}", names.get(id).unwrap_or(id));
        out.push(Item::Named(
            "Selected".into(),
            rows.iter().map(|r| (label(&r.0, &r.1), Some(view.nodes.contains(r)), Act::Setting(r.0.clone(), r.1.clone()))).collect(),
        ));
    }
    let mut to: Vec<_> = others.iter().map(|(e, name)| (kit::short(name), Some(view.to.contains(e)), Act::To(*e))).collect();
    to.push(("All cuts".into(), None, Act::All));
    out.push(Item::Named("In cuts".into(), to));
    // Once there is a list, the button that uses it is the main one.
    let listed = matches!(view.list, Some(Ok(_)));
    let again = Act::List;
    out.push(if listed { Item::Buttons(vec![("List changes".into(), None, again)]) } else { Item::Main("List changes".into(), again) });
    match &view.list {
        None => {}
        Some(Err(reason)) => out.push(Item::Warning(reason.clone())),
        Some(Ok((lines, _))) => {
            // All of them, because the next button changes them all.
            out.push(Item::Text(lines.join("\n")));
            out.push(Item::Main(format!("Change all {}", lines.len()), Act::Apply));
        }
    }
    out
}
/// What is about the whole scene, and not about the active cut.
fn scene_part(w: &World, view: &View) -> Vec<Item> {
    let near = |words: &str| kit::near(words, view.scene.as_deref());
    let sheet = cuts::sheet::shown(w);
    let name = sheet.and_then(std::path::Path::file_name).map(|n| n.to_string_lossy().into_owned());
    let mut out = vec![
        Item::Card("sheet", "Contact sheet".into(), name.unwrap_or_else(|| "one picture of all cuts".into())),
        Item::Main("Make contact sheet".into(), Act::Sheet),
    ];
    if let Some(path) = sheet {
        out.push(Item::Text(near(&format!("The contact sheet is in {}", path.display()))));
        out.extend(Photo::at(&path.to_string_lossy()).map(Item::Picture));
    }
    out.push(Item::Card("files", "Files".into(), "unused files and the trash".into()));
    out.push(Item::Main("List unused files".into(), Act::Files(false)));
    out.push(Item::Buttons(vec![("List trash".into(), None, Act::Files(true))]));
    for (list, trash) in view.files.iter().zip([false, true]) {
        match list {
            None => {}
            Some(Err(reason)) => out.push(Item::Warning(near(reason))),
            Some(Ok((lines, _, used, _))) if lines.is_empty() && used.is_empty() => {
                out.push(Item::Text(if trash { "The trash is empty" } else { "There are no unused files" }.into()))
            }
            Some(Ok((lines, _, used, count))) => {
                if !used.is_empty() {
                    out.push(Item::Text(format!("Used again, so these stay. Move them back by hand:\n{}", near(&used.join("\n")))));
                }
                if lines.is_empty() {
                    continue;
                }
                // All of them, because the next button is for all of them.
                out.push(Item::Text(near(&lines.join("\n"))));
                let words = if trash { format!("Delete {} for good", plural(*count)) } else { format!("Move {} to trash", plural(*count)) };
                out.push(Item::Buttons(vec![(words, None, Act::Clean(trash))]));
            }
        }
    }
    out
}
fn plural(files: u64) -> String {
    if files == 1 { "1 file".into() } else { format!("{files} files") }
}
/// The list of unused files or of the trash, for the window.
fn files(w: &mut World, trash: bool) -> FileList {
    let list = if trash { cuts::files::list_trash(w) } else { cuts::files::list(w) }?;
    let line = |r: &Value| {
        let size = r["bytes"].as_f64().unwrap_or_default() / 1_048_576.;
        let why = r["why"].as_str().map(|w| format!(", {w}")).unwrap_or_default();
        let files = r["files"].as_u64().map(|n| format!("{}, ", plural(n))).unwrap_or_default();
        format!("{} ({files}{size:.1} MiB){why}", r["path"].as_str().unwrap_or_default())
    };
    let all = list.report[if trash { "trash" } else { "unused" }].as_array().cloned().unwrap_or_default();
    // A photo has more files than one.
    let count = all.iter().map(|r| r["files"].as_u64().unwrap_or(1)).sum();
    let rows = all.iter().map(line).collect();
    let used = list.report["used_again"].as_array().into_iter().flatten().filter_map(|p| p.as_str().map(str::to_owned)).collect();
    Ok((rows, list.code, used, count))
}
fn items(w: &mut World, view: &mut View) -> Vec<Item> {
    let scene = w.get_resource::<jackdaw_extension::document::SceneFilePath>().and_then(|s| s.path.clone());
    if view.scene != scene {
        view.scene = scene;
        view.files = default();
    }
    let mut out = cut_items(w, view);
    out.extend(scene_part(w, view));
    out
}
fn cut_items(w: &mut World, view: &mut View) -> Vec<Item> {
    let (cut, name) = match cuts::active(w) {
        Ok(Some(cut)) => (cut, w.get::<IlTeatrinoCut>(cut).map(|c| c.name.clone()).unwrap_or_default()),
        Ok(None) => return vec![Item::Card("takes", "Takes".into(), String::new()), Item::Text("Choose a cut".into())],
        Err(reason) => return vec![Item::Card("takes", "Takes".into(), String::new()), Item::Warning(reason)],
    };
    if view.cut != Some(cut) {
        // What was chosen and said was for the cut before.
        w.resource_mut::<Files>().said.clear();
        *view = View {
            cut: Some(cut),
            drawn: std::mem::take(&mut view.drawn),
            pictures: std::mem::take(&mut view.pictures),
            files: std::mem::take(&mut view.files),
            cards: std::mem::take(&mut view.cards),
            scene: view.scene.take(),
            ..default()
        };
    }
    // One that was erased cannot be unticked. A cut of a core scene is another node once it is in the document.
    let all: Vec<_> = cuts::order::all(w).into_iter().map(|c| c.0).collect();
    let before = view.to.len();
    view.to.retain(|e| all.contains(e));
    if view.to.len() != before {
        view.list = None;
    }
    let takes = takes_part(w, view, cut);
    let count = view.visible.1.len();
    let status = if count == 1 { "1 take".into() } else { format!("{count} takes") };
    let mut out = vec![Item::Card("takes", format!("Takes of {}", kit::short(&name)), status)];
    out.extend(takes);
    out.extend(spread_part(w, view, cut, &name));
    out
}

/// A photo at a size for the window.
fn load(w: &mut World, path: &str) -> Option<Handle<Image>> {
    let picture = image::open(path).inspect_err(|e| warn!("{path} cannot be shown: {e}")).ok()?;
    let picture = if picture.width().max(picture.height()) > 1024 { picture.thumbnail(1024, 1024) } else { picture };
    // As the photo looks elsewhere, without what is transparent in it.
    let picture = image::DynamicImage::ImageRgba8(image::DynamicImage::ImageRgb8(picture.into_rgb8()).into_rgba8());
    let picture = Image::from_dynamic(picture, true, bevy::asset::RenderAssetUsages::RENDER_WORLD);
    Some(w.resource_mut::<Assets<Image>>().add(picture))
}
/// Look a few times a second whether the window has to say something else. That is less often if it is slow, and only for what is
/// new while a cut plays.
pub(super) fn refresh(w: &mut World) {
    let Some(panel) = w.query_filtered::<Entity, With<Panel>>().iter(w).next() else { return };
    // What someone opened or closed stays that way, also when the window is closed and opened again.
    let cards: Vec<_> = w.query::<(&Body, &Node)>().iter(w).map(|(body, node)| (body.0, node.display == Display::None)).collect();
    w.resource_mut::<View>().cards.extend(cards);
    let now = w.resource::<Time>().elapsed_secs();
    let empty = w.get::<Children>(panel).is_none();
    let (next, shown) = (w.resource::<View>().next, w.resource::<View>().cut);
    // A button was pressed, or another cut is active. Its buttons must never stand below the takes of the one before.
    let must = empty || next == 0. || cuts::active(w).ok().flatten() != shown;
    if !must && (now < next || w.resource::<humanoid::Transport>().0) {
        return;
    }
    let start = std::time::Instant::now();
    let mut view = std::mem::take(&mut *w.resource_mut::<View>());
    let items = items(w, &mut view);
    if items != view.drawn || empty {
        let of = |item: &Item| match item {
            Item::Sides(sides) => sides.iter().filter_map(|s| s.photo.clone()).collect(),
            Item::Picture(photo) => vec![photo.clone()],
            _ => vec![],
        };
        let photos: Vec<Photo> = items.iter().flat_map(of).collect();
        view.pictures.retain(|photo, _| photos.contains(photo));
        for photo in photos {
            view.pictures.entry(photo).or_insert_with_key(|photo| load(w, &photo.path));
        }
        let pictures = view.pictures.clone();
        w.entity_mut(panel).despawn_children();
        let mut commands = w.commands();
        let mut body = panel;
        for item in &items {
            if let Item::Card(key, title, words) = item {
                let closed = view.cards.get(key).copied().unwrap_or(CLOSED.contains(key));
                body = kit::card_with(&mut commands, panel, title, closed, words, ());
                commands.entity(body).insert(Body(key));
            } else {
                commands.entity(body).with_children(|col| build(col, item, &pictures));
            }
        }
        w.flush();
        view.drawn = items;
    }
    view.next = now + (start.elapsed().as_secs_f32() * 50.).max(0.25);
    *w.resource_mut::<View>() = view;
}
fn build(col: &mut ChildSpawnerCommands, item: &Item, pictures: &BTreeMap<Photo, Option<Handle<Image>>>) {
    let small = kit::small;
    let choices = |row: &mut ChildSpawnerCommands, all: &[(String, Option<bool>, Act)]| {
        for (label, on, act) in all {
            match on {
                Some(on) => _ = row.spawn((button(ButtonProps::new(label).with_left_radio(*on)), act.clone())),
                None => _ = row.spawn((kit::quiet(ButtonProps::new(label)), act.clone())),
            }
        }
    };
    match item {
        // The caller makes these.
        Item::Card(..) => {}
        Item::Text(words) => _ = col.spawn((Text::new(words), small())),
        Item::Warning(words) => _ = col.spawn((Text::new(words), small(), TextColor(kit::WARNING))),
        Item::Buttons(all) => _ = col.spawn(kit::wrapping()).with_children(|row| choices(row, all)),
        Item::Named(name, all) => {
            col.spawn(Node { column_gap: px(4), ..default() }).with_children(|row| {
                row.spawn((
                    Text::new(name),
                    small(),
                    TextColor(kit::MUTED),
                    Node { min_width: px(64), flex_shrink: 0., margin: UiRect::top(px(4)), ..default() },
                ));
                row.spawn(Node { flex_grow: 1., flex_basis: px(0), min_width: px(0), ..kit::wrapping() }).with_children(|row| choices(row, all));
            });
        }
        Item::Main(label, act) => {
            col.spawn(kit::wrapping()).with_child((kit::main(ButtonProps::new(label)), act.clone()));
        }
        Item::Picture(photo) => match pictures.get(photo).cloned().flatten() {
            Some(picture) => _ = col.spawn((ImageNode::new(picture), Node { width: percent(100), ..default() })),
            None => _ = col.spawn((Text::new("The picture cannot be read"), small())),
        },
        Item::Sides(sides) => {
            col.spawn(Node { column_gap: px(8), width: percent(100), ..default() }).with_children(|row| {
                for (i, side) in sides.iter().enumerate() {
                    let node = Node { flex_direction: FlexDirection::Column, row_gap: px(4), flex_basis: px(0), flex_grow: 1., min_width: px(0), ..default() };
                    row.spawn(node).with_children(|col| {
                        col.spawn((Text::new(["Left", "Right"][i]), small(), TextColor(kit::MUTED)));
                        // Both sides have the same buttons, so the pictures below them stand side by side.
                        let takes: Vec<_> = side.takes.iter().map(|(n, on)| (format!("Take {n}"), Some(*on), Act::Take(i, *n))).collect();
                        col.spawn(kit::wrapping()).with_children(|row| choices(row, &takes));
                        col.spawn((Text::new(&side.title), small()));
                        match side.photo.as_ref().map(|p| pictures.get(p).cloned().flatten()) {
                            Some(Some(picture)) => _ = col.spawn((ImageNode::new(picture), Node { width: percent(100), ..default() })),
                            Some(None) => _ = col.spawn((Text::new("The photo cannot be read"), small())),
                            None => {}
                        }
                        // The label tells the two buttons apart.
                        col.spawn(kit::wrapping()).with_child((kit::quiet(ButtonProps::new(format!("Choose take {}", side.take))), Act::Choose(side.take)));
                        side.lines.iter().for_each(|line| _ = col.spawn((Text::new(line), small(), TextColor(kit::WARNING))));
                    });
                }
            });
        }
    }
}

/// The settings that are ticked, as `cut.spread` takes them.
fn settings(view: &View) -> Value {
    let mut out = serde_json::Map::new();
    for i in &view.camera {
        let (_, group, fields) = CAMERA[*i];
        let list = out.entry(group).or_insert_with(|| json!([]));
        list.as_array_mut().expect("a list").extend(fields.iter().map(|f| json!(f)));
    }
    let mut nodes = BTreeMap::<&String, Vec<&String>>::new();
    view.nodes.iter().for_each(|(id, setting)| nodes.entry(id).or_default().push(setting));
    if !nodes.is_empty() {
        out.insert("nodes".into(), json!(nodes));
    }
    out.into()
}
/// What would change, for the window.
fn list(w: &mut World, view: &View) -> Listed {
    // The one in the window, also if another one has just become active.
    let cut = view.cut.filter(|cut| w.get_entity(*cut).is_ok()).ok_or(NO_CUT)?;
    let settings = settings(view);
    if settings.as_object().is_none_or(serde_json::Map::is_empty) {
        return Err("Choose a setting first".into());
    }
    let to: Vec<_> = spread::others(w, cut, None)?.into_iter().filter(|e| view.to.contains(e)).collect();
    if to.is_empty() {
        return Err("Choose a cut to change first".into());
    }
    let plan = spread::plan(w, cut, &settings, &to)?;
    let line = |r: &Value| {
        let scene = if r["from_the_scene"] == true { ", from the scene" } else { "" };
        format!("{}: {}: {} -> {}{scene}", r["cut"].as_str().unwrap_or_default(), what(r), plain(&r["old"]), plain(&r["new"]))
    };
    Ok((plan.rows.iter().map(line).collect(), plan.code))
}
fn toggle<T: Ord>(set: &mut BTreeSet<T>, value: T) {
    if !set.remove(&value) {
        set.insert(value);
    }
}
pub(super) fn press(event: On<Activate>, buttons: Query<&Act>, mut commands: Commands) {
    let Ok(act) = buttons.get(event.entity).cloned() else { return };
    commands.queue(move |w: &mut World| {
        let int = |n: u32| PropertyValue::Int(n.into());
        let words = |s: &str| PropertyValue::String(s.to_owned().into());
        // It can have changed what the window shows, so look again at once.
        w.resource_mut::<View>().next = 0.;
        // The cut that is in the window, also if another one has just become active.
        let cut = w.resource::<View>().cut.map(|cut| cuts::compare::cut_id(w, cut)).unwrap_or_default();
        let chosen = w.resource::<View>().drawn.iter().find_map(|i| if let Item::Sides(s) = i { Some([s[0].take, s[1].take]) } else { None });
        match act {
            Act::Take(side, n) => {
                let mut view = w.resource_mut::<View>();
                // Both sides stay as they are seen, apart from this one. The same take on both changes places.
                let mut sides = chosen.unwrap_or_default().map(Some);
                if sides[1 - side] == Some(n) {
                    sides.swap(0, 1);
                } else {
                    sides[side] = Some(n);
                }
                view.sides = sides;
            }
            Act::Choose(n) => run(w, "Choose take", vec![(TakeChooseOp::ID, vec![("cut", words(&cut)), ("take", int(n))])]),
            Act::Save => {
                let Some([a, b]) = chosen else { return };
                run(
                    w,
                    "Compare takes",
                    vec![(TakeCompareOp::ID, vec![("cut", words(&cut)), ("a", int(a)), ("b", int(b)), ("save", PropertyValue::Bool(true))])],
                );
            }
            Act::Apply => {
                let view = w.resource::<View>();
                let Some(Ok((_, code))) = &view.list else { return };
                let (code, settings, to) = (code.clone(), settings(view).to_string(), view.to.clone());
                let to: Vec<_> = to.into_iter().map(|e| cuts::compare::cut_id(w, e)).collect();
                let params = vec![("cut", words(&cut)), ("settings", words(&settings)), ("to", words(&json!(to).to_string())), ("confirm", words(&code))];
                run(w, "Use settings in other cuts", vec![(CutSpreadOp::ID, params)]);
                w.resource_mut::<View>().list = None;
            }
            Act::List => {
                let view = std::mem::take(&mut *w.resource_mut::<View>());
                let list = list(w, &view);
                *w.resource_mut::<View>() = View { list: Some(list), ..view };
            }
            Act::Sheet => run(w, "Contact sheet", vec![(cuts::sheet::ContactSheetOp::ID, vec![])]),
            Act::Files(trash) => {
                let list = files(w, trash);
                w.resource_mut::<View>().files[usize::from(trash)] = Some(list);
            }
            Act::Clean(trash) => {
                let Some(Ok((_, code, ..))) = w.resource_mut::<View>().files[usize::from(trash)].take() else { return };
                let id = if trash { cuts::files::FilesEmptyTrashOp::ID } else { cuts::files::FilesCleanOp::ID };
                run(w, "Files", vec![(id, vec![("confirm", words(&code))])]);
                // The trash has other files now.
                w.resource_mut::<View>().files = default();
            }
            Act::Camera(_) | Act::Setting(..) | Act::To(_) | Act::All => {
                let all: BTreeSet<_> = cuts::order::all(w).into_iter().map(|c| c.0).collect();
                let mut view = w.resource_mut::<View>();
                // The list was for something else.
                view.list = None;
                match act {
                    Act::Camera(i) => toggle(&mut view.camera, i),
                    Act::Setting(id, setting) => toggle(&mut view.nodes, (id, setting)),
                    Act::To(e) => toggle(&mut view.to, e),
                    _ => {
                        let cut = view.cut;
                        view.to = all.into_iter().filter(|e| Some(*e) != cut).collect();
                    }
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_good_take_is_compared_with_the_current_one() {
        let takes = |chosen, current| Takes { chosen, current, ..default() };
        let view = |a, b| View { sides: [a, b], ..default() };
        assert_eq!(sides(&view(None, None), &takes(2, 5), &[1, 2, 5]), Some([2, 5]));
        assert_eq!(sides(&view(None, None), &takes(5, 5), &[1, 2, 5]), Some([5, 2]));
        assert_eq!(sides(&view(None, None), &takes(0, 0), &[1, 2, 5]), Some([1, 5]));
        assert_eq!(sides(&view(None, Some(2)), &takes(2, 5), &[1, 2, 5]), Some([1, 2]));
        assert_eq!(sides(&view(Some(5), Some(1)), &takes(2, 2), &[1, 2, 5]), Some([5, 1]));
        // One that was hidden meanwhile does not count.
        assert_eq!(sides(&view(Some(3), None), &takes(3, 3), &[1, 2]), Some([1, 2]));
        assert_eq!(sides(&view(None, None), &takes(1, 1), &[1]), None);
    }

    #[test]
    fn camera_buttons_name_real_fields_and_all_of_them() {
        let real = |v: &dyn PartialReflect, skip: &[&str]| cuts::object(v, skip).as_object().unwrap().keys().cloned().collect::<BTreeSet<_>>();
        let named = |group: &str| CAMERA.iter().filter(|c| c.1 == group).flat_map(|c| c.2).map(|f| (*f).to_owned()).collect::<BTreeSet<_>>();
        assert_eq!(named("cut"), real(&IlTeatrinoCut::default(), &["name", "beat", "notes"]));
        assert_eq!(named("lens"), real(&camera::IlTeatrinoLens::default(), &[]));
        let view = View { camera: [2, 0].into(), nodes: [("9".into(), "shown".into()), ("9".into(), "character.clip".into())].into(), ..default() };
        assert_eq!(settings(&view), json!({"cut": ["start_eye", "start_target", "start_fov", "duration_frames"], "nodes": {"9": ["character.clip", "shown"]}}));
    }

    #[test]
    fn values_are_short_and_plain() {
        assert_eq!(plain(&json!(0.30000001192092896)), "0.3");
        assert_eq!(plain(&json!([1.0, -0.25, 0])), "1, -0.25, 0");
        assert_eq!(plain(&json!("")), "nothing");
        assert_eq!(plain(&json!("é".repeat(80))).chars().count(), 60);
        let lines = short((0..50).map(|i| i.to_string()).collect());
        assert_eq!((lines.len(), lines[40].as_str()), (41, "and 10 more"));
    }

    #[test]
    fn a_cut_that_is_gone_is_not_ticked_any_more() {
        let mut app = App::new();
        app.insert_resource(ActiveCutState { cut_name: Some("a".into()), t: 0. })
            .init_resource::<Files>()
            .init_resource::<Marks>()
            .init_resource::<View>()
            .init_resource::<cuts::sheet::Sheet>();
        let w = app.world_mut();
        let [a, b, c] = ["a", "b", "c"].map(|n| w.spawn((Name::new(n), IlTeatrinoCut { name: n.into(), ..default() })).id());
        let mut view = View { cut: Some(a), to: [b, c].into(), list: Some(Ok((vec!["x".into()], "code".into()))), ..default() };
        items(w, &mut view);
        assert!(view.to.len() == 2 && view.list.is_some());
        w.despawn(b);
        items(w, &mut view);
        assert!(view.to == [c].into() && view.list.is_none());
    }

    #[test]
    fn the_window_follows_the_cut_while_all_of_them_play() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::world_serialization::WorldSerializationPlugin, bevy::scene::ScenePlugin))
            .init_asset::<Font>()
            .init_asset::<Image>();
        app.insert_resource(ActiveCutState { cut_name: Some("a".into()), t: 0. })
            .init_resource::<Files>()
            .init_resource::<Marks>()
            .init_resource::<View>()
            .init_resource::<cuts::sheet::Sheet>()
            .init_resource::<Time>()
            .insert_resource(humanoid::Transport(true));
        let w = app.world_mut();
        w.spawn(Node::default()).with_children(window);
        ["a", "b"].iter().for_each(|n| _ = w.spawn(IlTeatrinoCut { name: (*n).into(), ..default() }));
        let title = |w: &World| w.resource::<View>().drawn.first().cloned();
        refresh(w);
        assert_eq!(title(w), Some(Item::Card("takes", "Takes of a".into(), "0 takes".into())));
        // A card that is closed stays closed when the window is closed and opened again.
        let takes = |w: &mut World| w.query::<(Entity, &Body)>().iter(w).find(|b| b.1.0 == "takes").unwrap().0;
        let body = takes(w);
        w.get_mut::<Node>(body).unwrap().display = Display::None;
        refresh(w);
        let panel = w.query_filtered::<Entity, With<Panel>>().single(w).unwrap();
        w.despawn(panel);
        refresh(w);
        w.spawn(Node::default()).with_children(window);
        refresh(w);
        let body = takes(w);
        assert_eq!(w.get::<Node>(body).unwrap().display, Display::None);
        w.resource_mut::<ActiveCutState>().cut_name = Some("b".into());
        refresh(w);
        assert_eq!(title(w), Some(Item::Card("takes", "Takes of b".into(), "0 takes".into())));
        // Buttons still work.
        w.resource_mut::<View>().camera.insert(0);
        refresh(w);
        let ticked =
            |w: &World| w.resource::<View>().drawn.iter().any(|i| matches!(i, Item::Named(_, b) if b[0] == (CAMERA[0].0.into(), Some(true), Act::Camera(0))));
        assert!(!ticked(w));
        w.resource_mut::<View>().next = 0.;
        refresh(w);
        assert!(ticked(w));
    }

    #[test]
    fn a_photo_that_was_replaced_is_read_again() {
        let path = std::env::temp_dir().join(format!("il-teatrino-window-{}.png", std::process::id())).to_string_lossy().into_owned();
        assert_eq!(Photo::at(&path), None);
        let write = |width: u32, day: u64| {
            image::RgbImage::new(width, 2).save(&path).unwrap();
            let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(day * 86400);
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(when).unwrap();
            Photo::at(&path).unwrap()
        };
        let first = write(3, 1);
        assert_eq!(first, write(3, 1));
        assert_ne!(first, write(3, 2));
        assert_ne!(first, write(900, 1));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn the_list_is_for_the_cut_in_the_window() {
        let mut app = App::new();
        app.insert_resource(ActiveCutState { cut_name: Some("b".into()), t: 0. });
        let w = app.world_mut();
        let [a, b] = [("a", 30.), ("b", 40.)].map(|(n, start_fov)| w.spawn(IlTeatrinoCut { name: n.into(), start_fov, duration_frames: 9, ..default() }).id());
        let view = View { cut: Some(a), camera: [0].into(), to: [b].into(), ..default() };
        assert_eq!(list(w, &view).unwrap().0, ["b: cut.start_fov: 40 -> 30"]);
        w.despawn(a);
        assert_eq!(list(w, &view).unwrap_err(), NO_CUT);
    }
}
