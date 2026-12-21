//! Inspect scene 0 without loading meshes, textures or the editor.
use bevy::gltf::gltf::{Gltf, Node, Scene};
use il_teatrino::canonical::{IlTeatrinoTag, parse_actor_tag};

fn node_tag(node: Node<'_>) -> Option<IlTeatrinoTag> {
    node.extras()
        .as_ref()
        .and_then(|e| parse_actor_tag(e.get()))
        .or_else(|| node.children().find_map(node_tag))
}

fn compatible(scene: Scene<'_>) -> bool {
    let tag = scene
        .extras()
        .as_ref()
        .and_then(|e| parse_actor_tag(e.get()))
        .or_else(|| scene.nodes().find_map(node_tag));
    matches!(tag, Some(IlTeatrinoTag::CanonicalHumanoid { .. }))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let files = std::env::args_os().skip(1);
    if files.len() == 0 {
        return Err("pass one or more .glb or .gltf files".into());
    }
    for path in files {
        let model = Gltf::open(&path)?;
        let scene = model.scenes().next().ok_or("missing scene 0")?;
        let result = if compatible(scene) {
            "canonical humanoid v1"
        } else {
            "no supported humanoid tag"
        };
        println!("{} — {result}", path.to_string_lossy());
    }
    Ok(())
}

#[test]
fn scene_actor_takes_precedence_over_nested_humanoid() {
    use il_teatrino::canonical::CANONICAL_SKELETON_V1;
    use serde_json::json;
    let humanoid = json!({"schema":1,"kind":"canonical_humanoid","skeleton":CANONICAL_SKELETON_V1});
    let billboard = json!({"schema":1,"kind":"billboard","skeleton":CANONICAL_SKELETON_V1,"lod":2});
    for (scene_tag, expected) in [
        (billboard, false),
        (json!({"schema":1,"kind":"prop","socket":"hand_r"}), true),
        (humanoid.clone(), true),
    ] {
        let doc = json!({
            "asset":{"version":"2.0"},
            "scenes":[{"nodes":[0],"extras":{"il_teatrino":scene_tag}}],
            "nodes":[{"children":[1]},{"extras":{"il_teatrino":humanoid}}]
        });
        let model = Gltf::from_slice(doc.to_string().as_bytes()).unwrap();
        assert_eq!(compatible(model.scenes().next().unwrap()), expected);
    }
}
