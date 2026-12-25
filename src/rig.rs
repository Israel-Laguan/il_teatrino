//! Optional bindings authored on the model, attached to its actor.
use bevy::prelude::{Component, Deref, DerefMut};
pub use il_teatrino_model::rig::Bone;
use serde::Serialize;
use std::sync::LazyLock;

#[derive(Component, Clone, Default, Deref, DerefMut, Serialize)]
pub struct RigProfile(il_teatrino_model::rig::RigProfile);

impl RigProfile {
    pub fn or_empty(profile: Option<&Self>) -> &Self {
        static EMPTY: LazyLock<RigProfile> = LazyLock::new(RigProfile::default);
        profile.unwrap_or(&EMPTY)
    }

    pub fn from_tag(tag: &serde_json::Value) -> Option<Self> {
        il_teatrino_model::rig::RigProfile::from_tag(tag).map(Self)
    }
}
