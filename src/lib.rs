//! il-teatrino: a Jackdaw editor extension for Ragatta-style cuts, posing & provenance.

use bevy::prelude::*;
mod asset_paths;
pub mod canonical;
mod capture;
mod constraints;
mod detail;
mod hands;
mod humanoid;
mod metrics;
mod performance;
mod post_process;
mod rig;
mod sheen;
mod stage;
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
        let t = t.clamp(0.0, 1.0);
        let eye = self.start_eye.lerp(self.end_eye, t);
        let target = self.start_target.lerp(self.end_target, t);
        let sf = if self.start_fov > 1.0 { self.start_fov } else { 45.0 };
        let ef = if self.end_fov > 1.0 { self.end_fov } else { sf };
        (eye, target, sf + (ef - sf) * t)
    }
}

/// Undoable, `.bsn`-persisted pose overrides for a character entity.
#[derive(Component, Reflect, Default, Clone)]
#[reflect(Component, Default)]
pub struct IlTeatrinoPose {
    pub preset: String,
    /// Semicolon-separated `bone=rx,ry,rz` Euler XYZ degrees, e.g. `upper_arm.L=90,0,-25`.
    pub bone_overrides: String,
}

#[derive(Component, Copy, Clone)]
struct RestBoneRotation(Quat);

#[derive(Resource, Default)]
struct ActiveCutState {
    cut_name: Option<String>,
    t: f32,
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
            metrics::install(app);
            capture::install(app);
            app.add_observer(canonical::detect_canonical_actors)
                .register_type::<humanoid::IlTeatrinoCharacter>()
                .init_resource::<humanoid::Transport>()
                .init_resource::<stage::GraphCache>()
                .add_systems(PreUpdate, humanoid::advance)
                .add_systems(Update, (humanoid::index_rigs, detail::update, performance::bind, hands::sync).chain().before(stage::stage_tracks))
                .add_systems(PostUpdate, constraints::apply.after(bevy::app::AnimationSystems).before(stage::pose))
                .add_systems(PostUpdate, constraints::restore.after(stage::restore).before(bevy::app::AnimationSystems))
                .add_systems(PostUpdate, performance::restore.after(stage::restore).before(constraints::restore))
                .add_systems(PostUpdate, (detail::expressions, performance::apply).chain().after(constraints::apply).before(stage::pose));
            bevy::asset::embedded_asset!(app, "shaders/mannequin_sheen.wesl");
            app.add_plugins(MaterialPlugin::<sheen::SheenMaterial>::default())
                .register_type::<IlTeatrinoCut>()
                .register_type::<IlTeatrinoPose>()
                .register_type::<IlTeatrinoTrack>()
                .register_type::<canonical::CanonicalHumanoidActor>()
                .register_type::<canonical::IlTeatrinoWardrobe>()
                .register_type::<post_process::IlTeatrinoPostProcess>()
                .init_resource::<ActiveCutState>()
                .init_resource::<post_process::ActivePostProcess>()
                .add_systems(
                    Update,
                    (
                        stage::stage_tracks,
                        capture::readback.after(stage::stage_tracks),
                        post_process::sync_viewport_post_process,
                        update_panel_status,
                        canonical::sync_garment_slots,
                        canonical::rebind_pending_garments,
                        canonical::sync_body_region_masks,
                        canonical::sync_prop_sockets,
                        canonical::apply_proportions,
                        canonical::apply_morph_weights,
                        canonical::apply_material_appearance,
                        sheen::sync_mannequin_sheen,
                        canonical::update_canonical_panel,
                    ),
                )
                .add_systems(PostUpdate, stage::restore.before(bevy::app::AnimationSystems))
                .add_systems(PostUpdate, stage::pose.after(bevy::app::AnimationSystems).before(TransformSystems::Propagate));
        }))
    }

    fn register(&self, registrar: &mut ExtensionRegistrar<'_>) {
        registrar.register_window(WindowDescriptor::new("il_teatrino.panel").with_name("Il Teatrino").with_build(|window| {
            window.spawn(Node { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), padding: UiRect::all(Val::Px(8.0)), ..default() }).with_children(
                |col| {
                    col.spawn(Text::new("Il Teatrino — Cuts & Poses"));
                    col.spawn(Text::new("Post-Process"));
                    col.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                        row.spawn(button(ButtonProps::from_operator::<post_process::PostOffOp>()));
                        row.spawn(button(ButtonProps::from_operator::<post_process::PostPortraitOp>()));
                        row.spawn(button(ButtonProps::from_operator::<post_process::PostCinematicOp>()));
                        row.spawn(button(ButtonProps::from_operator::<post_process::PostActionOp>()));
                        row.spawn(button(ButtonProps::from_operator::<post_process::PostStylizedOp>()));
                    });

                    col.spawn((Text::new("No active cut"), PanelStatusText));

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
                        row.spawn(button(ButtonProps::from_operator::<humanoid::PlayOp>()));
                        row.spawn(button(ButtonProps::from_operator::<humanoid::PauseOp>()));
                        row.spawn(button(ButtonProps::from_operator::<humanoid::TravelOp>()));
                        row.spawn(button(ButtonProps::from_operator::<humanoid::BlinkOp>()));
                    });
                    col.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                        row.spawn(button(ButtonProps::from_operator::<humanoid::SetLodOp>()));
                        row.spawn(button(ButtonProps::from_operator::<humanoid::CloseUpOp>()));
                    });
                    col.spawn(Text::new("Cuts"));
                    col.spawn(button(ButtonProps::from_operator::<CreateCutFromCameraOp>()));
                    col.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                        row.spawn(button(ButtonProps::from_operator::<RecordStartOp>()));
                        row.spawn(button(ButtonProps::from_operator::<RecordEndOp>()));
                    });
                    col.spawn(Node { flex_direction: FlexDirection::Row, column_gap: Val::Px(4.0), ..default() }).with_children(|row| {
                        row.spawn(button(ButtonProps::from_operator::<GotoStartOp>()));
                        row.spawn(button(ButtonProps::from_operator::<GotoMidOp>()));
                        row.spawn(button(ButtonProps::from_operator::<GotoEndOp>()));
                    });

                    col.spawn(Text::new("Poses"));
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
                },
            );
        }));

        registrar.register_operator::<CreateCutFromCameraOp>();
        registrar.register_operator::<RecordKeyOp>();
        registrar.register_operator::<RecordStartOp>();
        registrar.register_operator::<RecordEndOp>();
        registrar.register_operator::<ApplyCutOp>();
        registrar.register_operator::<GotoStartOp>();
        registrar.register_operator::<GotoMidOp>();
        registrar.register_operator::<GotoEndOp>();
        registrar.register_operator::<WriteProvenanceOp>();
        registrar.register_operator::<capture::CaptureOp>();
        registrar.register_operator::<post_process::PostSetPresetOp>();
        registrar.register_operator::<post_process::PostSetParamsOp>();
        registrar.register_operator::<post_process::PostOffOp>();
        registrar.register_operator::<post_process::PostPortraitOp>();
        registrar.register_operator::<post_process::PostCinematicOp>();
        registrar.register_operator::<post_process::PostActionOp>();
        registrar.register_operator::<post_process::PostStylizedOp>();
        registrar.register_operator::<SetBoneOp>();
        registrar.register_operator::<hands::FingerOp>();
        registrar.register_operator::<performance::LoadOp>();
        registrar.register_operator::<performance::CopyActingOp>();
        registrar.register_operator::<performance::ExportActingOp>();
        registrar.register_operator::<performance::RemoveKeyframeOp>();
        registrar.register_operator::<performance::SetKeyframeOp>();
        registrar.register_operator::<performance::InspectOp>();
        registrar.register_operator::<performance::SetExpressionOp>();
        registrar.register_operator::<performance::SetVisemeOp>();
        registrar.register_operator::<performance::SetChannelOp>();
        registrar.register_operator::<performance::GestureOp>();
        registrar.register_operator::<performance::ClearTracksOp>();
        registrar.register_operator::<metrics::SampleOp>();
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

fn update_panel_status(
    characters: Query<(&Name, &detail::Detail, &humanoid::IlTeatrinoCharacter), With<Selected>>,
    graphs: Res<Assets<bevy::animation::graph::AnimationGraph>>,
    time: Res<Time>,
    state: Res<ActiveCutState>,
    cuts: Query<&IlTeatrinoCut>,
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
    for mut text in &mut texts {
        if text.0 != msg {
            text.0 = msg.clone();
        }
    }
}

fn parse_bone_overrides(spec: &str) -> Vec<(&str, [f32; 3])> {
    let mut out = Vec::new();
    for entry in spec.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let Some((bone, vals)) = entry.split_once('=') else {
            continue;
        };
        let parts: Vec<f32> = vals.split(',').filter_map(|s| s.trim().parse::<f32>().ok()).collect();
        if parts.len() == 3 {
            out.push((bone.trim(), [parts[0], parts[1], parts[2]]));
        }
    }
    out
}

fn param_f32(params: &OperatorParameters, key: &str, default: f32) -> f32 {
    params.as_float(key).map(|v| v as f32).unwrap_or(default)
}

fn param_bool(params: &OperatorParameters, key: &str, default: bool) -> bool {
    params.as_bool(key).unwrap_or(default)
}

#[operator(
    id = "il_teatrino.cut.create_from_camera",
    label = "Create Cut from Camera",
    description = "Spawn an IlTeatrinoCut initialized from the current viewport camera"
)]
fn create_cut_from_camera(
    In(params): In<OperatorParameters>,
    mut commands: Commands,
    cuts: Query<&IlTeatrinoCut>,
    cam: Query<(&Transform, &Projection), With<jackdaw_extension::viewport::MainViewportCamera>>,
    mut state: ResMut<ActiveCutState>,
) -> OperatorResult {
    let Some((tf, proj)) = cam.iter().next() else {
        return OperatorResult::Cancelled;
    };
    let idx = cuts.iter().count() + 1;
    let name = params.as_str("name").map(str::to_string).unwrap_or_else(|| format!("CUT-{idx:02}"));
    let eye = tf.translation;
    let target = eye + tf.forward().as_vec3() * 2.5;
    let fov = match proj {
        Projection::Perspective(p) => p.fov.to_degrees(),
        _ => 45.0,
    };

    commands.spawn((
        Name::new(name.clone()),
        IlTeatrinoCut {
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
        },
    ));
    state.cut_name = Some(name);
    state.t = 0.0;
    OperatorResult::Finished
}

fn record_cut_key(
    target_name: Option<&str>,
    which: &str,
    cuts: &mut Query<(&mut IlTeatrinoCut, Option<&Name>)>,
    cam: &Query<(&Transform, &Projection), With<jackdaw_extension::viewport::MainViewportCamera>>,
    state: &ActiveCutState,
) -> OperatorResult {
    let Some((tf, proj)) = cam.iter().next() else {
        return OperatorResult::Cancelled;
    };
    let eye = tf.translation;
    let target = eye + tf.forward().as_vec3() * 2.5;
    let fov = match proj {
        Projection::Perspective(p) => p.fov.to_degrees(),
        _ => 45.0,
    };
    let lookup = target_name.or(state.cut_name.as_deref());
    let found = cuts.iter_mut().find(|(c, n)| match lookup {
        Some(name) => c.name == name || n.is_some_and(|n| n.as_str() == name),
        None => true,
    });
    let Some((mut cut, _)) = found else {
        return OperatorResult::Cancelled;
    };
    if which == "end" {
        cut.end_eye = eye;
        cut.end_target = target;
        cut.end_fov = fov;
    } else {
        cut.start_eye = eye;
        cut.start_target = target;
        cut.start_fov = fov;
    }
    OperatorResult::Finished
}

#[operator(
    id = "il_teatrino.cut.record_key",
    label = "Record Cut Keyframe",
    description = "Record the current viewport camera into a cut's start or end keyframe"
)]
fn record_key(
    In(params): In<OperatorParameters>,
    mut cuts: Query<(&mut IlTeatrinoCut, Option<&Name>)>,
    cam: Query<(&Transform, &Projection), With<jackdaw_extension::viewport::MainViewportCamera>>,
    state: Res<ActiveCutState>,
) -> OperatorResult {
    let which = params.as_str("which").unwrap_or("start");
    record_cut_key(params.as_str("name"), which, &mut cuts, &cam, &state)
}

#[operator(id = "il_teatrino.cut.record_start", label = "Record Start", description = "Record current camera into active cut's start keyframe")]
fn record_start(
    _: In<OperatorParameters>,
    mut cuts: Query<(&mut IlTeatrinoCut, Option<&Name>)>,
    cam: Query<(&Transform, &Projection), With<jackdaw_extension::viewport::MainViewportCamera>>,
    state: Res<ActiveCutState>,
) -> OperatorResult {
    record_cut_key(None, "start", &mut cuts, &cam, &state)
}

#[operator(id = "il_teatrino.cut.record_end", label = "Record End", description = "Record current camera into active cut's end keyframe")]
fn record_end(
    _: In<OperatorParameters>,
    mut cuts: Query<(&mut IlTeatrinoCut, Option<&Name>)>,
    cam: Query<(&Transform, &Projection), With<jackdaw_extension::viewport::MainViewportCamera>>,
    state: Res<ActiveCutState>,
) -> OperatorResult {
    record_cut_key(None, "end", &mut cuts, &cam, &state)
}

fn apply_cut_at(
    target_name: Option<&str>,
    t: f32,
    cuts: &Query<(&IlTeatrinoCut, Option<&Name>)>,
    cam: &mut Query<(&mut Transform, &mut Projection), With<jackdaw_extension::viewport::MainViewportCamera>>,
    state: &mut ActiveCutState,
) -> OperatorResult {
    let lookup = target_name.or(state.cut_name.as_deref());
    let found = cuts.iter().find(|(c, n)| match lookup {
        Some(name) => c.name == name || n.is_some_and(|n| n.as_str() == name),
        None => true,
    });
    let Some((cut, _)) = found else {
        warn!("il_teatrino.cut.apply: no matching IlTeatrinoCut found");
        return OperatorResult::Cancelled;
    };
    let t = t.clamp(0.0, 1.0);
    let (eye, target, fov) = cut.sample(t);
    for (mut tf, mut proj) in cam.iter_mut() {
        *tf = Transform::from_translation(eye).looking_at(target, Vec3::Y);
        if fov > 1.0
            && let Projection::Perspective(p) = &mut *proj
        {
            p.fov = fov.to_radians();
        }
    }
    state.cut_name = Some(cut.name.clone());
    state.t = t;
    OperatorResult::Finished
}

#[operator(
    id = "il_teatrino.cut.apply",
    label = "Apply Cut",
    description = "Aim the main viewport camera to an IlTeatrinoCut at t (0..1), frame, or which (start|mid|end)"
)]
fn apply_cut(
    In(params): In<OperatorParameters>,
    cuts: Query<(&IlTeatrinoCut, Option<&Name>)>,
    mut cam: Query<(&mut Transform, &mut Projection), With<jackdaw_extension::viewport::MainViewportCamera>>,
    mut state: ResMut<ActiveCutState>,
) -> OperatorResult {
    let target_name = params.as_str("name");
    let lookup = target_name.or(state.cut_name.as_deref());
    let dur = cuts
        .iter()
        .find(|(c, n)| match lookup {
            Some(name) => c.name == name || n.is_some_and(|n| n.as_str() == name),
            None => true,
        })
        .map(|(c, _)| c.duration_frames.saturating_sub(1) as f32)
        .unwrap_or(120.0);

    let t = if let Some(which) = params.as_str("which") {
        match which {
            "mid" => 0.5,
            "end" => 1.0,
            _ => 0.0,
        }
    } else if let Some(f) = params.as_float("frame") {
        if dur > 0. { (f as f32) / dur } else { 0. }
    } else {
        param_f32(&params, "t", 0.0)
    };
    apply_cut_at(target_name, t, &cuts, &mut cam, &mut state)
}

#[operator(id = "il_teatrino.cut.goto_start", label = "Start", description = "Jump to cut start (t=0)")]
fn goto_start(
    _: In<OperatorParameters>,
    cuts: Query<(&IlTeatrinoCut, Option<&Name>)>,
    mut cam: Query<(&mut Transform, &mut Projection), With<jackdaw_extension::viewport::MainViewportCamera>>,
    mut state: ResMut<ActiveCutState>,
) -> OperatorResult {
    apply_cut_at(None, 0.0, &cuts, &mut cam, &mut state)
}

#[operator(id = "il_teatrino.cut.goto_mid", label = "Mid", description = "Jump to cut midpoint (t=0.5)")]
fn goto_mid(
    _: In<OperatorParameters>,
    cuts: Query<(&IlTeatrinoCut, Option<&Name>)>,
    mut cam: Query<(&mut Transform, &mut Projection), With<jackdaw_extension::viewport::MainViewportCamera>>,
    mut state: ResMut<ActiveCutState>,
) -> OperatorResult {
    apply_cut_at(None, 0.5, &cuts, &mut cam, &mut state)
}

#[operator(id = "il_teatrino.cut.goto_end", label = "End", description = "Jump to cut end (t=1)")]
fn goto_end(
    _: In<OperatorParameters>,
    cuts: Query<(&IlTeatrinoCut, Option<&Name>)>,
    mut cam: Query<(&mut Transform, &mut Projection), With<jackdaw_extension::viewport::MainViewportCamera>>,
    mut state: ResMut<ActiveCutState>,
) -> OperatorResult {
    apply_cut_at(None, 1.0, &cuts, &mut cam, &mut state)
}

#[operator(
    id = "il_teatrino.cut.write_provenance",
    label = "Write Cut Provenance",
    description = "Write a <path>.provenance.json sidecar for the named IlTeatrinoCut and active IlTeatrinoPose"
)]
#[expect(clippy::too_many_arguments, clippy::type_complexity, reason = "Bevy system parameters")]
fn write_provenance(
    In(params): In<OperatorParameters>,
    cuts: Query<(&IlTeatrinoCut, Option<&Name>)>,
    poses: Query<(&IlTeatrinoPose, Option<&Name>, Option<&IlTeatrinoTrack>, Option<&BoundTrack>, &Transform, Entity)>,
    children: Query<&Children>,
    names: Query<&Name, With<RestBoneRotation>>,
    details: Query<(&humanoid::IlTeatrinoCharacter, Option<&detail::Detail>, Option<&humanoid::RigBindings>)>,
    joint_transforms: Query<&GlobalTransform>,
    state: Res<ActiveCutState>,
) -> OperatorResult {
    let cut_name = params.as_str("cut").or(state.cut_name.as_deref());
    let Some(path) = params.as_str("path") else {
        warn!("il_teatrino.cut.write_provenance: missing `path` parameter");
        return OperatorResult::Cancelled;
    };
    let Some((cut, _)) = cuts.iter().find(|(c, n)| match cut_name {
        Some(name) => c.name == name || n.is_some_and(|n| n.as_str() == name),
        None => true,
    }) else {
        warn!("il_teatrino.cut.write_provenance: no matching IlTeatrinoCut");
        return OperatorResult::Cancelled;
    };

    let t = param_f32(&params, "t", state.t).clamp(0.0, 1.0);
    if poses.iter().any(|(_, _, tr, ..)| tr.is_some()) && (state.cut_name.as_deref() != Some(&cut.name) || (t - state.t).abs() > 1e-5) {
        warn!("Apply the cut before recording staged provenance");
        return OperatorResult::Cancelled;
    }
    let (eye, target, fov) = cut.sample(t);
    let frame = (t * cut.duration_frames.saturating_sub(1) as f32).round() as u32;
    let mut actors = vec![];
    for (p, name, track, bound, tf, root) in &poses {
        if track.is_some_and(|track| track.cut != cut.name) {
            continue;
        }
        let mut matches: Vec<_> = children.iter_descendants(root).filter_map(|e| names.get(e).ok().map(Name::as_str)).collect();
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
        actors.push(json!({"character":character,"entity":name.map(Name::as_str),"preset":p.preset,"bone_overrides":p.bone_overrides,
            "applied_bones":matches,"pos":tf.translation.to_array(),"scale":tf.scale.to_array(),"rotation":tf.rotation.to_array(),
            "clip":bound.map(|v|&v.clip).or_else(||track.map(|v|&v.clip)),"clothing":track.map(|v|&v.clothing),
            "sample_sec":bound.map(|v|v.seconds),"players":bound.map(|v|v.players.len()),"slots":bound.map(|v|v.slots.len())}));
    }
    actors.sort_by_key(|p| p["entity"].to_string());
    let json = json!({"extension":concat!("il-teatrino ",env!("CARGO_PKG_VERSION")),"jackdaw":"0.20.2",
        "cut":{"name":cut.name,"beat":cut.beat,"t":t,"frame":frame,"duration_frames":cut.duration_frames,
        "eye":eye.to_array(),"target":target.to_array(),"fov_degrees":fov,"notes":cut.notes},"poses":actors})
    .to_string();

    let out_path = format!("{path}.provenance.json");
    if let Err(e) = std::fs::write(&out_path, json) {
        warn!("il_teatrino.cut.write_provenance: failed to write `{out_path}`: {e}");
        return OperatorResult::Cancelled;
    }
    OperatorResult::Finished
}

// Resolve exactly one authored character. A duplicate display name is ambiguous.
fn character(world: &mut World, params: &OperatorParameters) -> Option<Entity> {
    let target = params.as_str("entity");
    let mut chars = world.query_filtered::<(Entity, &Name, Has<Selected>), With<IlTeatrinoPose>>();
    let mut found = chars.iter(world).filter(|(_, n, selected)| target.map_or(*selected, |v| v == n.as_str()));
    if let Some((root, ..)) = found.next() {
        return found.next().is_none().then_some(root);
    }
    if target.is_none() { chars.single(world).ok().map(|v| v.0) } else { None }
}

fn joint(world: &World, root: Entity, bone: &str) -> Option<Entity> {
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

// Use Jackdaw's document edit path so undo, redo and serialization see a single change.
fn commit_pose(world: &mut World, root: Entity, preset: &str, spec: &str) -> OperatorResult {
    let value = json!({"preset":preset,"bone_overrides":spec}).to_string();
    world
        .operator("component.set")
        .param("entity", root)
        .param("type_path", std::any::type_name::<IlTeatrinoPose>().to_string())
        .param("field", String::new())
        .param("value", value)
        .call()
        .unwrap_or(OperatorResult::Cancelled)
}

#[operator(
    id = "il_teatrino.pose.set_bone",
    label = "Set Bone Rotation",
    description = "Set bone on a named pose entity. XYZ degrees added to the current rotation, or absolute local rotation if relative=false."
)]
fn set_bone(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let (Some(root), Some(bone)) = (character(world, &params), params.as_str("bone")) else { return OperatorResult::Cancelled };
    if bone.contains([';', '=']) {
        return OperatorResult::Cancelled;
    }
    let Some(e) = joint(world, root, bone) else { return OperatorResult::Cancelled };
    let Some(tf) = world.get::<Transform>(e) else { return OperatorResult::Cancelled };
    let rest = world.get::<RestBoneRotation>(e);
    let Some(pose) = world.get::<IlTeatrinoPose>(root) else { return OperatorResult::Cancelled };
    let preset = pose.preset.clone();
    let [x, y, z] = ["rx", "ry", "rz"].map(|k| param_f32(&params, k, 0.).to_radians());
    let delta = Quat::from_euler(EulerRot::XYZ, x, y, z);
    let base = rest.map_or(tf.rotation, |v| v.0);
    let desired = if param_bool(&params, "relative", true) { tf.rotation * delta } else { delta };
    let (x, y, z) = (base.inverse() * desired).normalize().to_euler(EulerRot::XYZ);
    let mut entries: Vec<_> =
        pose.bone_overrides.split(';').filter(|s| !s.is_empty() && !s.split_once('=').is_some_and(|(k, _)| k.trim() == bone)).map(str::to_owned).collect();
    entries.push(format!("{bone}={},{},{}", x.to_degrees(), y.to_degrees(), z.to_degrees()));
    commit_pose(world, root, &preset, &entries.join(";"))
}

fn preset_for(params: &OperatorParameters, world: &mut World, preset: &str) -> OperatorResult {
    let Some(root) = character(world, params) else { return OperatorResult::Cancelled };
    let spec = match preset {
        "seated_chin_on_right_palm" => "thigh.L=-90,0,0;thigh.R=-90,0,0;shin.L=90,0,0;shin.R=90,0,0;upper_arm.R=70,0,0;forearm.R=100,0,0",
        "wave_left" => "upper_arm.L=90,0,-25;forearm.L=65,0,0",
        "" => "",
        _ => return OperatorResult::Cancelled,
    };
    if parse_bone_overrides(spec).iter().any(|(bone, _)| joint(world, root, bone).is_none()) {
        return OperatorResult::Cancelled;
    }
    commit_pose(world, root, preset, spec)
}
#[operator(id = "il_teatrino.pose.apply_preset", label = "Apply Pose Preset", description = "Apply raw-name preset to one pose entity")]
fn apply_preset(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let Some(key) = params.as_str("preset") else { return OperatorResult::Cancelled };
    preset_for(&params, world, key)
}
#[operator(id = "il_teatrino.pose.preset_seated", label = "Seated", description = "Seat selected character")]
fn preset_seated(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    preset_for(&params, world, "seated_chin_on_right_palm")
}
#[operator(id = "il_teatrino.pose.preset_wave", label = "Wave L", description = "Wave with selected character")]
fn preset_wave(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    preset_for(&params, world, "wave_left")
}
#[operator(id = "il_teatrino.pose.reset", label = "Reset Pose", description = "Clear overrides on selected character")]
fn reset_pose(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    preset_for(&params, world, "")
}
