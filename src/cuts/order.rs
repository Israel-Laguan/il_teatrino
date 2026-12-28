//! The order of the cuts, and playing them one after the other.
//!
//! The place of a cut is a component of its own. A field of `IlTeatrinoCut` would change the print of every take.
use super::*;
use jackdaw_extension::scene::Tags;
use stage::core_eval::CoreSceneSource;

/// The place of a cut in the order, from 1. Without one, or with 0, it comes after those that have one.
#[derive(Component, Reflect, Default, Clone, PartialEq, Debug)]
#[reflect(Component, Default)]
pub struct CutOrder {
    pub place: u32,
}

/// Cuts with a place come first, then those of a core scene as its manifest has them, and then the others by name.
pub(super) fn sort<T>(mut cuts: Vec<(T, String, u32, u64)>, core: Option<&CoreSceneSource>) -> Vec<(T, String)> {
    let scene = core.and_then(|s| s.state.as_ref()?.active_scene());
    cuts.sort_by_cached_key(|(_, name, place, id)| {
        let listed = scene.and_then(|s| s.cuts.iter().find(|c| c.id == *name)).map_or(u32::MAX, |c| c.order);
        (if *place == 0 { u32::MAX } else { *place }, listed, name.clone(), *id)
    });
    cuts.into_iter().map(|(at, name, ..)| (at, name)).collect()
}
type Placed<'a> = (Entity, &'a IlTeatrinoCut, Option<&'a CutOrder>, Option<&'a SceneNodeId>, Option<&'a ImportedCut>);
/// What [`sort`] needs. The copy of an imported cut in the document wins, until the imported one goes with the next frame.
fn rows<'a>(cuts: impl Iterator<Item = Placed<'a>>) -> Vec<(Entity, String, u32, u64)> {
    let cuts: Vec<_> = cuts.collect();
    let own: BTreeSet<&str> = cuts.iter().filter(|c| c.4.is_none()).map(|c| c.1.name.as_str()).collect();
    let shown = cuts.iter().filter(|c| c.4.is_none() || !own.contains(c.1.name.as_str()));
    shown.map(|(e, cut, order, id, _)| (*e, cut.name.clone(), order.map_or(0, |o| o.place), id.map_or(u64::MAX, |id| id.0))).collect()
}
/// All cuts in their order, with the names inside them.
pub fn all(world: &mut World) -> Vec<(Entity, String)> {
    let cuts = rows(world.query::<Placed>().iter(world));
    sort(cuts, world.get_resource::<CoreSceneSource>())
}
/// The same for a system.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Order<'w, 's> {
    cuts: Query<'w, 's, Placed<'static>>,
    core: Option<Res<'w, CoreSceneSource>>,
}
impl Order<'_, '_> {
    pub fn names(&self) -> Vec<String> {
        sort(rows(self.cuts.iter()), self.core.as_deref()).into_iter().map(|c| c.1).collect()
    }
}

/// Give the cuts this order. Only those get a new place that need one. The caller makes it one undo step.
fn arrange(world: &mut World, wanted: &[Entity]) -> bool {
    if all(world).iter().map(|c| c.0).eq(wanted.iter().copied()) {
        return true;
    }
    wanted.iter().zip(1..).all(|(cut, place)| {
        if world.get::<CutOrder>(*cut).is_some_and(|o| o.place == place) {
            return true;
        }
        change::in_document(world, *cut).is_some_and(|cut| write_document(world, cut, &CutOrder { place }).is_finished())
    })
}
/// Put a new cut right behind another one.
pub(super) fn behind(world: &mut World, first: Entity, new: Entity) -> bool {
    let mut wanted: Vec<_> = all(world).into_iter().map(|c| c.0).filter(|e| *e != new).collect();
    let Some(at) = wanted.iter().position(|e| *e == first) else { return true };
    wanted.insert(at + 1, new);
    arrange(world, &wanted)
}

/// The order as JSON, for `cut.list` and after a move.
fn list(world: &mut World, search: &labels::Search) -> Value {
    let active = world.get_resource::<ActiveCutState>().and_then(|s| s.cut_name.clone());
    let (mut start, mut out) = (0, vec![]);
    for ((e, name), place) in all(world).into_iter().zip(1..) {
        let Some(cut) = world.get::<IlTeatrinoCut>(e) else { continue };
        let frames = cut.duration_frames.max(1);
        // Those that are not in the list still take their time.
        start += frames;
        if !search.finds(cut, world.get::<Tags>(e)) {
            continue;
        }
        let takes = world.get::<takes::Takes>(e);
        out.push(json!({
            "place": place, "cut": name, "id": world.get::<SceneNodeId>(e).map(key), "beat": cut.beat, "duration_frames": cut.duration_frames,
            "starts_at_frame": start - frames, "labels": world.get::<Tags>(e).map(|t| t.0.clone()).unwrap_or_default(),
            "takes": takes.map_or(0, |t| t.takes.len()), "chosen": takes.map(|t| t.chosen).filter(|n| *n > 0),
            "active": active.as_ref() == Some(&name), "imported": world.entity(e).contains::<ImportedCut>(),
            "ticks": notes::report(&cut.notes),
        }));
    }
    let (on, words) = world.get_resource::<Reel>().map_or((false, None), |r| (r.on, Some(r.line()).filter(|l| !l.is_empty())));
    let (playing, stopped) = if on { (words, None) } else { (None, words) };
    json!({"cuts": out, "frames": start, "seconds": start as f32 / sequence::FPS, "play_all": playing, "play_all_stopped": stopped})
}

#[operator(
    id = "il_teatrino.cut.list",
    allows_undo = false,
    label = "List cuts",
    params(
        label(String, doc = "Only cuts with this label"),
        text(String, doc = "Only cuts with this in their name, beat, note or labels. Big and small letters are the same"),
        all_scenes(bool, default = false, doc = "Search the saved files of all scenes of the project instead. Opens and changes none")
    ),
    description = "Report the cuts in their order as JSON, with length, labels, ticks and takes, and what play_all does. Places and starting frames are those in the whole film. With all_scenes, report the cuts of every saved scene by its file, and the files that cannot be read."
)]
pub fn cut_list(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let search = labels::Search { label: params.as_str("label").map(str::to_owned), text: params.as_str("text").unwrap_or_default().to_owned() };
    let report = if param_bool(&params, "all_scenes", false) {
        match scenes::report(world, &search) {
            Ok(report) => report.to_string(),
            Err(reason) => return refused(world, "cut", &reason),
        }
    } else {
        list(world, &search).to_string()
    };
    jackdaw_extension::op::report_to_caller(world, report);
    OperatorResult::Finished
}

#[operator(
    id = "il_teatrino.cut.move",
    allows_undo = false,
    label = "Move cut",
    params(
        cut(String, doc = "Name or id of the cut. The active one if omitted"),
        to(i64, doc = "Its new place, from 1"),
        by(i64, doc = "Or how many places later. Below 0 for earlier")
    ),
    description = "Change the place of a cut in the order, as one undo step, and report the order."
)]
pub fn cut_move(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let found = change::named(world, &params).and_then(|cut| {
        let mut wanted: Vec<_> = all(world).into_iter().map(|c| c.0).collect();
        let (now, count) = (wanted.iter().position(|e| *e == cut).ok_or("the cut is gone")? as i64, wanted.len() as i64);
        let to = match (params.as_int("to"), params.as_int("by")) {
            (Some(to), None) => to.saturating_sub(1),
            (None, Some(by)) => now.saturating_add(by),
            _ => return Err("give its new place with to, or a number of places with by".into()),
        };
        if to == now {
            return Err("the cut is already there".into());
        }
        if !(0..count).contains(&to) {
            return Err(format!("the cut is number {} of {count}, and cannot go there", now + 1));
        }
        wanted.remove(now as usize);
        wanted.insert(to as usize, cut);
        Ok(wanted)
    });
    let wanted = match found {
        Ok(wanted) => wanted,
        Err(reason) => return refused(world, "cut", &reason),
    };
    if !jackdaw_extension::op::with_history_span(world, "Move cut", |world| arrange(world, &wanted)) {
        return refused(world, "cut", "the editor could not write the order. Undo once if a part of it is there");
    }
    cut_list(In(default()), world)
}

/// Playing all cuts. It counts whole frames, so a cut lasts as long as its exported frames.
#[derive(Resource, Default)]
pub struct Reel {
    on: bool,
    /// The cut on screen, and the playhead that was set last.
    shown: Option<(Entity, f32)>,
    seconds: f32,
    /// Since when the actors of a new cut load.
    waiting: Option<std::time::Instant>,
    /// What the panel says.
    words: String,
}
impl Reel {
    pub fn on(&self) -> bool {
        self.on
    }
    pub fn stop(&mut self) {
        *self = Self::default();
    }
    pub fn line(&self) -> String {
        self.words.clone()
    }
}
const LOADING: std::time::Duration = std::time::Duration::from_secs(30);

#[operator(
    id = "il_teatrino.animation.play_all",
    allows_undo = false,
    label = "Play all",
    params(from(String, doc = "Name or id of the cut to start with. The first one if omitted")),
    description = "Play all cuts in their order through their cameras. It waits at each cut until its actors are loaded. animation.pause stops it."
)]
pub fn play_all(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    if world.resource::<capture::export::Exporting>().running() {
        return refused(world, "play", capture::export::RUNNING);
    }
    let cuts = all(world);
    let first = match params.as_str("from") {
        Some(name) => find(world, name),
        None => cuts.first().map(|c| c.0).ok_or_else(|| "the scene has no cuts".into()),
    };
    let first = match first {
        Ok(first) => first,
        Err(reason) => return refused(world, "play", &reason),
    };
    if let Some(twice) = cuts.iter().enumerate().find(|(i, c)| cuts[..*i].iter().any(|o| o.1 == c.1)) {
        return refused(world, "play", &format!("several cuts are named {} inside. Give the copies another name first", twice.1.1));
    }
    *world.resource_mut::<Reel>() = Reel { on: true, ..default() };
    world.resource_mut::<humanoid::Transport>().0 = true;
    show(world, first, 0.);
    OperatorResult::Finished
}
/// Show a cut some seconds after its start.
fn show(world: &mut World, cut: Entity, seconds: f32) {
    let frames = world.get::<IlTeatrinoCut>(cut).map_or(0, |c| c.duration_frames);
    let t = capture::export::playhead(seconds * sequence::FPS, frames).min(1.);
    let last = world.resource::<Reel>().shown.map(|s| s.0);
    _ = world.run_system_cached_with(apply_cut_at, (cut, t));
    let cuts = all(world);
    let mut reel = world.resource_mut::<Reel>();
    (reel.shown, reel.seconds) = (Some((cut, t)), seconds);
    if last != Some(cut) {
        reel.waiting = Some(std::time::Instant::now());
        let at = cuts.iter().position(|c| c.0 == cut).unwrap_or(0);
        reel.words = format!("Playing all cuts: {}, {} of {}", cuts.get(at).map_or("", |c| &c.1), at + 1, cuts.len());
    }
}
fn end(world: &mut World, words: String) {
    *world.resource_mut::<Reel>() = Reel { words, ..default() };
    world.resource_mut::<humanoid::Transport>().0 = false;
}
/// Move the playhead, and go to the next cut at the end of one.
pub fn play(world: &mut World) {
    if !world.resource::<Reel>().on {
        return;
    }
    // Pause, the slider and the buttons of the cuts all stop the transport.
    if !world.resource::<humanoid::Transport>().0 {
        return world.resource_mut::<Reel>().stop();
    }
    // A photo needs the playhead where it is.
    if world.query::<&capture::Still>().iter(world).next().is_some() {
        return;
    }
    let state = world.resource::<ActiveCutState>();
    let (name, t) = (state.cut_name.clone(), state.t);
    let cuts = all(world);
    let Some((cut, name)) = cuts.iter().find(|c| Some(&c.1) == name.as_ref()).cloned() else { return end(world, "The cut that played is gone".into()) };
    let frames = world.get::<IlTeatrinoCut>(cut).map_or(1, |c| c.duration_frames.max(1));
    if world.resource::<Reel>().shown != Some((cut, t)) {
        // A command went somewhere else. Play on from there.
        return show(world, cut, sequence::frame(t, frames) / sequence::FPS);
    }
    let mut passed = world.resource::<Time>().delta_secs();
    if let Some(since) = world.resource::<Reel>().waiting {
        // Until the cut is resolved, the actors are still those of the one before.
        let resolved = world.get_resource::<OnStage>().is_none_or(|s| s.cut.as_ref() == Some(&name));
        if !resolved || !world.run_system_cached_with(capture::cast_ready, name.clone()).unwrap_or(true) {
            if since.elapsed() > LOADING {
                return end(world, format!("Stopped at {name}: its actors did not load"));
            }
            // The camera can follow an actor that only now gets to its place.
            _ = world.run_system_cached_with(apply_cut_at, (cut, t));
            return;
        }
        // The first frame was on screen since the last update. Loading can have made that long, so it counts as one frame at most.
        world.resource_mut::<Reel>().waiting = None;
        passed = passed.min(1. / sequence::FPS);
    }
    let seconds = world.resource::<Reel>().seconds + passed;
    let length = frames as f32 / sequence::FPS;
    if seconds < length {
        return show(world, cut, seconds);
    }
    match cuts.iter().skip_while(|c| c.0 != cut).nth(1) {
        Some((next, _)) => show(world, *next, 0.),
        None => {
            show(world, cut, length);
            end(world, String::new());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(cuts: &[(&str, u32, u32)]) -> App {
        let mut app = App::new();
        app.init_resource::<Time>()
            .init_resource::<Reel>()
            .init_resource::<humanoid::Transport>()
            .init_resource::<ActiveCutState>()
            .init_resource::<stage::preview::PreviewLayer>()
            .init_resource::<capture::export::Exporting>()
            .add_systems(PreUpdate, play);
        for (i, (name, duration_frames, place)) in cuts.iter().enumerate() {
            let mut cut =
                app.world_mut().spawn((SceneNodeId(i as u64 + 1), IlTeatrinoCut { name: (*name).into(), duration_frames: *duration_frames, ..default() }));
            if *place > 0 {
                cut.insert(CutOrder { place: *place });
            }
        }
        app
    }
    fn names(app: &mut App) -> Vec<String> {
        all(app.world_mut()).into_iter().map(|c| c.1).collect()
    }
    fn after(app: &mut App, seconds: f32) -> (String, f32) {
        app.world_mut().resource_mut::<Time>().advance_by(std::time::Duration::from_secs_f32(seconds));
        app.update();
        let state = app.world().resource::<ActiveCutState>();
        (state.cut_name.clone().unwrap(), state.t)
    }

    #[test]
    fn places_count_first_and_then_the_manifest_and_the_names() {
        assert_eq!(names(&mut stage(&[("c", 1, 0), ("a", 1, 0), ("b", 1, 0)])), ["a", "b", "c"]);
        assert_eq!(names(&mut stage(&[("a", 1, 0), ("b", 1, 2), ("c", 1, 1), ("0", 1, 0)])), ["c", "b", "0", "a"]);
        let mut app = stage(&[("a", 1, 0), ("b", 1, 0), ("new", 1, 0)]);
        let anchor = json!({"camera": {"pos": [0, 0, 1], "target": [0, 0, 0], "focalLengthMm": 35}});
        let cut = |id, order| json!({"id": id, "order": order, "name": id, "durationFrames": 1, "deterministicSeed": 0, "start": anchor, "end": anchor});
        // The numbers in the manifest count, and not where a cut is in the list.
        let scene = serde_json::from_value(json!({"schemaVersion": 1, "id": "s", "name": "s", "cuts": [cut("a", 1), cut("b", 0)]})).unwrap();
        let mut state = il_teatrino_core::AppState { active_scene_id: Some("s".into()), ..default() };
        state.scenes.insert("s".into(), scene);
        app.insert_resource(CoreSceneSource { state: Some(state) });
        assert_eq!(names(&mut app), ["b", "a", "new"]);
    }

    #[test]
    fn all_cuts_play_for_as_long_as_their_frames() {
        let mut app = stage(&[("b", 31, 1), ("a", 1, 2), ("c", 16, 3)]);
        assert!(play_all(In(default()), app.world_mut()).is_finished());
        // While the first frame was on screen, its actors were found to be there. That counts as one frame at most.
        let (name, t) = after(&mut app, 5.);
        assert!(name == "b" && (t - 1. / 30.).abs() < 1e-5, "{t}");
        let (_, t) = after(&mut app, 0.5);
        assert!((t - 16. / 30.).abs() < 1e-5, "{t}");
        // The last frame stays for its thirtieth of a second.
        assert_eq!(after(&mut app, 0.48), ("b".into(), 1.));
        // A cut of one frame is shown at its end, as after Play.
        assert_eq!(after(&mut app, 0.05), ("a".into(), 1.));
        // It takes as long as one frame, and no longer.
        assert_eq!(after(&mut app, 0.034), ("c".into(), 0.));
        assert!(app.world().resource::<Reel>().line().contains("c, 3 of 3"));
        after(&mut app, 0.);
        assert_eq!(after(&mut app, 9.), ("c".into(), 1.));
        assert!(!app.world().resource::<Reel>().on() && !app.world().resource::<humanoid::Transport>().0);
    }

    #[test]
    fn an_imported_cut_with_a_copy_in_the_document_counts_once() {
        let mut app = stage(&[("a", 30, 2), ("b", 30, 1)]);
        app.world_mut().spawn((ImportedCut, IlTeatrinoCut { name: "a".into(), duration_frames: 30, ..default() }));
        app.world_mut().spawn((ImportedCut, IlTeatrinoCut { name: "c".into(), duration_frames: 30, ..default() }));
        let report = list(app.world_mut(), &default());
        assert_eq!((names(&mut app), report["frames"].as_u64()), (vec!["b".into(), "a".into(), "c".into()], Some(90)));
    }

    #[test]
    fn it_waits_for_actors_that_only_stand_there() {
        let mut app = stage(&[("a", 31, 0)]);
        let actor = Shown(humanoid::IlTeatrinoCharacter { avatar: "x".into(), ..default() });
        // Its detail level comes only after its model.
        let actor = app.world_mut().spawn(actor).id();
        // One without a model has nothing to wait for.
        app.world_mut().spawn(Shown(humanoid::IlTeatrinoCharacter::default()));
        assert!(play_all(In(default()), app.world_mut()).is_finished());
        after(&mut app, 0.);
        assert!(app.world().resource::<Reel>().waiting.is_some());
        app.world_mut().entity_mut(actor).insert(detail::Detail::default());
        after(&mut app, 0.);
        assert!(app.world().resource::<Reel>().waiting.is_some());
        app.world_mut().get_mut::<detail::Detail>(actor).unwrap().ready = true;
        after(&mut app, 0.);
        assert!(app.world().resource::<Reel>().waiting.is_none());
    }

    #[test]
    fn it_does_not_count_the_actors_of_the_cut_before() {
        let mut app = stage(&[("a", 31, 0), ("b", 31, 0)]);
        // The command can come after the cut of this update was resolved.
        app.insert_resource(OnStage { cut: Some("b".into()), ..default() });
        assert!(play_all(In(default()), app.world_mut()).is_finished());
        after(&mut app, 0.);
        assert!(app.world().resource::<Reel>().waiting.is_some());
        app.insert_resource(OnStage { cut: Some("a".into()), ..default() });
        after(&mut app, 0.);
        assert!(app.world().resource::<Reel>().waiting.is_none());
    }

    #[test]
    fn the_camera_follows_an_actor_while_the_cut_loads() {
        let mut app = stage(&[("a", 31, 0)]);
        let cut = find(app.world_mut(), "a").unwrap();
        app.world_mut().entity_mut(cut).insert(camera::IlTeatrinoLens { follow_entity: "Walker".into(), ..default() });
        let walker = app.world_mut().spawn((Name::new("Walker"), GlobalTransform::IDENTITY)).id();
        let view = app.world_mut().spawn((jackdaw_extension::viewport::MainViewportCamera, Transform::IDENTITY, Projection::default())).id();
        app.world_mut().spawn(Shown(IlTeatrinoTrack { cut: "a".into(), ..default() }));
        assert!(play_all(In(default()), app.world_mut()).is_finished());
        *app.world_mut().get_mut::<GlobalTransform>(walker).unwrap() = GlobalTransform::from_xyz(5., 0., 0.);
        after(&mut app, 0.);
        assert!(app.world().resource::<Reel>().waiting.is_some());
        assert_eq!(app.world().get::<Transform>(view).unwrap().translation.x, 5.);
    }

    #[test]
    fn it_waits_for_actors_and_follows_other_commands() {
        let mut app = stage(&[("a", 31, 0), ("b", 31, 0)]);
        let actor = app.world_mut().spawn(Shown(IlTeatrinoTrack { cut: "b".into(), ..default() })).id();
        assert!(play_all(In(default()), app.world_mut()).is_finished());
        after(&mut app, 0.);
        assert_eq!(after(&mut app, 2.), ("b".into(), 0.));
        // Its actor has no clip yet.
        assert_eq!(after(&mut app, 2.), ("b".into(), 0.));
        app.world_mut().entity_mut(actor).insert(BoundTrack::test(vec![]));
        after(&mut app, 0.);
        assert_eq!(after(&mut app, 0.5), ("b".into(), 0.5));
        *app.world_mut().resource_mut::<ActiveCutState>() = ActiveCutState { cut_name: Some("a".into()), t: 0.2 };
        after(&mut app, 0.);
        after(&mut app, 0.);
        let (name, t) = after(&mut app, 0.25);
        assert!(name == "a" && (t - 0.45).abs() < 1e-5, "{t}");
        // Pause ends it, and Play alone stays in the cut.
        app.world_mut().resource_mut::<humanoid::Transport>().0 = false;
        after(&mut app, 0.);
        assert!(!app.world().resource::<Reel>().on());
        // An actor that never loads.
        app.world_mut().entity_mut(actor).remove::<BoundTrack>();
        let b = find(app.world_mut(), "b").unwrap();
        *app.world_mut().resource_mut::<Reel>() = Reel { on: true, ..default() };
        app.world_mut().resource_mut::<humanoid::Transport>().0 = true;
        show(app.world_mut(), b, 0.);
        app.world_mut().resource_mut::<Reel>().waiting = std::time::Instant::now().checked_sub(LOADING * 2);
        after(&mut app, 0.);
        assert!(app.world().resource::<Reel>().line().contains("Stopped at b"));
        // Whoever waits for the end of it sees that it is over.
        let report = list(app.world_mut(), &default());
        assert!(report["play_all"].is_null() && report["play_all_stopped"].as_str().unwrap().contains("did not load"), "{report}");
        app.world_mut().resource_mut::<Reel>().stop();
        assert_eq!(app.world().resource::<Reel>().line(), "");
        assert!(!app.world().resource::<humanoid::Transport>().0);
    }
}
