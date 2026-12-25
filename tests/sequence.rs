//! The sequence module stands on Bevy alone, so that it can move to another editor or into a game.
#[allow(dead_code, reason = "only its compilation and its own tests matter here")]
#[path = "../src/sequence.rs"]
mod sequence;

#[test]
fn it_imports_nothing_but_bevy() {
    let source = include_str!("../src/sequence.rs");
    let code: Vec<_> = source.lines().map(|l| l.split("//").next().unwrap()).collect();
    for word in ["jackdaw", "crate::", "super::", "il_teatrino", "extern "] {
        assert!(!code.iter().any(|l| l.to_lowercase().contains(word)), "the sequence module uses {word}");
    }
    let uses: Vec<_> = code.iter().filter(|l| l.trim_start().starts_with("use ")).collect();
    assert_eq!(uses, [&"use bevy::prelude::*;"]);
}
