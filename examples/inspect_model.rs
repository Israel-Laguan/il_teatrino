//! Inspect scene 0 without loading meshes, textures or the editor.
use bevy::gltf::gltf::{Gltf, Node};
use il_teatrino::canonical::is_canonical_humanoid;

fn tagged(node: Node<'_>) -> bool {
    node.extras()
        .as_ref()
        .is_some_and(|e| is_canonical_humanoid(e.get()))
        || node.children().any(tagged)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let files = std::env::args_os().skip(1);
    if files.len() == 0 {
        return Err("pass one or more .glb or .gltf files".into());
    }
    for path in files {
        let model = Gltf::open(&path)?;
        let scene = model.scenes().next().ok_or("missing scene 0")?;
        let compatible = scene
            .extras()
            .as_ref()
            .is_some_and(|e| is_canonical_humanoid(e.get()))
            || scene.nodes().any(tagged);
        let result = if compatible {
            "canonical humanoid v1"
        } else {
            "no supported humanoid tag"
        };
        println!("{} — {result}", path.to_string_lossy());
    }
    Ok(())
}
