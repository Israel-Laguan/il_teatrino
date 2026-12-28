//! The Il Teatrino window, in the order of the work: cuts and playhead, takes and photo, notes, export, the look of the picture,
//! and tools for the selected actor. Every button calls an operator, as MCP does.
use super::*;
use kit::operators;
use takes::Do;

/// A new window, which [`build`] fills.
#[derive(Component)]
pub(super) struct Panel;
pub(crate) fn window(window: &mut ChildSpawner) {
    kit::window(window, Panel);
}

/// The words in the header of a card. They say what matters while it is closed.
#[derive(Component, Clone, Copy, PartialEq, Debug)]
pub(super) enum Status {
    Playhead,
    Notes,
    Export,
    Look,
    Actor,
    Joint,
}
/// What the panel says about the selected actor and about a photo that waits.
#[derive(Component, Clone, Copy, PartialEq)]
pub(super) enum About {
    /// The clip, the detail level and the joints.
    Actor,
    /// What is wrong with it.
    Problems,
    Photo,
}
/// Tools that need a selected actor.
#[derive(Component)]
pub(super) struct Tools;
/// Buttons that cannot be pressed all the time.
#[derive(Component, Clone, Copy)]
#[require(kit::Dims)]
pub(super) enum Only {
    Playing,
    Exporting,
}
#[derive(Component)]
pub(super) struct OpenActing;

pub(super) fn build(mut commands: Commands, panels: Query<Entity, Added<Panel>>) {
    for panel in &panels {
        let c = &mut commands;
        cuts_card(c, panel);
        playhead_card(c, panel);
        takes::card(c, panel);
        takes::notes_card(c, panel);
        export_card(c, panel);
        let body = kit::card_with(c, panel, "Picture look", true, "", Status::Look);
        let row = kit::row(c, body);
        use post_process::{PostActionOp, PostCinematicOp, PostOffOp, PostPortraitOp, PostStylizedOp};
        operators!(c, row, PostOffOp, PostPortraitOp, PostCinematicOp, PostActionOp, PostStylizedOp);
        actor_card(c, panel);
    }
}
fn cuts_card(c: &mut Commands, panel: Entity) {
    let body = kit::card_with(c, panel, "Cuts", false, "", cut_selector::Found);
    cuts(c, body);
    let row = kit::row(c, body);
    c.spawn((kit::main(ButtonProps::from_operator::<CreateCutFromCameraOp>()), kit::Listens, ChildOf(row)));
    takes::whole_cuts(c, row);
}
fn playhead_card(c: &mut Commands, panel: Entity) {
    let body = kit::card_with(c, panel, "Playhead", false, "", Status::Playhead);
    playhead(c, body);
    let row = kit::row(c, body);
    c.spawn((kit::main(ButtonProps::from_operator::<humanoid::PlayOp>()), kit::Listens, ChildOf(row)));
    c.spawn((kit::quiet(ButtonProps::from_operator::<humanoid::PauseOp>()), kit::Listens, Only::Playing, ChildOf(row)));
    operators!(c, row, cuts::order::PlayAllOp, GotoStartOp);
    takes::step(c, row, "- 1 frame", -1);
    takes::step(c, row, "+ 1 frame", 1);
    operators!(c, row, GotoMidOp, GotoEndOp);
    kit::line(c, body, Color::WHITE, takes::Playing);
    let row = kit::row(c, body);
    kit::label(c, row, "Camera");
    operators!(c, row, RecordStartOp, RecordEndOp);
}
fn export_card(c: &mut Commands, panel: Entity) {
    let body = kit::card_with(c, panel, "Export", true, "", Status::Export);
    let row = kit::row(c, body);
    c.spawn((kit::main(ButtonProps::new("Export frames")), Do::Export, ChildOf(row)));
    c.spawn((kit::quiet(ButtonProps::new("Stop export")), Do::StopExport, Only::Exporting, ChildOf(row)));
    c.spawn((kit::quiet(ButtonProps::new("Export timeline")), Do::Timeline, ChildOf(row)));
    kit::line(c, body, Color::WHITE, takes::Progress);
}
fn actor_card(c: &mut Commands, panel: Entity) {
    let body = kit::card_with(c, panel, "Selected actor", false, "", Status::Actor);
    let row = kit::row(c, body);
    c.spawn((kit::main(ButtonProps::new("Open Acting")), OpenActing, kit::Listens, ChildOf(row)));
    operators!(c, row, humanoid::SelectOp);
    let tools = c.spawn((Node { flex_direction: FlexDirection::Column, row_gap: px(4), display: Display::None, ..default() }, Tools, ChildOf(body))).id();

    let model = kit::card_with(c, tools, "Model", true, "", model_report::ReportLine);
    kit::line(c, model, Color::WHITE, model_report::ModelReportText);
    kit::line(c, model, Color::WHITE, About::Actor);
    kit::line(c, tools, kit::WARNING, model_report::ReportProblems);
    kit::line(c, tools, kit::WARNING, About::Problems);

    let row = kit::card(c, tools, "Quick keys at the playhead", false);
    let row = kit::row(c, row);
    use performance::{ClearTracksOp, GestureOp, SetChannelOp, SetExpressionOp, SetVisemeOp};
    operators!(c, row, SetExpressionOp, SetVisemeOp, SetChannelOp, GestureOp, ClearTracksOp);
    let row = kit::card(c, tools, "Motion and face", false);
    let row = kit::row(c, row);
    operators!(c, row, humanoid::WaveOp, humanoid::UpperWaveOp, humanoid::TravelOp, humanoid::SmileOp, humanoid::BlinkOp);

    use canonical::*;
    let body = kit::card(c, tools, "Detail", true);
    let row = kit::row(c, body);
    operators!(c, row, humanoid::SetLodOp, humanoid::CloseUpOp);
    let row = kit::row(c, body);
    c.entity(row).insert(CanonicalControl::Package);
    operators!(c, row, Lod0Op, Lod1Op, Lod2Op, QualityLowpolyOp, QualityHighpolyOp, QualityMidgroundOp);

    let body = kit::card_with(c, tools, "Pose of single joints", true, "", Status::Joint);
    poses(c, body);
    let row = kit::row(c, body);
    operators!(c, row, PresetSeatedOp, PresetWaveOp, ResetPoseOp);

    let section = c.spawn((Node { flex_direction: FlexDirection::Column, display: Display::None, ..default() }, CanonicalControlsSection, ChildOf(tools))).id();
    let body = kit::card(c, section, "Body, clothes and hair", true);
    kit::line(c, body, Color::WHITE, CanonicalStatusText);
    body_rows(c, body);
}
/// One row of choices for each part of the mannequin.
fn body_rows(c: &mut Commands, body: Entity) {
    use canonical::*;
    macro_rules! part {
        ($name:expr, $($op:ty),+) => {{
            let row = kit::row(c, body);
            kit::label(c, row, $name);
            operators!(c, row, $($op),+);
            row
        }};
    }
    // Files that only the bodies of this extension have.
    macro_rules! package {
        ($row:expr, $($op:ty),+) => {
            $( c.spawn((kit::quiet(ButtonProps::from_operator::<$op>()), kit::Listens, CanonicalControl::Package, ChildOf($row))); )+
        };
    }
    part!("Pose", PoseTposeOp, PoseIdleOp, PoseSeatedOp, PoseAimOp);
    let row = part!("Top", TopNoneOp);
    c.entity(row).insert(CanonicalControl::Slot("top"));
    package!(row, TopTunicOp, TopJacketOp);
    let row = part!("Bottom", BottomNoneOp);
    c.entity(row).insert(CanonicalControl::Slot("bottom"));
    package!(row, BottomTrousersOp, BottomShortsOp);
    part!("Hands", HandsOvoidOp, HandsFingersOp);
    let row = part!("Right hand", PropNoneOp);
    c.entity(row).insert(CanonicalControl::Slot("hand_r"));
    package!(row, PropBatonOp);
    part!("Height", HeightChildOp, HeightStdOp, HeightTallOp);
    part!("Weight", WeightSlimOp, WeightAvgOp, WeightHeavyOp, WeightMuscularOp);
    part!("Hair", HairBaldOp, HairShortOp, HairMedOp, HairLongOp);
    part!("Hair style", HstyleBaldOp, HstyleStraightOp, HstyleSemibaldOp, HstylePonytailOp, HstyleTwintailsOp, HstyleAfroOp, HstyleCurlyOp);
    part!("Beard (M)", FhairNoneOp, FhairStubbleOp, FhairMustacheOp, FhairGoateeOp, FhairChinOp);
    part!("Face", FaceDefaultOp, FaceRoundOp, FacePointyOp, FaceDoubleChinOp, FaceWideOp, FaceSquareOp);
    part!("Nose", NoseNoneOp, NoseStraightOp, NoseButtonOp, NoseWideOp, NoseLongOp, NoseAquilineOp, NoseFlatOp);
    part!("Expression", ExprNeutralOp, ExprHappyOp, ExprSadOp, ExprAngryOp, ExprSleepyOp, ExprCryingOp, ExprEmbarrassedOp);
    part!("Eyes", EyeStdOp, EyeAnimeOp, EyeAlmondOp, EyeComicOp, EyeBoredOp, EyeRoundOp);
    part!("Mouth", MouthStdOp, MouthFullOp, MouthThinOp, MouthAnimeOp, MouthComicOp);
    part!("On the face", FxToggleBlushOp, FxToggleTearsOp, FxToggleSweatOp);
    part!("Skin", SkinDefaultOp, SkinFairOp, SkinTanOp, SkinDarkOp, SkinFrecklesOp, SkinTattoosOp, SkinCyberOp);
    part!("Skin sheen", sheen::SheenOffOp, sheen::SheenStudioOp, sheen::SheenSssOp, sheen::SheenRimOp);
    part!("Waist (F)", WaistStdOp, WaistCinchOp);
    part!("Bust (F)", BustSOp, BustMOp, BustLOp);
}

/// How many lines to tick are open, and the labels.
fn notes_line(notes: &str, labels: usize) -> String {
    let ticks = cuts::notes::ticks(notes);
    let open = ticks.iter().filter(|t| !t.done).count();
    let mut words = vec![];
    if !ticks.is_empty() {
        words.push(format!("{open} of {} open", ticks.len()));
    } else if !notes.trim().is_empty() {
        words.push("a note".into());
    }
    if labels > 0 {
        words.push(format!("{labels} label{}", if labels == 1 { "" } else { "s" }));
    }
    if words.is_empty() {
        words.push("nothing yet".into());
    }
    words.join(", ")
}
#[expect(clippy::type_complexity, reason = "Bevy system parameters")]
pub(super) fn status(
    mut texts: Query<(&Status, &mut Text)>,
    cuts: Query<(&IlTeatrinoCut, Option<&jackdaw_extension::scene::Tags>)>,
    active: Res<ActiveCutState>,
    exporting: Option<Res<capture::export::Exporting>>,
    look: Option<Res<post_process::ActivePostProcess>>,
    joints: Res<pose_sliders::JointSelection>,
    selected: Query<(Option<&Name>, Option<&Shown<humanoid::IlTeatrinoCharacter>>, Option<&detail::Detail>), With<Selected>>,
) {
    if texts.is_empty() {
        return;
    }
    let cut = cuts.iter().find(|(c, _)| Some(&c.name) == active.cut_name.as_ref());
    for (status, mut text) in &mut texts {
        let words = match status {
            Status::Playhead => cut.map_or_else(
                || if cuts.is_empty() { "Create a cut first".into() } else { "Choose a cut".into() },
                |(c, _)| {
                    let last = c.duration_frames.saturating_sub(1);
                    format!("{}, frame {:.0} of {last}", kit::short(&c.name), active.t * last as f32)
                },
            ),
            Status::Notes => cut.map(|(c, tags)| notes_line(&c.notes, tags.map_or(0, |t| t.0.len()))).unwrap_or_default(),
            Status::Export => match exporting.as_ref().map(|e| (e.running(), e.line())) {
                Some((true, line)) => line,
                // The whole line has the folder, and is in the card.
                Some((false, line)) if !line.is_empty() => if line.contains("stopped") { "The last export stopped" } else { "Done" }.into(),
                _ => "nothing yet".into(),
            },
            Status::Look => match &look {
                Some(l) if l.0.enabled => l.0.preset.replace('_', " "),
                _ => "off".into(),
            },
            Status::Joint => joints.name().unwrap_or_default().to_owned(),
            Status::Actor => match selected.iter().collect::<Vec<_>>()[..] {
                [] => "Nothing is selected".into(),
                [(name, character, detail)] => {
                    let name = name.map_or_else(|| "One node".into(), |n| kit::short(n));
                    let clip = character.map(|c| c.clip.clone()).filter(|c| !c.is_empty());
                    let level = detail.map(|d| d.current.clone()).filter(|l| !l.is_empty());
                    [Some(name), clip, level].into_iter().flatten().collect::<Vec<_>>().join(", ")
                }
                [..] => format!("{} nodes are selected. Select one", selected.iter().count()),
            },
        };
        text.set_if_neq(Text(words));
    }
}

/// What the running scene knows about the selected actor, and why a photo waits.
#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
pub(super) fn about(
    characters: Query<(&Name, &detail::Detail, &Shown<humanoid::IlTeatrinoCharacter>), With<Selected>>,
    poses: Query<
        (&Shown<IlTeatrinoPose>, Option<&humanoid::RigBindings>, Option<&canonical::diagnostics::FkDiagnostics>, Option<&constraints::ConstraintDiagnostics>),
        With<Selected>,
    >,
    graphs: Option<Res<Assets<bevy::animation::graph::AnimationGraph>>>,
    time: Option<Res<Time>>,
    readiness: Option<Res<capture::CaptureReadiness>>,
    exporting: Option<Res<capture::export::Exporting>>,
    selected: Query<(), (With<Selected>, Or<(With<WorldAssetRoot>, With<IlTeatrinoPose>)>)>,
    mut tools: Query<&mut Node, With<Tools>>,
    mut texts: Query<(&About, &mut Text)>,
) {
    if texts.is_empty() {
        return;
    }
    let display = if selected.iter().count() == 1 { Display::Flex } else { Display::None };
    for mut node in &mut tools {
        if node.display != display {
            node.display = display;
        }
    }
    let (mut facts, mut problems) = (vec![], vec![]);
    if let Ok((name, d, c)) = characters.single() {
        facts.push(format!("{name}: {}, {}, {:.0} pixels high", c.clip, d.current, d.pixels));
        let ms = time.map_or(0., |t| t.delta_secs() * 1000.);
        facts.push(format!("{ms:.1} ms for a frame, {} animation graphs", graphs.map_or(0, |g| g.len())));
        problems.extend(Some(d.error.clone()).filter(|e| !e.is_empty()));
    }
    if let Ok((pose, rig, fk, contacts)) = poses.single() {
        if let Some(fk) = fk {
            // Its first line is a fact, and the others are what is missing.
            let line = fk.summary_line();
            let mut lines = line.lines().map(str::to_owned);
            let first = lines.next().unwrap_or_default();
            if first.ends_with("FAIL") {
                problems.push(first)
            } else {
                facts.push(first)
            }
            problems.extend(lines);
        } else if let Some(rig) = rig {
            let unmapped = unmapped_pose_joints(pose, rig);
            if !unmapped.is_empty() {
                problems.push(format!("Unmapped pose joints: {}", unmapped.join(", ")));
            }
        } else if characters.single().is_ok() {
            problems.push("Rig bindings are not ready".into());
        }
        if let Some(all) = contacts.map(|d| &d.contact_problems).filter(|p| !p.is_empty()) {
            problems.push(format!("Contacts not applied: {}", all.join("; ")));
        }
    }
    // While frames are exported, it would come and go with every one of them.
    let waits = readiness.filter(|r| r.pending && !r.blockers.is_empty() && !exporting.is_some_and(|e| e.running()));
    let photo = waits.map(|r| format!("Capture waiting: {}", r.blockers.join(", "))).unwrap_or_default();
    for (about, mut text) in &mut texts {
        let words = match about {
            About::Actor => facts.join("\n"),
            About::Problems => problems.join("\n"),
            About::Photo => photo.clone(),
        };
        text.set_if_neq(Text(words));
    }
}
pub(super) fn only(
    mut commands: Commands,
    buttons: Query<(Entity, &Only, Has<bevy::ui::InteractionDisabled>)>,
    transport: Res<humanoid::Transport>,
    exporting: Option<Res<capture::export::Exporting>>,
) {
    for (button, only, off) in &buttons {
        let on = match only {
            Only::Playing => transport.0,
            Only::Exporting => exporting.as_ref().is_some_and(|e| e.running()),
        };
        kit::enable(&mut commands, button, off, on);
    }
}
pub(super) fn open_acting(event: On<Activate>, buttons: Query<(), With<OpenActing>>, mut commands: Commands) {
    if buttons.contains(event.entity) {
        commands.operator("window.open").param("window_id", "il_teatrino.acting".to_string()).call();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_unmapped_pose_joints_once_in_sorted_order() {
        let pose = IlTeatrinoPose { bone_overrides: "wrist=0,0,0;head=1,2,3;ankle=0,0,0;wrist=1,2,3".into(), ..default() };
        let mut rig = humanoid::RigBindings::default();
        rig.bones.insert("head".into(), Entity::PLACEHOLDER);
        assert_eq!(unmapped_pose_joints(&pose, &rig), ["ankle", "wrist"]);
    }

    #[test]
    fn a_closed_note_card_says_what_is_open() {
        assert_eq!(notes_line("", 0), "nothing yet");
        assert_eq!(notes_line("plain words", 0), "a note");
        assert_eq!(notes_line("[ ] a\n[x] b\n[ ] c", 1), "2 of 3 open, 1 label");
        assert_eq!(notes_line(" ", 2), "2 labels");
    }

    /// Every operator that the panel had a button for before it had cards, by the end of its id.
    const BUTTONS: &str = "face.set_expression face.set_viseme face.set_channel hand.gesture performance.reset character.select animation.wave \
        animation.upper_wave face.smile animation.travel face.blink lod.set lod.cinematic animation.play animation.play_all animation.pause cut.goto_start \
        cut.goto_mid cut.goto_end cut.create_from_camera cut.record_start cut.record_end pose.preset_seated pose.preset_wave pose.reset post.off post.portrait \
        post.cinematic post.action post.stylized canonical.lod_0 canonical.lod_1 canonical.lod_2 canonical.quality_lowpoly canonical.quality_highpoly \
        canonical.quality_midground canonical.pose_tpose canonical.pose_idle canonical.pose_seated canonical.pose_aim canonical.top_none canonical.top_tunic \
        canonical.top_jacket canonical.bottom_none canonical.bottom_trousers canonical.bottom_shorts canonical.hands_ovoid canonical.hands_fingers \
        canonical.prop_none canonical.prop_baton canonical.height_child canonical.height_std canonical.height_tall canonical.weight_slim canonical.weight_avg \
        canonical.weight_heavy canonical.weight_muscular canonical.hair_bald canonical.hair_short canonical.hair_med canonical.hair_long \
        canonical.hstyle_bald canonical.hstyle_straight canonical.hstyle_semibald canonical.hstyle_ponytail canonical.hstyle_twintails canonical.hstyle_afro \
        canonical.hstyle_curly canonical.fhair_none canonical.fhair_stubble canonical.fhair_mustache canonical.fhair_goatee canonical.fhair_chin \
        canonical.face_default canonical.face_round canonical.face_pointy canonical.face_double_chin canonical.face_wide canonical.face_square \
        canonical.nose_none canonical.nose_straight canonical.nose_button canonical.nose_wide canonical.nose_long canonical.nose_aquiline canonical.nose_flat \
        canonical.expr_neutral canonical.expr_happy canonical.expr_sad canonical.expr_angry canonical.expr_sleepy canonical.expr_crying \
        canonical.expr_embarrassed canonical.eye_std canonical.eye_anime canonical.eye_almond canonical.eye_comic canonical.eye_bored canonical.eye_round \
        canonical.mouth_std canonical.mouth_full canonical.mouth_thin canonical.mouth_anime canonical.mouth_comic canonical.fx_toggle_blush \
        canonical.fx_toggle_tears canonical.fx_toggle_sweat canonical.skin_default canonical.skin_fair canonical.skin_tan canonical.skin_dark \
        canonical.skin_freckles canonical.skin_tattoos canonical.skin_cyber canonical.sheen_off canonical.sheen_studio canonical.sheen_sss \
        canonical.sheen_rim canonical.waist_std canonical.waist_cinch canonical.bust_s canonical.bust_m canonical.bust_l";

    #[test]
    fn no_button_of_the_old_panel_is_missing() {
        // The buttons keep their operator to themselves, so this reads the code that makes them.
        let code = include_str!("panel.rs").split("#[cfg(test)]").next().unwrap();
        let buttons: Vec<_> = BUTTONS.split_whitespace().collect();
        assert_eq!(buttons.len(), 123);
        let mut ops: std::collections::BTreeSet<&str> = default();
        for word in code.split(|c: char| !c.is_ascii_alphanumeric()) {
            if word.len() > 2 && word.ends_with("Op") {
                ops.insert(word);
            }
        }
        assert_eq!(ops.len(), 123, "{ops:?}");
        for id in buttons {
            let last = id.rsplit('.').next().unwrap();
            let name = |words: &str| words.split('_').map(|w| w[..1].to_uppercase() + &w[1..]).collect::<String>() + "Op";
            // A few operators have another name in the code.
            let known = match id {
                "performance.reset" => "ClearTracksOp".into(),
                "lod.set" => "SetLodOp".into(),
                "lod.cinematic" => "CloseUpOp".into(),
                "cut.create_from_camera" => "CreateCutFromCameraOp".into(),
                "pose.reset" => "ResetPoseOp".into(),
                _ if id.starts_with("post.") => name(&format!("post_{last}")),
                "canonical.lod_0" | "canonical.lod_1" | "canonical.lod_2" => name(&last.replace('_', "")),
                _ => name(last),
            };
            assert!(ops.contains(known.as_str()), "{id} as {known}");
        }
    }
}
