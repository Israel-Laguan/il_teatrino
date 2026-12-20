> Development record: the demo project, external assets and Ragatta workspace described below are not included in this repository. See the [README](../README.md#install-and-load-in-jackdaw) for installation instructions.

See [the 0.5.0 cinematic pipeline](ROCKETBOX_PIPELINE.md) for the four-tier assets, child rigs, animation controls and live evidence. The notes below describe the original pilot.

# Rocketbox adult pilot

The catalog IDs are `rocketbox_female` and `rocketbox_male`. Rebuild the extension before using them. Both entries use mid detail at all quality levels. The models have their own clothes. They cannot share mannequin garments because the original skinned joints and bind matrices differ.

## Reproduce from this extension directory

Use Python 3 with NumPy and Pillow with WebP support, a C++ compiler and a built Ragatta debug CLI. Download the [v0.1.5 mid archive](https://github.com/ch-bas/rocketbox-threejs/releases/download/v0.1.5/rocketbox-threejs-mid.zip) to /tmp/rbmid.zip. Keep the included Microsoft license and credits with converted files.

```bash
git clone --depth 1 --branch v0.25 https://github.com/zeux/meshoptimizer /tmp/rbmeshopt
g++ -O2 -shared -fPIC /tmp/rbmeshopt/src/{vertexcodec,indexcodec}.cpp -o /tmp/librbmesh.so
unzip /tmp/rbmid.zip '*_Adult_01.mid.glb' LICENSE-ROCKETBOX.md CREDITS.md -d /tmp/rbdata
out=../demo-project/assets/models/rocketbox
python3 scripts/import_rocketbox.py --decoder /tmp/librbmesh.so --out "$out" /tmp/rbdata/*.glb
cp /tmp/rbdata/*.md "$out/"
python3 scripts/test_rocketbox.py
python3 scripts/render_rocketbox.py
python3 scripts/render_rocketbox.py --editor
```

The converter accepts static Rocketbox avatars. It creates 17 named rotation controls using each body's measured segment lengths. Skin joints follow the controls. Fingers, face and toe nodes retain their original parents. The hierarchy changes, so raw Rocketbox animation tracks are not directly interchangeable. Skin weights and face targets remain in the file. No face or grip preset is supplied.

The tests compare eight limb vectors against the rotated control axes in both pose sets and check spine and neck isolation. They do not measure surface contact. Both image sheets use Ragatta CLI. The editor variant reads the angle strings in src/canonical.rs. Aim and writing require prop placement, hand curl and contact solving for close-ups. Seating still needs a chair and placement calibration.

## Motion and finger controls

Build with `jd build` and load the updated extension in Jackdaw. In demo-project open `scenes/rocketbox/wave.bsn`. Apply the cut named `wave` at a frame or a normalized time. Each of the 29 files uses its filename stem as the cut name. Both actors span the same cut, so clips of different durations run at different rates. Use the durations in `models/rocketbox/clips.json` for native timing on a single actor. The scenes contain motion only. Props and furniture are separate.

Example calls from matrix-lab with the scene open and the rebuilt extension active

```bash
python3 mcp.py call_operator '{"id":"il_teatrino.cut.apply","history":false,"params":{"name":"wave","t":0.5}}'
python3 mcp.py call_operator '{"id":"il_teatrino.rocketbox.finger","history":true,"params":{"entity":"RocketboxMale","side":"right","finger":"index","base":28.0,"middle":60.0,"tip":28.0,"spread":0.0}}'
```

Use left or right and thumb, index, middle, ring or little. Each call replaces that digit's local Euler offsets in degrees. Missing angles default to zero. Omitting all angles clears the edit for that digit. The extension adds curl around local Z and base spread around local Y after animation evaluation. For thumb opposition and fine three-axis control, use `il_teatrino.pose.set_bone` with raw names such as `Bip01 R Finger0`, `Bip01 R Finger01`, `Bip01 R Finger02`. Digit numbering starts at thumb 0 and ends at little 4. These are joint controls without automatic collision avoidance.

### Regenerate motion

Download [v0.1.5 animations](https://github.com/ch-bas/rocketbox-threejs/releases/download/v0.1.5/rocketbox-threejs-animations.zip) to /tmp/rbanim.zip. Run after generating both static avatars. Rerun after any avatar rebuild to restore the tiny bind clip that enables the Bevy animation player.

```bash
unzip /tmp/rbanim.zip -d /tmp/rbanim
g++ -O2 -shared -fPIC /tmp/rbmeshopt/src/{vertexcodec,indexcodec,vertexfilter}.cpp -o /tmp/rbmotion.so
python3 scripts/import_rocketbox_motion.py /tmp/rbanim /tmp/rbmotion.so
python3 -m unittest discover -s scripts -p 'test_rocketbox*.py'
```

One shared motion GLB per adult rig contains all 25 original clips and four in-place variants. The variants subtract linear horizontal travel and keep vertical bob and lateral sway. They share all original sampler data except the pelvis position. The importer checks animated world matrices against the original on every source keyframe. This covers the two adult pilots only. Different proportions need their own validation. The runtime consumes expanded glTF, so the two motion files total about 25 MB. The original compressed delivery size does not carry over.
