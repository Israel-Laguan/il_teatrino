"""CMU FBX pilot for the two Rocketbox adult controls. Run after import_rocketbox_motion."""
import argparse
import json
import subprocess
from pathlib import Path

import numpy as np
from tools.canonicalize.import_rocketbox_motion import (
    OUT, CANON_JOINTS, accessor, channel, evaluate, load_asset, pack, preview_scenes,
    quaternion, write_glb,
)
from tools.canonicalize.retarget_to_canonical_v1 import ALIGN_TARGETS, read_accessor, rot_arc

BONES = dict(pelvis='hip', spine='abdomen', chest='chest', neck='neck', head='head')
for side in 'LR':
    for role, suffix in zip(('upper_arm', 'forearm', 'hand', 'thigh', 'shin', 'foot'),
                            ('Shldr', 'ForeArm', 'Hand', 'Thigh', 'Shin', 'Foot')):
        BONES[f'{role}.{side}'] = side.lower() + suffix


def sample(tool, path):
    lines = subprocess.check_output([tool, path], text=True).splitlines()
    seconds, intervals = lines[0].split()
    count = int(intervals)
    rows = [line.split() for line in lines[1:]]
    names = [r[0] for r in rows[:len(rows)//(count+2)]]
    matrices = np.array([r[1:] for r in rows], float).reshape(count+2, len(names), 4, 3)
    data = {key: matrices[:, names.index(name)] for key, name in BONES.items()}
    # Rest, calibration sample, then actual performance. Reject unexpected starts.
    for hand in ('hand.L', 'hand.R'):
        if np.linalg.norm(data[hand][0, 3]-data[hand][1, 3]) > 2:
            raise ValueError('Expected CMU calibration frame')
    times = np.arange(count) * float(seconds) / count
    rotations = {}
    for key, values in data.items():
        rest = values[0, :3]
        world = values[2:, :3].transpose(0, 2, 1)
        rotations[key] = world @ rest
        if key in ALIGN_TARGETS:
            tip, axis = ALIGN_TARGETS[key]
            direction = data[tip][0, 3] - values[0, 3]
            rotations[key] = rotations[key] @ rot_arc(axis, direction)
        np.testing.assert_allclose(np.linalg.det(rotations[key]), 1, atol=1e-4)
    hip = data['pelvis'][2:, 3].copy()
    hip -= hip[0].copy()
    return times, rotations, hip / data['pelvis'][0, 3, 1], data


def sole_heights(avatar, blob, world):
    # Both performances have at least one support foot. Use actual skinned soles.
    low = np.inf
    for node in avatar['nodes']:
        if 'skin' not in node:
            continue
        skin = avatar['skins'][node['skin']]
        names = [avatar['nodes'][i]['name'] for i in skin['joints']]
        ibm = read_accessor(avatar, blob, skin['inverseBindMatrices']).reshape(-1,4,4).transpose(0,2,1)
        y = (np.stack([world[k] for k in names], axis=1) @ ibm)[:, :, 1, :]
        for prim in avatar['meshes'][node['mesh']]['primitives']:
            v,j,w = [read_accessor(avatar, blob, prim['attributes'][k])
                     for k in ('POSITION','JOINTS_0','WEIGHTS_0')]
            mask = v[:, 1] < 0.22
            if not mask.any():
                continue
            pos = np.column_stack((v[mask], np.ones(mask.sum())))
            heights = np.einsum('fnki,nk,ni->fn', y[:, j[mask]], w[mask], pos)
            low = np.minimum(low, heights.min(axis=1))
    if not np.isfinite(low).all():
        raise ValueError('No support vertices')
    return low


def bake(rig, samples):
    avatar, blob, _ = load_asset(OUT / f'{rig.title()}_Adult_01.mid.canonical.glb')
    if not avatar.get('animations'):
        raise ValueError('Run import_rocketbox_motion first to attach the Bevy animation player')
    template, _, _ = load_asset(OUT / f'{rig}.glb')
    doc = {k:template[k] for k in ('nodes','scenes','scene')}
    doc.update(asset=dict(version='2.0', generator='il_teatrino CMU pilot'), accessors=[], animations=[])
    ids = {n['name']:i for i,n in enumerate(doc['nodes'])}
    rest = np.array(doc['nodes'][ids['pelvis']]['translation'])
    arrays, index = [], {}
    for name, (times, rotations, displacement, source) in samples.items():
        anim = dict(name=name, channels=[], samplers=[])
        doc['animations'].append(anim)
        t = accessor(doc, arrays, times[:, None])
        for key, parent, _ in CANON_JOINTS:
            local = rotations[key]
            if parent:
                local = rotations[parent].transpose(0,2,1) @ local
            channel(doc, arrays, anim, t, ids[key], 'rotation', quaternion(local))
        channel(doc, arrays, anim, t, ids['pelvis'], 'translation', rest + rest[1]*displacement)
        _, world = evaluate(doc, arrays, anim)
        arrays[-1][:, 1] -= sole_heights(avatar, blob, world)
        _, world = evaluate(doc, arrays, anim)
        floor = abs(sole_heights(avatar, blob, world)).max()
        assert floor < 1e-5
        worst = 0.
        for bone, (tip, _) in ALIGN_TARGETS.items():
            actual = world[tip][:,:3,3] - world[bone][:,:3,3]
            expected = source[tip][2:,3] - source[bone][2:,3]
            def unit(x):
                return x / np.linalg.norm(x, axis=1, keepdims=True)
            cosine = np.sum(unit(actual)*unit(expected), axis=1)
            worst = max(worst, np.degrees(np.arccos(cosine.clip(-1,1))).max())
        assert worst < 0.1
        print(rig, name, 'worst limb angle', worst, 'floor error', floor)
        index[name] = dict(clip=f'models/rocketbox/cmu-{rig}.glb#Animation{len(doc["animations"])-1}',
                           duration=float(times[-1]))
    write_glb(OUT / f'cmu-{rig}.glb', doc, pack(doc, arrays, []))
    return index


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('sampler', type=Path)
    args = parser.parse_args()
    samples = {name:sample(args.sampler.resolve(), args.folder / f'{name[:5]}.fbx')
               for name in ['02_01_walk','10_01_soccer_kick']}
    index = {rig:bake(rig, samples) for rig in ['female','male']}
    (OUT/'cmu.json').write_text(json.dumps(index, indent=2))
    preview_scenes(index)
    # Follow the walk and leave space for the delayed kick approach.
    for name in samples:
        scene = OUT.parents[1] / f'scenes/rocketbox/{name}.bsn'
        text = scene.read_text()
        if name.endswith('walk'):
            text = text.replace('end_eye: glam::Vec3 { x: 0.0, y: 1.2, z: 4.1 }',
                                'end_eye: glam::Vec3 { x: 0.0, y: 1.2, z: 7.55 }')
            text = text.replace('end_target: glam::Vec3 { x: 0.0, y: 0.95, z: 0.0 }',
                                'end_target: glam::Vec3 { x: 0.0, y: 0.95, z: 3.45 }')
        else:
            text = text.replace('x: 0.0, y: 1.2, z: 4.1', 'x: -0.3, y: 1.2, z: 5.9')
        scene.write_text(text)
