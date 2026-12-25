//! Map the morph names of a model to performance channels.
use crate::document::list;
use il_teatrino_model::face;
use il_teatrino_model::rig::RigProfile;
use serde_json::Value;
use std::collections::BTreeMap;

pub fn aliases(doc: &Value) -> BTreeMap<String, String> {
    let names = list(doc, "meshes").iter().flat_map(|m| list(&m["extras"], "targetNames")).filter_map(Value::as_str);
    face::aliases(names, &RigProfile::default())
}
