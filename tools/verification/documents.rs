//! Reading damaged, unusual and hostile files.
use model_tools::array::{Array, Data};
use model_tools::document::Model;
use model_tools::meshopt_view;
use serde_json::{Value, json};
use std::fs;
use std::io::Cursor;
use std::path::Path;

fn parse(mut doc: Value, dir: &Path) -> Result<Model, String> {
    doc["asset"] = json!({"version": "2.0"});
    Model::parse(doc.to_string().as_bytes(), dir)
}

fn picture(shade: u8, format: image::ImageFormat) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    image::RgbImage::from_pixel(2, 2, image::Rgb([shade; 3])).write_to(&mut out, format).unwrap();
    out.into_inner()
}

#[test]
fn a_model_reads_only_files_beside_it() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("model");
    fs::create_dir_all(dir.join("maps")).unwrap();
    for file in [tmp.path().join("private.png"), dir.join("maps/skin tone.png")] {
        fs::write(file, picture(9, image::ImageFormat::Png)).unwrap();
    }
    let absolute = tmp.path().join("private.png");
    for uri in ["../private.png", "%2e%2e/private.png", "maps/../../private.png", absolute.to_str().unwrap()] {
        let error = parse(json!({"images": [{"uri": uri}]}), &dir).err().unwrap();
        assert!(error.contains("outside the model's directory"), "{uri}: {error}");
    }
    let model = parse(json!({"images": [{"uri": "maps/skin%20tone.png"}]}), &dir).unwrap();
    assert_eq!(model.images[0].uri.as_deref(), Some("maps/skin tone.png"));
}

#[test]
fn webp_and_its_png_fallback_stay_apart() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("skin.png"), picture(10, image::ImageFormat::Png)).unwrap();
    fs::write(tmp.path().join("skin.webp"), picture(200, image::ImageFormat::WebP)).unwrap();
    let texture = json!({"source": 0, "extensions": {"EXT_texture_webp": {"source": 1}}});
    let doc = json!({
        "extensionsUsed": ["EXT_texture_webp"], "scenes": [{}],
        "images": [{"uri": "skin.png"}, {"uri": "skin.webp"}], "textures": [texture, {"source": 0}],
    });
    let model = parse(doc, tmp.path()).unwrap();
    assert_eq!((model.images[0].uri.as_deref(), model.images[1].uri.as_deref()), (Some("skin.png"), None));
    model.export("out.glb").unwrap();
}

#[test]
fn damaged_entries_are_errors() {
    let here = Path::new("");
    for (doc, reason) in [
        (json!({"textures": ["skin"]}), "textures holds something that is not an object"),
        (json!({"accessors": [{"count": 1, "type": "MAT3", "componentType": 5121}]}), "whole numbers"),
        (
            json!({"buffers": [{"uri": "data:,abcdefgh"}], "bufferViews": [{"buffer": 0, "byteLength": 8, "byteStride": 2}],
                "accessors": [{"bufferView": 0, "count": 1, "type": "SCALAR", "componentType": 5126}]}),
            "stride smaller",
        ),
    ] {
        let error = parse(doc, here).err().unwrap();
        assert!(error.contains(reason), "{error}");
    }
    assert_eq!(Array::read(&[1, 9, 2, 9], 2, 2, 1, 5121).unwrap().data, Data::U8(vec![1, 2]));
    assert!(Array::read(&[0; 8], 1, usize::MAX, 1, 5121).is_err());

    let view = |filter: Value| json!({"count": 4, "byteStride": 4, "mode": "ATTRIBUTES", "filter": filter});
    assert!(meshopt_view::decode(&view(json!(7)), &[], 16).unwrap_err().contains("filter"));
    assert_eq!(meshopt_view::decode(&view(Value::Null), &[], 16).unwrap_err(), "meshopt data is damaged");
    let huge = json!({"count": 1u64 << 40, "byteStride": 4, "mode": "ATTRIBUTES"});
    assert!(meshopt_view::decode(&huge, &[], 1 << 42).unwrap_err().contains("wrong size"));
}
