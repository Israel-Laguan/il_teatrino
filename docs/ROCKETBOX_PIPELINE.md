# Rocketbox cinematic pipeline • 0.5.0

> Development record: the demo project, assets, isolated environment and evidence paths below are not included in this repository. See the [README](../README.md#install-and-load-in-jackdaw) for current installation instructions.

Open the demo project and choose **scenes/rocketbox/lab/portrait.bsn**. Apply the cut named **portrait**. Select Actor0 in the hierarchy or use Next actor in Il Teatrino. Try Smile, Blink, Travel, Wave, Arm layer and Close-up. The panel reports the current clip, resolved level, pixel height, frame time and graph count. Use the Inspector or the typed MCP operators for numeric edits.

## Rebuild and run

From the extension directory use the isolated environment. Keep the existing SDK and the local publisher key in place. The signed bundle requires a matching Linux Jackdaw 0.20.2 ABI. Install only once per version and restart the editor.

```bash
source ../matrix-lab/env.sh
cargo test --locked --lib --offline -j1
jd build
jd extension pack --key "$JACKDAW_CONFIG_DIR/publisher-key.pk8"
jd extension verify il-teatrino-0.5.0-x86_64-unknown-linux-gnu.jdext
jd extension install il-teatrino-0.5.0-x86_64-unknown-linux-gnu.jdext
JACKDAW_OPEN_PROJECT="$JACKDAW_ROOT/demo-project" jackdaw
```

The local bundle is already installed. For rollback retain the earlier bundles. The original 0.4.0 install predates the Rocketbox source. The 0.4.1 baseline includes the performance sampler. The original adult bind samplers incorrectly addressed accessors 0 and 1. The repaired demo models point at the appended time and rotation accessors. The pre-repair copies are under demo-project/renders/rocketbox/originals.

## Offline conversion

Use stable Rust with Cargo, Python 3, NumPy, Pillow with WebP, meshoptimizer v0.25, and Khronos KTX-Software 4.4.2. Put the [v0.1.5 release archives](https://github.com/ch-bas/rocketbox-threejs/releases/tag/v0.1.5) in a staging directory as mid.zip, low.zip, full.zip, high.zip and animations.zip. Keep Microsoft licensing and credits with the results. No runtime downloads are needed.

```bash
g++ -O2 -shared -fPIC /tmp/rbmeshopt/src/{vertexcodec,indexcodec,vertexfilter}.cpp -o /tmp/rbmotion.so
python3 -m tools.optimize.rocketbox_pack /tmp/it-rb --decoder /tmp/rbmotion.so --toktx /tmp/it-rb/KTX-Software-4.4.2-Linux-x86_64/bin/toktx
python3 -m tools.experiments.rocketbox_lab after --generate-only
python3 -m unittest discover -s tools/verification -t . -p 'test_rocketbox*.py'
```

The default set contains Adult 01 and Child 01 in both families. Use --actors for extra IDs or --all for catalog conversion. The latter remains experimental. Supply --out with a fresh directory for alternate recipes. Omitting --toktx exports PNGs. Conversion verifies avatar SHA256 against the mid archive index. Cache keys include scripts, decoder, encoder, motion archive and upstream metadata. The output catalog records file hashes, measured anatomy, per-tier topology and clip metadata. Keep source downloads outside project assets.

### Design decisions

* Bevy 0.20.1's loader does not implement the upstream meshopt, quantized mesh, WebP and Basis glTF extension syntax. Reuse the offline decoder, correct quantized inverse binds, keep sparse morph deltas, share external KTX2 by digest and generate mip chains with explicit linear or sRGB transfer. The installed SDK supports Zstandard KTX2. This format decompresses at load time. It does not provide GPU block compression. The PNG fallback is portable. No custom runtime decoder or network service is required.
* Upstream [conversion](https://github.com/ch-bas/rocketbox-threejs/blob/main/pipeline/build.mjs) simplifies only Low. High provides 2048 textures, Full provides 175 shapes and 1024 textures. Cinematic uses Full geometry with High materials. Preserve upstream normal maps, roughness, alpha blend and double-sided hair. The authored tint applies to the complete actor through cached material variants.
* The converter checks joint order and primitive/material layout across levels. The four reference bodies share their own per-actor skeleton across render levels. Use the actor's matching mid GLB as the stable source. Do not change avatar or family fields independently of the source. The original mid scene stays resident. Body tiers are requested asynchronously, and rendered mesh and material handles switch together once loaded. Auto uses projected height with 100/300/700 px boundaries and 15% hysteresis. The capture camera resolves thresholds without history. Manual selection and full-only expressions can override auto.
* The [upstream fitting method](https://github.com/ch-bas/rocketbox-threejs/blob/main/src/lib/clips.ts) inspired measurement of native ankle distance and hip height above the toe before hierarchy conversion. Known leg lengths in metres are 0.8344, 0.8023, 0.7001 and 0.6338 within 0.5%. Other proportions fail explicitly, as do missing joints, a broken pelvis-to-foot hierarchy and a hip height that disagrees with the leg length. The message lists every problem. [anatomy.py](../tools/canonicalize/anatomy.py) holds these checks for the importer, the motion fitter and the packer. Children reuse the adult rotations with native bone translations and scaled pelvis motion. Native fingers, clavicles and eyes remain accessible by raw joint name.
* Each family has 25 loadable motion files, with four additional in-place clips sharing samplers. Constant tracks use a single key. Rotations use normalized signed 16-bit values when reconstructed keyframe FK stays within 0.5 mm. Graph keys include ordered clip IDs and mask membership. Caches hold asset IDs while players own strong handles. Preview throttling during Play uses zero weights on skipped ticks, with full sampling on seeks and capture. Absolute cut time drives smoothstep fades, one-shot clamps, reverse and repeat. Manual Euler offsets follow contact solving. The 30 Hz transport stops at the cut end.
* One optional reflected IlTeatrinoCharacter component groups authored state. Existing scenes without that component retain the path-based track. The demo generator shows how to author the new component. Separate runtime bindings, graph cache, detail state and constraint restoration never enter the scene document. The converter writes [rig bindings](CANONICAL_SKELETON_V1.md#optional-rig-bindings) for facial aliases and in-place clips. [Upgrade older models](ROCKETBOX.md#upgrade-existing-glbs) before using them with the current plugin. Generic characters retain their own wardrobe, sockets and material behavior.

## MCP examples

Run from matrix-lab with the corresponding lab scene open. The scene filename stem is the cut name. Transport is transient. Use history for document edits.

```bash
python3 mcp.py call_operator '{"id":"il_teatrino.cut.apply","history":false,"params":{"name":"mid","frame":36}}'
python3 mcp.py call_operator '{"id":"il_teatrino.character.select","history":false,"params":{"entity":"Actor0"}}'
python3 mcp.py call_operator '{"id":"il_teatrino.lod.set","history":true,"params":{"entity":"Actor0","mode":"cinematic"}}'
python3 mcp.py call_operator '{"id":"il_teatrino.animation.set","history":true,"params":{"entity":"Actor0","clip":"walk","previous":"idle","fade":0.3,"transition":0.4,"in_place":true,"speed":1.0}}'
python3 mcp.py call_operator '{"id":"il_teatrino.animation.layer","history":true,"params":{"entity":"Actor0","clip":"wave","mask":"upper_arm.R,forearm.R,hand.R","weight":0.9}}'
python3 mcp.py call_operator '{"id":"il_teatrino.face.set","history":true,"params":{"entity":"Actor0","weights":"JawOpen=0.3;MouthSmileRight=0.7;PP=0.1","blink":true,"gaze_x":0.4}}'
python3 mcp.py call_operator '{"id":"il_teatrino.contact.set","history":true,"params":{"entity":"Actor0","targets":"foot.L@0.1:0.5=0.12,0.1,0.02;hand.R=-0.45,1.18,0.3"}}'
python3 mcp.py call_operator '{"id":"il_teatrino.performance.sample","history":false,"params":{"frames":120,"path":"/tmp/teatrino.json"}}'
```

Contact positions are actor-local joint pivots in metres. Windows are inclusive normalized cut intervals. Use pelvis for seat placement. A target out of reach stretches the limb towards it and reports the remaining distance in `contact_residuals`. Targets that cannot be applied, such as an unknown limb, an invalid window or a rig without the needed joints, are named in `contact_problems` and in the panel. A mask lists exact target names. The body layer is a weighted override. Additive corrections use pose.set_bone and `il_teatrino.hand.finger`. Facial names accept original target names or shortened AK and AA_VI aliases. Eye direction and blinking use morphs. Names that the rig or its current level of detail lacks have no visible effect and appear in `missing_channels` of `il_teatrino.face.inspect`.

## Evidence and reproduction

The lab driver opens real Jackdaw instances with temporary config, copied scene documents, shared demo models and isolated extension data. It uses MCP port 15740. Close other lab processes first. Use the matching installed bundle for each phase. The baseline source archive and raw results live in demo-project/renders/rocketbox. The benchmark uses a requested 1920×1080 editor window, including UI. The effective viewport is smaller. Offscreen evidence uses 960×540, perspective PBR, MSAA off, a 13000 lux directional light and ambient brightness 400. Each movie samples 31 positions at 15 output FPS for visual review, independent of live playback speed.

```bash
source ../matrix-lab/env.sh
python3 -m tools.experiments.rocketbox_lab after
python3 -m tools.experiments.rocketbox_draws after
python3 -m tools.experiments.rocketbox_report
python3 -m tools.verification.rocketbox_verify
python3 -m tools.experiments.rocketbox_evidence --movies
```

The original render_rocketbox.py uses a standalone renderer. Only rocketbox_evidence.py produces the live Jackdaw sheets, captures and MP4s here. Inspect the sample sidecars for actual capture levels. The separate provenance call records the editor state after readback, which may have switched back to viewport quality. The image is atomically renamed after writing. The driver retries blank captures and checks sample times.

## Validation boundaries

The raw archive audit found 76 male-sized adult rigs, 35 female-sized adult rigs and two examples of each child proportion. Fire_Female_01 through 03 and Police_Female_01 have the male-sized leg measure. Only four example avatars were packaged and rendered. The 53- and 64-joint variants still need dedicated binding and motion coverage checks. Keep the canonical mannequin garment restriction.

Offline checks on the two reference adults covered 20,062 original animation samples. Maximum absolute matrix element differences were 0.000001995 male and 0.000001450 female before track compression. The largest keyframe FK translation difference recorded by the four-family quantizer was 0.107 mm. The quantizer does not certify interpolated poses, twists, or skinned surface distances. The live contact frame measured 0.015 mm right hand and 0.039 mm left ankle pivot error. That sample does not establish ground contact through a stride. Automatic contact detection, furniture collision and foot sliding metrics remain open. Use explicit contact windows.

The original and optimized mid stills at t=0.45 differed by 0.212 mean absolute RGB levels on a 0–255 scale, maximum 144. This is a whole-frame comparison including background. Inspect the close-ups, especially transparent edges. The pilot's automatic mannequin face attachments were removed from native heads in both paths. The original scene uses the repaired legacy assets with the new runtime. The performance baseline used the older runtime.

### Benchmark protocol

Intel Core Ultra 5 226V, Intel Graphics LNL integrated GPU, Mesa 26.1.4, Vulkan, 15.28 GiB host RAM. Each population alternates adult models, sharing idle motion with deterministic offsets. Each run starts a fresh editor on an empty scene. Cold load includes MCP open through first bound, visible sample. OS caches were not flushed. Warm load and unload are tab switches, ten warm opens and eleven switches to empty per run. They do not imply complete project teardown. Scrub timing includes MCP seek and two frame boundaries. Frame samples follow 30 warmup ticks. The sampler advances normalized time by one authored frame per editor update for 600 updates, with 3 processes per population. This tests continuous seeks, bypassing Play-only throttling.

Timing columns are milliseconds. FPS is 1000 divided by mean frame interval. Animation is median wall time bracketing Bevy animation systems including possible concurrent work. Graph and triangle counts are medians. Triangles count visible skinned primitives before rasterization. Draws count whole-editor Vulkan draw commands per presented frame using the separate Mesa overlay run, median of the last 150 recorded frames. Indirect submissions may contain multiple draws. RSS and Xe resident GTT are process-level snapshots in MiB after sampling. GTT shares system memory, so do not sum these values or treat them as dedicated VRAM. CPU and GPU allocation peaks and isolated per-actor bytes are not established.

Two adult mid bodies including mipmapped textures grew from 19,022,788 to 19,572,175 bytes. Their motion libraries fell from 25,213,848 to 12,891,036 bytes. The combined comparable set fell 26.6%. The complete four-body four-tier demo consumes substantially more disk than the original two mid-tier bodies. The cost of temporary and retained mid assets is most relevant for close-ups. Future work should measure a dedicated rig-only source, compressed GPU textures, and cache release before adding skinning or instancing code.
| phase | n | load | warm | unload | scrub | fps | p50 | p95 | p99 | animation | graphs | triangles | draws | rss | gtt |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| before | 1 | 183.366 | 133.886 | 84.445 | 66.693 | 59.992 | 16.912 | 21.203 | 28.423 | 0.34 | 1.0 | 8732.0 | 67.0 | 859.906 | 866.094 |
| after | 1 | 131.042 | 105.704 | 154.191 | 65.778 | 60.003 | 17.017 | 21.282 | 27.261 | 0.372 | 1.0 | 8732.0 | 65.0 | 1201.949 | 996.273 |
| before | 10 | 200.546 | 163.818 | 81.925 | 67.218 | 60.005 | 16.95 | 21.48 | 26.191 | 0.445 | 10.0 | 80860.0 | 68.0 | 963.047 | 866.094 |
| after | 10 | 171.446 | 150.233 | 83.572 | 66.417 | 59.986 | 17.021 | 21.733 | 26.013 | 0.484 | 2.0 | 80860.0 | 66.0 | 828.297 | 738.105 |
| before | 25 | 212.036 | 176.922 | 81.037 | 66.642 | 60.024 | 16.722 | 22.096 | 25.447 | 0.55 | 25.0 | 202796.0 | 68.0 | 955.434 | 738.094 |
| after | 25 | 168.461 | 152.313 | 77.504 | 71.308 | 59.93 | 13.793 | 35.766 | 43.286 | 0.681 | 2.0 | 189734.0 | 66.0 | 1028.82 | 996.207 |
| before | 50 | 245.468 | 176.659 | 64.918 | 67.12 | 60.004 | 16.689 | 20.014 | 21.832 | 0.699 | 50.0 | 404300.0 | 68.0 | 943.5 | 740.094 |
| after | 50 | 174.76 | 132.996 | 64.881 | 71.614 | 54.753 | 14.534 | 33.466 | 38.5 | 0.944 | 2.0 | 315000.0 | 66.0 | 1053.613 | 874.094 |
| before | 100 | 274.756 | 196.931 | 72.203 | 66.63 | 57.076 | 16.813 | 22.379 | 25.679 | 1.095 | 100.0 | 808600.0 | 68.0 | 984.582 | 744.094 |
| after | 100 | 209.679 | 163.597 | 72.466 | 66.395 | 59.997 | 16.724 | 20.838 | 23.531 | 0.955 | 2.0 | 482050.0 | 66.0 | 903.438 | 738.121 |

### Live verification and remaining work

The installed 0.5.0 bundle passed 31 preview binding checks including both CMU clips. The integration script verified a named character selection, JawOpen edit, undo, redo and saved BSN contents on a disposable copy. Returning to the same sample after five out-of-order seeks produced zero maximum matrix difference. Save/reopen parity for every operator remains unverified.

Over 20 switches from ten actors to the empty scene, the first and last empty samples each had zero players and graphs, 19 meshes, 46 images, 30 materials and 740 MiB GTT. RSS rose from 901 to 1059 MiB. This is insufficient evidence of leak-free operation. Profile editor tab retention and allocator behavior over longer runs.

At 100 actors the median load time fell from 275 to 210 ms and the editor averaged 60 FPS. At 25 and 50 actors p95 worsened to 35.8 and 33.5 ms. These mixed-tier runs need follow-up profiling of prefetch requests, retained tier resources and render scheduling. Avoid relying on a uniform speedup. A dedicated performance pass should also separate repeated same-character and stationary scenes from continuous seeks, validate animated bounds on extreme expressions and measure GPU skinning independently.

The full catalog, automatic gait/contact extraction, prop-aware seating, additional simultaneous animation layers, continuous root travel across repeat seams, full per-character memory attribution, offline motion-blur history and production-grade crowd residency budgets remain future work. Keep existing scene IDs and use the generated lab examples as starting points for the new controls.
