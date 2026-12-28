//! A picture of all cuts in their order, with a photo of each.
use super::*;
use ab_glyph::{Font, FontRef, ScaleFont};
use image::{Rgb, RgbImage};
use jackdaw_extension::document::{SceneFilePath, SceneOpened, SceneRenamed, SceneSaved};
use std::path::{Path, PathBuf};
use takes::Takes;

const WIDTH: u32 = 320;
const GAP: u32 = 12;
const LINE: u32 = 20;
const BACK: Rgb<u8> = Rgb([24, 24, 27]);
const EMPTY: Rgb<u8> = Rgb([52, 52, 58]);

/// The sheet that was made last, for the window, with its scene.
#[derive(Resource, Default)]
pub struct Sheet(Option<Made>);
struct Made {
    path: PathBuf,
    /// None if it was not saved yet.
    file: Option<String>,
    cuts: Vec<Entity>,
}
/// The sheet of the open scene.
pub fn shown(world: &World) -> Option<&Path> {
    let made = world.get_resource::<Sheet>()?.0.as_ref()?;
    // Saving gives a scene another file, but its cuts stay. Opening it again makes new cuts, but its file stays.
    let same = made.file.is_some() && made.file == scene_file(world) || made.cuts.iter().any(|c| world.get::<IlTeatrinoCut>(*c).is_some());
    same.then_some(&made.path)
}
/// A scene gets its file with the first save, or another one. The sheet goes along if it shows cuts of this scene.
pub fn on_scene_saved(_: On<SceneSaved>, sheet: Option<ResMut<Sheet>>, scene: Res<SceneFilePath>, cuts: Query<(), With<IlTeatrinoCut>>) {
    follow(sheet, &scene, &cuts);
}
/// Jackdaw renames a scene without saving it, and then only says this.
pub fn on_scene_renamed(_: On<SceneRenamed>, sheet: Option<ResMut<Sheet>>, scene: Res<SceneFilePath>, cuts: Query<(), With<IlTeatrinoCut>>) {
    follow(sheet, &scene, &cuts);
}
/// A scene that comes to the front again has new cuts. Its sheet has to know them, or it would stay behind at the next new name.
pub fn on_scene_opened(_: On<SceneOpened>, sheet: Option<ResMut<Sheet>>, scene: Res<SceneFilePath>, cuts: Query<Entity, With<IlTeatrinoCut>>) {
    if let Some(made) = sheet.and_then(|s| s.into_inner().0.as_mut())
        && made.file.is_some()
        && made.file == scene.path
    {
        made.cuts = cuts.iter().collect();
    }
}
fn follow(sheet: Option<ResMut<Sheet>>, scene: &SceneFilePath, cuts: &Query<(), With<IlTeatrinoCut>>) {
    if let Some(made) = sheet.and_then(|s| s.into_inner().0.as_mut())
        && made.cuts.iter().any(|c| cuts.contains(*c))
    {
        made.file.clone_from(&scene.path);
    }
}
fn scene_file(world: &World) -> Option<String> {
    world.get_resource::<SceneFilePath>().and_then(|s| s.path.clone())
}

/// The newest photo of the chosen take, or else the newest of all that are not hidden, with the number of its take.
fn photo(takes: &Takes) -> Option<(u32, String)> {
    let written = |path: &str| std::fs::metadata(path).ok().filter(std::fs::Metadata::is_file)?.modified().ok();
    let of = |(n, take): (u32, Value)| {
        let paths: Vec<_> = take["photos"].as_array().into_iter().flatten().filter_map(|p| p["path"].as_str().map(str::to_owned)).collect();
        paths.into_iter().filter_map(move |path| Some((written(&path)?, n, path)))
    };
    let newest = |all: Vec<_>| all.into_iter().max().map(|(_, n, path)| (n, path));
    let chosen = takes.get(takes.chosen).map(|take| (takes.chosen, take));
    newest(chosen.into_iter().flat_map(of).collect()).or_else(|| newest(takes.all().into_iter().filter(|(_, t)| t["hidden"] != true).flat_map(of).collect()))
}

struct Tile {
    lines: [String; 2],
    picture: Option<RgbImage>,
}
/// Write words on one line. What does not fit ends in dots, and signs that the font does not have become question marks.
fn write(out: &mut RgbImage, font: &FontRef, words: &str, [left, top]: [u32; 2], size: f32, light: u8) {
    let font = font.as_scaled(size);
    let sign = |c: char| if font.glyph_id(c).0 == 0 { '?' } else { c };
    let wide = |c: char| font.h_advance(font.glyph_id(sign(c)));
    // The words up to here fit with dots behind them. One look at each sign is enough, however long the name is.
    let (mut long, mut fits) = (0., 0);
    let whole = words.char_indices().all(|(at, c)| {
        long += wide(c);
        if long + 3. * wide('.') <= WIDTH as f32 {
            fits = at + c.len_utf8();
        }
        long <= WIDTH as f32
    });
    let words = if whole { words.to_owned() } else { format!("{}...", &words[..fits]) };
    let mut x = left as f32;
    for c in words.chars() {
        let id = font.glyph_id(sign(c));
        let glyph = id.with_scale_and_position(size, ab_glyph::point(x, top as f32 + font.ascent()));
        x += font.h_advance(id);
        let Some(outline) = font.outline_glyph(glyph) else { continue };
        let corner = outline.px_bounds().min;
        outline.draw(|dx, dy, cover| {
            let at = (corner.x as i64 + i64::from(dx), corner.y as i64 + i64::from(dy));
            let (Ok(x), Ok(y)) = (u32::try_from(at.0), u32::try_from(at.1)) else { return };
            if let Some(pixel) = out.get_pixel_mut_checked(x, y) {
                pixel.0 = pixel.0.map(|old| (f32::from(old) + (f32::from(light) - f32::from(old)) * cover.clamp(0., 1.)).round() as u8);
            }
        });
    }
}
fn draw(tiles: &[Tile], columns: u32) -> Result<RgbImage, String> {
    let font = FontRef::try_from_slice(bevy::text::DEFAULT_FONT_DATA).map_err(|e| format!("the font cannot be read: {e}"))?;
    // All tiles are as high as the highest picture. Without any picture, they are as wide as a film.
    let high = tiles.iter().filter_map(|t| t.picture.as_ref()).map(RgbImage::height).max().unwrap_or(WIDTH * 9 / 16);
    let rows = (tiles.len() as u32).div_ceil(columns);
    let step = [WIDTH + GAP, high + 2 * LINE + GAP];
    let mut out = RgbImage::from_pixel(GAP + columns * step[0], GAP + rows * step[1], BACK);
    for (tile, i) in tiles.iter().zip(0..) {
        let [left, top] = [GAP + i % columns * step[0], GAP + i / columns * step[1]];
        let back = RgbImage::from_pixel(WIDTH, high, EMPTY);
        image::imageops::replace(&mut out, &back, left.into(), top.into());
        if let Some(picture) = &tile.picture {
            let [x, y] = [left + (WIDTH - picture.width()) / 2, top + (high - picture.height()) / 2];
            image::imageops::replace(&mut out, picture, x.into(), y.into());
        }
        write(&mut out, &font, &tile.lines[0], [left, top + high + 3], 16., 235);
        write(&mut out, &font, &tile.lines[1], [left, top + high + 1 + LINE], 14., 160);
    }
    Ok(out)
}
/// A picture that is as wide or as high as a tile.
fn small(path: &str) -> Result<RgbImage, String> {
    let picture = image::open(path).map_err(|e| format!("{path} cannot be read: {e}"))?;
    Ok(picture.resize(WIDTH, WIDTH, image::imageops::FilterType::Triangle).into_rgb8())
}
fn make(world: &mut World, params: &OperatorParameters) -> Result<Value, String> {
    let path = match params.as_str("path") {
        Some(path) if path.ends_with(".png") => PathBuf::from(path),
        Some(_) => return Err("path must end in .png".into()),
        None => {
            let scene = scene_file(world).ok_or("save the scene first, or give a path")?;
            let folder = capture::project_folder(&scene, "photos").ok_or("save the scene first, or give a path")?;
            let name = capture::clean(&Path::new(&scene).file_stem().unwrap_or_default().to_string_lossy());
            let mut free = (1..10_000).map(|i| folder.join(format!("{name}-sheet-{i}.png")));
            free.find(|p| std::fs::symlink_metadata(p).is_err()).ok_or("there is no free name left")?
        }
    };
    if std::fs::symlink_metadata(&path).is_ok() {
        return Err(format!("{} exists, and a contact sheet never replaces a file", path.display()));
    }
    let cuts = order::all(world);
    if cuts.is_empty() {
        return Err("the scene has no cuts".into());
    }
    let own = cuts.iter().map(|c| c.0).collect();
    let columns = match params.as_int("columns") {
        None => (cuts.len() as f32).sqrt().ceil().min(6.) as u32,
        Some(n) => u32::try_from(n).ok().filter(|n| (1..=20).contains(n)).ok_or("columns must be from 1 to 20")?.min(cuts.len() as u32),
    };
    let (mut tiles, mut rows) = (vec![], vec![]);
    for ((e, name), place) in cuts.into_iter().zip(1..) {
        let frames = world.get::<IlTeatrinoCut>(e).map_or(0, |c| c.duration_frames);
        let takes = world.get::<Takes>(e).cloned().unwrap_or_default();
        let found = photo(&takes);
        let read = found.as_ref().map(|(_, path)| small(path));
        let problem = read.as_ref().and_then(|r| r.as_ref().err().cloned());
        let words = match &found {
            Some((take, _)) if *take == takes.chosen => format!("{frames} frames, chosen take {take}"),
            Some((take, _)) => format!("{frames} frames, take {take}"),
            None => format!("{frames} frames, no photo"),
        };
        tiles.push(Tile { lines: [format!("{place}. {name}"), words], picture: read.and_then(Result::ok) });
        rows.push(json!({"tile": place, "cut": name, "take": found.as_ref().map(|f| f.0), "photo": found.map(|f| f.1), "problem": problem}));
    }
    let mut png = std::io::Cursor::new(vec![]);
    draw(&tiles, columns)?.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("{} cannot be made: {e}", parent.display()))?;
    }
    capture::export::write_new(&path, png.get_ref()).map_err(|e| format!("{} cannot be written: {e}", path.display()))?;
    let made = Made { path: path.clone(), file: scene_file(world), cuts: own };
    world.get_resource_or_init::<Sheet>().0 = Some(made);
    Ok(json!({"path": path, "columns": columns, "tiles": rows}))
}

#[operator(
    id = "il_teatrino.cut.contact_sheet",
    allows_undo = false,
    label = "Contact sheet",
    writes_disk,
    params(
        path(String, doc = "A new file, ending in .png. Omit it for a new name in the photos folder of the project"),
        columns(i64, doc = "Pictures in one row, from 1 to 20")
    ),
    description = "Write one picture of all cuts in their order, each with a photo of its chosen take or else its newest photo. Takes no photos. Reports which tile is which cut."
)]
pub fn contact_sheet(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    match make(world, &params) {
        Ok(report) => {
            jackdaw_extension::op::report_to_caller(world, report.to_string());
            OperatorResult::Finished
        }
        Err(reason) => refused(world, "contact sheet", &reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chosen_take_comes_first_and_then_the_newest_photo() {
        let dir = std::env::temp_dir().join(format!("il-teatrino-sheet-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str, day: u64| {
            let path = dir.join(name);
            std::fs::write(&path, "x").unwrap();
            let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(day * 86400);
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(when).unwrap();
            path.to_string_lossy().into_owned()
        };
        let (a, b, c) = (file("a", 1), file("b", 3), file("c", 2));
        let take = |photos: &[&String]| json!({"photos": photos.iter().map(|p| json!({"path": p})).collect::<Vec<_>>()}).to_string();
        let gone = dir.join("gone").to_string_lossy().into_owned();
        let all = [("1", take(&[&a, &gone])), ("2", take(&[&b])), ("3", take(&[&c])), ("4", take(&[&gone]))];
        let mut takes = Takes { takes: all.map(|(n, t)| (n.to_owned(), t)).into(), chosen: 1, ..default() };
        assert_eq!(photo(&takes), Some((1, a)));
        // The files of the chosen one are gone, or none is chosen.
        takes.chosen = 4;
        assert_eq!(photo(&takes), Some((2, b.clone())));
        takes.chosen = 0;
        assert_eq!(photo(&takes), Some((2, b)));
        assert_eq!(photo(&Takes::default()), None);
        let mut hidden = takes.get(2).unwrap();
        hidden["hidden"] = json!(true);
        takes.takes.insert("2".into(), hidden.to_string());
        assert_eq!(photo(&takes), Some((3, c)));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_sheet_belongs_to_its_scene() {
        let mut w = World::new();
        w.init_resource::<SceneFilePath>();
        let file = |w: &mut World, path: Option<&str>| w.resource_mut::<SceneFilePath>().path = path.map(str::to_owned);
        let cut = w.spawn(IlTeatrinoCut::default()).id();
        w.insert_resource(Sheet(Some(Made { path: "a.png".into(), file: None, cuts: vec![cut] })));
        let is_shown = |w: &World| shown(w) == Some(Path::new("a.png"));
        assert!(is_shown(&w));
        // Saved for the first time, and then another scene that is not saved yet.
        file(&mut w, Some("a.bsn"));
        assert!(is_shown(&w));
        file(&mut w, None);
        w.despawn(cut);
        w.spawn(IlTeatrinoCut::default());
        assert!(!is_shown(&w));
        // A saved one, opened again after another one.
        w.insert_resource(Sheet(Some(Made { path: "a.png".into(), file: Some("a.bsn".into()), cuts: vec![cut] })));
        file(&mut w, Some("b.bsn"));
        assert!(!is_shown(&w));
        file(&mut w, Some("a.bsn"));
        assert!(is_shown(&w));
    }

    #[test]
    fn a_sheet_from_before_the_first_save_is_found_again() {
        let mut w = World::new();
        w.init_resource::<SceneFilePath>();
        w.add_observer(on_scene_saved);
        let save = |w: &mut World, path: &str| {
            w.resource_mut::<SceneFilePath>().path = Some(path.into());
            w.trigger(SceneSaved { path: path.into() });
        };
        let sheet = |w: &World| shown(w).map(Path::to_owned);
        let cut = w.spawn(IlTeatrinoCut::default()).id();
        w.insert_resource(Sheet(Some(Made { path: "a.png".into(), file: None, cuts: vec![cut] })));
        save(&mut w, "a.bsn");
        // Saving another scene does not make the sheet its own.
        w.despawn(cut);
        w.spawn(IlTeatrinoCut::default());
        save(&mut w, "b.bsn");
        assert_eq!(sheet(&w), None);
        // The first one again, with new cuts.
        w.resource_mut::<SceneFilePath>().path = Some("a.bsn".into());
        assert_eq!(sheet(&w), Some("a.png".into()));
    }

    #[test]
    fn a_sheet_goes_along_when_its_scene_is_renamed() {
        let mut w = World::new();
        w.init_resource::<SceneFilePath>();
        w.add_observer(on_scene_renamed);
        let rename = |w: &mut World, path: &str| {
            w.resource_mut::<SceneFilePath>().path = Some(path.into());
            w.trigger(SceneRenamed { path: path.into() });
        };
        let sheet = |w: &World| shown(w).map(Path::to_owned);
        let cut = w.spawn(IlTeatrinoCut::default()).id();
        w.insert_resource(Sheet(Some(Made { path: "a.png".into(), file: Some("a.bsn".into()), cuts: vec![cut] })));
        rename(&mut w, "b.bsn");
        // Opened again later, with new cuts.
        w.despawn(cut);
        w.spawn(IlTeatrinoCut::default());
        assert_eq!(sheet(&w), Some("a.png".into()));
        // Another scene that takes a new name does not take the sheet.
        rename(&mut w, "c.bsn");
        assert_eq!(sheet(&w), None);
        let open = |w: &mut World, path: &str| {
            w.resource_mut::<SceneFilePath>().path = Some(path.into());
            w.trigger(SceneOpened { path: Some(path.into()) });
        };
        w.add_observer(on_scene_opened);
        open(&mut w, "b.bsn");
        assert_eq!(sheet(&w), Some("a.png".into()));
        // Its cuts are new ones now, and it still goes along.
        rename(&mut w, "d.bsn");
        assert_eq!(sheet(&w), Some("a.png".into()));
        w.query_filtered::<Entity, With<IlTeatrinoCut>>().iter(&w).collect::<Vec<_>>().into_iter().for_each(|e| _ = w.despawn(e));
        open(&mut w, "d.bsn");
        assert_eq!(sheet(&w), Some("a.png".into()));
    }

    #[test]
    fn tiles_stand_in_their_order_with_words_below() {
        let tile = |name: &str, picture: Option<[u32; 2]>| {
            let picture = picture.map(|[w, h]| RgbImage::from_pixel(w, h, Rgb([200, 0, 0])));
            Tile { lines: [name.into(), "9 frames".into()], picture }
        };
        let tiles = [tile("first", Some([320, 100])), tile("ü世", None), tile(&"long é".repeat(100_000), Some([50, 160]))];
        let out = draw(&tiles, 2).unwrap();
        let high = 160 + 2 * LINE + GAP;
        assert_eq!(out.dimensions(), (GAP + 2 * (WIDTH + GAP), GAP + 2 * high));
        let at = |x: u32, y: u32| out[(x, y)].0;
        // The first is wide and stands in the middle, the second is empty, and the third is in the next row.
        assert_eq!((at(GAP, GAP + 80), at(GAP, GAP + 10)), ([200, 0, 0], EMPTY.0));
        assert_eq!(at(GAP + WIDTH + GAP + 5, GAP + 80), EMPTY.0);
        assert_eq!((at(GAP + WIDTH / 2, GAP + high + 5), at(GAP + 5, GAP + high + 5)), ([200, 0, 0], EMPTY.0));
        // Words are below each tile, and never in the gap to the next one.
        let ink = |x: u32, y: u32, w: u32, h: u32| (x..x + w).flat_map(|x| (y..y + h).map(move |y| (x, y))).filter(|p| out[*p].0[0] > 90).count();
        for (x, y) in [(GAP, GAP), (2 * GAP + WIDTH, GAP), (GAP, GAP + high)] {
            assert!(ink(x, y + 160, WIDTH, LINE) > 20 && ink(x, y + 160 + LINE, WIDTH, LINE) > 20, "{x} {y}");
        }
        assert_eq!(ink(GAP + WIDTH, GAP + high, GAP, high - GAP), 0);
    }
}
