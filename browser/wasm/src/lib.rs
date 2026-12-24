//! The model commands for a web page. Files stay in memory, and reports are JSON text.
// Only here: on other targets the C++ runtime already has these.
#[cfg(target_family = "wasm")]
mod allocator;

use il_teatrino_core::CanonicalBone;
use il_teatrino_model::inspect;
use model_tools::canonicalize::{convert, detect, select_scene};
use model_tools::document::Model;
use model_tools::files::{Export, plain};
use model_tools::optimize::{PROFILES, optimize};
use model_tools::scene::Tree;
use model_tools::{Result, glb_name};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;
use wasm_bindgen::prelude::wasm_bindgen;

/// A model and the files that were chosen with it.
#[wasm_bindgen]
pub struct Source {
    name: String,
    bytes: Vec<u8>,
    files: HashMap<String, Vec<u8>>,
}

#[wasm_bindgen]
pub struct Output {
    report: Value,
    files: Vec<(String, Vec<u8>)>,
}

#[wasm_bindgen]
impl Source {
    #[wasm_bindgen(constructor)]
    pub fn new(name: String, bytes: Vec<u8>) -> Self {
        Self { name, bytes, files: HashMap::new() }
    }

    /// `name` is relative to the model.
    pub fn add(&mut self, name: String, bytes: Vec<u8>) {
        self.files.insert(name, bytes);
    }

    /// Files that the model names, relative to it.
    pub fn needs(&self) -> Result<Vec<String>> {
        let names = RefCell::new(BTreeSet::new());
        inspect(&self.bytes, &|name| {
            names.borrow_mut().insert(plain(name));
            None
        })?;
        Ok(names.into_inner().into_iter().collect())
    }

    pub fn inspect(&self) -> Result<String> {
        let find = |name: &str| self.files.get(&plain(name)).cloned();
        let report = inspect(&self.bytes, &find)?;
        Ok(json!({"summary": report.to_string(), "report": report}).to_string())
    }

    /// The 17 controls and the nodes that each can use, parents first.
    pub fn joints(&self) -> Result<String> {
        let mut model = self.read()?;
        select_scene(&mut model)?;
        let tree = Tree::new(&model.doc)?;
        let joints: Vec<_> = tree.order.iter().map(|&i| json!({"node": i, "label": detect::label(&model.doc, &tree, i)})).collect();
        Ok(json!({"controls": CanonicalBone::CORE_BONES.map(|b| b.crosswalk_name()), "joints": joints}).to_string())
    }

    /// Each entry of `map` is `CONTROL=NODE`, as in the command.
    pub fn canonicalize(&self, map: Vec<String>) -> Result<Output> {
        let pair = |entry: &String| {
            let (control, node) = entry.split_once('=')?;
            Some((CanonicalBone::from_str_any(control)?, node.to_owned()))
        };
        let map: Vec<_> = map.iter().map(|entry| pair(entry).ok_or_else(|| format!("{entry} is not CONTROL=NODE"))).collect::<Result<_>>()?;
        let (export, summary, after) = convert(self.read()?, &self.output()?, &map)?;
        let joints: Vec<_> = summary.joints.iter().map(|(control, node)| json!({"control": control, "label": node})).collect();
        Ok(Output::new(export, json!({"summary": summary.to_string(), "joints": joints, "after": after, "after_summary": after.to_string()})))
    }

    pub fn optimize(&self, profile: &str, simplify: bool) -> Result<Output> {
        let profile = PROFILES.iter().find(|p| p.name == profile).ok_or_else(|| format!("no profile is called {profile}"))?;
        let (export, outcome) = optimize(&self.read()?, &self.output()?, profile, simplify)?;
        let mut report = outcome.to_json();
        report["summary"] = json!(outcome.to_string());
        report["after_summary"] = json!(outcome.after.to_string());
        Ok(Output::new(export, report))
    }

    fn output(&self) -> Result<String> {
        glb_name(Path::new(&self.name))
    }

    fn read(&self) -> Result<Model> {
        let missing = |name: &str| format!("the model needs the file {name}. Choose it together with the model");
        Model::parse(&self.bytes, &|name| self.files.get(name).cloned().ok_or_else(|| missing(name)))
    }
}

#[wasm_bindgen]
impl Output {
    pub fn report(&self) -> String {
        self.report.to_string()
    }

    /// The images beside the model come first and the model last.
    pub fn names(&self) -> Vec<String> {
        self.files.iter().map(|(name, _)| name.clone()).collect()
    }

    pub fn bytes(&self, file: usize) -> Vec<u8> {
        self.files.get(file).map(|(_, bytes)| bytes.clone()).unwrap_or_default()
    }
}

impl Output {
    fn new(export: Export, report: Value) -> Self {
        Self { report, files: export.files().to_vec() }
    }
}
