use super::*;
#[derive(Component)]
pub(super) struct FrameRow;
#[derive(Component)]
pub(super) struct Scrubber;

fn last_frame(cuts: &Query<&IlTeatrinoCut>, active: &ActiveCutState) -> Option<u32> {
    cuts.iter().find(|cut| active.cut_name.as_ref() == Some(&cut.name)).map(|cut| cut.duration_frames.saturating_sub(1))
}

pub(super) fn refresh(
    mut commands: Commands,
    mut rows: Query<(Entity, Ref<FrameRow>, &mut Node)>,
    sliders: Query<(Entity, &SliderRange, &SliderValue), With<Scrubber>>,
    cuts: Query<&IlTeatrinoCut>,
    active: Res<ActiveCutState>,
) {
    let last = last_frame(&cuts, &active).unwrap_or(0);
    for (entity, row, mut node) in &mut rows {
        if row.is_added() {
            slider(&mut commands, entity, "Frame", 0., last.max(1) as f32, Scrubber);
        }
        let display = if last == 0 { Display::None } else { Display::Flex };
        if node.display != display {
            node.display = display;
        }
    }
    let value = (active.t.clamp(0., 1.) * last as f32).round();
    for (entity, range, current) in &sliders {
        if range.end() != last.max(1) as f32 {
            commands.entity(entity).insert(SliderRange::new(0., last.max(1) as f32));
        }
        if current.0 != value {
            commands.entity(entity).insert(SliderValue(value));
        }
    }
}

pub(super) fn scrub(
    event: On<ValueChange<f32>>,
    sliders: Query<(), With<Scrubber>>,
    mut commands: Commands,
    mut transport: ResMut<humanoid::Transport>,
    active: Res<ActiveCutState>,
    cuts: Query<&IlTeatrinoCut>,
) {
    if !sliders.contains(event.source) {
        return;
    }
    let Some(last) = last_frame(&cuts, &active) else { return };
    transport.0 = false;
    let frame = event.value.round().clamp(0., last as f32);
    commands.entity(event.source).insert(SliderValue(frame));
    commands.operator(ApplyCutOp::ID).param("frame", frame as i64).call();
}
