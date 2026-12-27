//! Native Jackdaw buttons and Feathers sliders. The document and active cut remain authoritative.
use super::*;
use bevy::{
    feathers::controls::FeathersSlider,
    ui_widgets::{Activate, SliderDragState, SliderPrecision, SliderRange, SliderValue, ValueChange},
};

pub(crate) mod acting;
pub(crate) mod compare;
mod cut_selector;
mod frame_scrubber;
mod pose_sliders;
pub(crate) mod takes;

pub(super) fn install(app: &mut App) {
    app.init_resource::<pose_sliders::JointSelection>()
        .add_systems(Update, (cut_selector::refresh, frame_scrubber::refresh, pose_sliders::refresh))
        .add_observer(cut_selector::select)
        .add_observer(frame_scrubber::scrub)
        .add_observer(pose_sliders::step)
        .add_observer(pose_sliders::edit)
        .init_resource::<acting::Form>()
        .init_resource::<cast::Library>()
        .add_systems(Update, (cast::search, acting::build, acting::arrange, acting::shelves, acting::refresh, acting::missing).chain().after(cuts::Resolve))
        .add_observer(acting::moved)
        .add_observer(acting::chosen)
        .add_observer(acting::press)
        .add_systems(
            Update,
            (
                takes::refresh,
                takes::note,
                takes::fields,
                takes::about,
                takes::saved,
                takes::marks,
                takes::checked,
                takes::progress,
                takes::reel,
                compare::refresh,
            )
                .chain()
                .after(cuts::Resolve),
        )
        .add_observer(takes::press)
        .add_observer(takes::press_one)
        .init_resource::<compare::View>()
        .init_resource::<cut_selector::Wanted>()
        .add_observer(compare::press);
}

/// The panel is longer than most windows once an actor is selected.
pub(super) fn scrolling() -> Node {
    Node { width: percent(100), overflow: Overflow::scroll_y(), ..default() }
}

pub(super) fn cuts(col: &mut ChildSpawner) {
    takes::field(col, "Find", takes::Field::Search);
    col.spawn((Text::new(""), cut_selector::Found));
    col.spawn((cut_selector::CutList::default(), Node { flex_wrap: FlexWrap::Wrap, column_gap: px(4), row_gap: px(4), ..default() }));
    col.spawn((frame_scrubber::FrameRow, Node { align_items: AlignItems::Center, column_gap: px(8), ..default() }));
}

pub(super) fn poses(col: &mut ChildSpawner) {
    col.spawn(Node { align_items: AlignItems::Center, column_gap: px(6), ..default() }).with_children(|row| {
        row.spawn((button(ButtonProps::new("‹")), pose_sliders::Step(-1)));
        row.spawn((Text::new("Select a pose actor"), pose_sliders::JointLabel, Node { flex_grow: 1., ..default() }));
        row.spawn((button(ButtonProps::new("›")), pose_sliders::Step(1)));
    });
    for axis in 0..3 {
        col.spawn((pose_sliders::AxisRow(axis), Node { align_items: AlignItems::Center, column_gap: px(8), ..default() }));
    }
}

fn slider(commands: &mut Commands, parent: Entity, label: &str, min: f32, max: f32, tag: impl Component) {
    commands.spawn((Text::new(label), ChildOf(parent)));
    commands
        .spawn_scene(bsn! {
            @FeathersSlider { @min: {min}, @max: {max} }
            SliderValue(0.0)
            Node { flex_grow:1.0, min_width:px(90) }
        })
        .insert((tag, SliderPrecision(0), ChildOf(parent)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dock_tracks_frame_range_and_pose_without_cached_rig() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::world_serialization::WorldSerializationPlugin, bevy::scene::ScenePlugin))
            .init_asset::<Font>()
            .init_asset::<Image>()
            .init_asset::<Mesh>()
            .init_resource::<humanoid::Transport>()
            .init_resource::<crate::cuts::OnStage>()
            .insert_resource(ActiveCutState { cut_name: Some("A".into()), t: 1. });
        install(&mut app);
        let world = app.world_mut();
        world.spawn(Node::default()).with_children(|col| {
            cuts(col);
            poses(col);
        });
        world.spawn(IlTeatrinoCut { name: "A".into(), duration_frames: 48, ..default() });
        world.spawn(IlTeatrinoCut { name: "B".into(), duration_frames: 1, ..default() });
        let root = world.spawn((Selected, IlTeatrinoPose { bone_overrides: "head=10,15,-20".into(), ..default() })).id();
        world.spawn((ChildOf(root), Name::new("head"), Transform::default()));
        app.update();
        app.update();
        let world = app.world_mut();
        assert_eq!(world.query::<&cut_selector::Choice>().iter(world).count(), 2);
        let (range, value) = world.query_filtered::<(&SliderRange, &SliderValue), With<frame_scrubber::Scrubber>>().single(world).unwrap();
        assert_eq!((range.end(), value.0), (47., 47.));
        let mut values: Vec<_> = world.query_filtered::<&SliderValue, With<pose_sliders::Axis>>().iter(world).map(|v| v.0).collect();
        values.sort_by(f32::total_cmp);
        assert_eq!(values, [-20., 10., 15.]);
        world.resource_mut::<ActiveCutState>().cut_name = Some("B".into());
        app.update();
        let world = app.world_mut();
        assert_eq!(world.query_filtered::<&Node, With<frame_scrubber::FrameRow>>().single(world).unwrap().display, Display::None);
        assert_eq!(replace_joint("head=1,2,3;neck=2,3,4", "head", [1., 2., 8.]), "neck=2,3,4;head=1,2,8");
    }

    #[test]
    fn the_note_field_follows_the_cut_but_not_while_someone_types() {
        use bevy::input_focus::{FocusCause, InputFocus};
        use bevy::text::EditableText;
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), bevy::world_serialization::WorldSerializationPlugin, bevy::scene::ScenePlugin))
            .init_asset::<Font>()
            .init_asset::<Image>()
            .init_resource::<InputFocus>()
            .insert_resource(ActiveCutState { cut_name: Some("A".into()), t: 0. })
            .add_systems(Update, takes::note);
        let world = app.world_mut();
        world.spawn(IlTeatrinoCut { name: "A".into(), notes: "old".into(), ..default() });
        world.spawn(IlTeatrinoCut { name: "B".into(), notes: "of b".into(), ..default() });
        world.spawn((takes::NoteRow, Node::default()));
        (0..3).for_each(|_| app.update());
        let world = app.world_mut();
        let field = world.query_filtered::<Entity, With<takes::NoteField>>().single(world).unwrap();
        let shown = |app: &App| app.world().get::<EditableText>(field).unwrap().value().to_string();
        assert_eq!(shown(&app), "old");
        app.world_mut().resource_mut::<InputFocus>().set(field, FocusCause::Navigated);
        app.update();
        app.world_mut().get_mut::<EditableText>(field).unwrap().editor_mut().set_text("new");
        app.update();
        // What is typed stays while the field has the keyboard, also if the note changes meanwhile.
        let mut all = app.world_mut().query::<&mut IlTeatrinoCut>();
        all.iter_mut(app.world_mut()).find(|c| c.name == "A").unwrap().notes = "other".into();
        app.update();
        assert_eq!(shown(&app), "new");
        for cut in ["B", "A"] {
            app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some(cut.into());
            app.update();
            assert_eq!(shown(&app), "new");
        }
        // Nothing was changed, so leaving it writes nothing. A write would need the editor.
        app.world_mut().get_mut::<EditableText>(field).unwrap().editor_mut().set_text("old");
        app.world_mut().resource_mut::<InputFocus>().clear();
        app.update();
        assert_eq!(shown(&app), "other");
        app.world_mut().resource_mut::<ActiveCutState>().cut_name = Some("B".into());
        app.update();
        assert_eq!(shown(&app), "of b");
    }

    #[test]
    fn operator_metadata_describes_typed_arguments() {
        assert_eq!(
            capture::CaptureOp::PARAMETERS.iter().map(|p| (p.name, p.ty)).collect::<Vec<_>>(),
            [("path", "String"), ("width", "Int"), ("height", "Int"), ("cel", "Bool"), ("preview", "Bool")]
        );
        for spec in [
            ApplyCutOp::PARAMETERS,
            SetBoneOp::PARAMETERS,
            material_slots::SetSlotOp::PARAMETERS,
            canonical::CanonicalSetColorsOp::PARAMETERS,
            post_process::PostSetParamsOp::PARAMETERS,
        ] {
            assert!(!spec.is_empty() && spec.iter().all(|p| !p.doc.is_empty()));
        }
    }
}
