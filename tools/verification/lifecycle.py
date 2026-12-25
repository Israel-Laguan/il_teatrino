"""Edit, undo, redo, save and reopen real documents, and describe every operator. Run after `matrix OUT prepare`.

python3 -m tools.verification.lifecycle OUT
"""
import json
from pathlib import Path
import re
import sys

import numpy as np
from PIL import Image

from tools.paths import REPO_ROOT
from tools.verification.crowd import EMPTY, copy_rocketbox
from tools.verification.matrix import SMALL, sha
from tools.verification.session import Session

# An actor that the camera sees at the middle of each cut.
CUTS = {'CROSSWALK': 'wait_007', 'BUMP-OTS': 'neo', 'RED-LOOK': 'red', 'AGENT-3SHOT': 'neo'}
SLOTS = 'il_teatrino::performance::material_slots::MaterialSlots'


def operators(editor):
    """Every operator in the source must be listed by the editor and described with the same parameters."""
    source = '\n'.join(p.read_text() for p in (REPO_ROOT/'src').rglob('*.rs'))
    ids = sorted(set(re.findall(r'id = "(il_teatrino\.[^"]+)"', source)))
    listed = editor.client.call('list_operators')
    missing = [i for i in ids if i not in listed]
    described = {i: editor.client.call('describe_operator', id=i) for i in ids if i not in missing}
    return dict(count=len(ids), missing=missing, unlabelled=[i for i, text in described.items() if i not in text], descriptions=described)


def lifecycle(editor, out, seg):
    """Copy the document, give one actor a material table, then compare pictures along its history."""
    scenes = out/'profile/project/assets/scenes'
    cut = seg['cut']
    actor = CUTS[cut]
    text = (scenes/seg['scene']).read_text()
    head, tail = text.split(f'#"{actor}"\n')
    name = f'life-{cut}.bsn'
    (scenes/name).write_text(f'{head}#"{actor}"\n{SLOTS}\n{tail}')
    model = json.loads((out/'profile/project/assets'/re.search(r'path: "([^"]+)"', tail)[1]).read_text())
    bone = next(n['name'] for n in model['nodes'] if 'Neck' in n.get('name', ''))
    # The material that covers the most vertices.
    size = lambda p: model['accessors'][p['attributes']['POSITION']]['count']
    slot = model['materials'][max((p for m in model['meshes'] for p in m['primitives']), key=size)['material']]['name']
    animated = sum(a['clip'] for a in seg['actors'].values())
    editor.open(name, cut, animated)

    def shot(label):
        editor.op('cut.apply', name=cut, t=.5)
        path = out/'lifecycle'/f'{cut}-{label}.png'
        editor.capture(path, *SMALL)
        return sha(path)

    def history(op):
        editor.editor_op(f'history.{op}')

    result = dict(actor=actor, bone=bone, slot=slot, start=shot('start'))
    # The same frame again, after the editor has shown others.
    editor.op('cut.apply', name=cut, t=1.)
    editor.measure(5)
    result['warm'] = shot('warm')
    editor.op('pose.set_bone', history=True, entity=actor, bone=bone, rx=35.)
    result['posed'] = shot('posed')
    editor.op('material.set_slot', history=True, entity=actor, slot=slot, value='#20c060')
    result['tinted'] = shot('tinted')
    history('undo')
    result['undo_tint'] = shot('undo-tint')
    history('undo')
    result['undo_pose'] = shot('undo-pose')
    history('redo')
    history('redo')
    result['redo'] = shot('redo')
    editor.client.call('save_scene')
    editor.client.call('open_scene', path='scenes/empty.bsn')
    editor.measure()
    editor.open(name, cut, animated)
    result['reopened'] = shot('reopened')
    r = result
    result['checks'] = dict(warm=r['warm'] == r['start'], pose_visible=r['start'] != r['posed'], tint_visible=r['posed'] != r['tinted'], undo_tint=r['undo_tint'] == r['posed'],
                            undo_pose=r['undo_pose'] == r['start'], redo=r['redo'] == r['tinted'], reopen=r['reopened'] == r['tinted'],
                            saved='#20c060' in (scenes/name).read_text())
    return result


def materials(editor, out):
    """One actor, a green default and a red override for the night cut, seen at every level of detail."""
    project = out/'profile/project'
    copy_rocketbox(project)
    cut = lambda name: f'''#{name}
il_teatrino::IlTeatrinoCut {{
 name: "{name}", duration_frames: 48,
 start_eye: glam::Vec3 {{ x: 0.0, y: 1.0, z: 3.4 }}, end_eye: glam::Vec3 {{ x: 0.0, y: 1.0, z: 3.4 }},
 start_target: glam::Vec3 {{ x: 0.0, y: 0.9, z: 0.0 }}, end_target: glam::Vec3 {{ x: 0.0, y: 0.9, z: 0.0 }}, start_fov: 36.0, end_fov: 36.0,
}}'''
    actor = '''#Actor
jackdaw_scene_types::types::GltfSource { path: "models/rocketbox/v2/Female_Adult_01.mid.glb", scene_index: 0 }
bevy_transform::components::transform::Transform
bevy_camera::visibility::Visibility::Inherited
il_teatrino::humanoid::IlTeatrinoCharacter { avatar: "Female_Adult_01", family: "female", lod: "mid" }
'''+SLOTS
    light = '''#Key
bevy_light::directional_light::DirectionalLight { illuminance: 8000.0 }
bevy_transform::components::transform::Transform { rotation: glam::Quat { x: -0.35, y: 0.35, z: 0.14, w: 0.85 } }'''
    (project/'assets/scenes/materials.bsn').write_text(EMPTY+'bevy_ecs::hierarchy::Children [\n'+'\n--\n'.join([actor, light, cut('day'), cut('night')])+'\n]\n')
    editor.client.call('open_scene', path='scenes/materials.bsn')
    editor.client.call('wait', frames=60)
    for cut_name, value in [('', '#20c020'), ('night', '#c02020')]:
        editor.op('material.set_slot', history=True, entity='Actor', slot='f001_body', cut=cut_name, value=value)

    def tint(label, name):
        """The dominant channel of the coloured pixels."""
        editor.op('cut.apply', name=name, t=0.)
        path = out/f'lifecycle/materials-{label}-{name}.png'
        level = editor.capture(path, *SMALL)['levels']
        r, g, _ = np.moveaxis(np.asarray(Image.open(path).convert('RGB'), dtype=int), 2, 0)
        return dict(green=int((g > 2*r).sum()), red=int((r > 3*g).sum()), levels=level)

    result, checks = {}, {}
    for visit, lod in enumerate(('low', 'mid', 'high', 'cinematic', 'low')):
        editor.op('lod.set', history=True, entity='Actor', mode=lod)
        editor.client.call('wait', frames=30)
        for step, (name, want) in enumerate([('day', 'green'), ('night', 'red'), ('day', 'green')]):
            label = f'{visit}-{lod}-{step}'
            seen = result[f'{label}-{name}'] = tint(label, name)
            checks[f'{label}-{name}'] = seen[want] > 1000 and seen['red' if want == 'green' else 'green'] < 100
    editor.client.call('select', names=['Actor'])
    editor.editor_op('entity.delete', history=True)
    editor.editor_op('history.undo')
    editor.client.call('wait', frames=60)
    checks['respawned'] = tint('respawned', 'night')['red'] > 1000
    return dict(seen=result, checks=checks)


def first_edits(editor, out):
    """Each command as the first edit of a scene that leaves out the fields it writes. One undo must bring every live value back."""
    project = out/'profile/project'
    copy_rocketbox(project)
    actor = lambda name, extra='': f'''#{name}
jackdaw_scene_types::types::GltfSource {{ path: "models/rocketbox/v2/Female_Adult_01.mid.glb", scene_index: 0 }}
bevy_transform::components::transform::Transform
bevy_camera::visibility::Visibility::Inherited
il_teatrino::IlTeatrinoPose
il_teatrino::humanoid::IlTeatrinoCharacter {{ avatar: "Female_Adult_01", family: "female", lod: "mid"{extra} }}'''
    score = lambda *keys: json.dumps(dict(version=1, tracks=dict(fistL=keys)))
    source = actor('Source', ', performance: '+json.dumps(score([0, .5])))
    cut = '#first\nil_teatrino::IlTeatrinoCut { name: "first", duration_frames: 48 }'
    text = EMPTY+'bevy_ecs::hierarchy::Children [\n'+'\n--\n'.join([actor('Actor'), source, cut])+'\n]\n'
    (project/'assets/scenes/first-edits.bsn').write_text(text)
    editor.client.call('open_scene', path='scenes/first-edits.bsn')
    editor.client.call('wait', frames=60)
    folder = out/'lifecycle'

    def live():
        editor.client.call('wait', frames=5)
        editor.op('cut.apply', name='first', t=0.)
        editor.client.call('wait', frames=5)
        face, prov = folder/'first-face.json', folder/'first.provenance.json'
        for path in (face, prov):
            path.unlink(missing_ok=True)
        editor.op('face.inspect', entity='Actor', path=str(face))
        editor.op('cut.write_provenance', cut='first', path=str(folder/'first'), t=0.)
        prov = json.loads(prov.read_text())
        actor = next(p for p in prov['poses'] if p['entity'] == 'Actor')
        character = {k: v for k, v in actor['character'].items() if k != 'world_matrices'}
        return dict(character, bones=actor['bone_overrides'], preset=actor['preset'], cut=prov['cut'], performance=json.loads(face.read_text())['performance'])

    history = lambda op: editor.editor_op(f'history.{op}')
    person = dict(entity='Actor')
    # The prepared commands need a performance to change, so their setup is undone as well.
    keyed = ('performance.load', dict(person, json=score([0, 0], [10, 1])))
    cases = {
        'performance.load': (dict(person, json=score([0, 1])), None),
        'performance.copy': (dict(person, source='Source'), None),
        'performance.set_keyframe': (dict(person, channel='fistL', frame=5., weight=1.), None),
        'performance.remove_keyframe': (dict(person, channel='fistL', frame=10.), keyed),
        'performance.reset': (person, keyed),
        'face.set_channel': (dict(person, channel='JawOpen', weight=.5), None),
        'face.set_expression': (dict(person, preset='happy', weight=1.), None),
        'face.set_viseme': (dict(person, viseme='aa', weight=.7), None),
        'contact.set': (dict(person, targets='foot.L=0,0.1,0'), None),
        'animation.layer': (dict(person, clip='wave', mask='upper', weight=.5), None),
        'lod.set': (dict(person, mode='low'), None),
        'pose.set_bone': (dict(person, bone='Bip01 Neck', rx=20.), None),
        'hand.finger': (dict(person, side='left', finger='index', base=20.), None),
        'hand.wrist': (dict(person, side='left', twist=30.), None),
        'cut.set_lens': (dict(name='first', start_focal_mm=85., start_roll_deg=5.), None),
        'cut.record_key': (dict(name='first', which='start'), None),
    }
    result, checks = {}, {}
    for op, (params, setup) in cases.items():
        states = [live()]
        for name, args in [*([setup] if setup else []), (op, params)]:
            editor.op(name, history=True, **args)
            states.append(live())
        checks[f'{op} changes'] = states[-1] != states[-2]
        for state in reversed(states[:-1]):
            history('undo')
            checks[f'{op} undo'] = checks.get(f'{op} undo', True) and live() == state
        for state in states[1:]:
            history('redo')
            checks[f'{op} redo'] = checks.get(f'{op} redo', True) and live() == state
        for _ in states[1:]:
            history('undo')
        result[op] = states
    return dict(states=result, checks=checks)


if __name__ == '__main__':
    out = Path(sys.argv[1]).resolve()
    (out/'lifecycle').mkdir(exist_ok=True)
    (out/'profile/project/assets/scenes/empty.bsn').write_text(EMPTY)
    segments = {s['cut']: s for s in reversed(json.loads((out/'manifest.json').read_text())['segments'])}
    report = {}
    with Session(out/'profile', 'empty.bsn', log='lifecycle.log') as editor:
        report['operators'] = operators(editor)
        print({k: v for k, v in report['operators'].items() if k != 'descriptions'}, flush=True)
        for cut in CUTS:
            report[cut] = lifecycle(editor, out, segments[cut])
            print(cut, report[cut]['checks'], flush=True)
            (out/'lifecycle/report.json').write_text(json.dumps(report, indent=1)+'\n')
        report['first_edits'] = first_edits(editor, out)
        print('first edits', [k for k, ok in report['first_edits']['checks'].items() if not ok] or 'all pass', flush=True)
        report['materials'] = materials(editor, out)
        print('materials', report['materials']['checks'], flush=True)
        (out/'lifecycle/report.json').write_text(json.dumps(report, indent=1)+'\n')
    failed = [cut for cut in [*CUTS, 'first_edits', 'materials'] if not all(report[cut]['checks'].values())]
    if failed or report['operators']['missing'] or report['operators']['unlabelled']:
        raise SystemExit(f'Failed: {failed}')
