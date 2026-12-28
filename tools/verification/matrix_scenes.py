"""Turn evaluated cut samples into editor documents and models, copying the reference assets."""
import base64
import json
import math
from pathlib import Path
import shutil
import subprocess

import numpy as np

from tools.paths import RAGATTA_ROOT, REPO_ROOT

SPIKE = RAGATTA_ROOT/'spikes/s011-matrix-stress'
SCENES = [SPIKE/f'out/scene-{name}.json' for name in ('1-walk', '2-bump', '3-red', '4-agent')]


def evaluate(out):
    """Il Teatrino's own evaluator reads the scene files that Ragatta renders."""
    text = subprocess.run(['cargo', 'run', '--quiet', '--locked', '--manifest-path', str(REPO_ROOT/'crates/core/Cargo.toml'), '--example', 'evaluate_cuts',
                           '--', str(SPIKE/'library.json'), *map(str, SCENES)], check=True, stdout=subprocess.PIPE, text=True).stdout
    out.write_text(text)
    return json.loads(text)


def rgb(h):
    return [int(h[i:i+2], 16)/255 for i in (1, 3, 5)]


def vec(v):
    return 'glam::Vec3 { '+', '.join(f'{k}: {float(x)}' for k, x in zip('xyz', v, strict=True))+' }'


def transform(pos, scale=(1, 1, 1), yaw=0., pitch=0.):
    cy, sy, cx, sx = math.cos(yaw/2), math.sin(yaw/2), math.cos(pitch/2), math.sin(pitch/2)
    q = f'glam::Quat {{ x: {cy*sx}, y: {sy*cx}, z: {-sy*sx}, w: {cy*cx} }}'
    return f'bevy_transform::components::transform::Transform {{ translation: {vec(pos)}, rotation: {q}, scale: {vec(scale)} }}'


def yaw(p):
    if p['rot'][0] or p['rot'][2]:
        raise ValueError('Only yaw is exported')
    return p['rot'][1]


def box(path, color):
    """A unit box resting on Y=0. Each placement stays its own entity, so that outlines separate them."""
    verts, normals = [], []
    for i in range(3):
        for sign in (-1, 1):
            n = np.eye(3)[i]*sign
            a = np.eye(3)[(i+1) % 3]
            b = np.cross(n, a)
            for u, v in [(-1, -1), (1, -1), (1, 1), (-1, -1), (1, 1), (-1, 1)]:
                verts.append((n+a*u+b*v)*.5+[0, .5, 0])
                normals.append(n)
    data = np.array([verts, normals], dtype='<f4').tobytes()
    linear = [x/12.92 if x <= .04045 else ((x+.055)/1.055)**2.4 for x in rgb(color)]
    path.write_text(json.dumps(dict(
        asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(mesh=0)],
        materials=[dict(pbrMetallicRoughness=dict(baseColorFactor=linear+[1], metallicFactor=0, roughnessFactor=.9))],
        meshes=[dict(primitives=[dict(attributes=dict(POSITION=0, NORMAL=1), material=0)])],
        buffers=[dict(byteLength=len(data), uri='data:application/octet-stream;base64,'+base64.b64encode(data).decode())],
        bufferViews=[dict(buffer=0, byteOffset=i*432, byteLength=432) for i in range(2)],
        accessors=[dict(bufferView=i, componentType=5126, type='VEC3', count=36, min=np.min(a, axis=0).tolist(), max=np.max(a, axis=0).tolist())
                   for i, a in enumerate((verts, normals))])))


def prepare_model(asset, models, fresh):
    """Copy a model. Assets that name one node of a pack keep only that node, centred like Ragatta does."""
    source = (SPIKE/asset['sourceUri']).resolve()
    folder = models/asset['id']
    shared = models/'shared'/source.parent.name
    # Once per run, so a changed reference asset is picked up. Folders that only other cuts use stay.
    if shared not in fresh:
        fresh.add(shared)
        shutil.rmtree(shared, ignore_errors=True)
        shutil.copytree(source.parent, shared)
    folder.mkdir(exist_ok=True)
    doc = json.loads(source.read_text())
    # Every pack member reads the one copied buffer and texture set.
    for item in [*doc['buffers'], *doc.get('images', [])]:
        if 'uri' in item and not item['uri'].startswith('data:'):
            item['uri'] = f'../shared/{source.parent.name}/'+item['uri']
    if 'sourceNode' in asset:
        index, = [i for i, node in enumerate(doc['nodes']) if node.get('name') == asset['sourceNode']]
        node = doc['nodes'][index]
        if 'matrix' in node:
            node['matrix'][12] = node['matrix'][14] = 0
        elif 'translation' in node:
            node['translation'][0] = node['translation'][2] = 0
        parent, = [v for v in doc['nodes'] if index in v.get('children', [])]
        parent['children'] = [index]
        # Animation channels of the removed siblings would target nodes that no longer load.
        reachable, pending = set(), list(doc['scenes'][0]['nodes'])
        while pending:
            i = pending.pop()
            reachable.add(i)
            pending.extend(doc['nodes'][i].get('children', []))
        for anim in doc.get('animations', []):
            anim['channels'] = [ch for ch in anim['channels'] if ch['target']['node'] in reachable]
    (folder/'scene.gltf').write_text(json.dumps(doc))
    return doc


def generate(shots, project, only=None, suffix=''):
    """Write one document per segment. Returns what each captured frame must contain.

    only limits the characters, for benchmarks.
    """
    library = json.loads((SPIKE/'library.json').read_text())
    # Older checkouts write the bare list.
    library = {a['id']: a for a in (library['assets'] if isinstance(library, dict) else library)}
    models = project/'assets/models/matrix'
    (models/'shared').mkdir(parents=True, exist_ok=True)
    (project/'assets/scenes').mkdir(parents=True, exist_ok=True)
    docs, fresh = {}, set()
    manifest = []
    for shot in shots:
        for number, seg in enumerate(shot['segments']):
            cut, start, end = shot['cut'], seg['start'], seg['end']
            stem = cut+(f'.{number}' if number else '')+suffix
            n = end['frame']-start['frame']+1
            sun, = start['lights'].values()
            x, y, z = np.subtract(sun['pos'], sun['target'])
            r, g, b = rgb(sun['colorHex'])
            entities = [f'''#MatrixSun
bevy_light::directional_light::DirectionalLight {{
 color: bevy_color::color::Color::Srgba(bevy_color::srgba::Srgba {{ red: {r}, green: {g}, blue: {b}, alpha: 1.0 }}),
 illuminance: {sun['intensity']*4000}, shadow_maps_enabled: true,
}}
{transform(sun['pos'], yaw=math.atan2(x, z), pitch=-math.atan2(y, math.hypot(x, z)))}''', f'''#"{cut}"
il_teatrino::IlTeatrinoCut {{
 name: "{cut}", duration_frames: {n}, beat: "s011", notes: "24 fps, frames {start['frame']} to {end['frame']}",
 start_eye: {vec(start['eye'])}, start_target: {vec(start['target'])}, start_fov: {start['fov']},
 end_eye: {vec(end['eye'])}, end_target: {vec(end['target'])}, end_fov: {end['fov']},
}}
il_teatrino::camera::IlTeatrinoLens {{
 start_focal_length_mm: {start['focal']}, end_focal_length_mm: {end['focal']},
 start_sensor_height_mm: {start['sensor']}, end_sensor_height_mm: {end['sensor']},
 start_roll_deg: {start['roll']}, end_roll_deg: {end['roll']},
}}''']
            names = {}
            for pid, p in start['placements'].items():
                asset = library[p['asset']]
                if asset['sourceUri'] == 'builtin:box':
                    if p != end['placements'][pid]:
                        raise ValueError(f'{cut}: box {pid} moves')
                    color = p['materials']['color']
                    path = f'models/matrix/box-{color[1:]}.gltf'
                    box(project/'assets'/path, color)
                    entities.append(f'''#"{pid}"
jackdaw_scene_types::types::GltfSource {{ path: "{path}", scene_index: 0 }}
{transform(p['pos'], p['scale'], yaw(p))}
bevy_camera::visibility::Visibility::Inherited''')
                    continue
                if asset['kind'] == 'Character' and only and pid not in only:
                    continue
                if asset['id'] not in docs:
                    docs[asset['id']] = prepare_model(asset, models, fresh)
                path = f"models/matrix/{asset['id']}/scene.gltf"
                turn = yaw(p)
                pivot = np.array(asset.get('pivot', [0, 0, 0]))*p['scale']
                c, s = math.cos(turn), math.sin(turn)
                shift = np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])@pivot
                scale = np.array(p['scale'])*asset.get('unitScale', 1)
                a, b = np.subtract(p['pos'], shift), np.subtract(end['placements'][pid]['pos'], shift)
                text = f'''#"{pid}"
jackdaw_scene_types::types::GltfSource {{ path: "{path}", scene_index: 0 }}
{transform(a, scale, turn)}
bevy_camera::visibility::Visibility::Inherited'''
                if asset['kind'] == 'Character':
                    if set(p['materials']) - {'clothing'}:
                        raise ValueError(f"{cut}: unsupported material slots {set(p['materials'])}")
                    clip = ''
                    if p['clip']:
                        clip = f"{path}#Animation{[c['name'] for c in docs[asset['id']]['animations']].index(p['clip'])}"
                    override = ';'.join(k+'='+','.join(map(str, v)) for k, v in p['bones'].items())
                    names[pid] = dict(shift=shift.tolist(), bones=sorted(p['bones']), clip=bool(clip), clothing=p['materials'].get('clothing', ''))
                    text += f'''
il_teatrino::IlTeatrinoPose {{ preset: "{p['pose']}", bone_overrides: "{override}" }}
il_teatrino::stage::IlTeatrinoTrack {{
 cut: "{cut}", start: {vec(a)}, end: {vec(b)},
 clip: "{clip}", start_sec: {p['seconds']}, end_sec: {end['placements'][pid]['seconds']}, clothing: "{p['materials'].get('clothing', '')}",
}}'''
                elif not np.allclose(a, b, atol=1e-6):
                    raise ValueError(f'{cut}: prop {pid} moves')
                entities.append(text)
            # The editor saves an ID with every node. Without one it draws a random ID, and the mask colours change each session.
            for i, text in enumerate(entities):
                name, body = text.split('\n', 1)
                entities[i] = f'{name}\njackdaw_scene_types::node_id::SceneNodeId({(1 << 32)+i})\n{body}'
            (project/f'assets/scenes/{stem}.bsn').write_text('''// jackdaw 0.20.2 | bevy 0.20
#SceneRoot
bevy_transform::components::transform::Transform
bevy_camera::visibility::Visibility::Visible
bevy_ecs::hierarchy::Children [
'''+'\n--\n'.join(entities)+'\n]\n')
            samples = [dict(frame=f['frame'], local=f['frame']-start['frame'], eye=f['eye'], target=f['target'], fov=f['fov'],
                            actors={k: (np.subtract(f['placements'][k]['pos'], names[k]['shift'])).tolist() for k in names}) for f in seg['samples']]
            manifest.append(dict(cut=cut, scene=f'{stem}.bsn', source=shot['scene'], frames=n, first=start['frame'], actors=names, samples=samples))
    credits = {k: library[k]['attribution'] for k in docs}
    return dict(segments=manifest, credits=credits)
