use bevy::prelude::*;
use il_teatrino::{
    ActiveCutState, IlTeatrinoCut, capture,
    post_process::ActivePostProcess,
    stage::{core_eval::CorePlacementBinding, preview::PreviewLayer},
};
use image::{Rgba, Rgba32FImage};
use jackdaw_extension::prelude::{Operator, OperatorParameters};

#[test]
fn linear_depth_encodes_near_mid_far_and_saturates() {
    let input = Rgba32FImage::from_fn(5, 1, |x, _| Rgba([[1.1, 1., 0.5, 0., -1.][x as usize], 0., 0., 1.]));
    assert_eq!(capture::depth_pass::quantize(&input).as_raw(), &[65535, 65535, 32768, 0, 0]);
}

#[test]
#[ignore = "requires a Vulkan, Metal or DX12 rendering adapter"]
fn offscreen_cube_has_metric_depth_and_placement_id() {
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(WindowPlugin { primary_window: None, exit_condition: bevy::window::ExitCondition::DontExit, ..default() })
            .disable::<bevy::winit::WinitPlugin>()
            .disable::<bevy::audio::AudioPlugin>()
            .disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>(),
    );
    capture::install(&mut app);
    app.init_resource::<PreviewLayer>()
        .init_resource::<ActivePostProcess>()
        .insert_resource(ActiveCutState { cut_name: Some("cube".into()), t: 0. })
        .add_systems(Update, capture::readback);
    app.finish();
    app.cleanup();
    let world = app.world_mut();
    let mesh = world.resource_mut::<Assets<Mesh>>().add(Cuboid::default());
    let mat = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial { unlit: true, ..default() });
    world.spawn((Mesh3d(mesh), MeshMaterial3d(mat), CorePlacementBinding { placement_id: "box".into() }));
    world.spawn(IlTeatrinoCut { name: "cube".into(), start_eye: Vec3::Z * 4., start_target: Vec3::ZERO, ..default() });
    let capture_id = capture::CaptureOp::register_execute(&mut world.commands());
    world.flush();
    for width in [64, 129] {
        let file = std::env::temp_dir().join(format!("teatrino-{}-{width}.png", std::process::id())).to_string_lossy().into_owned();
        let mut params = OperatorParameters::default();
        params.0.insert("path".into(), file.clone().into());
        params.0.insert("width".into(), i64::from(width).into());
        params.0.insert("height".into(), 64_i64.into());
        params.0.insert("cel".into(), true.into());
        // A photo would go to a take, and there is no document here.
        params.0.insert("preview".into(), true.into());
        assert!(app.world_mut().run_system_with(capture_id, params).unwrap().is_finished());
        let start = std::time::Instant::now();
        while !std::path::Path::new(&format!("{file}.sample.json")).exists() {
            app.update();
            assert!(start.elapsed().as_secs() < 32, "{:?}", app.world().resource::<capture::CaptureReadiness>());
        }
        let depth = image::open(format!("{file}.depth.png")).unwrap().into_luma16();
        let ids = image::open(format!("{file}.semantic.png")).unwrap().into_rgb8();
        let pbr = image::open(&file).unwrap().into_rgb8();
        let cel = image::open(format!("{file}.cel.png")).unwrap().into_rgb8();
        let sample: serde_json::Value = serde_json::from_slice(&std::fs::read(format!("{file}.sample.json")).unwrap()).unwrap();
        assert_eq!(sample["preview"], true);
        // Ragatta's first three SHA-256 bytes for "box", ORed with 0x40.
        assert_eq!(sample["renderer"]["semantic_ids"]["box"], serde_json::json!([102, 248, 86]));
        assert_eq!(ids.get_pixel(width / 2, 32).0, [102, 248, 86]);
        for (key, suffix) in [("png", ""), ("depth", ".depth.png"), ("semantic_id", ".semantic.png"), ("cel", ".cel.png")] {
            let bytes = std::fs::read(format!("{file}{suffix}")).unwrap();
            assert_eq!(sample[key]["blake3"], blake3::hash(&bytes).to_hex().to_string());
        }
        let world = app.world_mut();
        assert_eq!(world.query::<&Mesh3d>().iter(world).count(), 1);
        assert_eq!(world.query::<&Camera3d>().iter(world).count(), 0);
        assert_eq!(ids.get_pixel(0, 0).0, [0; 3]);
        let metres = (1. - depth.get_pixel(width / 2, 32)[0] as f32 / 65535.) * 30.;
        assert!((metres - 3.5).abs() < 0.03, "{metres} m");
        assert_eq!(depth.get_pixel(0, 0)[0], 0);
        // Check the rendered silhouette independently of the compositor.
        let left = (0..width).find(|&x| ids.get_pixel(x, 32).0 != [0; 3]).unwrap();
        assert_eq!(cel.get_pixel(left - 1, 32).0, [20, 20, 24]);
        assert_eq!(cel.get_pixel(width / 2, 32), pbr.get_pixel(width / 2, 32));
        assert_eq!(cel.get_pixel(0, 0), pbr.get_pixel(0, 0));
        for suffix in ["", ".depth.png", ".semantic.png", ".cel.png", ".sample.json"] {
            std::fs::remove_file(format!("{file}{suffix}")).unwrap();
        }
    }
}
