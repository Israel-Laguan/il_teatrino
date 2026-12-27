//! Labels of a cut. They are Jackdaw's own tags, so its queries find them too.
use super::*;
use jackdaw_extension::scene::Tags;

/// What a search for cuts looks for. Nothing matches every cut.
#[derive(Default)]
pub struct Search {
    pub label: Option<String>,
    /// In names, beats, notes and labels. Big and small letters are the same.
    pub text: String,
}
impl Search {
    pub fn finds(&self, cut: &IlTeatrinoCut, tags: Option<&Tags>) -> bool {
        let labels = tags.map(|t| t.0.as_slice()).unwrap_or_default();
        let text = self.text.trim().to_lowercase();
        let mut words = [&cut.name, &cut.beat, &cut.notes].into_iter().chain(labels);
        self.label.as_ref().is_none_or(|l| labels.contains(l)) && (text.is_empty() || words.any(|w| w.to_lowercase().contains(&text)))
    }
}

#[operator(
    id = "il_teatrino.cut.label",
    allows_undo = false,
    label = "Label cut",
    params(
        cut(String, doc = "Name or id of the cut. The active one if omitted"),
        add(String, doc = "A new label: ASCII letters, digits, _, - and ."),
        remove(String, doc = "A label to take off")
    ),
    description = "Add or remove a label of a cut, as one undo step, and report its labels. cut.list finds cuts by label."
)]
pub fn cut_label(In(params): In<OperatorParameters>, world: &mut World) -> OperatorResult {
    let read = |world: &mut World| -> Result<(Entity, Tags), String> {
        let cut = change::named(world, &params)?;
        let mut tags = world.get::<Tags>(cut).cloned().unwrap_or_default();
        let (add, remove) = (params.as_str("add"), params.as_str("remove"));
        if add.is_none() && remove.is_none() {
            return Err("name a label with add or remove".into());
        }
        if let Some(label) = remove
            && !tags.remove(label)
        {
            return Err(format!("the cut has no label {label:?}"));
        }
        if let Some(label) = add {
            if let Some(reason) = Tags::refuse(label) {
                return Err(reason);
            }
            if !tags.insert(label) {
                return Err(format!("the cut has the label {label:?} already"));
            }
        }
        Ok((cut, tags))
    };
    let (cut, tags) = match read(world) {
        Ok(found) => found,
        Err(reason) => return refused(world, "cut", &reason),
    };
    let done = jackdaw_extension::op::with_history_span(world, "Label cut", |world| {
        change::in_document(world, cut).is_some_and(|cut| write_document(world, cut, &tags).is_finished())
    });
    if !done {
        return refused(world, "cut", "the editor could not write the label");
    }
    let name = world.get::<IlTeatrinoCut>(cut).map(|c| c.name.clone());
    jackdaw_extension::op::report_to_caller(world, json!({"cut": name, "labels": tags.0}).to_string());
    OperatorResult::Finished
}
