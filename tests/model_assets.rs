//! Exercise the same metadata reader as the editor using the shipped test models.
use bevy::gltf::gltf::{Gltf, image::Source};
use il_teatrino::canonical::{IlTeatrinoTag, parse_extras_json};
use std::path::Path;

#[test]
fn sample_humanoids_declare_their_slots_and_include_their_textures() {
    let models = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/assets/models");
    for (file, expected_slots) in [
        (
            "canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb",
            &["top", "bottom"][..],
        ),
        ("rocketbox/v2/Female_Adult_01.low.glb", &[][..]),
    ] {
        let path = models.join(file);
        let model = Gltf::open(&path).unwrap();
        let scene = model.scenes().next().unwrap();
        let tag = scene
            .extras()
            .as_ref()
            .and_then(|e| parse_extras_json(e.get()));
        let Some(IlTeatrinoTag::CanonicalHumanoid { slots, .. }) = tag else {
            panic!("{file} must declare a canonical humanoid");
        };
        assert_eq!(slots, expected_slots, "{file}");
        for image in model.images() {
            if let Source::Uri { uri, .. } = image.source() {
                assert!(
                    path.parent().unwrap().join(uri).is_file(),
                    "{file} needs {uri}"
                );
            }
        }
    }
}
