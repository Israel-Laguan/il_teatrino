//! Reading damaged, unusual and hostile files.
use model_tools::array::{Array, Data};
use model_tools::document::Model;
use model_tools::files::beside;
use model_tools::meshopt_view;
use serde_json::{Value, json};
use std::fs;
use std::io::Cursor;
use std::path::Path;

fn parse(mut doc: Value, dir: &Path) -> Result<Model, String> {
    doc["asset"] = json!({"version": "2.0"});
    Model::parse(doc.to_string().as_bytes(), &beside(dir))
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

    // Two spellings of one file are counted and written once. Extras and unknown lists may hold anything.
    let images = json!([{"uri": "./maps/skin tone.png"}, {"uri": "maps//./skin tone.png"}]);
    let doc = json!({"asset": {"version": "2.0"}, "extras": [1], "customData": [1], "scenes": [{}], "images": images}).to_string();
    let model = Model::parse(doc.as_bytes(), &beside(&dir)).unwrap();
    assert_eq!(model.size, doc.len() + fs::read(dir.join("maps/skin tone.png")).unwrap().len());
    model.export("out.glb").unwrap().0.write(&tmp.path().join("out")).unwrap();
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

    // Two WebP files that would both become `skin.png`. One file used twice keeps its name.
    fs::write(tmp.path().join("skin.old"), picture(90, image::ImageFormat::WebP)).unwrap();
    let doc = json!({"scenes": [{}], "images": [{"uri": "skin.webp"}, {"uri": "skin.old"}, {"uri": "skin.webp"}]});
    let model = parse(doc, tmp.path()).unwrap();
    assert_eq!(model.images.iter().map(|i| i.uri.as_deref()).collect::<Vec<_>>(), [Some("skin.png"), None, Some("skin.png")]);
    model.export("out.glb").unwrap();
}

#[test]
fn a_failed_write_leaves_no_files() {
    let tmp = tempfile::tempdir().unwrap();
    fs::create_dir(tmp.path().join("maps")).unwrap();
    for file in ["a.png", "maps/b.png"] {
        fs::write(tmp.path().join(file), picture(9, image::ImageFormat::Png)).unwrap();
    }
    let model = parse(json!({"scenes": [{}], "images": [{"uri": "a.png"}, {"uri": "maps/b.png"}]}), tmp.path()).unwrap();
    assert!(model.export("a.png").err().unwrap().contains("both called a.png"));
    let out = tmp.path().join("out");
    fs::create_dir(&out).unwrap();
    // A file where the second image needs a folder.
    fs::write(out.join("maps"), "mine").unwrap();
    let export = model.export("out.glb").unwrap().0;
    assert!(export.write(&out).is_err());
    assert!(fs::read_dir(&out).unwrap().count() == 1 && fs::read(out.join("maps")).unwrap() == b"mine");
    fs::remove_file(out.join("maps")).unwrap();
    export.write(&out).unwrap();
}

#[cfg(target_os = "linux")]
#[test]
fn unusual_file_names() {
    use std::os::unix::ffi::OsStrExt;
    let tmp = tempfile::tempdir().unwrap();
    fs::write(tmp.path().join("skin:rough.png"), picture(9, image::ImageFormat::Png)).unwrap();
    assert!(parse(json!({"images": [{"uri": "skin:rough.png"}]}), tmp.path()).is_ok());

    // The folder may have any name, but the name of the output has to be Unicode.
    let odd = std::ffi::OsStr::from_bytes(b"odd\xff");
    fs::create_dir(tmp.path().join(odd)).unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tests/assets/models/canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb");
    let (good, bad) = (tmp.path().join(odd).join("hero.glb"), tmp.path().join(std::ffi::OsStr::from_bytes(b"hero\xff.glb")));
    for file in [&good, &bad] {
        fs::copy(&source, file).unwrap();
    }
    let run = |file: &Path| {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_optimize"));
        command.args(["--profile", "lossless", "--json", "--dry-run"]).arg(file).output().unwrap()
    };
    let output = run(&good);
    assert!(output.status.success() && String::from_utf8_lossy(&output.stdout).contains("xFF"));
    let output = run(&bad);
    assert!(output.status.code() == Some(1) && String::from_utf8_lossy(&output.stderr).contains("is not Unicode"));
}

#[test]
fn missing_textures_are_not_renumbered() {
    let png = "data:image/png;base64,iVBORw0KGgo=";
    let material = json!([{"normalTexture": {"index": 1}}]);
    let mut model = parse(json!({"images": [{"uri": png}], "textures": [{"source": 0}], "materials": material}), Path::new("")).unwrap();
    assert!(model.drop_unused_images().unwrap_err().contains("missing texture"));
    let mut model = parse(json!({"images": [{"uri": png}], "textures": [{"source": 7}]}), Path::new("")).unwrap();
    assert!(model.drop_unused_images().unwrap_err().contains("missing image"));
}

#[test]
fn damaged_entries_are_errors() {
    let here = Path::new("");
    for (doc, reason) in [
        (json!({"textures": ["skin"]}), "textures holds something that is not an object"),
        (
            json!({"accessors": [{"count": 3, "type": "VEC3", "componentType": 5126}, {"count": 3, "type": "SCALAR", "componentType": 5126}],
                "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "targets": [{"POSITION": 1}]}]}]}),
            "POSITION needs 3 numbers",
        ),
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
