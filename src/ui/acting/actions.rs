//! Which operators the buttons and sliders call.
use super::*;

#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Action {
    AddActor,
    Clip,
    Put,
    TakeOut,
    AddProp,
    NoProp,
    Expression,
    NoExpression,
    Viseme,
    Look,
    NoLook,
    Gesture,
    NoGesture,
    Finger,
    Wrist,
    PickUp,
    Hold,
    /// The arm that carries the prop lifts it for this hand.
    HoldUp,
    Release,
    HandOver,
    HandOverUp,
    Move,
}
/// An operator with its parameters.
pub type Call = (&'static str, Vec<(&'static str, PropertyValue)>);

fn words(s: impl Into<String>) -> PropertyValue {
    PropertyValue::String(s.into().into())
}
fn number(v: f32) -> PropertyValue {
    // Two decimals of a slider, not its binary neighbour.
    PropertyValue::Float((f64::from(v) * 1000.).round() / 1000.)
}

/// What a button does. `frame` is the playhead.
pub fn calls(action: Action, form: &Form, frame: f32) -> Vec<Call> {
    let hand = SIDES[form.choice("hand").min(2)];
    let hands: &[&str] = if hand == "both" { &["left", "right"] } else { &[hand] };
    let grip = SIDES[form.choice("grip hand").min(1)];
    let preset = EXPRESSIONS[form.choice("preset").min(EXPRESSIONS.len() - 1)].0;
    let remove = |channel: &str| (performance::RemoveKeyframeOp::ID, vec![("channel", words(channel)), ("frame", number(frame))]);
    let given = |keys: &[&'static str]| keys.iter().map(|k| (*k, number(form.number(k)))).collect::<Vec<_>>();
    let sided = |op, keys: &[&'static str]| hands.iter().map(|side| (op, [vec![("side", words(*side))], given(keys)].concat())).collect();
    let chosen = |all: &[(String, String)], key: &str| all.get(form.choice(key)).map(|(_, path)| words(path));
    match action {
        Action::AddActor => chosen(&form.actors, "avatar").map(|path| (cast::AddOp::ID, vec![("model", path)])).into_iter().collect(),
        Action::Clip => form.clips.get(form.choice("clip")).map(|clip| (humanoid::SetAnimationOp::ID, vec![("clip", words(clip))])).into_iter().collect(),
        Action::Put => vec![(cast::PutOp::ID, vec![])],
        Action::TakeOut => {
            let hide = |id: &String| json!({"nodes": {id: {"shown": false}}}).to_string();
            form.node.iter().map(|id| (cuts::change::CutChangeOp::ID, vec![("changes", words(hide(id)))])).collect()
        }
        Action::AddProp => chosen(&form.props, "prop").map(|path| (cast::GiveOp::ID, vec![("path", path)])).into_iter().collect(),
        Action::NoProp => vec![(performance::ClearTracksOp::ID, vec![("region", words("grip"))])],
        Action::Expression => vec![(performance::SetExpressionOp::ID, vec![("preset", words(preset)), ("weight", number(form.number("weight")))])],
        Action::NoExpression => vec![remove(preset)],
        Action::Viseme => {
            let viseme = VISEMES[form.choice("viseme").min(VISEMES.len() - 1)];
            vec![(performance::SetVisemeOp::ID, vec![("viseme", words(viseme)), ("weight", number(form.number("viseme weight")))])]
        }
        Action::Look => {
            let Some(target) = form.targets.get(form.choice("target")) else { return vec![] };
            let mut params = vec![("target", words(target.kind))];
            params.extend(target.name.iter().map(|name| ("name", words(name))));
            if target.kind == "point" {
                params.extend([("x", "look x"), ("y", "look y"), ("z", "look z")].map(|(k, key)| (k, number(form.number(key)))));
            }
            params.extend(given(&["head", "ease", "follow"]));
            vec![(performance::gaze::LookOp::ID, params)]
        }
        Action::NoLook => vec![remove("look")],
        Action::Gesture => {
            let gesture = Gesture::ALL[form.choice("gesture").min(Gesture::ALL.len() - 1)];
            let more = [("weight", number(form.number("gesture weight"))), ("ease", number(form.number("gesture ease")))];
            vec![(performance::GestureOp::ID, [vec![("side", words(hand)), ("gesture", words(gesture.name()))], more.to_vec()].concat())]
        }
        Action::NoGesture => hands.iter().map(|side| remove(if *side == "left" { "gestures.L" } else { "gestures.R" })).collect(),
        Action::Finger => {
            let finger = il_teatrino_model::rig::DIGITS[form.choice("finger").min(4)];
            let mut all: Vec<Call> = sided(hands::FingerOp::ID, &["base", "middle", "tip", "spread", "oppose"]);
            all.iter_mut().for_each(|call| call.1.push(("finger", words(finger))));
            all
        }
        Action::Wrist => sided(hands::WristOp::ID, &["flexion", "deviation", "twist"]),
        Action::PickUp => vec![(hands::interact::PickUpPropOp::ID, [vec![("side", words(grip))], given(&["approach", "strength"])].concat())],
        Action::Hold | Action::HoldUp => {
            let up = PropertyValue::Bool(action == Action::HoldUp);
            vec![(hands::interact::HoldPropOp::ID, [vec![("side", words(grip)), ("lift", up)], given(&["approach", "release", "strength"])].concat())]
        }
        Action::Release => vec![(hands::interact::ReleasePropOp::ID, vec![("side", words(grip)), ("frames", number(form.number("release")))])],
        Action::HandOver | Action::HandOverUp => {
            let up = PropertyValue::Bool(action == Action::HandOverUp);
            vec![(hands::interact::HandoffPropOp::ID, [vec![("lift", up)], given(&["overlap", "approach", "strength"])].concat())]
        }
        Action::Move => {
            let to = [("x", "prop x"), ("y", "prop y"), ("z", "prop z")].map(|(k, key)| (k, number(form.number(key))));
            vec![(hands::interact::RepositionPropOp::ID, [to.to_vec(), given(&["frames"])].concat())]
        }
    }
}
/// What a slider of the actor does.
pub fn live(slider: &Live, value: f64) -> Vec<Call> {
    let value = number(value as f32);
    vec![match slider {
        Live::Channel(k) => (performance::SetChannelOp::ID, vec![("channel", words(k)), ("weight", value)]),
        // The same operator keys any track at the playhead.
        Live::Track(k) => (performance::SetChannelOp::ID, vec![("channel", words(*k)), ("weight", value)]),
        Live::Limit(k) => (performance::gaze::LimitsOp::ID, vec![(*k, value)]),
    }]
}

/// Call the operators as one undo step, and keep the reason if one refuses.
pub fn run(w: &mut World, label: &str, calls: Vec<Call>) {
    w.get_resource_or_init::<OperatorWarnings>().0.clear();
    let done = with_history_span(w, label.to_owned(), |w| {
        // One hand can refuse what the other one does.
        any(calls, |(id, params)| {
            let call = params.into_iter().fold(w.operator(id), |call, (k, v)| call.param(k, v));
            call.call().is_ok_and(|r| r.is_finished())
        })
    });
    let said = std::mem::take(&mut w.get_resource_or_init::<OperatorWarnings>().0);
    w.resource_mut::<Form>().note = note(done, &said);
}
/// Do all of them, and tell whether one worked.
pub fn any<T>(all: Vec<T>, act: impl FnMut(T) -> bool) -> bool {
    all.into_iter().map(act).fold(false, |a, b| a | b)
}
/// What the window says after a command.
pub fn note(done: bool, said: &[String]) -> String {
    match (done, said) {
        (true, []) => String::new(),
        (false, []) => "This does not work here. Select one actor that is in this cut".into(),
        _ => said.iter().map(|s| plain(s)).collect::<Vec<_>>().join("; "),
    }
}
/// A reason without the `il-teatrino take: ` that the log needs before it.
pub fn plain(said: &str) -> String {
    said.strip_prefix("il-teatrino ").and_then(|rest| rest.split_once(": ")).map_or_else(|| said.to_owned(), |(_, rest)| rest.to_owned())
}

pub fn press(event: On<Activate>, buttons: Query<&Action>, mut commands: Commands) {
    let Ok(action) = buttons.get(event.entity).copied() else { return };
    commands.queue(move |w: &mut World| {
        let state = w.resource::<ActiveCutState>();
        let (name, t) = (state.cut_name.clone(), state.t);
        let last = w.query::<&IlTeatrinoCut>().iter(w).find(|c| Some(&c.name) == name.as_ref()).map_or(0, |c| c.duration_frames.saturating_sub(1));
        let calls = calls(action, w.resource::<Form>(), (t * last as f32).round());
        run(w, "Acting", calls);
    });
}
