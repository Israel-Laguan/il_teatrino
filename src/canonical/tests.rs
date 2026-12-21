use super::*;

#[test]
fn parses_extras_object_and_string() {
    let obj_json = r#"{"il_teatrino":{"schema":1,"kind":"canonical_humanoid","skeleton":"il_teatrino_humanoid_v1","slots":["top","bottom"],"sockets":{"hand_r":{"joint":"hand.R"}}}}"#;
    let tag = parse_extras_json(obj_json).expect("object tag");
    assert!(
        matches!(tag, IlTeatrinoTag::CanonicalHumanoid { ref skeleton, .. } if skeleton == CANONICAL_SKELETON_V1)
    );

    let str_json = r#"{"il_teatrino":"{\"schema\":1,\"kind\":\"garment\",\"skeleton\":\"il_teatrino_humanoid_v1\",\"slot\":\"top\",\"variant\":\"tunic\"}"}"#;
    let gtag = parse_extras_json(str_json).expect("string tag");
    assert!(
        matches!(gtag, IlTeatrinoTag::Garment { ref slot, ref variant, .. } if slot == "top" && variant == "tunic")
    );

    assert!(parse_extras_json(r#"{"other":123}"#).is_none());
    assert!(
        parse_extras_json(
            r#"{"il_teatrino":{"schema":99,"kind":"canonical_humanoid","skeleton":"x"}}"#
        )
        .is_none()
    );
}

#[test]
fn garment_rebind_validates_ibms_and_rejects_mismatch() {
    let mut app = App::new();
    app.init_resource::<Assets<SkinnedMeshInverseBindposes>>();
    app.add_systems(Update, rebind_pending_garments);

    let ibms = vec![Mat4::IDENTITY, Mat4::from_translation(Vec3::Y).inverse()];
    let ibm_h = app
        .world_mut()
        .resource_mut::<Assets<SkinnedMeshInverseBindposes>>()
        .add(SkinnedMeshInverseBindposes::from(ibms.clone()));

    let base = app.world_mut().spawn_empty().id();
    let j0 = app
        .world_mut()
        .spawn((Name::new("pelvis"), ChildOf(base)))
        .id();
    let j1 = app
        .world_mut()
        .spawn((Name::new("spine"), ChildOf(base)))
        .id();
    app.world_mut().spawn((
        SkinnedMesh {
            inverse_bindposes: ibm_h.clone(),
            joints: vec![j0, j1],
        },
        ChildOf(base),
    ));

    // Valid garment
    let g_ok = app
        .world_mut()
        .spawn((
            GarmentSlotRoot {
                base,
                slot: "top".into(),
                path: "ok.glb".into(),
                hide_body_regions: vec![],
            },
            PendingGarmentRebind { base },
            ChildOf(base),
        ))
        .id();
    let gj0 = app
        .world_mut()
        .spawn((Name::new("pelvis"), ChildOf(g_ok)))
        .id();
    let gj1 = app
        .world_mut()
        .spawn((Name::new("spine"), ChildOf(g_ok)))
        .id();
    let g_mesh = app
        .world_mut()
        .spawn((
            SkinnedMesh {
                inverse_bindposes: ibm_h,
                joints: vec![gj0, gj1],
            },
            ChildOf(g_ok),
        ))
        .id();

    // Mismatched IBM garment
    let bad_ibm_h = app
        .world_mut()
        .resource_mut::<Assets<SkinnedMeshInverseBindposes>>()
        .add(SkinnedMeshInverseBindposes::from(vec![
            Mat4::IDENTITY,
            Mat4::from_translation(Vec3::new(0.0, 5.0, 0.0)).inverse(),
        ]));
    let g_bad = app
        .world_mut()
        .spawn((
            GarmentSlotRoot {
                base,
                slot: "bottom".into(),
                path: "bad.glb".into(),
                hide_body_regions: vec![],
            },
            PendingGarmentRebind { base },
            ChildOf(base),
        ))
        .id();
    let bj0 = app
        .world_mut()
        .spawn((Name::new("pelvis"), ChildOf(g_bad)))
        .id();
    let bj1 = app
        .world_mut()
        .spawn((Name::new("spine"), ChildOf(g_bad)))
        .id();
    app.world_mut().spawn((
        SkinnedMesh {
            inverse_bindposes: bad_ibm_h,
            joints: vec![bj0, bj1],
        },
        ChildOf(g_bad),
    ));

    app.update();

    assert_eq!(
        app.world().get::<SkinnedMesh>(g_mesh).unwrap().joints,
        vec![j0, j1]
    );
    assert!(app.world().get::<PendingGarmentRebind>(g_ok).is_none());
    assert!(
        app.world().get_entity(g_bad).is_err(),
        "mismatched garment must be despawned"
    );
}

#[test]
fn canonical_pose_presets_and_vrm_mapping_resolve() {
    assert_eq!(vrm_to_crosswalk("leftUpperArm"), "upper_arm.L");
    assert_eq!(vrm_to_crosswalk("hips"), "pelvis");
    for preset in [
        "t_pose",
        "stand_idle",
        "stand_talk",
        "seated",
        "aim_pistol",
        "write_pad_knee",
    ] {
        assert!(
            canonical_pose_spec(preset).is_some(),
            "missing preset {preset}"
        );
    }
}

#[test]
fn weight_presets_resolve() {
    assert_eq!(weight_preset_values("slim"), Some((1.0, 0.0, 0.0)));
    assert_eq!(weight_preset_values("heavy"), Some((0.0, 1.0, 0.0)));
    assert_eq!(weight_preset_values("muscular"), Some((0.0, 0.0, 1.0)));
    assert_eq!(weight_preset_values("average"), Some((0.0, 0.0, 0.0)));
}

#[test]
fn body_region_masks_hide_covered_regions() {
    let mut app = App::new();
    app.add_systems(Update, sync_body_region_masks);

    let base = app
        .world_mut()
        .spawn(CanonicalHumanoidActor::default())
        .id();
    let torso = app
        .world_mut()
        .spawn((
            Name::new("body_torso"),
            Visibility::Inherited,
            ChildOf(base),
        ))
        .id();
    let head = app
        .world_mut()
        .spawn((Name::new("body_head"), Visibility::Inherited, ChildOf(base)))
        .id();
    app.world_mut().spawn((
        GarmentSlotRoot {
            base,
            slot: "top".into(),
            path: "jacket.glb".into(),
            hide_body_regions: vec!["torso".into()],
        },
        ChildOf(base),
    ));

    app.update();
    assert_eq!(
        *app.world().get::<Visibility>(torso).unwrap(),
        Visibility::Hidden
    );
    assert_eq!(
        *app.world().get::<Visibility>(head).unwrap(),
        Visibility::Inherited
    );

    // Bald hair masking when wardrobe.hair_length < 0.0
    let hair = app
        .world_mut()
        .spawn((Name::new("body_hair"), Visibility::Inherited, ChildOf(base)))
        .id();
    app.world_mut().entity_mut(base).insert(IlTeatrinoWardrobe {
        hair_length: -1.0,
        ..default()
    });
    app.update();
    assert_eq!(
        *app.world().get::<Visibility>(hair).unwrap(),
        Visibility::Hidden
    );
    // `has_fingers` toggles `body_hands` vs `body_hands_fingers` when present.
    let ovoid = app
        .world_mut()
        .spawn((
            Name::new("body_hands"),
            Visibility::Inherited,
            ChildOf(base),
        ))
        .id();
    let fingers = app
        .world_mut()
        .spawn((
            Name::new("body_hands_fingers"),
            Visibility::Inherited,
            ChildOf(base),
        ))
        .id();
    app.world_mut().entity_mut(base).insert(IlTeatrinoWardrobe {
        has_fingers: false,
        ..default()
    });
    app.update();
    assert_eq!(
        *app.world().get::<Visibility>(ovoid).unwrap(),
        Visibility::Inherited
    );
    assert_eq!(
        *app.world().get::<Visibility>(fingers).unwrap(),
        Visibility::Hidden
    );

    app.world_mut().entity_mut(base).insert(IlTeatrinoWardrobe {
        has_fingers: true,
        ..default()
    });
    app.update();
    assert_eq!(
        *app.world().get::<Visibility>(ovoid).unwrap(),
        Visibility::Hidden
    );
    assert_eq!(
        *app.world().get::<Visibility>(fingers).unwrap(),
        Visibility::Inherited
    );

    assert_eq!(hair_preset_value("bald"), Some(-1.0));
    assert_eq!(hair_preset_value("long"), Some(1.0));
    assert_eq!(
        expression_preset_values("crying"),
        Some(("eye_crying", "mouth_sad", "brow_sad", false, true, false))
    );
    assert_eq!(
        expression_preset_values("embarrassed"),
        Some(("eye_closed", "mouth_smile", "brow_sad", true, false, true))
    );
    assert!(parse_hex_color("#d8b268").is_some());
    assert!(parse_hex_color("invalid").is_none());
}

#[test]
fn generated_assets_follow_the_package_when_relocated() {
    for root in ["", "cast/", "project/characters/"] {
        let wardrobe = IlTeatrinoWardrobe {
            base_mesh: format!("{root}midground/archetypes/body_example_mg_lod0.glb"),
            quality: "midground".into(),
            ..default()
        };
        let package = Package::from_actor(&wardrobe).unwrap();
        assert_eq!(
            package.variant("highpoly", 1).unwrap(),
            format!("{root}highpoly/archetypes/body_example_hp_lod1.glb")
        );
        assert_eq!(
            package.variant("lowpoly", 0).unwrap(),
            format!("{root}archetypes/body_example.glb")
        );
        let jacket = package.garment("top", "jacket");
        assert_eq!(
            jacket,
            format!("{root}midground/archetypes/garments/example/garment_top_jacket.glb")
        );
        assert_eq!(package.garment_variant("top", &jacket), Some("jacket"));
        assert_eq!(package.garment_variant("top", "custom/my_jacket.glb"), None);
        assert_eq!(
            package.skin("cyber").unwrap(),
            format!("{root}textures/skin_cyber.png")
        );
        assert_eq!(package.baton(), format!("{root}prop_baton.glb"));
        for (prefix, style) in [
            ("hair/hair", "ponytail"),
            ("hair/facial", "mustache"),
            ("face/nose", "straight"),
            ("face/eyes", "anime_big"),
            ("face/mouth", "full"),
        ] {
            assert_eq!(
                style_path(Some(package), prefix, style),
                format!("{root}midground/{prefix}_{style}.glb")
            );
        }
        assert_eq!(style_path(Some(package), "hair/hair", "none"), "");
        assert_eq!(style_path(Some(package), "face/nose", "../face"), "");
    }
}

#[test]
fn accessories_follow_lod_and_explicit_project_paths() {
    let mut wardrobe = IlTeatrinoWardrobe {
        base_mesh: "actors/lead.glb".into(),
        ..default()
    };
    assert!(Package::from_actor(&wardrobe).is_none());
    assert_eq!(style_path(None, "hair/hair", "afro"), "");
    assert_eq!(
        style_path(None, "hair/hair", "wardrobe/curls.glb"),
        "wardrobe/curls.glb"
    );
    wardrobe.quality = "lowpoly".into();
    assert_eq!(
        Package::from_actor(&wardrobe)
            .unwrap()
            .accessory("hair/hair_afro"),
        "actors/hair/hair_afro.glb"
    );
    wardrobe.quality = "highpoly".into();
    for (lod, expected) in [
        (0, "actors/highpoly/hair/hair_afro.glb"),
        (1, "actors/highpoly/hair/hair_afro_lod1.glb"),
        (2, ""),
    ] {
        wardrobe.lod = lod;
        wardrobe.base_mesh = format!("actors/highpoly/lead_hp_lod{lod}.glb");
        assert_eq!(
            Package::from_actor(&wardrobe)
                .unwrap()
                .accessory("hair/hair_afro"),
            expected
        );
    }
}

#[test]
fn relinking_a_package_keeps_explicit_paths_and_moves_generated_assets() {
    let mut w = IlTeatrinoWardrobe {
        base_mesh: "old/body.glb".into(),
        quality: "lowpoly".into(),
        top: "old/garment_top_jacket.glb".into(),
        bottom: "custom/jeans.gltf".into(),
        prop_hand_r: "old/prop_baton.glb".into(),
        skin_texture: "old/textures/skin_fair.png".into(),
        ..default()
    };
    follow_model(&mut w, "new/body.glb".into(), "lowpoly".into(), 0);
    assert_eq!(w.top, "new/garment_top_jacket.glb");
    assert_eq!(w.bottom, "custom/jeans.gltf");
    assert_eq!(w.prop_hand_r, "new/prop_baton.glb");
    assert_eq!(w.skin_texture, "new/textures/skin_fair.png");
    w.prop_hand_r = "props/mug.glb".into();
    follow_model(
        &mut w,
        "new/midground/body_mg_lod1.glb".into(),
        "midground".into(),
        1,
    );
    assert_eq!(w.top, "new/midground/garments/garment_top_jacket.glb");
    assert_eq!(w.prop_hand_r, "props/mug.glb");
}

#[test]
fn standalone_actors_keep_the_slot_row_without_package_presets() {
    let mut app = App::new();
    app.add_systems(Update, update_canonical_panel);
    let actor = app
        .world_mut()
        .spawn((
            Selected,
            CanonicalHumanoidActor {
                slots: "top".into(),
                ..default()
            },
            IlTeatrinoWardrobe {
                base_mesh: "body.glb".into(),
                ..default()
            },
        ))
        .id();
    let row = app
        .world_mut()
        .spawn((Node::default(), CanonicalControl::Slot("top")))
        .id();
    let preset = app
        .world_mut()
        .spawn((Node::default(), CanonicalControl::Package, ChildOf(row)))
        .id();
    app.update();
    assert_eq!(app.world().get::<Node>(row).unwrap().display, Display::Flex);
    assert_eq!(
        app.world().get::<Node>(preset).unwrap().display,
        Display::None
    );
    app.world_mut()
        .get_mut::<IlTeatrinoWardrobe>(actor)
        .unwrap()
        .quality = "lowpoly".into();
    app.update();
    assert_eq!(
        app.world().get::<Node>(preset).unwrap().display,
        Display::Flex
    );
}
