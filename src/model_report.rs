//! The shared model report for the selected actor, in the panel and through MCP.
//!
//! The file is read again through its asset source, so the editor and `inspect` report the same facts. `loaded` adds what
//! only the running scene knows.
use super::*;
use bevy::{
    asset::AssetPath,
    mesh::morph::MorphWeights,
    tasks::{IoTaskPool, Task, block_on, poll_once},
};
use humanoid::RigBindings;
use il_teatrino_core::CanonicalBone;
use il_teatrino_model::{ModelReport, Status, inspect};
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeSet;

/// All of the report.
#[derive(Component)]
pub(crate) struct ModelReportText;
/// The report in one line.
#[derive(Component)]
pub(crate) struct ReportLine;
/// What is wrong with the model, in short.
#[derive(Component)]
pub(crate) struct ReportProblems;

/// The report of the selected model. Only one is kept.
#[derive(Resource, Default)]
pub(crate) struct Inspected {
    model: Option<AssetId<WorldAsset>>,
    task: Option<Task<Result<ModelReport, String>>>,
    report: Option<Result<ModelReport, String>>,
}

/// What the scene has bound at the current level of detail.
#[derive(Debug, PartialEq, Serialize)]
struct Loaded {
    bound_controls: usize,
    missing_controls: Vec<&'static str>,
    /// Finger joints named by the rig bindings that the scene does not have.
    missing_finger_joints: Vec<String>,
    morph_targets: BTreeSet<String>,
    /// Palm and fingers in the frame of each hand.
    hands: Value,
}

type Models<'w, 's> = Query<
    'w,
    's,
    (&'static WorldAssetRoot, Option<&'static RigBindings>, Option<&'static RigProfile>, Option<&'static hands::HandRig>),
    (With<Selected>, Without<canonical::GarmentSlotRoot>, Without<canonical::PropSocketRoot>),
>;

fn read(server: &AssetServer, path: &AssetPath) -> Result<ModelReport, String> {
    let source = server.get_source(path.source()).map_err(|e| e.to_string())?;
    let bytes = block_on(capture::read_source_bytes(source, path.path())).ok_or("the file cannot be read")?;
    inspect(&bytes, &|uri| block_on(capture::read_source_bytes(source, &path.path().parent()?.join(uri))))
}

fn loaded(rig: &RigBindings, profile: Option<&RigProfile>, hands: Option<&hands::HandRig>, weights: impl Fn(Entity) -> Option<Vec<String>>) -> Loaded {
    let missing: Vec<_> = CanonicalBone::CORE_BONES.iter().map(|b| b.crosswalk_name()).filter(|n| !rig.bones.contains_key(*n)).collect();
    Loaded {
        bound_controls: CanonicalBone::CORE_BONES.len() - missing.len(),
        missing_controls: missing,
        missing_finger_joints: RigProfile::or_empty(profile).fingers.values().flatten().filter(|n| !rig.bones.contains_key(*n)).cloned().collect(),
        morph_targets: rig.faces.iter().filter_map(|e| weights(*e)).flatten().collect(),
        hands: hands.map_or(Value::Null, hands::HandRig::report),
    }
}

fn morph_names(weights: &MorphWeights, meshes: &Assets<Mesh>) -> Option<Vec<String>> {
    Some(meshes.get(weights.first_mesh()?)?.try_morph_target_names().ok()??.to_vec())
}

fn summary(file: &str, report: &ModelReport, loaded: Option<&Loaded>) -> String {
    let kind = report.claim.kind.as_deref().unwrap_or("no Il Teatrino tag");
    let verified: Vec<_> = report.capabilities.iter().filter(|(_, c)| c.status == Status::Verified).map(|(name, _)| *name).collect();
    let mut text = format!("Model {file}: {kind}");
    if !verified.is_empty() {
        text += &format!("\nVerified: {}", verified.join(", "));
    }
    for (name, c) in report.capabilities.iter().filter(|(_, c)| c.status != Status::Verified) {
        text += &format!("\n{name} {}: {}. {}", c.status.label(), c.evidence, c.fix);
    }
    if let Some(posing) = report.capabilities.get("posing").filter(|c| !c.missing.is_empty()) {
        text += &format!("\nMissing controls: {}", posing.missing.join(", "));
    }
    for p in &report.problems {
        text += &format!("\nProblem: {}. {}", p.message, p.fix);
    }
    match loaded {
        Some(l) => {
            text += &format!("\nLoaded: {} of 17 controls, {} morph targets", l.bound_controls, l.morph_targets.len());
            if !l.missing_finger_joints.is_empty() {
                text += &format!("\nFinger joints not in the scene: {}", l.missing_finger_joints.join(", "));
            }
        }
        // `index_rigs` binds only characters with a skin and an animation player.
        None => {
            text += "\nLoaded: no rig bindings. They need an IlTeatrinoCharacter component, a skin and an animation player, which any clip in the file adds. They appear a moment after loading"
        }
    }
    text
}

/// `canonical_humanoid, 17 of 17 controls, 2 problems`, and one short line for each problem.
fn brief(report: &ModelReport, loaded: Option<&Loaded>) -> (String, Vec<String>) {
    let kind = report.claim.kind.as_deref().unwrap_or("no Il Teatrino tag");
    let controls = loaded.map_or_else(|| "no rig bindings".into(), |l| format!("{} of 17 controls", l.bound_controls));
    let other = report.capabilities.iter().filter(|(_, c)| c.status != Status::Verified);
    let mut problems: Vec<_> = other.map(|(name, c)| format!("{name} {}: {}", c.status.label(), c.evidence)).collect();
    problems.extend(report.problems.iter().map(|p| p.message.clone()));
    if let Some(l) = loaded {
        let joints = [("Controls", l.missing_controls.join(", ")), ("Finger joints", l.missing_finger_joints.join(", "))];
        problems.extend(joints.into_iter().filter(|j| !j.1.is_empty()).map(|(what, names)| format!("{what} not in the scene: {names}")));
    }
    let count = match problems.len() {
        0 => "no problems".into(),
        1 => "1 problem".into(),
        n => format!("{n} problems"),
    };
    (format!("{kind}, {controls}, {count}"), problems)
}

/// Inspect the selected model once, again after a replacement or a reload of the file.
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub(crate) fn refresh(
    selected: Models,
    server: Option<Res<AssetServer>>,
    meshes: Option<Res<Assets<Mesh>>>,
    weights: Query<&MorphWeights>,
    mut events: MessageReader<AssetEvent<WorldAsset>>,
    mut state: ResMut<Inspected>,
    mut texts: Query<(&mut Text, Has<ReportLine>, Has<ReportProblems>), Or<(With<ModelReportText>, With<ReportLine>, With<ReportProblems>)>>,
) {
    let reloaded: Vec<_> = events.read().filter_map(|e| if let AssetEvent::Modified { id } = e { Some(*id) } else { None }).collect();
    let (mut msg, mut line, mut problems) = (String::new(), String::new(), vec![]);
    if let (Ok((root, rig, profile, hands)), Some(server)) = (selected.single(), server)
        && let Some(path) = root.0.path()
    {
        let id = root.0.id();
        if state.model != Some(id) || reloaded.contains(&id) {
            let (server, path) = (server.clone(), path.clone_owned());
            *state = Inspected { model: Some(id), task: Some(IoTaskPool::get().spawn(async move { read(&server, &path) })), report: None };
        }
        if let Some(result) = state.task.as_mut().and_then(|task| block_on(poll_once(task))) {
            state.report = Some(result);
            state.task = None;
        }
        let file = path.path().display();
        msg = match &state.report {
            None => {
                line = "reading".into();
                format!("Model {file}: reading")
            }
            Some(Err(e)) => {
                line = "1 problem".into();
                problems.push(e.clone());
                format!("Model {file}: {e}")
            }
            Some(Ok(report)) => {
                let loaded = rig.map(|rig| loaded(rig, profile, hands, |e| morph_names(weights.get(e).ok()?, meshes.as_deref()?)));
                (line, problems) = brief(report, loaded.as_ref());
                summary(&file.to_string(), report, loaded.as_ref())
            }
        };
    } else if state.model.is_some() {
        *state = Inspected::default();
    }
    let problems = problems.join("\n");
    for (mut text, is_line, is_problems) in &mut texts {
        let words = if is_line {
            &line
        } else if is_problems {
            &problems
        } else {
            &msg
        };
        if text.0 != *words {
            text.0.clone_from(words);
        }
    }
}

/// Write one view of the report. Operators cannot return data, so each writes a JSON file.
fn write(world: &mut World, params: &OperatorParameters, view: impl FnOnce(&ModelReport, Option<&Loaded>) -> Value) -> OperatorResult {
    let Some(path) = params.as_str("path").filter(|p| p.ends_with(".json")) else { return refused(world, "model", "path must end in .json") };
    let target = params.as_str("entity");
    let mut models = world.query_filtered::<(Entity, Option<&Name>, Has<Selected>), (
        With<WorldAssetRoot>,
        Without<canonical::GarmentSlotRoot>,
        Without<canonical::PropSocketRoot>,
    )>();
    let mut found = models.iter(world).filter(|(_, name, selected)| target.map_or(*selected, |t| name.is_some_and(|n| n.as_str() == t)));
    let root = match (found.next(), found.next()) {
        (Some((root, ..)), None) => root,
        _ => return refused(world, "model", "there is no single model with this name, or none is selected"),
    };
    let Some(model) = world.get::<WorldAssetRoot>(root).and_then(|r| r.0.path()).map(|p| p.clone_owned().without_label().clone_owned()) else {
        return refused(world, "model", "the model is not from a file");
    };
    let report = match read(world.resource::<AssetServer>(), &model) {
        Ok(report) => report,
        Err(e) => {
            return refused(world, "model", &format!("{model} cannot be read: {e}"));
        }
    };
    let loaded = world
        .get::<RigBindings>(root)
        .map(|rig| loaded(rig, world.get(root), world.get(root), |e| morph_names(world.get::<MorphWeights>(e)?, world.get_resource::<Assets<Mesh>>()?)));
    let mut data = view(&report, loaded.as_ref());
    data["model"] = json!(model.to_string());
    data["loaded"] = json!(loaded);
    match jackdaw_extension::document::write_atomic(std::path::Path::new(path), data.to_string().as_bytes()) {
        Ok(()) => OperatorResult::Finished,
        Err(e) => refused(world, "model", &format!("{path} cannot be written: {e}")),
    }
}

#[operator(
    id = "il_teatrino.model.inspect",
    allows_undo = false,
    label = "Inspect model",
    params(entity(String, doc = "Target name. Omit to use selection."), path(String, doc = "Output .json file path")),
    writes_disk,
    description = "Write everything the model claims, contains and can do, plus what the scene has bound."
)]
pub(crate) fn inspect_model(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    write(w, &a, |report, _| json!({"report": report}))
}

#[operator(
    id = "il_teatrino.model.capabilities",
    allows_undo = false,
    label = "Model capabilities",
    params(entity(String, doc = "Target name. Omit to use selection."), path(String, doc = "Output .json file path")),
    writes_disk,
    description = "Write the status, evidence and suggested fix for posing, fingers, face, visemes, gaze, sockets, garments and animation."
)]
pub(crate) fn model_capabilities(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    write(w, &a, |report, _| json!({"capabilities": report.capabilities}))
}

#[operator(
    id = "il_teatrino.model.validate",
    allows_undo = false,
    label = "Validate model",
    params(entity(String, doc = "Target name. Omit to use selection."), path(String, doc = "Output .json file path")),
    writes_disk,
    description = "Write passed, the problems with a fix for each, and what still needs a loaded scene. Finishes for a bad model too, so read passed. If loaded is null, passed covers only the file."
)]
pub(crate) fn validate_model(In(a): In<OperatorParameters>, w: &mut World) -> OperatorResult {
    write(w, &a, |report, loaded| {
        let bound = loaded.is_none_or(|l| l.missing_controls.is_empty() && l.missing_finger_joints.is_empty());
        json!({"passed": report.passed && bound, "problems": report.problems, "needs_scene": report.needs_scene})
    })
}

#[cfg(test)]
mod tests;
