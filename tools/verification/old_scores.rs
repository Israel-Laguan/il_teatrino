//! Plays scores on a model and writes every joint, face weight and prop of every frame. `old_scores.py` copies this file into two
//! versions of the extension, so it may only use what both have. `moved` is the part that differs: it brings the scene to the newest form
//! that the version knows, as opening it in the editor does. It is a test, because the systems that play a score are private.
use super::*;
use jackdaw_extension::scene::SceneNodeId;
use std::path::{Path, PathBuf};

const FRAMES: u32 = 121;
/// The length of the second cut, which has an actor of its own.
const SECOND: u32 = 61;

/// The systems that move an actor, in the order of the editor.
fn stage(assets: &str) -> App {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin { file_path: assets.into(), ..default() },
        bevy::world_serialization::WorldSerializationPlugin,
        bevy::mesh::MeshPlugin,
        bevy::image::ImagePlugin::default(),
        bevy::animation::AnimationPlugin,
        bevy::gltf::GltfPlugin::default(),
    ))
    .init_resource::<Assets<StandardMaterial>>()
    .init_resource::<stage::preview::PreviewLayer>()
    .init_resource::<stage::GraphCache>()
    .init_resource::<humanoid::Transport>()
    .insert_resource(ActiveCutState { cut_name: Some("c".into()), t: 0. })
    .add_observer(canonical::detect_canonical_actors)
    .add_systems(First, stage::preview::restore)
    .add_systems(Update, (humanoid::index_rigs, learn, hands::measure, bind, hands::skin::fit, hands::sync, stage::stage_tracks).chain())
    .add_systems(PostUpdate, (gaze::restore, stage::restore, performance::restore, constraints::restore).chain().before(bevy::app::AnimationSystems))
    .add_systems(
        PostUpdate,
        (constraints::apply, detail::expressions, performance::apply, stage::pose, hands::place, stage::preview::apply, gaze::apply)
            .chain()
            .after(bevy::app::AnimationSystems)
            .before(TransformSystems::Propagate),
    );
    moved::install(&mut app);
    app.finish();
    app.cleanup();
    for (id, name, duration_frames, end) in [(1, "c", FRAMES, Vec3::new(-2., 1.2, 3.)), (2, "d", SECOND, Vec3::new(0.4, 1.5, 2.))] {
        app.world_mut().spawn((SceneNodeId(id), IlTeatrinoCut { name: name.into(), duration_frames, start_eye: Vec3::new(1., 1.7, 3.), end_eye: end, ..default() }));
    }
    app.world_mut().spawn((Name::new("Lamp"), Transform::from_xyz(-1.5, 2., 1.), Visibility::default()));
    app
}

/// `entry` is a performance, or `{"actor": {...}}` with fields of the character as well.
fn actor(app: &mut App, (id, cut, name): (u64, &str, &str), file: &str, entry: &Value, [from, to]: [Vec3; 2], turn: f32) -> Entity {
    let own = &entry["actor"];
    let performance = if own.is_null() { Some(entry) } else { own.get("performance") };
    let text = |key: &str| own[key].as_str().unwrap_or_default().to_owned();
    let character = Character {
        performance: performance.map(Value::to_string).unwrap_or_default(),
        face: text("face"),
        contacts: text("contacts"),
        blink: own["blink"] == true,
        gaze_x: own["gaze_x"].as_f64().unwrap_or_default() as f32,
        gaze_y: own["gaze_y"].as_f64().unwrap_or_default() as f32,
        seed: 7,
        ..default()
    };
    let track = IlTeatrinoTrack { cut: cut.into(), start: from, end: to, end_sec: 4., clip: format!("{file}#Animation0"), ..default() };
    let scene = WorldAssetRoot(app.world().resource::<AssetServer>().load(format!("{file}#Scene0")));
    let pose = IlTeatrinoPose { bone_overrides: text("pose"), ..default() };
    app.world_mut()
        .spawn((SceneNodeId(id), scene, Name::new(name.to_owned()), Transform::from_rotation(Quat::from_rotation_y(turn)), Visibility::default(), character, track, pose))
        .id()
}

fn world(app: &App, e: Entity) -> Transform {
    std::iter::successors(Some(e), |e| app.world().get::<ChildOf>(*e).map(ChildOf::parent))
        .skip(1)
        .fold(*app.world().get::<Transform>(e).unwrap(), |t, e| app.world().get::<Transform>(e).unwrap().mul_transform(t))
}

fn ready(app: &mut App, actor: Entity, needs_score: bool, grips: bool) -> bool {
    let props = app.world_mut().query::<&hands::Held>().iter(app.world()).filter(|h| h.root == actor).count();
    let w = app.world();
    w.get::<RigBindings>(actor).is_some()
        && w.get::<RigProfile>(actor).is_some()
        && w.get::<stage::BoundTrack>(actor).is_some()
        && w.get::<Score>(actor).is_some() == needs_score
        && props == usize::from(grips)
}

/// The names of all values, and the values of each frame.
fn play(assets: &str, file: &str, entry: &Value) -> (Vec<String>, Vec<f32>) {
    let mut app = stage(assets);
    let main = actor(&mut app, (10, "c", "Actor0"), file, entry, [Vec3::new(0.2, 0., 0.), Vec3::new(-0.2, 0., 0.3)], 0.4);
    let other = actor(&mut app, (11, "c", "Actor1"), file, &json!({}), [Vec3::new(0.3, 0., 1.6); 2], std::f32::consts::PI);
    let later = actor(&mut app, (12, "d", "Actor2"), file, entry, [Vec3::new(0.1, 0., 0.5), Vec3::new(0.6, 0., 0.2)], -0.7);
    moved::migrate(app.world_mut());
    let score = if entry["actor"].is_null() { Some(entry) } else { entry["actor"].get("performance") };
    let grips = score.is_some_and(|s| s.get("grip").is_some());
    let show = |app: &mut App, cut: &str, frame: u32| {
        let last = if cut == "c" { FRAMES } else { SECOND } - 1;
        *app.world_mut().resource_mut::<ActiveCutState>() = ActiveCutState { cut_name: Some(cut.into()), t: frame as f32 / last as f32 };
    };
    // An actor of another cut is let go, so each change of the cut has to wait for the cast.
    let settle = |app: &mut App, cut: &str| {
        let start = std::time::Instant::now();
        show(app, cut, 0);
        app.update();
        while !(if cut == "c" { ready(app, main, score.is_some(), grips) && ready(app, other, true, false) } else { ready(app, later, score.is_some(), grips) }) {
            assert!(start.elapsed().as_secs() < 60, "{file} does not load or this score does not bind: {entry}");
            app.update();
            std::thread::yield_now();
        }
        // Grips are fitted in the frames after.
        (0..5).for_each(|_| app.update());
    };
    let (mut names, mut values) = (vec![], vec![]);
    // The first cut, the second, and the first again.
    let plan = (0..FRAMES).map(|f| ("c", f)).chain((0..SECOND).step_by(2).map(|f| ("d", f))).chain((0..FRAMES).step_by(10).map(|f| ("c", f)));
    let mut cut = "";
    for (next, frame) in plan {
        if next != cut {
            settle(&mut app, next);
            cut = next;
        }
        let main = if cut == "c" { main } else { later };
        show(&mut app, cut, frame);
        app.update();
        let mut now: Vec<(String, f32)> = vec![];
        let mut place = |name: &str, t: Transform| {
            for (k, v) in "xyz".chars().zip(t.translation.to_array()).chain("abcd".chars().zip(t.rotation.to_array())) {
                now.push((format!("{name}.{k}"), v));
            }
        };
        let rig = app.world().get::<RigBindings>(main).unwrap();
        let mut bones: Vec<_> = rig.named_bones.iter().collect();
        bones.sort();
        for (name, e) in bones {
            if app.world().get::<Transform>(*e).is_some() {
                // The root has the name of the actor, which is another one in the second cut.
                let name = if *e == main { "root" } else { name.as_str() };
                place(&format!("joint {name}"), world(&app, *e));
            }
        }
        let faces = rig.faces.clone();
        let held = app.world_mut().query::<(Entity, &hands::Held)>().iter(app.world()).find(|(_, h)| h.root == main).map(|(e, _)| e);
        if let Some(e) = held {
            place("prop", world(&app, e));
        }
        for (i, e) in faces.iter().enumerate() {
            let weights = app.world().get::<MorphWeights>(*e).unwrap();
            let mesh = app.world().resource::<Assets<Mesh>>().get(weights.first_mesh().unwrap()).unwrap();
            let morphs = mesh.try_morph_target_names().ok().flatten().unwrap();
            now.extend(morphs.iter().zip(weights.weights()).map(|(n, w)| (format!("face{i} {n}"), *w)));
        }
        if names.is_empty() {
            names = now.iter().map(|(n, _)| n.clone()).collect();
        }
        assert!(names.iter().eq(now.iter().map(|(n, _)| n)), "the values change their names at frame {frame}");
        values.extend(now.into_iter().map(|(_, v)| v));
    }
    (names, values)
}

#[test]
#[ignore = "old_scores.py runs it"]
fn dump() {
    let var = |k: &str| std::env::var(k).unwrap_or_else(|_| panic!("{k} is not set"));
    let out = PathBuf::from(var("OLD_SCORES_OUT"));
    std::fs::write(out.join("commit"), env!("OLD_SCORES_COMMIT")).unwrap();
    let scores: BTreeMap<String, Value> = serde_json::from_slice(&std::fs::read(var("OLD_SCORES")).unwrap()).unwrap();
    let assets = var("OLD_SCORES_ASSETS");
    let models = var("OLD_SCORES_MODELS");
    let all: Vec<_> = models.split(',').flat_map(|file| scores.iter().map(move |(name, entry)| (file, name, entry))).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    // Each has its own app, so they do not share anything.
    std::thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| {
                while let Some((file, name, entry)) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                    let (names, values) = play(&assets, file, entry);
                    let to = |end: &str| out.join(format!("{}~{name}.{end}", Path::new(file).file_stem().unwrap().to_string_lossy()));
                    std::fs::write(to("json"), serde_json::to_vec(&names).unwrap()).unwrap();
                    std::fs::write(to("f32"), values.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>()).unwrap();
                }
            });
        }
    });
}
