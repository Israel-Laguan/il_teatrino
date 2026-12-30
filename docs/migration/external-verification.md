# External asset verification

## Choosing Rocketbox models

The [v0.1.5 release](https://github.com/ch-bas/rocketbox-threejs/releases/tag/v0.1.5) remains the regression baseline. The [v0.3.0 release](https://github.com/ch-bas/rocketbox-threejs/releases/tag/v0.3.0) has the same 115 avatars. Every mid-tier GLB matched its declared SHA-256 and the corresponding older file. The archive hashes differ and the index changed its version field. We compared the mid-tier payloads only. Newer library playback features are separate from the models.

Choose different avatar IDs for further coverage. The newer mid archive yielded four additional successful conversions using tools.optimize.rocketbox_pack.convert with the v0.25 decoder and PNG textures. The native inspector recognized Female_Adult_09, Male_Adult_06, Business_Male_01 and Medical_Female_02 as canonical humanoid v1. Each had 67 morph targets, 17 pose controls, 18 facial channels, 10 finger chains, 15 visemes, eight gaze channels and two eye joints. No sockets or garment slots were declared. The bind animation is not a test of the full motion library.

### Additional avatars

Business_Male_01 | Medical_Female_02 | Female_Adult_09 | Male_Adult_06
---|---|---|---
![Business male 01](../images/Business_Male_01.webp) | ![Medical female 02](../images/Medical_Female_02.webp) | ![Female adult 09](../images/Female_Adult_09.webp) | ![Male adult 06](../images/Male_Adult_06.webp)

[Upstream preview credits](../images/README.md). These images identify the inputs. We verified the converted outputs through inspection and did not capture new editor frames.

### Reproduce the comparison

To reproduce the comparison, download both mid archives separately. Verify each against the [asset manifest](asset-manifest.json) before running the following from the Il Teatrino root.

```sh
python3 -m tools.verification.compare_rocketbox downloads/mid.zip latest/rocketbox-threejs-mid.zip
```

For a four-tier pack, keep all five pinned v0.1.5 archives together. The importer checks this version. Use the decoder build in [Rocketbox](../ROCKETBOX.md). On macOS, build the shared library with clang++ -dynamiclib and set JACKDAW_WORKSPACE to the parent of demo-project. The default pack and these tests used PNG fallback. KTX2 recompression was not exercised. Append `--actors Business_Male_01 Medical_Female_02` to the pack command to add actors beyond the four defaults.

```sh
python3 -m tools.optimize.rocketbox_pack downloads --decoder downloads/decoder.so
python3 -m unittest tools.verification.test_rocketbox tools.verification.test_rocketbox_motion tools.verification.test_rocketbox_pack
```

The two pilot imports require the static and motion steps in the Rocketbox guide first. All five tests passed. Four default avatars across low, mid, high and full yielded 16 variants and 29 clips for each of four families. Both props were regenerated with tools.generators.props.build. All ten demo fixtures resolve their model, prop and family clip paths. This checks input availability. Live playback still needs the editor.

## Sketchfab and Matrix

Ragatta revision f666b628d51b9b792b28e7348810a399f2c8e4fe provided the downloader and numerical fixtures. The six CC Attribution models in the asset manifest resolved all 16 Sketchfab references in the generated library. All referenced local buffers and images were found. Author, source, license, archive and scene hashes are recorded. Downloaded models and credentials stay outside Git.

Use the [original setup instructions](../VERIFICATION.md) with RAGATTA_ROOT set to that checkout. Set RAGATTA_MATRIX_DIR to its spikes/s011-matrix-stress/out folder. Both ignored numerical tests passed across 12 cuts. They exercise scene state, not rendered geometry.

```sh
cargo test --locked --lib evaluates_all_original_matrix_cuts -- --ignored
cargo test --locked --test matrix_lifecycle intermediate_frame_parity -- --ignored
python3 -m tools.canonicalize.retarget_to_canonical_v1
```

The business character by manoeldarochadeoliveira produced full and body-only GLBs with all 17 controls. The separate outfit was identified as a garment. Keep the downloaded attribution with any derivatives. The live SDK session, CMU pilot and visual comparison remain outstanding.
