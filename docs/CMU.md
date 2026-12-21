# CMU FBX pilot for il_teatrino

> Development record: the demo project, CMU data and Rocketbox assets described below are not included in this repository. See the [README](../README.md#install-and-load-in-jackdaw) for installation instructions.

Open scenes/rocketbox/02_01_walk.bsn or scenes/rocketbox/10_01_soccer_kick.bsn in demo-project. Use il_teatrino.cut.apply with the filename stem as name and t from 0 to 1. Both scenes use the existing Rocketbox Adult 01 mid avatars with the bind animation. The soccer capture contains only the performer. The approach starts roughly four seconds in.

The data used in this project was obtained from mocap.cs.cmu.edu. The database was created with funding from NSF EIA-0196217.

Source: https://huggingface.co/datasets/gbionics/cmu-fbx/tree/d18e9d3d14c08318eaa6c0602a6ead7fac40e58c
FBX conversion by RancidMilk via cgspeed. See cmu-pilot/README.md for the dataset terms including the restriction on reselling motion data directly. The Rocketbox character license is separate.

## Rebuild

With the existing il_teatrino Rocketbox pilot and both shared motion libraries present, run from il-teatrino with NumPy, Pillow and a C compiler.

```bash
git clone --depth 1 --branch v0.17.1 https://github.com/ufbx/ufbx /tmp/cmu-ufbx
cc -O2 -I/tmp/cmu-ufbx tools/canonicalize/sample_cmu.c /tmp/cmu-ufbx/ufbx.c -lm -o /tmp/sample_cmu
python3 -m tools.canonicalize.import_cmu ../cmu-pilot /tmp/sample_cmu
```

The sampler evaluates the first stack near 30 Hz. The adapter removes the calibration sample, transfers rest-relative world rotations to canonical local controls, scales root travel by hip height and grounds the lowest skinned foot vertices. This last step assumes a planted foot. Disable or replace it for jumps. The limb checks measure joint directions at sampled frames. They do not verify axial twist, foot sliding, contact with a ball or interpolated frames. Fingers and facial expressions remain available for independent edits.
