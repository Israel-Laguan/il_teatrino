//! Measure how far lips and lids go through each other: `faces [--only NAMES] [--list] HEAD.glb ...`.
//!
//! It takes the full heads of the Rocketbox release and plays them by the rules of the extension, without the editor. `--only facs`
//! or `sranipal` leaves the morphs of the other conventions out, so that a head with such names alone is tested on real shapes.
//! Lips are pairs of vertices that touch at rest and that the jaw pulls apart. They cross if the lower one is above the upper one.
use glam::{DMat4, DVec3};
use il_teatrino_model::channels::{EXPRESSIONS, VISEMES};
use il_teatrino_model::face::{self, System};
use il_teatrino_model::limits::{self, Limits, Lips};
use il_teatrino_model::rig::RigProfile;
use model_tools::Result;
use model_tools::canonicalize::rocketbox;
use model_tools::document::{Model, index, list};
use model_tools::scene::Tree;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Vertices this close at rest are one place on two lips or lids, in metres.
const NEAR: f64 = 0.0025;

struct Head {
    names: Vec<String>,
    profile: RigProfile,
    rest: Vec<DVec3>,
    /// By morph, then by vertex.
    moves: Vec<Vec<DVec3>>,
}

struct Player<'a> {
    head: &'a Head,
    channels: Vec<String>,
    balance: Vec<f32>,
    limits: Limits,
}

fn read(path: &Path, only: Option<System>) -> Result<Head> {
    let model = Model::read(path)?;
    let doc = &model.doc;
    let worlds = Tree::new(doc)?.rest(doc);
    let mut head = Head { names: vec![], profile: RigProfile::default(), rest: vec![], moves: vec![] };
    for node in list(doc, "nodes") {
        let (Some(mesh), Some(skin)) = (index(&node["mesh"]), index(&node["skin"])) else { continue };
        let (mesh, skin) = (&doc["meshes"][mesh], &doc["skins"][skin]);
        let names: Vec<_> = list(&mesh["extras"], "targetNames").iter().filter_map(Value::as_str).map(str::to_owned).collect();
        if names.is_empty() {
            continue;
        }
        if head.names.is_empty() {
            head.moves = vec![vec![]; names.len()];
            head.names = names;
        } else if head.names != names {
            return Err("two meshes have different morphs".into());
        }
        // At rest, every joint puts the skin in the same place.
        let joint = list(skin, "joints").first().and_then(index).ok_or("a skin has no joints")?;
        let binds = model.array(&skin["inverseBindMatrices"])?;
        let place = worlds[joint] * DMat4::from_cols_array(&std::array::from_fn(|c| binds.get(0, c)));
        for primitive in list(mesh, "primitives") {
            let points = model.array(&primitive["attributes"]["POSITION"])?;
            let at = |a: &model_tools::array::Array, v: usize| DVec3::new(a.get(v, 0), a.get(v, 1), a.get(v, 2));
            head.rest.extend((0..points.len()).map(|v| place.transform_point3(at(points, v))));
            for (to, target) in head.moves.iter_mut().zip(list(primitive, "targets")) {
                match model.array(&target["POSITION"]) {
                    Ok(delta) => to.extend((0..points.len()).map(|v| place.transform_vector3(at(delta, v)))),
                    Err(_) => to.extend((0..points.len()).map(|_| DVec3::ZERO)),
                }
            }
        }
    }
    if head.names.is_empty() {
        return Err("no morphs".into());
    }
    let mut rig = rocketbox::profile(doc, "")?;
    if let Some(only) = only {
        let keep: Vec<_> = head.names.iter().map(|n| face::known(n).is_some_and(|(system, _)| system == only)).collect();
        let kept = |i: &usize| keep[*i];
        head.moves = (0..keep.len()).filter(kept).map(|i| std::mem::take(&mut head.moves[i])).collect();
        head.names = (0..keep.len()).filter(kept).map(|i| std::mem::take(&mut head.names[i])).collect();
        // Such a model has no mapping of its own.
        rig["aliases"] = json!({});
        rig["exclusive_groups"] = json!([]);
    }
    head.profile = RigProfile::from_tag(&json!({"rig": rig})).ok_or("the rig profile is not valid")?;
    head.profile.learn(head.names.iter().map(String::as_str));
    Ok(head)
}

/// What a case plays: expressions, visemes and channels, as a performance has them.
type Case = &'static [(&'static str, f32)];

impl<'a> Player<'a> {
    /// As `Face::new` in the extension.
    fn new(head: &'a Head) -> Self {
        let channels: Vec<_> = head.names.iter().map(|n| head.profile.channel(n).to_owned()).collect();
        let mut limits = Limits::new(&channels, &head.profile.exclusive_groups);
        let size = |i: usize| head.moves[i].iter().map(|m| m.length_squared() as f32).sum::<f32>().sqrt();
        let shapes = ["MouthClose", "JawOpen"].map(|k| (0..channels.len()).filter(|i| channels[*i] == k).collect::<Vec<_>>());
        if !shapes[1].is_empty() {
            let mean = |s: &Vec<usize>, v: usize| s.iter().map(|i| head.moves[*i][v].y as f32).sum::<f32>() / s.len() as f32;
            let lips: Vec<_> = (0..head.rest.len()).map(|v| shapes.each_ref().map(|s| mean(s, v))).collect();
            let of = |k: &str| -> Vec<[f32; 3]> {
                let all: Vec<_> = (0..channels.len()).filter(|i| channels[*i] == k).collect();
                (0..head.rest.len())
                    .map(|v| (all.iter().map(|i| head.moves[*i][v].as_vec3()).sum::<glam::Vec3>() / all.len().max(1) as f32).to_array())
                    .collect()
            };
            let rest: Vec<_> = head.rest.iter().map(|p| p.as_vec3().to_array()).collect();
            let (jaw, close, pp) = (of("JawOpen"), of("MouthClose"), of("PP"));
            let found = Lips::find(&rest, &jaw, &of("MouthPucker"));
            if !shapes[0].is_empty()
                && let Some(share) = limits::closing(&lips)
            {
                limits = limits.with_closing(found.as_ref().map_or(share, |l| l.closing(share, &rest, &jaw, &close)));
            }
            limits = limits.with_room(found.map_or(0., |l| l.room(&rest, &jaw, &pp)));
        }
        let mut balance = vec![1.; channels.len()];
        for left in 0..channels.len() {
            let Some(other) = channels[left].strip_suffix("Left").filter(|_| face::base(&channels[left]) != channels[left]).map(|b| format!("{b}Right")) else {
                continue;
            };
            if let Some(right) = channels.iter().position(|n| *n == other) {
                [balance[left], balance[right]] = limits::balance(size(left), size(right));
            }
        }
        Self { head, channels, balance, limits }
    }

    /// The weights of a case, as `performance::apply` computes them.
    fn weights(&self, case: Case, limited: bool) -> Vec<f32> {
        let get = |k: &str| case.iter().find(|c| c.0 == k).map_or(0., |c| c.1);
        let speech = VISEMES.map(get);
        let strength = speech[1..].iter().sum::<f32>();
        let mut x: Vec<_> = (self.channels.iter().zip(&self.balance))
            .map(|(n, side)| {
                let mut x = get(n);
                for (name, spec) in EXPRESSIONS {
                    for (k, v) in face::parts(spec) {
                        let weight = get(name) * v;
                        if n == k {
                            x += if face::base(k) == k { limits::balanced(weight, if limited { *side } else { 1. }) } else { weight };
                        } else if face::base(n) == k && face::base(k) == k {
                            x += limits::balanced(weight, if limited { *side } else { 1. });
                        }
                    }
                }
                if n.starts_with("Jaw") || n == "TongueOut" {
                    x *= 1. - strength.min(1.);
                }
                if n.starts_with("Mouth") {
                    x *= 1. - strength * 0.35 - speech[1] * 0.65;
                }
                x.clamp(0., 1.)
            })
            .collect();
        if limited {
            self.limits.apply(&mut x);
        }
        x
    }

    fn posed(&self, x: &[f32], v: usize) -> DVec3 {
        self.head.rest[v] + x.iter().zip(&self.head.moves).filter(|(x, _)| **x > 0.).map(|(x, m)| m[v] * f64::from(*x)).sum::<DVec3>()
    }

    fn of(&self, channels: &[&str], v: usize) -> DVec3 {
        self.channels.iter().zip(&self.head.moves).filter(|(n, _)| channels.contains(&n.as_str())).map(|(_, m)| m[v]).sum()
    }

    /// Pairs of an upper and a lower vertex that touch at rest and that `opens` parts. `soft` moves both, unlike teeth or eyes.
    fn pairs(&self, opens: &[&str], soft: &[&str], lower_moves: bool) -> Vec<[usize; 2]> {
        let n = self.head.rest.len();
        let down: Vec<_> = (0..n).map(|v| -self.of(opens, v).y).collect();
        let most = down.iter().copied().fold(0., f64::max);
        let is_soft: Vec<_> = (0..n).map(|v| soft.iter().any(|k| self.of(&[k], v).length() > 0.0005)).collect();
        let (moving, still): (Vec<_>, Vec<_>) =
            ((0..n).filter(|v| is_soft[*v] && down[*v] > most * 0.4).collect(), (0..n).filter(|v| is_soft[*v] && down[*v] < most * 0.2).collect());
        let near = |v: &usize| {
            let at = self.head.rest[*v];
            let other = still.iter().copied().min_by(|a, b| self.head.rest[*a].distance_squared(at).total_cmp(&self.head.rest[*b].distance_squared(at)))?;
            (self.head.rest[other].distance(at) < NEAR).then_some(if lower_moves { [other, *v] } else { [*v, other] })
        };
        moving.iter().filter_map(near).collect()
    }

    /// How far the lower vertices are above the upper ones, and how far they are apart, at most, in mm.
    fn crossing(&self, x: &[f32], pairs: &[[usize; 2]]) -> [f64; 2] {
        let gaps = pairs.iter().map(|[u, l]| (self.posed(x, *u).y - self.posed(x, *l).y) * 1000.);
        gaps.fold([0., 0.], |[cross, gap], g| [f64::max(cross, -g), f64::max(gap, g)])
    }
}

const CASES: &[(&str, Case)] = &[
    ("neutral", &[]),
    ("MouthClose", &[("MouthClose", 1.)]),
    ("MouthClose with JawOpen", &[("MouthClose", 1.), ("JawOpen", 1.)]),
    ("MouthClose with half JawOpen", &[("MouthClose", 1.), ("JawOpen", 0.5)]),
    ("PP", &[("PP", 1.)]),
    ("PP, half", &[("PP", 0.5)]),
    ("PP with smile", &[("PP", 1.), ("happy", 1.)]),
    ("FF", &[("FF", 1.)]),
    ("TongueOut", &[("TongueOut", 1.)]),
    ("sad", &[("sad", 1.)]),
    ("angry", &[("angry", 1.)]),
    ("determined", &[("determined", 1.)]),
    ("smirking", &[("smirking", 1.)]),
    ("happy", &[("happy", 1.)]),
];

fn measure(path: &Path, only: Option<System>) -> Result<Value> {
    let head = read(path, only)?;
    let player = Player::new(&head);
    // The convention that is left may lack a shape that parts the lips from the teeth.
    let whole = read(path, None)?;
    let judge = Player::new(&whole);
    let lips = judge.pairs(&["JawOpen"], &["MouthPucker"], true);
    if lips.len() < 6 {
        return Err("no matching lip vertices".into());
    }
    let mut out = BTreeMap::new();
    for (name, case) in CASES {
        out.insert(*name, [false, true].map(|limited| player.crossing(&player.weights(case, limited), &lips)));
    }
    Ok(json!({"lips": lips.len(), "cases": out}))
}

fn main() -> Result<()> {
    let mut args: Vec<_> = std::env::args().skip(1).collect();
    let mut only = None;
    if let Some(i) = args.iter().position(|a| a == "--only") {
        args.remove(i);
        only = Some(match args.get(i).map(String::as_str) {
            Some("facs") => System::Facs,
            Some("sranipal") => System::SRanipal,
            Some("arkit") => System::ArKit,
            _ => return Err("--only takes facs, sranipal or arkit".into()),
        });
        args.remove(i);
    }
    let listed = args.iter().position(|a| a == "--list").map(|i| args.remove(i)).is_some();
    if args.is_empty() {
        return Err("usage: faces [--only facs|sranipal|arkit] [--list] HEAD.glb ...".into());
    }
    let next = AtomicUsize::new(0);
    let work = || {
        let mut out = Vec::new();
        while let Some(path) = args.get(next.fetch_add(1, Ordering::Relaxed)) {
            let name = Path::new(path).file_name().unwrap_or_default().to_string_lossy();
            out.push((name.split('.').next().unwrap_or_default().to_owned(), measure(Path::new(path), only)));
        }
        out
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    // Not by name, because two files can have the same.
    let mut heads: Vec<_> = std::thread::scope(|s| {
        let workers: Vec<_> = (0..threads).map(|_| s.spawn(work)).collect();
        workers.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    heads.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, head) in &heads {
        match head {
            Err(e) => println!("{name}: {e}"),
            Ok(v) if listed => println!("{name}: {v}"),
            _ => {}
        }
    }
    let found: Vec<_> = heads.iter().filter_map(|(n, h)| Some((n, h.as_ref().ok()?))).collect();
    println!("{} heads. Median, then the worst head, in mm", found.len());
    println!("{:32}{:36}{:36}{:36}", "", "cross, without limits", "cross, with limits", "gap, with limits");
    for (case, _) in CASES {
        print!("{case:32}");
        for [limited, k] in [[0, 0], [1, 0], [1, 1]] {
            let mut all: Vec<_> = found.iter().map(|(n, h)| (h["cases"][case][limited][k].as_f64().unwrap_or_default(), n.as_str())).collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            let Some(worst) = all.last() else { continue };
            print!("{:36}", format!("{:.1}, {:.1} {}", all[all.len() / 2].0, worst.0, worst.1));
        }
        println!();
    }
    Ok(())
}
