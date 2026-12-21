"""Bake Rocketbox tracks into shared glTF clips for il_teatrino's 17-control rigs."""
import argparse
import ctypes
import json
from pathlib import Path

import numpy as np
from tools.canonicalize.import_rocketbox import (CANON_JOINTS, expand, load_asset, node_mat,
                              pack, world_matrices, write_glb)
from tools.canonicalize.rocketbox_profile import IN_PLACE_CLIPS
from tools.paths import DEMO_PROJECT

OUT = DEMO_PROJECT / 'assets/models/rocketbox'


def rotation(q):
    x, y, z, w = (q / np.linalg.norm(q, axis=-1, keepdims=True)).T
    return np.array([[1-2*(y*y+z*z), 2*(x*y-z*w), 2*(x*z+y*w)],
                     [2*(x*y+z*w), 1-2*(x*x+z*z), 2*(y*z-x*w)],
                     [2*(x*z-y*w), 2*(y*z+x*w), 1-2*(x*x+y*y)]]).transpose(2, 0, 1)


def quaternion(r):
    # Recover the largest quaternion component first, including near half turns.
    t = np.trace(r, axis1=1, axis2=2)
    m = np.empty((len(r), 4, 4))
    m[:, :3, :3] = r + r.transpose(0, 2, 1) + (1-t[:, None, None])*np.eye(3)
    m[:, 3, 3] = 1+t
    m[:, 3, :3] = m[:, :3, 3] = r[:, [2, 0, 1], [1, 2, 0]] - r[:, [1, 2, 0], [2, 0, 1]]
    q = m[np.arange(len(r)), np.diagonal(m, axis1=1, axis2=2).argmax(axis=1)]
    q /= np.linalg.norm(q, axis=1, keepdims=True)
    flips = np.sum(q[1:]*q[:-1], axis=1) < 0
    q[1:] *= np.cumprod(np.where(flips, -1, 1))[:, None]
    return q.astype('f4')


def evaluate(doc, arrays, anim):
    inputs = {s['input'] for s in anim['samplers']}
    if len(inputs) != 1:
        raise ValueError('Expected synchronous Rocketbox tracks')
    times = arrays[inputs.pop()].ravel()
    local = np.repeat(np.array([node_mat(n) for n in doc['nodes']])[:, None], len(times), axis=1)
    for ch in anim['channels']:
        target = ch['target']
        values = arrays[anim['samplers'][ch['sampler']]['output']].astype(float)
        if target['path'] == 'rotation':
            local[target['node'], :, :3, :3] = rotation(values)
        elif target['path'] == 'translation':
            local[target['node'], :, :3, 3] = values
        else:
            raise ValueError(target)
    world = {}

    def visit(i, parent):
        node = doc['nodes'][i]
        matrix = parent @ local[i]
        world[node['name']] = matrix
        for child in node.get('children', []):
            visit(child, matrix)

    for root in doc['scenes'][0]['nodes']:
        visit(root, np.eye(4))
    return times, world


def accessor(doc, arrays, data):
    data = np.ascontiguousarray(data, dtype='<f4')
    width = data.shape[1]
    acc = dict(componentType=5126, count=len(data), type={1:'SCALAR', 3:'VEC3', 4:'VEC4'}[width])
    if width == 1:
        acc.update(min=[float(data.min())], max=[float(data.max())])
    doc['accessors'].append(acc)
    arrays.append(data)
    return len(doc['accessors'])-1


def channel(doc, arrays, anim, time, i, prop, data):
    anim['channels'].append(dict(sampler=len(anim['samplers']), target=dict(node=i, path=prop)))
    anim['samplers'].append(dict(input=time, output=accessor(doc, arrays, data), interpolation='LINEAR'))


def bind_player(path, avatar, blob):
    # Bevy creates AnimationPlayer and AnimatedBy descendants only for animated roots.
    if avatar.get('animations'):
        if [a['name'] for a in avatar['animations']] != ['bind']:
            raise ValueError('Unexpected avatar animation')
        return
    anim = dict(name='bind', channels=[], samplers=[])
    avatar['animations'] = [anim]
    arrays = []
    t = accessor(avatar, arrays, np.array([[0], [1]]))
    channel(avatar, arrays, anim, t, avatar['scenes'][0]['nodes'][0], 'rotation',
            np.array([[0, 0, 0, 1]]*2))
    for acc, data in zip(avatar['accessors'][-2:], arrays):
        acc['bufferView'] = len(avatar['bufferViews'])
        avatar['bufferViews'].append(dict(buffer=0, byteOffset=len(blob), byteLength=data.nbytes))
        blob += data.tobytes()
    avatar['buffers'][0]['byteLength'] = len(blob)
    write_glb(path, avatar, blob)


def bake(folder, decoder, rig, *, output=OUT, fit=None):
    source, data, _ = load_asset(folder / f'rocketbox-anims-{rig}.glb')
    values, _ = expand(source, data, decoder)
    if fit is not None:
        # Keep target segment lengths in the native hierarchy, before adding controls.
        native = {n['name']: n for n in fit['nodes']}
        def hips(doc):
            w = world_matrices(doc)
            y = {n['name']: w[i][1, 3] for i, n in enumerate(doc['nodes'])}
            return y['Bip01 Pelvis'] - y['Bip01 L Toe0']
        ratio = hips(fit) / hips(source)
        for n in source['nodes']:
            if n['name'] in native:
                n['translation'] = node_mat(native[n['name']])[:3, 3].tolist()
        changed = set()
        for a in source['animations']:
            for c in a['channels']:
                if c['target']['path'] == 'translation':
                    assert source['nodes'][c['target']['node']]['name'] == 'Bip01 Pelvis'
                    i = a['samplers'][c['sampler']]['output']
                    if i not in changed:
                        values[i] *= ratio
                        changed.add(i)
    path = output / f'{rig.title()}_Adult_01.mid.canonical.glb'
    avatar, blob, _ = load_asset(path)
    nodes = [{k:v for k,v in n.items() if k in ('name','translation','rotation','children','matrix')}
             for n in avatar['nodes']]
    for n in nodes:
        if 'matrix' in n:
            m = node_mat(n)
            del n['matrix']
            n.update(translation=m[:3, 3].tolist(), rotation=quaternion(m[None,:3,:3])[0].tolist())
    doc = dict(asset=dict(version='2.0', copyright='Copyright (c) 2020 Microsoft, MIT'),
               nodes=nodes, scenes=[dict(nodes=avatar['scenes'][0]['nodes'])], scene=0,
               accessors=[], animations=[])
    rest = world_matrices(doc)
    controls = {name for name, _, _ in CANON_JOINTS}
    parents = {child:i for i,n in enumerate(nodes) for child in n.get('children', [])}
    drivers = {}
    for i,n in enumerate(nodes):
        if n['name'] in controls:
            raw = next(j for j in n['children'] if 'Clavicle' not in nodes[j]['name']
                       and nodes[j]['name'].startswith('Bip01 '))
            drivers[i] = raw
    arrays, metadata = [], {}
    animated = {source['nodes'][c['target']['node']]['name']
                for a in source['animations'] for c in a['channels']}
    worst = 0.
    for src in source['animations']:
        times, world = evaluate(source, values, src)
        goal = {i:world[n['name']] for i,n in enumerate(nodes) if n['name'] in world}
        for i, raw in drivers.items():
            goal[i] = goal[raw] @ np.linalg.inv(node_mat(nodes[raw]))
        name = src['name']
        anim = dict(name=name, channels=[], samplers=[], extras=src.get('extras', {}))
        metadata[name] = dict(clip=f'models/rocketbox/{rig}.glb#Animation{len(doc["animations"])}',
                              duration=float(times[-1]))
        doc['animations'].append(anim)
        t = accessor(doc, arrays, times[:, None])
        for i, matrix in goal.items():
            if i not in drivers and (nodes[i]['name'] not in animated or i in drivers.values()):
                continue
            parent = goal[parents[i]]
            inv = parent[:, :3, :3].transpose(0, 2, 1)
            local = inv @ matrix[:, :3, :3]
            offset = (inv @ (matrix[:, :3, 3:] - parent[:, :3, 3:]))[:, :, 0]
            channel(doc, arrays, anim, t, i, 'rotation', quaternion(local))
            if i in drivers or 'Clavicle' in nodes[i]['name']:
                channel(doc, arrays, anim, t, i, 'translation', offset)
        _, check = evaluate(doc, arrays, anim)
        for joint in animated:
            error = np.max(abs(world[joint] - check[joint]))
            worst = max(worst, error)
            if not error < 0.0001:
                raise ValueError((name, joint, error))
    # Reuse the original samplers for all but the pelvis translation.
    from copy import deepcopy
    for key in IN_PLACE_CLIPS:
        anim = deepcopy(next(a for a in doc['animations'] if a['name'] == key))
        anim['name'] = key + '_in_place'
        ch = next(c for c in anim['channels'] if c['target']['path'] == 'translation'
                  and nodes[c['target']['node']]['name'] == 'pelvis')
        sampler = anim['samplers'][ch['sampler']]
        xyz = arrays[sampler['output']].copy()
        xyz[:, [0, 2]] -= np.linspace(0., 1., len(xyz))[:, None] * (xyz[-1]-xyz[0])[[0, 2]]
        sampler['output'] = accessor(doc, arrays, xyz)
        metadata[anim['name']] = dict(clip=f'models/rocketbox/{rig}.glb#Animation{len(doc["animations"])}',
                                      duration=metadata[key]['duration'])
        doc['animations'].append(anim)
    write_glb(output / f'{rig}.glb' , doc, pack(doc, arrays, []))
    bind_player(path, avatar, blob)
    print(rig, len(metadata), 'clips, maximum matrix error', worst)
    return metadata


def preview_scenes(index):
    scenes = OUT.parents[1] / 'scenes/rocketbox'
    scenes.mkdir(parents=True, exist_ok=True)
    for name in index['female']:
        duration = max(index[rig][name]['duration'] for rig in index)
        parts = []
        for rig, x in [('female', -0.72), ('male', 0.72)]:
            title = rig.title()
            info = index[rig][name]
            pos = f'glam::Vec3 {{ x: {x}, y: 0.0, z: 0.0 }}'
            # The cut samples modulo duration. Stop just before wrap on the final frame.
            end = max(0., info['duration'] - 1e-5)
            parts.append(f'''#Rocketbox{title}
jackdaw_scene_types::types::GltfSource {{ path: "models/rocketbox/{title}_Adult_01.mid.canonical.glb", scene_index: 0 }}
bevy_transform::components::transform::Transform {{ translation: {pos} }}
bevy_camera::visibility::Visibility::Inherited
il_teatrino::IlTeatrinoPose {{ preset: "clip", bone_overrides: "" }}
il_teatrino::stage::IlTeatrinoTrack {{
 cut: "{name}", start: {pos}, end: {pos},
 clip: "{info['clip']}", start_sec: 0.0, end_sec: {end:.7f},
}}''')
        parts.append('''#Key
bevy_light::directional_light::DirectionalLight { illuminance: 13000.0 }
bevy_transform::components::transform::Transform {
 rotation: glam::Quat { x: -0.35, y: 0.35, z: 0.14, w: 0.85 },
}''')
        parts.append(f'''#"RB-{name}"
il_teatrino::IlTeatrinoCut {{
 name: "{name}", duration_frames: {round(duration*30)+1}, notes: "Rocketbox paired preview",
 start_eye: glam::Vec3 {{ x: 0.0, y: 1.2, z: 4.1 }},
 end_eye: glam::Vec3 {{ x: 0.0, y: 1.2, z: 4.1 }},
 start_target: glam::Vec3 {{ x: 0.0, y: 0.95, z: 0.0 }},
 end_target: glam::Vec3 {{ x: 0.0, y: 0.95, z: 0.0 }},
 start_fov: 36.0, end_fov: 36.0,
}}''')
        header = '''// jackdaw 0.20.2 | bevy 0.20
#SceneRoot
bevy_transform::components::transform::Transform
bevy_camera::visibility::Visibility::Visible
bevy_ecs::hierarchy::Children [
'''
        (scenes / f'{name}.bsn').write_text(header + '\n--\n'.join(parts) + '\n]\n')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    parser.add_argument('decoder')
    args = parser.parse_args()
    lib = ctypes.CDLL(args.decoder)
    index = {rig:bake(args.folder, lib, rig) for rig in ('female', 'male')}
    (OUT / 'clips.json').write_text(json.dumps(index, indent=2))
    preview_scenes(index)
