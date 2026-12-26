//! The sequence module stands on Bevy alone, so that it can move to another editor or into a game.
#[allow(dead_code, reason = "only its compilation and its own tests matter here")]
#[path = "../src/sequence.rs"]
mod sequence;

/// The first part of every path that starts with a small letter, which is a crate or a module.
fn roots(source: &str) -> Vec<String> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    // `::name` after nothing is a crate, and after a name or a type it is a part of that.
    let inside = |before: &str| before.strip_suffix("::").is_some_and(|b| b.ends_with(|c| word(c) || c == '>'));
    let mut found = vec![];
    for line in source.lines().map(|l| l.split("//").next().unwrap()) {
        for (at, _) in line.match_indices("::") {
            let before = &line[..at];
            let start = before.rfind(|c| !word(c)).map_or(0, |i| i + 1);
            // `name::<T>` calls a function of this module.
            if !line[at + 2..].starts_with('<') && !inside(&before[..start]) && before[start..].starts_with(|c: char| c.is_lowercase() || c == '_') {
                found.push(before[start..].to_owned());
            }
        }
        // Without a path: `use serde;` and `extern crate serde;`.
        if let Some(name) = line.trim().strip_prefix("use ").or(line.trim().strip_prefix("extern crate ")).filter(|l| !l.contains("::")) {
            found.push(name.trim_end_matches(';').to_owned());
        }
    }
    found
}

#[test]
fn it_uses_nothing_but_bevy() {
    let other: Vec<_> = roots(include_str!("../src/sequence.rs")).into_iter().filter(|r| !["bevy", "std", "f32"].contains(&r.as_str())).collect();
    assert!(other.is_empty(), "the sequence module uses {other:?}");
    let bad = "use bevy::math::Vec3;\nlet a = serde_json::Value::Null; // blake3::hash\nuse jackdaw_extension as j;\nlet b = f(&crate::x::y);\nlet c = ::blake3::hash(b);";
    assert_eq!(roots(bad), ["bevy", "serde_json", "jackdaw_extension as j", "crate", "blake3"]);
}
