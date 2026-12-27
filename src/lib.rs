//! il-teatrino: a Jackdaw editor extension for Ragatta-style cuts, posing & provenance.

use bevy::prelude::*;
mod asset_paths;
pub mod camera;
pub mod canonical;
pub mod capture;
mod cast;
pub mod constraints;
mod cuts;
mod detail;
mod hands;
pub mod humanoid;
mod metrics;
mod model_report;
mod performance;
pub use performance::material_slots;
pub mod post_process;
pub mod ragatta;
mod rig;
mod sequence;
mod sheen;
pub mod stage;
mod ui;
use canonical::poses::parse_bone_overrides;
use cuts::Shown;
use jackdaw_extension::prelude::*;
use jackdaw_extension::selection::Selected;
use rig::RigProfile;
use serde_json::json;
use stage::{BoundTrack, IlTeatrinoTrack};

/// A named camera cut with Start/End keyframes and duration in frames.
#[derive(Component, Reflect, Default, Clone)]
#[reflect(Component, Default)]
pub struct IlTeatrinoCut {
    pub name: String,
    pub beat: String,
    pub duration_frames: u32,
    pub notes: String,
    pub start_eye: Vec3,
    pub start_target: Vec3,
    pub start_fov: f32,
    pub end_eye: Vec3,
    pub end_target: Vec3,
    pub end_fov: f32,
}

impl IlTeatrinoCut {
    fn sample(&self, t: f32) -> (Vec3, Vec3, f32) {
        sequence::shot([self.start_eye, self.end_eye], [self.start_target, self.end_target], [self.start_fov, self.end_fov], t)
    }
}

/// Undoable, `.bsn`-persisted pose overrides for a character entity.
#[derive(Component, Reflect, Default, Clone, PartialEq)]
#[reflect(Component, Default)]
#[component(on_insert = crate::cuts::show::<Self>, on_remove = crate::cuts::hide::<Self>)]
pub struct IlTeatrinoPose {
    pub preset: String,
    /// Semicolon-separated `bone=rx,ry,rz` Euler XYZ degrees, e.g. `upper_arm.L=90,0,-25`.
    pub bone_overrides: String,
}

#[derive(Component, Copy, Clone)]
pub struct RestBoneRotation {
    /// Rotation from animation and constraints, before the authored override.
    base: Quat,
    written: Quat,
    /// Cleared by `stage::restore` until the override is applied again.
    active: bool,
}

#[derive(Resource, Default)]
pub struct ActiveCutState {
    pub cut_name: Option<String>,
    pub t: f32,
}

#[derive(Component)]
struct PanelStatusText;

#[derive(Default)]
pub struct MyExtension;

impl JackdawExtension for MyExtension {
    fn id(&self) -> String {
        "il-teatrino".to_string()
    }

    fn label(&self) -> String {
        "Il Teatrino".to_string()
    }

    fn description(&self) -> String {
        "Keyframe cuts (start/end frames), name-based bone posing, and provenance for Jackdaw.".to_string()
    }

    fn app_plugin(&self) -> Option<Box<dyn Plugin>> {
        Some(Box::new(|app: &mut App| {
            ui::install(app);
            cuts::install(app);
            metrics::install(app);
            capture::install(app);
            app.add_observer(canonical::detect_canonical_actors)
                .add_observer(stage::preview::on_scene_opened)
                .add_observer(stage::preview::on_scene_saved)
                .add_observer(cuts::sheet::on_scene_saved)
                .register_type::<humanoid::IlTeatrinoCharacter>()
                .register_type::<camera::IlTeatrinoLens>()
                .register_type::<stage::core_eval::CorePlacementBinding>()
                .register_type::<stage::core_eval::ImportedCut>()
                .register_type::<stage::core_eval::CoreLightBinding>()
                .register_type::<stage::core_eval::IlTeatrinoLightKey>()
                .register_type::<stage::core_eval::IlTeatrinoPoseVariation>()
                .init_resource::<humanoid::Transport>()
                .init_resource::<stage::GraphCache>()
                .init_resource::<stage::preview::PreviewLayer>()
                .init_resource::<stage::core_eval::CoreSceneSource>()
                .init_resource::<stage::core_eval::CoreFrameState>()
                .add_systems(First, stage::preview::restore)
                .add_systems(Update, canonical::redetect.after(cuts::Resolve).before(humanoid::index_rigs))
                .add_systems(PreUpdate, humanoid::advance)
                .add_systems(
                    Update,
                    (
                        humanoid::index_rigs,
                        detail::update,
                        performance::learn,
                        hands::measure,
                        performance::bind,
                        hands::skin::fit,
                        hands::sync,
                        stage::suspend::update,
                    )
                        .chain()
                        .after(cuts::Resolve)
                        .before(stage::stage_tracks),
                )
                .add_systems(PostUpdate, stage::suspend::release_inactive.after(canonical::playback::restore).before(bevy::app::AnimationSystems))
                .add_systems(PostUpdate, canonical::playback::restore.after(constraints::restore).before(bevy::app::AnimationSystems))
                .add_systems(PostUpdate, canonical::playback::apply.after(bevy::app::AnimationSystems).before(constraints::apply))
                .add_systems(PostUpdate, constraints::apply.after(bevy::app::AnimationSystems).before(stage::pose))
                .add_systems(PostUpdate, constraints::restore.after(stage::restore).before(bevy::app::AnimationSystems))
                .add_systems(PostUpdate, performance::restore.after(stage::restore).before(constraints::restore))
                .add_systems(PostUpdate, (detail::expressions, performance::limit, performance::apply).chain().after(constraints::apply).before(stage::pose))
                .add_systems(PostUpdate, hands::place.after(stage::pose).before(stage::preview::apply))
                .add_systems(PostUpdate, stage::preview::apply.after(stage::pose).before(TransformSystems::Propagate))
                .add_systems(PostUpdate, performance::gaze::apply.after(stage::preview::apply).before(TransformSystems::Propagate))
                .add_systems(PostUpdate, performance::gaze::restore.before(stage::restore));
            app.add_systems(PostUpdate, canonical::diagnostics::update.after(TransformSystems::Propagate));
            bevy::asset::embedded_asset!(app, "shaders/mannequin_sheen.wesl");
            app.add_plugins(MaterialPlugin::<sheen::SheenMaterial>::default())
                .register_type::<IlTeatrinoCut>()
                .register_type::<IlTeatrinoPose>()
                .register_type::<material_slots::MaterialSlots>()
                .register_type::<IlTeatrinoTrack>()
                .register_type::<canonical::CanonicalHumanoidActor>()
                .register_type::<canonical::IlTeatrinoWardrobe>()
                .register_type::<post_process::IlTeatrinoPostProcess>()
                .init_resource::<ActiveCutState>()
                .init_resource::<model_report::Inspected>()
                .init_resource::<post_process::ActivePostProcess>()
                .add_systems(
                    Update,
                    (
                        stage::core_eval::sync_cuts.before(stage::core_eval::evaluate_active_cut),
                        stage::core_eval::evaluate_active_cut,
                        stage::core_eval::sync_core_placements.after(stage::core_eval::evaluate_active_cut),
                        (stage::core_eval::apply_keyed_lights, stage::core_eval::apply_cut_lights).chain().after(stage::core_eval::evaluate_active_cut),
                        stage::stage_tracks.after(stage::core_eval::sync_core_placements),
                        (capture::compare, capture::readback).chain().after(material_slots::apply),
                        post_process::sync_viewport_post_process,
                        update_panel_status,
                        canonical::sync_garment_slots,
                        canonical::rebind_pending_garments.after(canonical::sync_garment_slots),
                        canonical::sync_body_region_masks,
                        canonical::sync_prop_sockets,
                        canonical::apply_proportions,
                        canonical::apply_morph_weights,
                        material_slots::apply.after(stage::stage_tracks),
                        sheen::sync_mannequin_sheen.after(material_slots::apply),
                        canonical::update_canonical_panel,
                        model_report::refresh,
                    )
                        .after(cuts::Resolve),
                )
                .add_systems(PostUpdate, stage::restore.before(bevy::app::AnimationSystems))
                .add_systems(PostUpdate, stage::pose.after(bevy::app::AnimationSystems).before(TransformSystems::Propagate));
        }))
    }

    fn register(&self, registrar: &mut ExtensionRegistrar<'_>) {
        registrar.register_window(WindowDescriptor::new("il_teatrino.acting").with_name("Acting").with_build(ui::acting::window));
        registrar.register_window(WindowDescriptor::new("il_teatrino.compare").with_name("Compare").with_build(ui::compare::window));
        registrar.register_window(WindowDescriptor::new("il_teatrino.panel").with_name("Il Teatrino").with_build(|window| {
            window
                .spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), padding: UiRect::all(Val::Px(8.0)), ..ui::scrolling() })
                .with_children(|col| {
                    col.spawn(Text::new("Il Teatrino — Cuts & Poses"));
                    col.spawn((Text::new("No active cut"), PanelStatusText));
                    col.spawn((Text::new(""), model_report::ModelReportText));

                    col.spawn(Text::new("Performance · key current frame"));
                    col.spawn(Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, ..default() }).with_children(|row| {
                        row.spawn(button(ButtonProps::from_operator::<performance::SetExpressionOp>()));
                        row.spawn(button(ButtonProps::from_operator::<performance::SetVisemeOp>()));
                        row.spawn(button(ButtonProps::from_operator::<performance::SetChannelOp>()));
                        row.spawn(button(ButtonProps::from_operator::<performance::GestureOp>()));
                        row.spawn(button(ButtonProps::from_operator::<performance::ClearTracksOp>()));
                    });
                    col.spawn(Text::new("Character direction"));
                    col.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                        row.spawn(button(ButtonProps::from_operator::<humanoid::SelectOp>()));
                        row.spawn(button(ButtonProps::from_operator::<humanoid::WaveOp>()));
                        row.spawn(button(ButtonProps::from_operator::<humanoid::UpperWaveOp>()));
                        row.spawn(button(ButtonProps::from_operator::<humanoid::SmileOp>()));
                    });
                    col.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                        row.spawn(button(ButtonProps::from_operator::<humanoid::TravelOp>()));
                        row.spawn(button(ButtonProps::from_operator::<humanoid::BlinkOp>()));
                    });
                    col.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                        row.spawn(button(ButtonProps::from_operator::<humanoid::SetLodOp>()));
                        row.spawn(button(ButtonProps::from_operator::<humanoid::CloseUpOp>()));
                    });
                    col.spawn(Text::new("Cuts"));
                    ui::cuts(col);
                    col.spawn(Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(4.0), ..default() }).with_children(
                        |row| {
                            row.spawn(button(ButtonProps::from_operator::<humanoid::PlayOp>()));
                            row.spawn(button(ButtonProps::from_operator::<cuts::order::PlayAllOp>()));
                            row.spawn(button(ButtonProps::from_operator::<humanoid::PauseOp>()));
                            row.spawn(button(ButtonProps::from_operator::<GotoStartOp>()));
                            ui::takes::step(row, "- 1 frame", -1);
                            ui::takes::step(row, "+ 1 frame", 1);
                            row.spawn(button(ButtonProps::from_operator::<GotoMidOp>()));
                            row.spawn(button(ButtonProps::from_operator::<GotoEndOp>()));
                        },
                    );
                    ui::takes::playing(col);
                    col.spawn(Node { flex_direction: FlexDirection::Row, flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(4.0), ..default() }).with_children(
                        |row| {
                            row.spawn(button(ButtonProps::from_operator::<CreateCutFromCameraOp>()));
                            row.spawn(button(ButtonProps::from_operator::<RecordStartOp>()));
                            row.spawn(button(ButtonProps::from_operator::<RecordEndOp>()));
                            ui::takes::whole_cuts(row);
                        },
                    );
                    ui::takes::section(col);

                    col.spawn(Text::new("Poses"));
                    ui::poses(col);
                    col.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                        row.spawn(button(ButtonProps::from_operator::<PresetSeatedOp>()));
                        row.spawn(button(ButtonProps::from_operator::<PresetWaveOp>()));
                        row.spawn(button(ButtonProps::from_operator::<ResetPoseOp>()));
                    });

                    col.spawn(Text::new("Post-Process"));
                    col.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                        row.spawn(button(ButtonProps::from_operator::<post_process::PostOffOp>()));
                        row.spawn(button(ButtonProps::from_operator::<post_process::PostPortraitOp>()));
                        row.spawn(button(ButtonProps::from_operator::<post_process::PostCinematicOp>()));
                        row.spawn(button(ButtonProps::from_operator::<post_process::PostActionOp>()));
                        row.spawn(button(ButtonProps::from_operator::<post_process::PostStylizedOp>()));
                    });

                    col.spawn((
                        Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), display: Display::None, ..default() },
                        canonical::CanonicalControlsSection,
                    ))
                    .with_children(|sec| {
                        sec.spawn((Text::new("Canonical: none"), canonical::CanonicalStatusText));
                        sec.spawn((Text::new("LOD / Quality"), canonical::CanonicalControl::Package));
                        sec.spawn((Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }, canonical::CanonicalControl::Package))
                            .with_children(|row| {
                                row.spawn(button(ButtonProps::from_operator::<canonical::Lod0Op>()));
                                row.spawn(button(ButtonProps::from_operator::<canonical::Lod1Op>()));
                                row.spawn(button(ButtonProps::from_operator::<canonical::Lod2Op>()));
                                row.spawn(button(ButtonProps::from_operator::<canonical::QualityLowpolyOp>()));
                                row.spawn(button(ButtonProps::from_operator::<canonical::QualityHighpolyOp>()));
                                row.spawn(button(ButtonProps::from_operator::<canonical::QualityMidgroundOp>()));
                            });
                        sec.spawn(Text::new("Canonical Poses"));
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::PoseTposeOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::PoseIdleOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::PoseSeatedOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::PoseAimOp>()));
                        });
                        sec.spawn((Text::new("Top Slot"), canonical::CanonicalControl::Slot("top")));
                        sec.spawn((
                            Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() },
                            canonical::CanonicalControl::Slot("top"),
                        ))
                        .with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::TopNoneOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::TopTunicOp>())).insert(canonical::CanonicalControl::Package);
                            row.spawn(button(ButtonProps::from_operator::<canonical::TopJacketOp>())).insert(canonical::CanonicalControl::Package);
                        });
                        sec.spawn((Text::new("Bottom Slot"), canonical::CanonicalControl::Slot("bottom")));
                        sec.spawn((
                            Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() },
                            canonical::CanonicalControl::Slot("bottom"),
                        ))
                        .with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::BottomNoneOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::BottomTrousersOp>())).insert(canonical::CanonicalControl::Package);
                            row.spawn(button(ButtonProps::from_operator::<canonical::BottomShortsOp>())).insert(canonical::CanonicalControl::Package);
                        });
                        sec.spawn(Text::new("Hands (HP)"));
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::HandsOvoidOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::HandsFingersOp>()));
                        });
                        sec.spawn((Text::new("Hand R Prop"), canonical::CanonicalControl::Slot("hand_r")));
                        sec.spawn((
                            Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() },
                            canonical::CanonicalControl::Slot("hand_r"),
                        ))
                        .with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::PropNoneOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::PropBatonOp>())).insert(canonical::CanonicalControl::Package);
                        });
                        sec.spawn(Text::new("Height"));
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::HeightChildOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::HeightStdOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::HeightTallOp>()));
                        });
                        sec.spawn(Text::new("Weight / Build"));
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::WeightSlimOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::WeightAvgOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::WeightHeavyOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::WeightMuscularOp>()));
                        });
                        sec.spawn(Text::new("Hair"));
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::HairBaldOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::HairShortOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::HairMedOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::HairLongOp>()));
                        });
                        sec.spawn(Text::new("Hair Style"));
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::HstyleBaldOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::HstyleStraightOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::HstyleSemibaldOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::HstylePonytailOp>()));
                        });
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::HstyleTwintailsOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::HstyleAfroOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::HstyleCurlyOp>()));
                        });
                        sec.spawn(Text::new("Facial Hair (M)"));
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::FhairNoneOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::FhairStubbleOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::FhairMustacheOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::FhairGoateeOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::FhairChinOp>()));
                        });
                        sec.spawn(Text::new("Face Shape"));
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::FaceDefaultOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::FaceRoundOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::FacePointyOp>()));
                        });
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::FaceDoubleChinOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::FaceWideOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::FaceSquareOp>()));
                        });
                        sec.spawn(Text::new("Nose"));
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::NoseNoneOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::NoseStraightOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::NoseButtonOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::NoseWideOp>()));
                        });
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::NoseLongOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::NoseAquilineOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::NoseFlatOp>()));
                        });
                        sec.spawn(Text::new("Expression"));
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::ExprNeutralOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::ExprHappyOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::ExprSadOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::ExprAngryOp>()));
                        });
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::ExprSleepyOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::ExprCryingOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::ExprEmbarrassedOp>()));
                        });
                        sec.spawn(Text::new("Eye Style"));
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::EyeStdOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::EyeAnimeOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::EyeAlmondOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::EyeComicOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::EyeBoredOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::EyeRoundOp>()));
                        });
                        sec.spawn(Text::new("Mouth & FX"));
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::MouthStdOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::MouthFullOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::MouthThinOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::MouthAnimeOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::MouthComicOp>()));
                        });
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::FxToggleBlushOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::FxToggleTearsOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::FxToggleSweatOp>()));
                        });
                        sec.spawn(Text::new("Skin PNG"));
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::SkinDefaultOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::SkinFairOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::SkinTanOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::SkinDarkOp>()));
                        });
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::SkinFrecklesOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::SkinTattoosOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::SkinCyberOp>()));
                        });
                        sec.spawn(Text::new("Skin Sheen / Rim"));
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<sheen::SheenOffOp>()));
                            row.spawn(button(ButtonProps::from_operator::<sheen::SheenStudioOp>()));
                            row.spawn(button(ButtonProps::from_operator::<sheen::SheenSssOp>()));
                            row.spawn(button(ButtonProps::from_operator::<sheen::SheenRimOp>()));
                        });
                        sec.spawn(Text::new("Waist / Bust (F)"));
                        sec.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                            row.spawn(button(ButtonProps::from_operator::<canonical::WaistStdOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::WaistCinchOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::BustSOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::BustMOp>()));
                            row.spawn(button(ButtonProps::from_operator::<canonical::BustLOp>()));
                        });
                    });
                });
        }));

        registrar.register_operator::<CreateCutFromCameraOp>();
        registrar.register_operator::<RecordKeyOp>();
        registrar.register_operator::<RecordStartOp>();
        registrar.register_operator::<RecordEndOp>();
        registrar.register_operator::<ApplyCutOp>();
        registrar.register_operator::<cuts::change::CutGetOp>();
        registrar.register_operator::<cuts::change::CutChangeOp>();
        registrar.register_operator::<cuts::order::CutListOp>();
        registrar.register_operator::<cuts::order::CutMoveOp>();
        registrar.register_operator::<cuts::order::PlayAllOp>();
        registrar.register_operator::<cuts::otio::ExportOtioOp>();
        registrar.register_operator::<cuts::copy::CutCloneOp>();
        registrar.register_operator::<cuts::copy::CutEraseOp>();
        registrar.register_operator::<cuts::copy::DuplicateOp>();
        registrar.register_operator::<cast::AddOp>();
        registrar.register_operator::<cast::PutOp>();
        registrar.register_operator::<cast::GiveOp>();
        registrar.register_operator::<cuts::takes::TakeLoadOp>();
        registrar.register_operator::<cuts::takes::TakeRetakeOp>();
        registrar.register_operator::<cuts::takes::TakeChooseOp>();
        registrar.register_operator::<cuts::takes::TakeHideOp>();
        registrar.register_operator::<cuts::takes::TakeGetOp>();
        registrar.register_operator::<cuts::compare::TakeCompareOp>();
        registrar.register_operator::<cuts::compare::TakeCheckOp>();
        registrar.register_operator::<cuts::spread::CutSpreadOp>();
        registrar.register_operator::<cuts::labels::CutLabelOp>();
        registrar.register_operator::<cuts::notes::CutNoteOp>();
        registrar.register_operator::<cuts::sheet::ContactSheetOp>();
        registrar.register_operator::<cuts::files::FilesListOp>();
        registrar.register_operator::<cuts::files::FilesCleanOp>();
        registrar.register_operator::<cuts::files::FilesEmptyTrashOp>();
        registrar.register_operator::<GotoStartOp>();
        registrar.register_operator::<GotoMidOp>();
        registrar.register_operator::<GotoEndOp>();
        registrar.register_operator::<WriteProvenanceOp>();
        registrar.register_operator::<capture::CaptureOp>();
        registrar.register_operator::<material_slots::SetSlotOp>();
        registrar.register_operator::<capture::ReadinessOp>();
        registrar.register_operator::<capture::export::ExportOp>();
        registrar.register_operator::<capture::export::ExportStopOp>();
        registrar.register_operator::<camera::SetLensOp>();
        registrar.register_operator::<stage::core_eval::LoadCoreSceneOp>();
        registrar.register_operator::<stage::core_eval::SetLightKeyOp>();
        registrar.register_operator::<stage::core_eval::SetVariationOp>();
        registrar.register_operator::<canonical::playback::ApplyPoseJsonOp>();
        registrar.register_operator::<canonical::playback::PlayClipOp>();
        registrar.register_operator::<post_process::PostSetPresetOp>();
        registrar.register_operator::<post_process::PostSetParamsOp>();
        registrar.register_operator::<post_process::PostOffOp>();
        registrar.register_operator::<post_process::PostPortraitOp>();
        registrar.register_operator::<post_process::PostCinematicOp>();
        registrar.register_operator::<post_process::PostActionOp>();
        registrar.register_operator::<post_process::PostStylizedOp>();
        registrar.register_operator::<SetBoneOp>();
        registrar.register_operator::<hands::FingerOp>();
        registrar.register_operator::<hands::WristOp>();
        registrar.register_operator::<hands::InspectHandsOp>();
        registrar.register_operator::<hands::interact::InspectGripOp>();
        registrar.register_operator::<hands::interact::PickUpPropOp>();
        registrar.register_operator::<hands::interact::HoldPropOp>();
        registrar.register_operator::<hands::interact::RepositionPropOp>();
        registrar.register_operator::<hands::interact::ReleasePropOp>();
        registrar.register_operator::<hands::interact::HandoffPropOp>();
        registrar.register_operator::<performance::LoadOp>();
        registrar.register_operator::<performance::CopyActingOp>();
        registrar.register_operator::<performance::ExportActingOp>();
        registrar.register_operator::<performance::RemoveKeyframeOp>();
        registrar.register_operator::<performance::SetKeyframeOp>();
        registrar.register_operator::<performance::InspectOp>();
        registrar.register_operator::<model_report::InspectModelOp>();
        registrar.register_operator::<model_report::ModelCapabilitiesOp>();
        registrar.register_operator::<model_report::ValidateModelOp>();
        registrar.register_operator::<performance::SetExpressionOp>();
        registrar.register_operator::<performance::BlendExpressionsOp>();
        registrar.register_operator::<performance::SetVisemeOp>();
        registrar.register_operator::<performance::SetChannelOp>();
        registrar.register_operator::<performance::GestureOp>();
        registrar.register_operator::<performance::gaze::LookOp>();
        registrar.register_operator::<performance::gaze::LimitsOp>();
        registrar.register_operator::<performance::ClearTracksOp>();
        registrar.register_operator::<metrics::SampleOp>();
        registrar.register_operator::<metrics::MemoryOp>();
        registrar.register_operator::<humanoid::PlayOp>();
        registrar.register_operator::<humanoid::SelectOp>();
        registrar.register_operator::<humanoid::WaveOp>();
        registrar.register_operator::<humanoid::UpperWaveOp>();
        registrar.register_operator::<humanoid::SmileOp>();
        registrar.register_operator::<humanoid::PauseOp>();
        registrar.register_operator::<humanoid::SetLodOp>();
        registrar.register_operator::<humanoid::CloseUpOp>();
        registrar.register_operator::<humanoid::TravelOp>();
        registrar.register_operator::<humanoid::BlinkOp>();
        registrar.register_operator::<humanoid::SetAnimationOp>();
        registrar.register_operator::<humanoid::LayerOp>();
        registrar.register_operator::<humanoid::FaceOp>();
        registrar.register_operator::<humanoid::ContactOp>();
        registrar.register_operator::<humanoid::InspectContactsOp>();
        registrar.register_operator::<ApplyPresetOp>();
        registrar.register_operator::<PresetSeatedOp>();
        registrar.register_operator::<PresetWaveOp>();
        registrar.register_operator::<ResetPoseOp>();
        registrar.register_operator::<canonical::CanonicalApplyPoseOp>();
        registrar.register_operator::<canonical::CanonicalSetBaseMeshOp>();
        registrar.register_operator::<canonical::CanonicalSetQualityOp>();
        registrar.register_operator::<canonical::QualityLowpolyOp>();
        registrar.register_operator::<canonical::QualityHighpolyOp>();
        registrar.register_operator::<canonical::QualityMidgroundOp>();
        registrar.register_operator::<canonical::CanonicalSetHandsOp>();
        registrar.register_operator::<canonical::HandsOvoidOp>();
        registrar.register_operator::<canonical::HandsFingersOp>();
        registrar.register_operator::<canonical::ToggleFingersOp>();
        registrar.register_operator::<canonical::CanonicalSetLodOp>();
        registrar.register_operator::<canonical::Lod0Op>();
        registrar.register_operator::<canonical::Lod1Op>();
        registrar.register_operator::<canonical::Lod2Op>();
        registrar.register_operator::<canonical::CanonicalSetSlotOp>();
        registrar.register_operator::<canonical::CanonicalSetPropOp>();
        registrar.register_operator::<canonical::CanonicalSetProportionsOp>();
        registrar.register_operator::<canonical::PoseTposeOp>();
        registrar.register_operator::<canonical::PoseIdleOp>();
        registrar.register_operator::<canonical::PoseSeatedOp>();
        registrar.register_operator::<canonical::PoseAimOp>();
        registrar.register_operator::<canonical::TopNoneOp>();
        registrar.register_operator::<canonical::TopTunicOp>();
        registrar.register_operator::<canonical::TopJacketOp>();
        registrar.register_operator::<canonical::BottomNoneOp>();
        registrar.register_operator::<canonical::BottomTrousersOp>();
        registrar.register_operator::<canonical::BottomShortsOp>();
        registrar.register_operator::<canonical::PropNoneOp>();
        registrar.register_operator::<canonical::PropBatonOp>();
        registrar.register_operator::<canonical::HeightChildOp>();
        registrar.register_operator::<canonical::HeightStdOp>();
        registrar.register_operator::<canonical::HeightTallOp>();
        registrar.register_operator::<canonical::CanonicalSetWeightOp>();
        registrar.register_operator::<canonical::WeightSlimOp>();
        registrar.register_operator::<canonical::WeightAvgOp>();
        registrar.register_operator::<canonical::WeightHeavyOp>();
        registrar.register_operator::<canonical::WeightMuscularOp>();
        registrar.register_operator::<canonical::CanonicalSetBustOp>();
        registrar.register_operator::<canonical::BustSOp>();
        registrar.register_operator::<canonical::BustMOp>();
        registrar.register_operator::<canonical::BustLOp>();
        registrar.register_operator::<canonical::CanonicalSetWaistOp>();
        registrar.register_operator::<canonical::WaistStdOp>();
        registrar.register_operator::<canonical::WaistCinchOp>();
        registrar.register_operator::<canonical::CanonicalSetHairOp>();
        registrar.register_operator::<canonical::HairBaldOp>();
        registrar.register_operator::<canonical::HairShortOp>();
        registrar.register_operator::<canonical::HairMedOp>();
        registrar.register_operator::<canonical::HairLongOp>();
        registrar.register_operator::<canonical::CanonicalSetHairStyleOp>();
        registrar.register_operator::<canonical::HstyleBaldOp>();
        registrar.register_operator::<canonical::HstyleStraightOp>();
        registrar.register_operator::<canonical::HstyleSemibaldOp>();
        registrar.register_operator::<canonical::HstylePonytailOp>();
        registrar.register_operator::<canonical::HstyleTwintailsOp>();
        registrar.register_operator::<canonical::HstyleAfroOp>();
        registrar.register_operator::<canonical::HstyleCurlyOp>();
        registrar.register_operator::<canonical::CanonicalSetFacialHairOp>();
        registrar.register_operator::<canonical::FhairNoneOp>();
        registrar.register_operator::<canonical::FhairStubbleOp>();
        registrar.register_operator::<canonical::FhairMustacheOp>();
        registrar.register_operator::<canonical::FhairGoateeOp>();
        registrar.register_operator::<canonical::FhairChinOp>();
        registrar.register_operator::<canonical::CanonicalSetFaceShapeOp>();
        registrar.register_operator::<canonical::FaceDefaultOp>();
        registrar.register_operator::<canonical::FaceRoundOp>();
        registrar.register_operator::<canonical::FacePointyOp>();
        registrar.register_operator::<canonical::FaceDoubleChinOp>();
        registrar.register_operator::<canonical::FaceWideOp>();
        registrar.register_operator::<canonical::FaceSquareOp>();
        registrar.register_operator::<canonical::CanonicalSetNoseStyleOp>();
        registrar.register_operator::<canonical::NoseNoneOp>();
        registrar.register_operator::<canonical::NoseStraightOp>();
        registrar.register_operator::<canonical::NoseButtonOp>();
        registrar.register_operator::<canonical::NoseWideOp>();
        registrar.register_operator::<canonical::NoseLongOp>();
        registrar.register_operator::<canonical::NoseAquilineOp>();
        registrar.register_operator::<canonical::NoseFlatOp>();
        registrar.register_operator::<canonical::CanonicalSetExpressionOp>();
        registrar.register_operator::<canonical::ExprNeutralOp>();
        registrar.register_operator::<canonical::ExprHappyOp>();
        registrar.register_operator::<canonical::ExprSadOp>();
        registrar.register_operator::<canonical::ExprAngryOp>();
        registrar.register_operator::<canonical::ExprSleepyOp>();
        registrar.register_operator::<canonical::ExprCryingOp>();
        registrar.register_operator::<canonical::ExprEmbarrassedOp>();
        registrar.register_operator::<canonical::CanonicalSetEyeStyleOp>();
        registrar.register_operator::<canonical::EyeStdOp>();
        registrar.register_operator::<canonical::EyeAnimeOp>();
        registrar.register_operator::<canonical::EyeAlmondOp>();
        registrar.register_operator::<canonical::EyeComicOp>();
        registrar.register_operator::<canonical::EyeBoredOp>();
        registrar.register_operator::<canonical::EyeRoundOp>();
        registrar.register_operator::<canonical::CanonicalSetMouthStyleOp>();
        registrar.register_operator::<canonical::MouthStdOp>();
        registrar.register_operator::<canonical::MouthFullOp>();
        registrar.register_operator::<canonical::MouthThinOp>();
        registrar.register_operator::<canonical::MouthAnimeOp>();
        registrar.register_operator::<canonical::MouthComicOp>();
        registrar.register_operator::<canonical::CanonicalSetFaceFxOp>();
        registrar.register_operator::<canonical::FxToggleBlushOp>();
        registrar.register_operator::<canonical::FxToggleTearsOp>();
        registrar.register_operator::<canonical::FxToggleSweatOp>();
        registrar.register_operator::<canonical::CanonicalSetSkinTextureOp>();
        registrar.register_operator::<canonical::SkinDefaultOp>();
        registrar.register_operator::<canonical::SkinFairOp>();
        registrar.register_operator::<canonical::SkinTanOp>();
        registrar.register_operator::<canonical::SkinDarkOp>();
        registrar.register_operator::<canonical::SkinFrecklesOp>();
        registrar.register_operator::<canonical::SkinTattoosOp>();
        registrar.register_operator::<canonical::SkinCyberOp>();
        registrar.register_operator::<canonical::CanonicalSetColorsOp>();
        registrar.register_operator::<sheen::CanonicalSetSheenOp>();
        registrar.register_operator::<sheen::SheenOffOp>();
        registrar.register_operator::<sheen::SheenStudioOp>();
        registrar.register_operator::<sheen::SheenSssOp>();
        registrar.register_operator::<sheen::SheenRimOp>();

        registrar.register_menu_entry::<CreateCutFromCameraOp>(TopLevelMenu::Add);
        info!("il-teatrino {} registered", env!("CARGO_PKG_VERSION"));
    }
}

fn unmapped_pose_joints<'a>(pose: &'a IlTeatrinoPose, rig: &humanoid::RigBindings) -> Vec<&'a str> {
    let overrides = parse_bone_overrides(&pose.bone_overrides);
    let mut unmapped: Vec<_> = overrides.into_iter().map(|(name, _)| name).filter(|name| !rig.bones.contains_key(*name)).collect();
    unmapped.sort_unstable();
    unmapped.dedup();
    unmapped
}

#[cfg(test)]
mod pose_diagnostics_tests {
    use super::*;

    #[test]
    fn an_edit_writes_only_the_changed_fields() {
        let old = json!({"clip": "walk", "fade": 0.3, "performance": ""});
        let new = json!({"clip": "run", "fade": 0.3, "performance": "{}"});
        assert_eq!(changed_fields(Some(old.clone()), new).unwrap(), [("clip".to_owned(), json!("run")), ("performance".to_owned(), json!("{}"))]);
        assert!(changed_fields(Some(old.clone()), old.clone()).unwrap().is_empty());
        assert_eq!(changed_fields(None, old.clone()).unwrap(), [(String::new(), old.clone())]);
        // Nothing is written if one of the numbers cannot be, also inside a vector.
        for bad in [json!({"clip": "run", "fade": f32::INFINITY}), json!({"clip": "run", "eye": [0., f32::NAN, 0.]})] {
            assert!(changed_fields(Some(old.clone()), bad.clone()).is_none(), "{bad}");
            assert!(changed_fields(None, bad).is_none());
        }
    }

    #[test]
    fn reports_unmapped_pose_joints_once_in_sorted_order() {
        let pose = IlTeatrinoPose { bone_overrides: "wrist=0,0,0;head=1,2,3;ankle=0,0,0;wrist=1,2,3".into(), ..default() };
        let mut rig = humanoid::RigBindings::default();
        rig.bones.insert("head".into(), Entity::PLACEHOLDER);
        assert_eq!(unmapped_pose_joints(&pose, &rig), ["ankle", "wrist"]);
    }
}

#[allow(clippy::type_complexity, clippy::too_many_arguments)]
fn update_panel_status(
    characters: Query<(&Name, &detail::Detail, &Shown<humanoid::IlTeatrinoCharacter>), With<Selected>>,
    poses: Query<
        (&Shown<IlTeatrinoPose>, Option<&humanoid::RigBindings>, Option<&canonical::diagnostics::FkDiagnostics>, Option<&constraints::ConstraintDiagnostics>),
        With<Selected>,
    >,
    graphs: Res<Assets<bevy::animation::graph::AnimationGraph>>,
    time: Res<Time>,
    state: Res<ActiveCutState>,
    cuts: Query<&IlTeatrinoCut>,
    (readiness, exporting): (Option<Res<capture::CaptureReadiness>>, Option<Res<capture::export::Exporting>>),
    mut texts: Query<&mut Text, With<PanelStatusText>>,
) {
    let count = cuts.iter().count();
    let mut msg = match &state.cut_name {
        Some(name) => format!("Active: {name} (t={:.2}) | {count} cut(s)", state.t),
        None => format!("Active: none | {count} cut(s) in scene"),
    };
    if let Ok((name, d, c)) = characters.single() {
        msg.push_str(&format!(
            "\n{} · {} · {} · {:.0}px\n{:.1} ms · {} graphs {}",
            name,
            c.clip,
            d.current,
            d.pixels,
            time.delta_secs() * 1000.,
            graphs.len(),
            d.error
        ));
    }
    if let Ok((pose, rig, fk_diag, contacts)) = poses.single() {
        if let Some(diag) = fk_diag {
            msg.push('\n');
            msg.push_str(&diag.summary_line());
        } else if let Some(rig) = rig {
            let unmapped = unmapped_pose_joints(pose, rig);
            if !unmapped.is_empty() {
                msg.push_str(&format!("\nUnmapped pose joints: {}", unmapped.join(", ")));
            }
        } else if characters.single().is_ok() {
            msg.push_str("\nRig bindings are not ready");
        }
        if let Some(problems) = contacts.map(|d| &d.contact_problems).filter(|p| !p.is_empty()) {
            msg.push_str(&format!("\nContacts not applied: {}", problems.join("; ")));
        }
    }
    if let Some(r) = readiness
        && r.pending
        && !r.blockers.is_empty()
        // It would come and go with every frame, and move the buttons away from the pointer.
        && !exporting.is_some_and(|e| e.running())
    {
        msg.push_str(&format!("\nCapture waiting: {}", r.blockers.join(", ")));
    }
    for mut text in &mut texts {
        if text.0 != msg {
            text.0 = msg.clone();
        }
    }
}

/// Refuse a command. The log, an MCP caller and the Acting window get the reason.
pub(crate) fn refuse(world: &mut World, what: &str, reason: &str) {
    jackdaw_extension::op::warn_caller(world, format!("il-teatrino {what}: {reason}"));
}

pub(crate) fn refused(world: &mut World, what: &str, reason: &str) -> OperatorResult {
    refuse(world, what, reason);
    OperatorResult::Cancelled
}
/// The same for a system without the world. The caller still gets the reason, because Jackdaw applies the commands of an operator
/// before it answers.
pub(crate) fn cannot(commands: &mut Commands, what: &'static str, reason: &str) -> OperatorResult {
    let reason = reason.to_owned();
    commands.queue(move |world: &mut World| refuse(world, what, &reason));
    OperatorResult::Cancelled
}
pub(crate) const NO_ACTOR: &str = "there is no single actor with this name, or none is selected";
pub(crate) const NO_CUT: &str = "no cut is active";
pub(crate) const NOT_READY: &str = "the actor has no rig bindings yet. It needs an IlTeatrinoCharacter, a skin and an animation player";
/// The actor that a command is for, or tell the caller why there is none.
pub(crate) fn one_actor(world: &mut World, params: &OperatorParameters, what: &str) -> Option<Entity> {
    let found = character(world, params);
    if found.is_none() {
        refuse(world, what, NO_ACTOR);
    }
    found
}
/// Write what an inspection found to the `path` of the caller. Operators cannot return data.
pub(crate) fn write_json(world: &mut World, params: &OperatorParameters, what: &str, data: &serde_json::Value) -> OperatorResult {
    let Some(path) = params.as_str("path").filter(|p| p.ends_with(".json")) else { return refused(world, what, "path must end in .json") };
    match jackdaw_extension::document::write_atomic(std::path::Path::new(path), data.to_string().as_bytes()) {
        Ok(()) => OperatorResult::Finished,
        Err(e) => refused(world, what, &format!("{path} cannot be written: {e}")),
    }
}

fn param_f32(params: &OperatorParameters, key: &str, default: f32) -> f32 {
    params.as_float(key).map(|v| v as f32).unwrap_or(default)
}

fn param_bool(params: &OperatorParameters, key: &str, default: bool) -> bool {
    params.as_bool(key).unwrap_or(default)
}

#[operator(
    id = "il_teatrino.cut.create_from_camera",
    allows_undo = false,
    label = "Create Cut from Camera",
    params(name(String, doc = "Cut name")),
    description = "Spawn an IlTeatrinoCut initialized from the current viewport camera"
)]
fn create_cut_from_camera(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    if let Some(name) = params.as_str("name")
        && world.query::<&IlTeatrinoCut>().iter(world).any(|c| c.name == name)
    {
        // Every other command finds a cut by its name.
        return refused(world, "cut", &format!("there is already a cut {name}"));
    }
    let Some((eye, target, fov)) = viewport_view(world) else { return refused(world, "cut", "there is no 3D viewport") };
    let mut names = world.query::<(Entity, &Name)>();
    let free = |name: &String| !names.iter(world).any(|(_, n)| n.as_str() == name);
    let name = params.as_str("name").map(str::to_string).or_else(|| (1..).map(|i| format!("CUT-{i:02}")).find(free)).unwrap();
    let cut = IlTeatrinoCut {
        name: name.clone(),
        beat: "shot".to_string(),
        duration_frames: 120,
        notes: String::new(),
        start_eye: eye,
        start_target: target,
        start_fov: fov,
        end_eye: eye,
        end_target: target,
        end_fov: fov,
    };
    // The node and its settings are one undo step.
    let done = jackdaw_extension::op::with_history_span(world, "Create cut", |world| {
        add_cut_node(world, &cut).is_some_and(|entity| set_component(world, entity, &cut).is_finished())
    });
    if !done {
        return refused(world, "cut", "the cut cannot be added to the scene");
    }
    *world.resource_mut::<ActiveCutState>() = ActiveCutState { cut_name: Some(name), t: 0.0 };
    OperatorResult::Finished
}

/// Add an empty node for a cut to the document. A plainly spawned entity has none, so saving would drop it.
fn add_cut_node(world: &mut World, cut: &IlTeatrinoCut) -> Option<Entity> {
    let mut names = world.query::<(Entity, &Name)>();
    let existing: Vec<_> = names.iter(world).map(|(e, _)| e).collect();
    let (yaw, pitch, roll) = Transform::from_translation(cut.start_eye).looking_at(cut.start_target, Vec3::Y).rotation.to_euler(EulerRot::YXZ);
    let rot = Vec3::new(yaw, pitch, roll).map(f32::to_degrees);
    let add = world.operator("entity.add.empty").param("name", cut.name.clone()).param("pos", cut.start_eye).param("rot", rot);
    if !matches!(add.call(), Ok(OperatorResult::Finished)) {
        return None;
    }
    // Jackdaw may have changed a name that is taken.
    names.iter(world).find(|(e, n)| n.as_str().starts_with(&cut.name) && !existing.contains(e)).map(|(e, _)| e)
}

/// Eye, target and vertical field of view in degrees.
fn viewport_view(world: &mut World) -> Option<(Vec3, Vec3, f32)> {
    let (tf, proj) = world.query_filtered::<(&Transform, &Projection), With<jackdaw_extension::viewport::MainViewportCamera>>().iter(world).next()?;
    let fov = match proj {
        Projection::Perspective(p) => p.fov.to_degrees(),
        _ => 45.0,
    };
    Some((tf.translation, tf.translation + tf.forward().as_vec3() * 2.5, fov))
}

/// Replace or add a component through the document, so that undo, redo and saving see the edit.
/// This records an undo step by itself. An operator that also allowed undo would record the same change again, so none does.
pub(crate) fn set_component<T: Component + Reflect + Clone + Default>(world: &mut World, entity: Entity, value: &T) -> OperatorResult {
    // The settings of an actor go to the cut that the command is for.
    if let Some(done) = cuts::write(world, entity, value) {
        return done;
    }
    write_document(world, entity, value)
}
/// The same, for the node itself.
pub(crate) fn write_document<T: Component + Reflect + Clone>(world: &mut World, entity: Entity, value: &T) -> OperatorResult {
    // Cuts of a loaded core scene have no node in the document, where `component.set` reports success and changes nothing.
    if world.entity(entity).contains::<stage::core_eval::ImportedCut>() {
        return adopt_cut(world, entity, value);
    }
    let what = value.reflect_short_type_path();
    let Some(new) = to_json(world, value) else { return refused(world, what, "it cannot be written") };
    let old = world.get::<T>(entity).and_then(|v| to_json(world, v));
    let Some(edits) = changed_fields(old, new) else { return refused(world, what, "a number is not finite") };
    // The fields are one undo step.
    let label = format!("Edit {}", value.reflect_short_type_path());
    let finished = jackdaw_extension::op::with_history_span(world, label, |world| {
        edits.into_iter().all(|(field, data)| {
            let edit = world.operator("component.set").param("entity", entity).param("type_path", std::any::type_name::<T>().to_string());
            edit.param("field", field).param("value", data.to_string()).call().is_ok_and(|r| r.is_finished())
        })
    });
    if finished { OperatorResult::Finished } else { refused(world, what, "the editor did not accept the change") }
}

fn to_json<T: Reflect>(world: &World, value: &T) -> Option<serde_json::Value> {
    let registry = world.resource::<AppTypeRegistry>().read();
    serde_json::to_value(bevy::reflect::serde::TypedReflectSerializer::new(value, &registry)).ok()
}

/// The first edit of a cut from a loaded core scene copies its camera to the document, as one undo step. `stage::core_eval::sync_cuts`
/// then removes the imported one, and brings it back after undo.
fn adopt_cut<T: Component + Reflect + Clone>(world: &mut World, imported: Entity, value: &T) -> OperatorResult {
    let (cut, lens) = (world.get::<IlTeatrinoCut>(imported).cloned(), world.get::<camera::IlTeatrinoLens>(imported).cloned());
    let Some(cut) = cut else { return refused(world, "cut", "the imported cut is gone") };
    // Otherwise a part of the copy would stay without the edit. A camera in the manifest can be broken as well.
    let parts = [to_json(world, value), to_json(world, &cut), lens.as_ref().map_or(Some(serde_json::Value::Bool(true)), |l| to_json(world, l))];
    if parts.iter().any(|v| v.as_ref().is_none_or(has_null)) {
        return refused(world, "cut", "a number is not finite");
    }
    let done = jackdaw_extension::op::with_history_span(world, "Edit imported cut", |world| {
        let Some(entity) = add_cut_node(world, &cut) else { return false };
        // The edit comes last, over one of the two.
        write_document(world, entity, &cut).is_finished()
            && lens.is_none_or(|lens| write_document(world, entity, &lens).is_finished())
            && write_document(world, entity, value).is_finished()
    });
    if done { OperatorResult::Finished } else { refused(world, "cut", "the imported cut cannot be added to the scene") }
}

/// The fields to write. Jackdaw undoes a write of the whole component to what the scene file holds, and a field that the file
/// leaves out would keep its new value. Written alone, it goes back to its default. An added component is written whole.
/// None if a number is not finite. JSON has null for it, which Jackdaw would refuse after it wrote the fields before.
fn changed_fields(old: Option<serde_json::Value>, new: serde_json::Value) -> Option<Vec<(String, serde_json::Value)>> {
    let edits: Vec<_> = match (old, new) {
        (Some(serde_json::Value::Object(old)), serde_json::Value::Object(new)) => new.into_iter().filter(|(k, v)| old.get(k) != Some(v)).collect(),
        (_, new) => vec![(String::new(), new)],
    };
    (!edits.iter().any(|(_, value)| has_null(value))).then_some(edits)
}

fn has_null(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::Array(values) => values.iter().any(has_null),
        serde_json::Value::Object(values) => values.values().any(has_null),
        value => value.is_null(),
    }
}

/// The cut with this name, the active one, or the first of the scene.
pub(crate) fn wanted_cut(world: &mut World, name: Option<&str>) -> Result<Entity, String> {
    if let Some(name) = name {
        return cuts::find(world, name);
    }
    if let Some(cut) = cuts::active(world)? {
        return Ok(cut);
    }
    world.query_filtered::<Entity, With<IlTeatrinoCut>>().iter(world).next().ok_or_else(|| "the scene has no cut".into())
}

fn record_cut_key(world: &mut World, name: Option<&str>, which: &str) -> OperatorResult {
    if !matches!(which, "start" | "end") {
        return refused(world, "cut", "which must be start or end");
    }
    let Some((eye, target, fov)) = viewport_view(world) else { return refused(world, "cut", "there is no 3D viewport") };
    let entity = match wanted_cut(world, name) {
        Ok(entity) => entity,
        Err(reason) => return refused(world, "cut", &reason),
    };
    let Some(mut cut) = world.get::<IlTeatrinoCut>(entity).cloned() else { return OperatorResult::Cancelled };
    if which == "end" {
        cut.end_eye = eye;
        cut.end_target = target;
        cut.end_fov = fov;
    } else {
        cut.start_eye = eye;
        cut.start_target = target;
        cut.start_fov = fov;
    }
    set_component(world, entity, &cut)
}

#[operator(
    id = "il_teatrino.cut.record_key",
    allows_undo = false,
    label = "Record Cut Keyframe",
    params(name(String, doc = "Cut name"), which(String, default = "start", doc = "Start or end key")),
    description = "Record the current viewport camera into a cut's start or end keyframe"
)]
fn record_key(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    record_cut_key(world, params.as_str("name"), params.as_str("which").unwrap_or("start"))
}

#[operator(
    id = "il_teatrino.cut.record_start",
    allows_undo = false,
    label = "Record Start",
    params(),
    description = "Record current camera into active cut's start keyframe"
)]
fn record_start(_: In<OperatorParameters>, world: &mut World) -> OperatorResult {
    record_cut_key(world, None, "start")
}

#[operator(
    id = "il_teatrino.cut.record_end",
    allows_undo = false,
    label = "Record End",
    params(),
    description = "Record current camera into active cut's end keyframe"
)]
fn record_end(_: In<OperatorParameters>, world: &mut World) -> OperatorResult {
    record_cut_key(world, None, "end")
}

fn resolve_follow_pos(lens: Option<&camera::IlTeatrinoLens>, named: &Query<(&Name, &GlobalTransform)>) -> Option<(Vec3, Option<Vec3>)> {
    let lens = lens?;
    if lens.follow_entity.is_empty() {
        return None;
    }
    let pos = named.iter().find(|(n, _)| n.as_str() == lens.follow_entity).map(|(_, gt)| gt.translation())?;
    let look_pos = if lens.follow_look_entity.is_empty() {
        None
    } else {
        named.iter().find(|(n, _)| n.as_str() == lens.follow_look_entity).map(|(_, gt)| gt.translation())
    };
    Some((pos, look_pos))
}

type ViewCamera<'w, 's> = Query<'w, 's, (&'static mut Transform, &'static mut Projection), With<jackdaw_extension::viewport::MainViewportCamera>>;
/// Show a cut at a playhead that `at` finds from its length.
fn show_cut(world: &mut World, name: Option<&str>, at: impl FnOnce(u32) -> f32) -> OperatorResult {
    // A click on the wrong button would end a long export.
    if world.get_resource::<capture::export::Exporting>().is_some_and(capture::export::Exporting::running) {
        return refused(world, "cut", capture::export::RUNNING);
    }
    let cut = match wanted_cut(world, name) {
        Ok(cut) => cut,
        Err(reason) => return refused(world, "cut", &reason),
    };
    let duration = world.get::<IlTeatrinoCut>(cut).map_or(0, |c| c.duration_frames);
    let t = at(duration);
    if !t.is_finite() {
        return refused(world, "cut", "the frame or t is not a number");
    }
    let shown = world.run_system_cached_with(apply_cut_at, (cut, t.clamp(0., 1.)));
    shown.unwrap_or_else(|e| refused(world, "cut", &e.to_string()))
}
pub(crate) fn apply_cut_at(
    In((cut, t)): In<(Entity, f32)>,
    cuts: Query<(&IlTeatrinoCut, Option<&camera::IlTeatrinoLens>)>,
    mut cam: ViewCamera,
    named: Query<(&Name, &GlobalTransform)>,
    followed: Option<Res<capture::Followed>>,
    mut state: ResMut<ActiveCutState>,
    mut preview: ResMut<stage::preview::PreviewLayer>,
) -> OperatorResult {
    let Ok((cut, lens)) = cuts.get(cut) else { return OperatorResult::Cancelled };
    let sample = camera::sample_cut_camera(cut, lens, t, followed.and_then(|f| f.of(&cut.name)).or_else(|| resolve_follow_pos(lens, &named)));
    for (mut tf, mut proj) in cam.iter_mut() {
        *tf = sample.to_transform();
        if sample.fov_deg > 1.0
            && let Projection::Perspective(p) = &mut *proj
        {
            p.fov = sample.fov_deg.to_radians();
        }
    }
    if state.cut_name.as_deref() != Some(cut.name.as_str()) || (state.t - t).abs() > f32::EPSILON {
        preview.bump_epoch();
    }
    state.cut_name = Some(cut.name.clone());
    state.t = t;
    OperatorResult::Finished
}

#[operator(
    id = "il_teatrino.cut.apply",
    allows_undo = false,
    label = "Apply Cut",
    params(
        name(String, doc = "Cut name or id"),
        which(String, doc = "start, mid or end. Overrides frame and t."),
        frame(f64, doc = "Zero-based frame"),
        t(f64, default = 0.0, doc = "Normalized cut time from 0 to 1")
    ),
    description = "Show a cut at t (0..1), frame, or which (start|mid|end): its camera in the viewport, and its cast"
)]
fn apply_cut(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let which = match params.as_str("which") {
        None => None,
        Some("start") => Some(0.),
        Some("mid") => Some(0.5),
        Some("end") => Some(1.),
        Some(other) => return refused(world, "cut", &format!("which must be start, mid or end, not {other}")),
    };
    show_cut(world, params.as_str("name"), |duration| {
        let frame = params.as_float("frame").map(|f| sequence::at_frame(f as f32, duration));
        which.or(frame).unwrap_or_else(|| param_f32(&params, "t", 0.0))
    })
}

#[operator(id = "il_teatrino.cut.goto_start", allows_undo = false, label = "Start", params(), description = "Jump to cut start (t=0)")]
fn goto_start(_: In<OperatorParameters>, world: &mut World) -> OperatorResult {
    show_cut(world, None, |_| 0.)
}

#[operator(id = "il_teatrino.cut.goto_mid", allows_undo = false, label = "Mid", params(), description = "Jump to cut midpoint (t=0.5)")]
fn goto_mid(_: In<OperatorParameters>, world: &mut World) -> OperatorResult {
    show_cut(world, None, |_| 0.5)
}

#[operator(id = "il_teatrino.cut.goto_end", allows_undo = false, label = "End", params(), description = "Jump to cut end (t=1)")]
fn goto_end(_: In<OperatorParameters>, world: &mut World) -> OperatorResult {
    show_cut(world, None, |_| 1.)
}

#[operator(
    id = "il_teatrino.cut.write_provenance",
    allows_undo = false,
    label = "Write Cut Provenance",
    params(cut(String, doc = "Cut name or ID"), path(String, doc = "Output file path"), t(f64, doc = "Normalized cut time from 0 to 1")),
    writes_disk,
    description = "Write a <path>.provenance.json sidecar for the named IlTeatrinoCut and active IlTeatrinoPose"
)]
#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
fn write_provenance(
    In(params): In<OperatorParameters>,
    mut commands: Commands,
    cuts: Query<(&IlTeatrinoCut, Option<&Name>, Option<&camera::IlTeatrinoLens>)>,
    poses: Query<(
        &Shown<IlTeatrinoPose>,
        Option<&Name>,
        Option<&Shown<IlTeatrinoTrack>>,
        Option<&BoundTrack>,
        Option<&stage::preview::PreviewPose>,
        &Transform,
        Option<&constraints::ConstraintDiagnostics>,
        Option<&canonical::diagnostics::FkDiagnostics>,
        Entity,
        Option<&jackdaw_extension::scene::SceneNodeId>,
    )>,
    children: Query<&Children>,
    names: Query<&Name, With<RestBoneRotation>>,
    details: Query<(&Shown<humanoid::IlTeatrinoCharacter>, Option<&detail::Detail>, Option<&humanoid::RigBindings>)>,
    joint_transforms: Query<&GlobalTransform>,
    named: Query<(&Name, &GlobalTransform)>,
    settings: Query<(&IlTeatrinoCut, &cuts::CutSettings)>,
    state: Res<ActiveCutState>,
) -> OperatorResult {
    let cut_name = params.as_str("cut").or(state.cut_name.as_deref());
    let Some(path) = params.as_str("path") else {
        return cannot(&mut commands, "provenance", "path is missing");
    };
    let Some((cut, _, lens)) = cuts.iter().find(|(c, n, _)| match cut_name {
        Some(name) => c.name == name || n.is_some_and(|n| n.as_str() == name),
        None => true,
    }) else {
        return cannot(&mut commands, "provenance", &cut_name.map_or(NO_CUT.into(), |n| format!("there is no cut {n}")));
    };

    let t = param_f32(&params, "t", state.t).clamp(0.0, 1.0);
    // Everything about an actor is as the picture has it. Without a track, that differs only if one of the two cuts changes the actor.
    let ours = [Some(&cut.name), state.cut_name.as_ref()];
    let differs = |id: Option<&jackdaw_extension::scene::SceneNodeId>| {
        let of = |s: &cuts::CutSettings| id.and_then(|id| s.nodes.get(&cuts::key(id))).is_some_and(|v| v.keys().any(|k| !k.starts_with(cuts::MATERIAL)));
        settings.iter().any(|(c, s)| ours.contains(&Some(&c.name)) && of(s))
    };
    if poses.iter().any(|(_, _, tr, .., id)| tr.is_some() || differs(id)) && (state.cut_name.as_deref() != Some(&cut.name) || (t - state.t).abs() > 1e-5) {
        return cannot(&mut commands, "provenance", "show the cut at this time with cut.apply first");
    }
    let cam_sample = camera::sample_cut_camera(cut, lens, t, resolve_follow_pos(lens, &named));
    let frame = (t * cut.duration_frames.saturating_sub(1) as f32).round() as u32;
    let mut actors = vec![];
    for (p, name, track, bound, preview, tf, c_diag, fk_diag, root, _) in &poses {
        if track.is_some_and(|track| track.cut != cut.name) {
            continue;
        }
        let mut matches: Vec<_> = if let Ok((_, _, Some(rig))) = details.get(root) {
            rig.named_bones.iter().filter_map(|(n, e)| names.contains(*e).then_some(n.as_str())).collect()
        } else {
            children.iter_descendants(root).filter_map(|e| names.get(e).ok().map(Name::as_str)).collect()
        };
        matches.sort();
        let character = details.get(root).ok().map(|(c, d, rig)| {
            let mut joints = std::collections::BTreeMap::new();
            if let Some(rig) = rig {
                for (bone, id) in &rig.bones {
                    if let Ok(transform) = joint_transforms.get(*id) {
                        joints.insert(bone, transform.to_matrix().to_cols_array());
                    }
                }
            }
            json!({"avatar":c.avatar,"family":c.family,"lod":d.map(|d|&d.current),"face":c.face,
            "layer":c.layer,"contacts":c.contacts,"world_matrices":joints})
        });
        let pos = preview.and_then(|pv| pv.translation).unwrap_or(tf.translation);
        let scale = preview.and_then(|pv| pv.scale).unwrap_or(tf.scale);
        let rot = preview.and_then(|pv| pv.rotation).unwrap_or(tf.rotation);
        actors.push(json!({"character":character,"entity":name.map(Name::as_str),"preset":p.preset,"bone_overrides":p.bone_overrides,
        "applied_bones":matches,"pos":pos.to_array(),"scale":scale.to_array(),"rotation":rot.to_array(),
        "clip":bound.map(|v|&v.clip).or_else(||track.map(|v|&v.clip)),"clothing":track.map(|v|&v.clothing),
        "sample_sec":bound.map(|v|v.seconds),"players":bound.map(|v|v.players.len()),"slots":bound.map(|v|v.slots.len()),
        "constraints":c_diag,"fk":fk_diag.map(|f| json!({
            "mapped_core": f.mapped_core, "total_core": f.total_core, "passed": f.passed,
            "max_error_deg": f.max_error_deg, "unmapped_pose_joints": f.unmapped_pose_joints
        }))}));
    }
    actors.sort_by_key(|p| p["entity"].to_string());
    let json = json!({"extension":concat!("il-teatrino ",env!("CARGO_PKG_VERSION")),"jackdaw":"0.20.2",
        "cut":{"name":cut.name,"beat":cut.beat,"t":t,"frame":frame,"duration_frames":cut.duration_frames,
        "eye":cam_sample.eye.to_array(),"target":cam_sample.target.to_array(),"fov_degrees":cam_sample.fov_deg,
        "roll_degrees":cam_sample.roll_deg,"focal_length_mm":cam_sample.focal_length_mm,"sensor_height_mm":cam_sample.sensor_height_mm,
        "notes":cut.notes},"poses":actors})
    .to_string();

    let out_path = format!("{path}.provenance.json");
    if let Err(e) = jackdaw_extension::document::write_atomic(std::path::Path::new(&out_path), json.as_bytes()) {
        return cannot(&mut commands, "provenance", &format!("{out_path} cannot be written: {e}"));
    }
    OperatorResult::Finished
}

// Resolve exactly one authored character. A duplicate display name is ambiguous.
fn character(world: &mut World, params: &OperatorParameters) -> Option<Entity> {
    cuts::aim(world, params);
    let target = params.as_str("entity");
    let mut chars = world.query_filtered::<(Entity, &Name, Has<Selected>), With<IlTeatrinoPose>>();
    let mut found = chars.iter(world).filter(|(_, n, selected)| target.map_or(*selected, |v| v == n.as_str()));
    if let Some((root, ..)) = found.next() {
        return found.next().is_none().then_some(root);
    }
    if target.is_none() { chars.single(world).ok().map(|v| v.0) } else { None }
}

fn joint(world: &World, root: Entity, bone: &str) -> Option<Entity> {
    if let Some(rig) = world.get::<humanoid::RigBindings>(root) {
        let mut matches = rig.named_bones.iter().filter(|(n, e)| n == bone && world.get::<Transform>(*e).is_some());
        let (_, first) = matches.next()?;
        return matches.next().is_none().then_some(*first);
    }
    let mut result = None;
    let mut stack = vec![root];
    while let Some(e) = stack.pop() {
        if e != root {
            if world.get::<IlTeatrinoPose>(e).is_some() {
                continue;
            }
            if world.get::<Name>(e).is_some_and(|n| n.as_str() == bone) && world.get::<Transform>(e).is_some() {
                if result.is_some() {
                    return None;
                }
                result = Some(e);
            }
        }
        if let Some(children) = world.get::<Children>(e) {
            stack.extend(children.iter());
        }
    }
    result
}

fn commit_pose(world: &mut World, root: Entity, preset: &str, spec: &str) -> OperatorResult {
    set_component(world, root, &IlTeatrinoPose { preset: preset.into(), bone_overrides: spec.into() })
}

#[operator(
    id = "il_teatrino.pose.set_bone",
    allows_undo = false,
    label = "Set Bone Rotation",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        bone(String, doc = "Exact joint name"),
        rx(f64, default = 0.0, doc = "RX rotation in degrees"),
        ry(f64, default = 0.0, doc = "RY rotation in degrees"),
        rz(f64, default = 0.0, doc = "RZ rotation in degrees"),
        relative(bool, default = true, doc = "Add to current rotation. False sets the absolute local rotation.")
    ),
    description = "Set bone on a named pose entity. XYZ degrees added to the current rotation, or absolute local rotation if relative=false."
)]
fn set_bone(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(root) = one_actor(world, &params, "pose") else { return OperatorResult::Cancelled };
    let Some(bone) = params.as_str("bone").filter(|b| !b.contains([';', '='])) else { return refused(world, "pose", "bone must name a joint") };
    let Some(e) = joint(world, root, bone) else { return refused(world, "pose", &format!("the actor has no joint {bone}, or several")) };
    let Some(pose) = cuts::read::<IlTeatrinoPose>(world, root) else { return refused(world, "pose", NO_ACTOR) };
    let Some(tf) = world.get::<Transform>(e).copied() else { return refused(world, "pose", "the joint is gone") };
    let rest = world.get::<RestBoneRotation>(e).copied();
    let preset = pose.preset.clone();
    let [x, y, z] = ["rx", "ry", "rz"].map(|k| param_f32(&params, k, 0.).to_radians());
    let delta = Quat::from_euler(EulerRot::XYZ, x, y, z);
    let base = rest.map_or(tf.rotation, |v| v.base);
    let relative = param_bool(&params, "relative", true);
    if !cuts::on_screen(world, root) {
        // The joint shows another cut, so only the saved offset can be turned.
        if !relative {
            return refused(world, "pose", "an absolute rotation needs the cut on screen. Show it with cut.apply first");
        }
        let saved = parse_bone_overrides(&pose.bone_overrides).into_iter().find(|(name, _)| *name == bone).map_or([0.; 3], |b| b.1);
        let [x, y, z] = saved.map(f32::to_radians);
        let (x, y, z) = (Quat::from_euler(EulerRot::XYZ, x, y, z) * delta).normalize().to_euler(EulerRot::XYZ);
        return commit_pose(world, root, &preset, &replace_joint(&pose.bone_overrides, bone, [x, y, z].map(f32::to_degrees)));
    }
    let desired = if relative { tf.rotation * delta } else { delta };
    let (x, y, z) = (base.inverse() * desired).normalize().to_euler(EulerRot::XYZ);
    commit_pose(world, root, &preset, &replace_joint(&pose.bone_overrides, bone, [x.to_degrees(), y.to_degrees(), z.to_degrees()]))
}

fn replace_joint(spec: &str, bone: &str, [x, y, z]: [f32; 3]) -> String {
    let rest = without_joint(spec, bone);
    let separator = if rest.is_empty() { "" } else { ";" };
    format!("{rest}{separator}{bone}={x},{y},{z}")
}

fn without_joint(spec: &str, bone: &str) -> String {
    let others: Vec<_> = spec.split(';').filter(|s| !s.is_empty() && !s.split_once('=').is_some_and(|(k, _)| k.trim() == bone)).collect();
    others.join(";")
}

fn preset_for(params: &OperatorParameters, world: &mut World, preset: &str) -> OperatorResult {
    let Some(root) = one_actor(world, params, "pose") else { return OperatorResult::Cancelled };
    let spec = match preset {
        "seated_chin_on_right_palm" => "thigh.L=-90,0,0;thigh.R=-90,0,0;shin.L=90,0,0;shin.R=90,0,0;upper_arm.R=70,0,0;forearm.R=100,0,0",
        "wave_left" => "upper_arm.L=90,0,-25;forearm.L=65,0,0",
        "" => "",
        _ => return refused(world, "pose", &format!("there is no preset {preset}. Use wave_left or seated_chin_on_right_palm")),
    };
    if let Some((bone, _)) = parse_bone_overrides(spec).iter().find(|(bone, _)| joint(world, root, bone).is_none()) {
        return refused(world, "pose", &format!("the actor has no joint {bone}"));
    }
    commit_pose(world, root, preset, spec)
}
#[operator(
    id = "il_teatrino.pose.apply_preset",
    allows_undo = false,
    label = "Apply Pose Preset",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows"),
        preset(String, doc = "wave_left or seated_chin_on_right_palm")
    ),
    description = "Apply raw-name preset to one pose entity"
)]
fn apply_preset(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(key) = params.as_str("preset") else { return refused(world, "pose", "preset is missing") };
    preset_for(&params, world, key)
}
#[operator(
    id = "il_teatrino.pose.preset_seated",
    allows_undo = false,
    label = "Seated",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows")
    ),
    description = "Seat selected character"
)]
fn preset_seated(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    preset_for(&params, world, "seated_chin_on_right_palm")
}
#[operator(
    id = "il_teatrino.pose.preset_wave",
    allows_undo = false,
    label = "Wave L",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows")
    ),
    description = "Wave with selected character"
)]
fn preset_wave(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    preset_for(&params, world, "wave_left")
}
#[operator(
    id = "il_teatrino.pose.reset",
    allows_undo = false,
    label = "Reset Pose",
    params(
        entity(String, doc = "Target name. Omit to use selection."),
        cut(String, doc = "Name or id of the cut to change. The active one if omitted, or scene for the value that every other cut follows")
    ),
    description = "Clear overrides on selected character"
)]
fn reset_pose(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    preset_for(&params, world, "")
}
