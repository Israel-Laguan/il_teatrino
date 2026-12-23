"""Prepare rocketbox-threejs avatar GLBs for il_teatrino's canonical pose operators."""
import argparse
import ctypes
from io import BytesIO
from pathlib import Path

import numpy as np
from PIL import Image

from tools.canonicalize.anatomy import measure
from tools.canonicalize.rocketbox_profile import rig_profile
from tools.canonicalize.retarget_to_canonical_v1 import (
    ALIGN_TARGETS, CANON_JOINTS, COMP_DTYPE, TYPE_COUNT, load_asset,
    node_mat, pad4, rot_arc, write_glb,
)


def expand(doc, blob, lib):
    """Materialize meshopt, interleaved, sparse and implicit-zero data."""
    views = []
    for v in doc['bufferViews']:
        ext = v.get('extensions', {}).get('EXT_meshopt_compression')
        src = ext or v
        if src['buffer'] != 0:
            raise ValueError('Expected embedded GLB data')
        start = src.get('byteOffset', 0)
        data = blob[start:start + src['byteLength']]
        if ext:

            decode = {'ATTRIBUTES': lib.meshopt_decodeVertexBuffer,
                      'TRIANGLES': lib.meshopt_decodeIndexBuffer}[ext['mode']]
            decode.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t,
                               ctypes.c_char_p, ctypes.c_size_t]
            size = ext['count'] * ext['byteStride']
            if size != v['byteLength']:
                raise ValueError('Invalid meshopt view size')
            buf = ctypes.create_string_buffer(size)
            if decode(buf, ext['count'], ext['byteStride'], data, len(data)):
                raise ValueError('meshopt decode failed')
            filter_name = ext.get('filter', 'NONE')
            if filter_name != 'NONE':
                fn, stride = {'EXPONENTIAL': ('Exp', 12), 'QUATERNION': ('Quat', 8)}[filter_name]
                if ext['mode'] != 'ATTRIBUTES' or ext['byteStride'] != stride:
                    raise ValueError('Invalid filter stride')
                apply = getattr(lib, 'meshopt_decodeFilter' + fn)
                apply.argtypes = [ctypes.c_void_p, ctypes.c_size_t, ctypes.c_size_t]
                apply.restype = None
                apply(buf, ext['count'], stride)
            data = buf.raw
        views.append(data)

    def read(spec, count, width, component):
        dtype = np.dtype(COMP_DTYPE[component])
        if 'bufferView' not in spec:
            return np.zeros((count, width), dtype)
        i = spec['bufferView']
        stride = doc['bufferViews'][i].get('byteStride', dtype.itemsize * width)
        return np.ndarray((count, width), dtype, views[i], spec.get('byteOffset', 0),
                          strides=(stride, dtype.itemsize)).copy()

    arrays = []
    for acc in doc['accessors']:
        width, component = TYPE_COUNT[acc['type']], acc['componentType']
        a = read(acc, acc['count'], width, component)
        if sparse := acc.pop('sparse', None):
            indices = sparse['indices']
            ids = read(indices, sparse['count'], 1, indices['componentType'])
            a[ids[:, 0]] = read(sparse['values'], sparse['count'], width, component)
        if acc.pop('normalized', False):
            a = np.maximum(a.astype('f4') / float(np.iinfo(a.dtype).max), -1)
            acc['componentType'] = 5126
        arrays.append(a)
    images = []
    for img in doc.get('images', []):
        png = BytesIO()
        Image.open(BytesIO(views[img['bufferView']])).save(png, 'PNG')
        images.append(png.getvalue())
        img['mimeType'] = 'image/png'
    for tex in doc.get('textures', []):
        tex['source'] = tex.pop('extensions')['EXT_texture_webp']['source']
    for key in ('extensionsRequired', 'extensionsUsed'):
        if set(doc.pop(key, [])) - {'EXT_meshopt_compression', 'EXT_texture_webp', 'KHR_mesh_quantization'}:
            raise ValueError('Unexpected GLB extension')
    return arrays, images


def pack(doc, arrays, images):
    out = bytearray()
    doc['bufferViews'] = []

    def append(data):
        doc['bufferViews'].append(dict(buffer=0, byteOffset=len(out), byteLength=len(data)))
        out.extend(pad4(data))
        return len(doc['bufferViews']) - 1

    for acc, a in zip(doc['accessors'], arrays):
        acc.pop('byteOffset', None)
        acc['bufferView'] = append(a.tobytes())
        for field in ('min', 'max'):
            if field in acc:
                acc[field] = getattr(a, field)(axis=0).tolist()
    for img, data in zip(doc.get('images', []), images):
        img['bufferView'] = append(data)
    doc['buffers'] = [dict(byteLength=len(out))]
    return bytes(out)


def world_matrices(doc):
    result = {}

    def walk(i, parent):
        if i in result:
            raise ValueError('Multiple parents')
        node = doc['nodes'][i]
        result[i] = parent @ node_mat(node)
        for child in node.get('children', []):
            walk(child, result[i])

    for i in doc['scenes'][0]['nodes']:
        walk(i, np.eye(4))
    return result


def metric_positions(doc, arrays):
    """Undo per-skin quantization transforms without changing weighted positions."""
    rest = world_matrices(doc)
    processed = {}
    for node in doc['nodes']:
        if 'mesh' not in node:
            continue
        skin = doc['skins'][node['skin']]
        idx = skin['inverseBindMatrices']
        ibms = arrays[idx].reshape(-1, 4, 4).transpose(0, 2, 1)
        transforms = np.stack([rest[j] for j in skin['joints']]) @ ibms
        scale = transforms[0, 0, 0]
        origin = transforms[0, :3, 3]
        unpack = np.diag([scale, scale, scale, 1.])
        unpack[:3, 3] = origin
        if scale <= 0 or np.max(abs(transforms - unpack)) > 1e-4:
            raise ValueError('Expected uniform position quantization per skin')
        adjusted = (ibms @ np.linalg.inv(unpack)).astype('f4')
        np.testing.assert_allclose(adjusted @ unpack, ibms, atol=1e-6)
        arrays[idx] = adjusted.transpose(0, 2, 1).reshape(-1, 16)
        for prim in doc['meshes'][node['mesh']]['primitives']:
            for k, attrs in enumerate([prim['attributes'], *prim.get('targets', [])]):
                if 'POSITION' not in attrs:
                    continue
                i = attrs['POSITION']
                offset = np.zeros(3) if k else origin
                if i in processed:
                    if not np.allclose(processed[i], [scale, *offset]):
                        raise ValueError('Shared accessor with conflicting transforms')
                    continue
                processed[i] = [scale, *offset]
                arrays[i] = (arrays[i] * scale + offset).astype('f4')


def add_controls(doc, family=''):
    """Keep both skins intact. Controls inherit canonical rotations at measured pivots."""
    measure(doc)
    nodes = doc['nodes']
    ids = {n['name']: i for i, n in enumerate(nodes)}
    source = dict(pelvis='Pelvis', spine='Spine1', chest='Spine2', neck='Neck', head='Head')
    for side in 'LR':
        for key, raw in zip(('upper_arm', 'forearm', 'hand', 'thigh', 'shin', 'foot'),
                            ('UpperArm', 'Forearm', 'Hand', 'Thigh', 'Calf', 'Foot')):
            source[f'{key}.{side}'] = f'{side} {raw}'
    joints = {k: ids['Bip01 ' + v] for k, v in source.items()}
    root = ids['Bip01']
    original = world_matrices(doc)
    if doc.get('animations') or not np.allclose(original[root], np.eye(4)):
        raise ValueError('Expected static Rocketbox avatar with identity root')
    pos = {k: original[i][:3, 3] for k, i in joints.items()}
    # Detach the mapped skin joints and clavicles. Unmapped descendants including
    # the face, fingers and toes still follow their native parent.
    attachments = dict(zip(joints.values(), joints.keys()))
    for side in 'LR':
        attachments[ids[f'Bip01 {side} Clavicle']] = 'chest'
    for n in nodes:
        if 'children' in n:
            children = [i for i in n.pop('children') if i not in attachments]
            if children:
                n['children'] = children

    controls, pivots, correction = {}, {}, {}
    for name, parent, _ in CANON_JOINTS:
        delta = pos[name] - pos[parent] if parent else pos[name]
        offset = correction[parent] @ delta if parent else delta
        pivots[name] = pivots[parent] + offset if parent else offset
        if name in ALIGN_TARGETS:
            tip, axis = ALIGN_TARGETS[name]
            correction[name] = rot_arc(pos[tip] - pos[name], axis)
        elif name.startswith('hand.'):
            correction[name] = correction[parent]
        else:
            correction[name] = np.eye(3)
        controls[name] = len(nodes)
        nodes.append(dict(name=name, translation=offset.tolist(), children=[]))
        nodes[controls[parent] if parent else root].setdefault('children', []).append(controls[name])

    for i, name in attachments.items():
        local = original[i].copy()
        local[:3, 3] -= pos[name]
        if i == joints[name]:
            local[:3, :] = correction[name] @ local[:3, :]
        for field in ('translation', 'rotation', 'scale'):
            nodes[i].pop(field, None)
        nodes[i]['matrix'] = local.T.flatten().tolist()
        nodes[controls[name]]['children'].append(i)

    world = world_matrices(doc)
    if len(world) != len(nodes):
        raise ValueError('Disconnected nodes')
    for name, i in joints.items():
        np.testing.assert_allclose(world[i][:3, 3], pivots[name], atol=1e-6)
    for name, (tip, axis) in ALIGN_TARGETS.items():
        segment = pivots[tip] - pivots[name]
        np.testing.assert_allclose(segment, axis * np.linalg.norm(pos[tip] - pos[name]), atol=1e-5)
    doc['scenes'][0].setdefault('extras', {})['il_teatrino'] = dict(
        schema=1, kind='canonical_humanoid', skeleton='il_teatrino_humanoid_v1',
        archetype='rocketbox', rest_pose='t_pose', units='meters', facing='+Z',
        hip_height_m=float(pos['pelvis'][1]), bone_naming='crosswalk', slots=[],
        sockets={}, head_size_m=0.22, rig=rig_profile(doc, family))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--decoder', required=True)
    parser.add_argument('--out', type=Path, required=True)
    parser.add_argument('avatars', nargs='+', type=Path)
    args = parser.parse_args()
    lib = ctypes.CDLL(args.decoder)
    for path in args.avatars:
        doc, blob, _ = load_asset(path)
        arrays, images = expand(doc, blob, lib)
        metric_positions(doc, arrays)
        add_controls(doc)
        output = args.out / (path.stem + '.canonical.glb')
        write_glb(output, doc, pack(doc, arrays, images))
        print(output)


if __name__ == '__main__':
    main()
