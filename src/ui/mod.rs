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
mod kit;
pub(crate) mod panel;
mod pose_sliders;
pub(crate) mod takes;

pub(super) fn install(app: &mut App) {
    app.init_resource::<pose_sliders::JointSelection>()
        .init_resource::<cut_selector::Everywhere>()
        .init_resource::<kit::Listening>()
        .add_systems(
            Update,
            (
                cut_selector::rename_follows,
                cut_selector::forget,
                cut_selector::look,
                cut_selector::arrive,
                cut_selector::scope,
                cut_selector::refresh,
                cut_selector::name,
            )
                .chain()
                .after(panel::build),
        )
        .add_systems(Update, (frame_scrubber::refresh, pose_sliders::refresh).after(panel::build))
        .add_systems(Update, (panel::build, panel::status, panel::about, panel::only).chain())
        .add_systems(Update, cut_selector::keep_in_view)
        .add_systems(PostUpdate, (kit::dim, kit::close_gaps).before(bevy::ui::UiSystems::Layout))
        .add_systems(Last, kit::hear)
        .add_observer(kit::outline)
        .add_observer(kit::listen)
        .add_observer(panel::open_acting)
        .add_observer(cut_selector::select)
        .add_observer(cut_selector::press)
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
                .after(panel::build)
                .after(cuts::Resolve),
        )
        .add_observer(takes::press)
        .add_observer(takes::press_one)
        .init_resource::<compare::View>()
        .init_resource::<cut_selector::Wanted>()
        .add_observer(compare::press);
}

/// Find and choose a cut, and give it another name.
pub(super) fn cuts(c: &mut Commands, body: Entity) {
    let row = c.spawn((Node { flex_wrap: FlexWrap::NoWrap, ..kit::wrapping() }, ChildOf(body))).id();
    takes::field(c, row, "Find", takes::Field::Search);
    c.spawn((cut_selector::ScopeRow::default(), Node { column_gap: px(4), flex_shrink: 0., ..default() }, ChildOf(row)));
    kit::line(c, body, kit::MUTED, cut_selector::Looked);
    kit::line(c, body, kit::WARNING, cut_selector::Unread);
    // With many cuts, the playhead and the photo stay where they are.
    c.spawn((cut_selector::CutList::default(), Node { max_height: px(156), overflow: Overflow::scroll_y(), ..kit::wrapping() }, ChildOf(body)));
    let row = c.spawn((Node { flex_wrap: FlexWrap::NoWrap, ..kit::wrapping() }, ChildOf(body))).id();
    kit::label(c, row, "Name");
    c.spawn((cut_selector::NameRow, takes::stretched(), ChildOf(row)));
    c.spawn((kit::quiet(ButtonProps::new("Rename")), cut_selector::Rename, ChildOf(row)));
}
pub(super) fn playhead(c: &mut Commands, body: Entity) {
    c.spawn((frame_scrubber::FrameRow, Node { align_items: AlignItems::Center, column_gap: px(4), ..default() }, ChildOf(body)));
}

pub(super) fn poses(c: &mut Commands, body: Entity) {
    let row = c.spawn((Node { align_items: AlignItems::Center, column_gap: px(6), ..default() }, ChildOf(body))).id();
    c.spawn((kit::quiet(ButtonProps::new("‹")), pose_sliders::Step(-1), kit::Listens, ChildOf(row)));
    c.spawn((Text::new("Select a pose actor"), kit::small(), pose_sliders::JointLabel, Node { flex_grow: 1., ..default() }, ChildOf(row)));
    c.spawn((kit::quiet(ButtonProps::new("›")), pose_sliders::Step(1), kit::Listens, ChildOf(row)));
    for axis in 0..3 {
        c.spawn((pose_sliders::AxisRow(axis), Node { align_items: AlignItems::Center, column_gap: px(4), ..default() }, ChildOf(body)));
    }
}

fn slider(commands: &mut Commands, parent: Entity, label: &str, min: f32, max: f32, tag: impl Component) {
    kit::label(commands, parent, label);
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
        let col = world.spawn(Node::default()).id();
        let mut commands = world.commands();
        cuts(&mut commands, col);
        playhead(&mut commands, col);
        poses(&mut commands, col);
        world.flush();
        world.spawn(IlTeatrinoCut { name: "A".into(), duration_frames: 48, ..default() });
        world.spawn(IlTeatrinoCut { name: "B".into(), duration_frames: 1, ..default() });
        let root = world.spawn((Selected, IlTeatrinoPose { bone_overrides: "head=10,15,-20".into(), ..default() })).id();
        world.spawn((ChildOf(root), Name::new("head"), Transform::default()));
        app.update();
        app.update();
        let world = app.world_mut();
        assert_eq!(world.query::<&cut_selector::Choice>().iter(world).count(), 2);
        // A refusal of these is shown, and they take the one before away.
        assert_eq!(world.query_filtered::<(), (With<cut_selector::Choice>, Without<kit::Listens>)>().iter(world).count(), 0);
        assert_eq!(world.query_filtered::<(), (With<cut_selector::Scope>, With<kit::Listens>)>().iter(world).count(), 2);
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
