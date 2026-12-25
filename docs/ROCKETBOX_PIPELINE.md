# Rocketbox packaging

Build detail levels, shared clips and optimized textures from the Rocketbox release archives. Start with the [static avatar conversion](ROCKETBOX.md#convert-static-avatars) if you only need one model. The archives, demo project and lab scenes are not in this repository.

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

Run from `matrix-lab` in the [external workspace](../tools/README.md#external-workspace) with the corresponding lab scene open. The scene filename stem is the cut name. Transport is transient. Use history for document edits.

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

Contact positions are actor-local joint pivots in metres. Windows are inclusive normalized cut intervals. Use pelvis for seat placement. A target out of reach stretches the limb towards it and reports the remaining distance in `contact_residuals`. Targets that cannot be applied, such as an unknown limb, an invalid window or a rig without the needed joints, are named in `contact_problems` and in the panel. `elbow.L` and `elbow.R` take a point that the elbow bends towards. A mask lists exact target names. The body layer is a weighted override. Additive corrections use pose.set_bone, `il_teatrino.hand.finger` and `il_teatrino.hand.wrist`. Facial names accept original target names or shortened AK and AA_VI aliases. Eye direction and blinking use morphs. Names that the rig or its current level of detail lacks have no visible effect and appear in `missing_channels` of `il_teatrino.face.inspect`.

## Limits

- Only Adult 01 and Child 01 of both families were packaged and rendered. The other avatars, including the 53- and 64-joint variants, bind and were [measured without the editor](VERIFICATION.md#rocketbox-catalog).
- Fire_Female_01 to 03 and Police_Female_01 have the male-sized leg measure, so they use the male clips.
- Female_Adult_16 has 53 joints and no eye joints. Its feet slide up to 4 cm in a walk.
- The packer compares joint positions at keyframes, where the largest difference was 0.107 mm. The catalog check also counts turns, by measuring 10 cm away from each joint. There, packaged clips differ by at most 0.30 mm at keyframes and 0.93 mm between them.
- Ground contact, furniture collision and foot sliding are measured offline, but not detected or corrected in the editor. Use explicit contact windows.
- Mannequin garments do not fit these bodies.

Open work is under [0.5.0 follow-up](../tracker/TASKS.md#050-follow-up).
