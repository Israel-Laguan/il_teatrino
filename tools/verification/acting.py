"""Check acting in the live editor. Run `session OUT` first.

python3 -m tools.verification.acting OUT commands     Each command is one undo step, undo and redo bring everything back, and inspecting changes nothing
python3 -m tools.verification.acting OUT scenes       The same for creating a cut, changing a model and editing the cut of a core scene
python3 -m tools.verification.acting OUT replay       Save, close, open again, restart and change the detail level, with two actors
python3 -m tools.verification.acting OUT faces        Mannequins who come into view with a cut show their own face
python3 -m tools.verification.acting OUT cuts         One actor with different settings in two cuts: every command, undo, redo, save, close, open and restart
python3 -m tools.verification.acting OUT takes        Photos and takes, clone and erase, and a copy of an actor
python3 -m tools.verification.acting OUT export       A cut as numbered frames: repeated, stopped, edited meanwhile, after a restart and as a video. Needs X11 and xdotool
python3 -m tools.verification.acting OUT order        Move cuts, play all of them, and write a timeline for a video editor. Needs X11, xdotool and opentimelineio
python3 -m tools.verification.acting OUT compare      Two takes side by side, takes from an older scene, and settings for other cuts. Needs X11 and xdotool
python3 -m tools.verification.acting OUT files        Labels, notes with ticks, a contact sheet and the clean-up of files. Needs X11, xdotool and opentimelineio
python3 -m tools.verification.acting OUT search       Cuts in all saved scenes, and a click that opens one. Needs X11 and xdotool
python3 -m tools.verification.acting OUT layout       The three windows at 640 and 1000 pixels: long names, many cuts, an actor, a refusal. Needs X11
python3 -m tools.verification.acting OUT panel        Cuts, takes, playhead and note in the Il Teatrino panel, with the mouse. Needs X11 and xdotool
python3 -m tools.verification.acting OUT models       The model report in the panel and through MCP against the command line tool. Needs X11 and xdotool
python3 -m tools.verification.acting OUT cast         Make a scene from nothing: actors, a cut, clips and props with the mouse in the Acting window. Needs X11 and xdotool
python3 -m tools.verification.acting OUT window       Use every control of the Acting window with the mouse. Needs X11 and xdotool

It looks at the document, at the joints that the editor shows and at its answers. A person has to judge the pictures.
"""
import argparse
import difflib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request

import numpy as np
from PIL import Image

from tools.generators import props
from tools.paths import REPO_ROOT
from tools.rendering import encode
from tools.verification.crowd import copy_rocketbox, rocketbox_scene
from tools.verification.session import EMPTY, SMALL, Session

ACTORS = [('Female_Adult_01', 'idle', (-.45, 0., 0.), 'cinematic', 3), ('Male_Adult_01', 'talk', (.45, 0., 0.), 'mid', 5)]
BATON = dict(path='models/canonical/prop_baton.glb', half=[.015, .015, .18], position=[0, 1.1, .35], rotation=[0, 90, 0], L=[0, 0, .24], R=[0, 0, .08])
MANNEQUIN = 'models/canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb'
# Everything that this part of the project added to a score.
SCORE = dict(
    version=3, faceLimits=True, eyes=dict(up=15, converge=.8),
    look=[dict(frame=0, at='camera'), dict(frame=30, at=dict(eyes='Actor1'), head=.6), dict(frame=60, at='prop'), dict(frame=95, at=[-.4, 1.2, 2])],
    tracks=dict(happy=[[0, 0], [30, .7], [90, 0]], autoBlink=[[0, 1]], saccade=[[0, 1]]),
    visemes=[dict(startSec=.3, endSec=.7, viseme='PP', weight=1), dict(startSec=.7, endSec=1.2, viseme='aa', weight=.8)],
    gestures=dict(L=[dict(frame=0, pose='relaxed'), dict(frame=30, pose='fist')]),
    grip={**{k: v for k, v in BATON.items() if k not in ('position', 'rotation')},
          'holds': [dict(hand='R', start=40, end=75), dict(hand='L', start=70)],
          'carry': [dict(frame=0, by='world', position=[-.45, 1.1, .4], rotation=[0, 90, 0]), dict(frame=40, by='R'),
                    dict(frame=70, by='L', position=[-.45, 1.2, .4], rotation=[0, 90, 0])]})
FRAMES = [0, 20, 40, 58, 72, 100, 120]


class Stage:
    def __init__(self, editor, folder):
        self.editor, self.folder = editor, folder
        self.checks = {}

    def check(self, name, ok, more=''):
        self.checks[name] = bool(ok)
        if not ok:
            print('FAIL', name, more, flush=True)

    def history(self, op):
        self.editor.editor_op(f'history.{op}')
        self.editor.client.call('wait', frames=4)

    def document(self):
        return self.editor.client.call('scene_bsn')

    def read(self, op, **params):
        path = self.folder/f'{op}.json'
        path.unlink(missing_ok=True)
        self.editor.op(op, path=str(path), **params)
        return json.loads(path.read_text())

    def show(self, cut, frame):
        self.editor.op('cut.apply', name=cut, frame=float(frame))
        self.editor.measure(3)

    def joints(self, cut, frame):
        """Every joint of every actor at a frame, with the settings that the running scene has."""
        self.show(cut, frame)
        path = self.folder/'now.provenance.json'
        path.unlink(missing_ok=True)
        self.editor.op('cut.write_provenance', path=str(self.folder/'now'), cut=cut)
        self.editor.wait_file(path, 10)
        poses = {p['entity']: p for p in json.loads(path.read_text())['poses']}
        return {name: {**{j: np.array(m) for j, m in p['character'].pop('world_matrices').items()}, 'settings': json.dumps([p['character'], p['bone_overrides']])}
                for name, p in poses.items()}

    def weights(self, actor):
        return [f['weights'] for f in self.read('face.inspect', entity=actor)['faces']]


def apart(a, b):
    """The largest difference of any joint, in metres and in parts of an axis."""
    assert a.keys() == b.keys()
    return max(float(np.abs(a[j]-b[j]).max()) for j in a if j != 'settings')


def prepare(out):
    project = out/'profile/project'
    copy_rocketbox(project)
    props.build(project/'assets/models')
    rocketbox_scene(project, 'acting', ACTORS, (0., 1.5, 2.4), (0., 1.25, 0.))
    (project/'assets/scenes/empty.bsn').write_text(EMPTY)
    return project


def commands(stage, project):
    """Undo has to bring back the document and what the running scene shows, in one step for each command."""
    editor = stage.editor
    me = dict(entity='Actor0')
    load = ('performance.load', dict(me, json=json.dumps(SCORE)))
    plain = ('performance.load', dict(me, json=json.dumps(dict(version=2, grip=BATON))))
    keyed = ('face.blend', dict(me, mix='happy=0.6;surprised=0.3'))
    carried = [plain, ('grip.pick_up', dict(me, side='right'))]
    # The command, its parameters, what has to be there before, and the frame at which it is called.
    cases = [
        ('performance.load', load[1], [], 0), ('performance.set_keyframe', dict(me, channel='JawOpen', frame=12., weight=.4), [], 0),
        ('performance.remove_keyframe', dict(me, channel='happy', frame=30.), [load], 0), ('performance.copy', dict(entity='Actor1', source='Actor0'), [load], 0),
        ('performance.reset', me, [load], 0), *[('performance.reset', dict(me, region=r), [load, ('face.set', dict(me, weights='JawOpen=0.3', gaze_x=.4)),
                                                 ('hand.finger', dict(me, side='left', finger='index', base=20.)), ('hand.wrist', dict(me, side='right', twist=30.))], 0)
                                               for r in ('face', 'eyes', 'left_hand', 'right_hand', 'grip')],
        ('face.set', dict(me, weights='MouthSmile=0.7;MouthClose=1', limits=True, blink=True), [], 0), ('face.set_channel', dict(me, channel='JawOpen', weight=.5), [], 20),
        ('face.set_expression', dict(me, preset='sad', weight=1.), [], 20), ('face.set_viseme', dict(me, viseme='aa', weight=.7), [], 20),
        ('face.blend', dict(me, mix='sad=0.8', ease=15.), [keyed], 60), ('face.blink', me, [], 0), ('face.smile', me, [], 0),
        ('gaze.look', dict(me, target='eyes', name='Actor1', head=.6), [], 20), ('gaze.limits', dict(me, up=12.), [], 0),
        ('hand.gesture', dict(me, side='both', gesture='point', ease=8.), [], 20), ('hand.finger', dict(me, side='right', finger='thumb', base=10., oppose=20.), [], 0),
        ('hand.wrist', dict(me, side='left', flexion=20., twist=30.), [], 0), ('grip.pick_up', dict(me, side='right'), [plain], 40), ('grip.hold', dict(me, side='left', frames=20.), [plain], 40),
        ('grip.reposition', dict(me, x=-.4, y=1., z=.5), [plain], 20), ('grip.handoff', me, carried, 60), ('grip.handoff', dict(me, lift=True), carried, 60), ('grip.hold', dict(me, side='left', lift=True), carried, 60), ('grip.release', dict(me, side='right'), carried, 60),
        ('contact.set', dict(me, targets='hand.L=0.3,1.2,0.4;elbow.L=0.8,1.3,0.2'), [], 0), ('pose.set_bone', dict(me, bone='head', rx=20.), [], 0), ('pose.reset', me, [('hand.wrist', dict(me, side='left', twist=30.))], 0),
        ('animation.set', dict(me, clip='wave', speed=1.5), [], 0), ('lod.set', dict(me, mode='mid'), [], 0), ('cut.set_lens', dict(name='acting', start_focal_mm=85.), [], 0),
        ('cut.record_key', dict(name='acting', which='end'), [], 0),
    ]
    editor.open('acting.bsn', 'acting', 2)
    live = lambda: {k: v['settings'] for k, v in stage.joints('acting', 20).items()}
    base = (stage.document(), live())
    for op, params, setup, frame in cases:
        name = op+(f' {params["region"]}' if 'region' in params else ' lift' if 'lift' in params else '')
        for i, (before, more) in enumerate(setup):
            stage.show('acting', 40 if before.startswith('grip') else frame)
            editor.op(before, history=True, **more)
        stage.show('acting', frame)
        old = (stage.document(), live())
        stage.show('acting', frame)
        editor.op(op, history=True, **params)
        new = (stage.document(), live())
        stage.check(f'{name} changes the scene', new[0] != old[0])
        stage.history('undo')
        stage.check(f'{name} is undone in one step', (stage.document(), live()) == old)
        stage.history('redo')
        stage.check(f'{name} is redone', (stage.document(), live()) == new)
        for _ in range(len(setup)+1):
            stage.history('undo')
        stage.check(f'{name} and its preparation are undone', (stage.document(), live()) == base)
    editor.op('performance.load', history=True, **load[1])
    stage.show('acting', 58)
    old = stage.document()
    grip, hands = stage.read('grip.inspect', **me), stage.read('hand.inspect', **me)
    stage.check('grip.inspect knows the prop', grip['carried_by'] == 'R' and grip['hands']['R']['touches'], grip['carried_by'])
    stage.check('hand.inspect knows the gesture', hands['hands']['L']['gesture']['pose'] == {'fist': 1.})
    stage.read('contact.inspect', **me)
    stage.read('face.inspect', **me)
    stage.check('inspecting changes nothing', stage.document() == old)
    stage.history('undo')
    stage.check('inspecting is no undo step', stage.document() == base[0])
    for op, params, reason in [('performance.load', dict(me, json='{"version":9}'), 'version must be'), ('face.blend', dict(me, mix='glad=1'), 'there is no glad'),
                               ('hand.finger', dict(me, side='left', finger='toe'), 'finger one of'), ('grip.release', dict(me, side='left'), 'no prop')]:
        try:
            said = editor.op(op, **params)
        except RuntimeError as e:
            said = str(e)
        stage.check(f'{op} says why it refuses', reason in said, said[:300])
    stage.check('a refused command changes nothing', stage.document() == base[0])
    # Everything at once, saved and opened again.
    done = []
    for op, params, _, frame in cases:
        if op.startswith(('grip', 'performance.re', 'pose.reset')):
            continue
        stage.show('acting', frame)
        editor.op(op, history=True, **params)
        done.append(op)
    for op, params, frame in [('performance.load', plain[1], 0), ('grip.pick_up', dict(me, side='right'), 40), ('grip.release', dict(me, side='right'), 60), ('pose.set_variation', dict(me, max_deg=4., seed=2), 0),
                              ('animation.layer', dict(me, clip='wave', mask='hand.L'), 0), ('cut.set_light_key', dict(entity='Key', start_intensity=4000., end_color='#ffddaa'), 0)]:
        stage.show('acting', frame)
        editor.op(op, history=True, **params)
        done.append(op)
    new = (stage.document(), live())
    editor.client.call('save_scene')
    editor.client.call('open_scene', path='scenes/empty.bsn')
    editor.open('acting.bsn', 'acting', 2)
    editor.measure(10)
    stage.check(f'{len(set(done))} commands together are the same after saving and opening', (stage.document(), live()) == new)
    memory = {a['name']: a for a in stage.read('performance.memory')['actors']}
    stage.check('every actor has its memory', set(memory) == {'Actor0', 'Actor1'} and all(a['mesh_bytes'] > 1e5 and a['texture_bytes'] > 1e5 and a['clip_curves'] > 50 for a in memory.values()), memory)


def scenes(stage, project):
    """Creating a cut, changing a model and editing an imported cut are one step each."""
    editor, call = stage.editor, stage.editor.client.call
    call('open_scene', path='scenes/empty.bsn')
    call('apply_bsn', source=f'#Mannequin\njackdaw_scene_types::types::GltfSource {{ path: "{MANNEQUIN}", scene_index: 0 }}\nbevy_transform::components::transform::Transform\n')
    call('wait', frames=60)
    old = stage.document()
    editor.op('cut.create_from_camera', history=True, name='made')
    new = stage.document()
    stage.history('undo')
    stage.check('creating a cut is undone in one step', 'made' in new and stage.document() == old)
    stage.history('redo')
    stage.check('creating a cut is redone', stage.document() == new)
    (project/'assets/models/canonical/other.glb').write_bytes((project/'assets'/MANNEQUIN).read_bytes())
    editor.op('canonical.set_base_mesh', history=True, entity='Mannequin', path='models/canonical/other.glb')
    call('wait', frames=60)
    changed = stage.document()
    stage.history('undo')
    call('wait', frames=30)
    stage.check('changing a model is undone in one step', 'other.glb' in changed and stage.document() == new)
    stage.history('redo')
    call('wait', frames=30)
    stage.check('changing a model is redone', stage.document() == changed)

    anchor = lambda z: dict(camera=dict(id='c', name='c', pos=[0, 1.5, z], target=[0, 1, 0], focalLengthMm=50., sensorHeightMm=24.))
    cuts = [dict(id=n, name=n, order=i, durationFrames=25, deterministicSeed=1, start=anchor(4), end=anchor(3)) for i, n in enumerate(['first', 'second'])]
    manifest = stage.folder/'core.json'
    manifest.write_text(json.dumps(dict(schemaVersion=1, id='s', name='s', cuts=cuts)))
    editor.op('core.load_scene', path=str(manifest))
    call('wait', frames=5)
    old = stage.document()
    stage.check('an imported cut is not in the document', 'second' not in old)
    try:
        # As a 32-bit number it is infinite.
        said = editor.op('cut.set_lens', history=True, name='second', start_focal_mm=1e39)
    except RuntimeError as e:
        said = str(e)
    call('wait', frames=5)
    stage.check('a refused edit does not copy the cut', 'not finite' in said and stage.document() == old, said[:300])
    try:
        said = editor.op('cut.change', cut='second', changes='{"cut":{"name":"other"}}')
    except RuntimeError as e:
        said = str(e)
    stage.check('a cut of a core scene keeps its name', 'keeps its name' in said and stage.document() == old, said[:300])
    editor.op('cut.set_lens', history=True, name='second', start_focal_mm=85.)
    call('wait', frames=5)
    new = stage.document()
    fov = lambda: (editor.op('cut.apply', name='second', t=0.), provenance(stage, 'second')['cut']['focal_length_mm'])[1]
    stage.check('editing an imported cut copies it', 'second' in new and 'first' not in new and fov() == 85.)
    stage.history('undo')
    stage.check('that is undone in one step', stage.document() == old and fov() == 50., fov())
    stage.history('redo')
    stage.check('and redone', stage.document() == new and fov() == 85.)
    call('save_scene')
    call('open_scene', path='scenes/acting.bsn')
    call('open_scene', path='scenes/empty.bsn')
    call('wait', frames=20)
    editor.op('core.load_scene', path=str(manifest))
    call('wait', frames=5)
    stage.check('the edited cut is saved, and wins over the imported one', fov() == 85.)
    old = stage.document()
    for cut in ('first', 'second'):
        refused(stage, 'cut.erase', 'its manifest brings it back', cut=cut)
        refused(stage, 'cut.clone', 'finds its cast by its name', cut=cut)
    stage.check('refusals for cuts of a core scene change nothing', stage.document() == old)
    # The manifest has the order until a cut is moved.
    order = lambda: [c['cut'] for c in report(editor.op('cut.list'))['cuts']]
    before = order()
    editor.op('cut.move', history=True, cut='second', to=1)
    call('wait', frames=5)
    moved = order()
    stage.check('the cuts of a core scene have the order of the manifest, and can be moved', before[:2] == ['first', 'second'] and moved == ['second', 'first', *before[2:]] and 'first' in stage.document(), (before, moved))
    stage.check('with their cameras', state(stage, 'first')['cut']['start_eye'] == [0, 1.5, 4] and fov() == 85.)
    stage.history('undo')
    call('wait', frames=5)
    stage.check('that is one undo step too', stage.document() == old and order() == before)
    # Settings for another cut of the manifest, which is copied to the document.
    ask = dict(cut='second', settings='{"lens":["start_focal_length_mm"]}', to='["first"]')
    listed = report(editor.op('cut.spread', **ask))
    stage.check('settings for another cut of a core scene are listed', [(r['cut'], r['setting'], r['new']) for r in listed['changes']] == [('first', 'lens.start_focal_length_mm', 85)] and stage.document() == old, listed)
    editor.op('cut.spread', history=True, **ask, confirm=listed['confirm'])
    call('wait', frames=5)
    now = state(stage, 'first')
    stage.check('and written with the code', now['lens']['start_focal_length_mm'] == 85 and not now['imported'] and order() == before, now['lens'])
    stage.history('undo')
    call('wait', frames=5)
    stage.check('as one undo step', stage.document() == old and order() == before)
    # A photo copies the cut to the document and keeps the take there.
    path = stage.folder/'core.png'
    for end in ('', '.sample.json'):
        Path(f'{path}{end}').unlink(missing_ok=True)
    stage.show('first', 12)
    editor.op('cut.capture', path=str(path), width=64, height=64)
    editor.wait_file(Path(f'{path}.sample.json'), 60)
    call('wait', frames=5)
    takes = state(stage, 'first')
    stage.check('a photo of a core cut makes a take', takes['saved_as'] == 1 and len(takes['takes']) == 1, takes)
    editor.op('cut.set_lens', history=True, name='first', start_focal_mm=35.)
    editor.op('take.load', history=True, cut='first', take=1)
    takes = state(stage, 'first')
    stage.check('and the take can be loaded', takes['saved_as'] == 1, takes['saved_as'])
    for _ in range(3):
        stage.history('undo')
    stage.check('undo takes the cut out of the document again', stage.document() == old)


def provenance(stage, cut):
    path = stage.folder/'cut.provenance.json'
    path.unlink(missing_ok=True)
    stage.editor.measure(2)
    stage.editor.op('cut.write_provenance', path=str(stage.folder/'cut'), cut=cut)
    return json.loads(path.read_text())


def replay(out, folder, project, port):
    """The same score after saving, in a new session, next to another actor and at every level of detail."""
    checks = {}
    look = lambda stage: ([stage.joints('acting', f) for f in FRAMES], [(stage.show('acting', f), stage.weights('Actor0'))[1] for f in FRAMES])

    def compare(stage, name, a, b, actor='Actor0', weights=True):
        off = max(apart(x[actor], y[actor]) for x, y in zip(a[0], b[0], strict=True))
        same = not weights or a[1] == b[1]
        stage.check(name, off == 0. and same, f'joints {off}, weights {"equal" if same else "differ"}')

    with Session(out/'profile', 'empty.bsn', log='replay.log', port=port, size=SMALL) as editor:
        stage = Stage(editor, folder)
        editor.open('acting.bsn', 'acting', 2)
        before = look(stage)
        editor.op('performance.load', history=True, entity='Actor0', json=json.dumps(SCORE))
        editor.op('hand.wrist', history=True, entity='Actor0', side='left', flexion=20.)
        editor.op('face.set', history=True, entity='Actor0', weights='BrowDown=0.4')
        editor.measure(10)
        first = look(stage)
        stage.check('the score moves the actor', max(apart(x['Actor0'], y['Actor0']) for x, y in zip(before[0], first[0], strict=True)) > .1)
        compare(stage, 'the other actor is left alone', before, first, 'Actor1', False)
        compare(stage, 'a second pass', first, look(stage))
        exported = stage.read('performance.export', entity='Actor0')
        stage.check('export gives the same score', exported == json.loads(json.dumps(SCORE)))
        document = stage.document()
        editor.client.call('save_scene')
        editor.client.call('open_scene', path='scenes/empty.bsn')
        editor.open('acting.bsn', 'acting', 2)
        editor.measure(10)
        stage.check('the document is the same after closing and opening', stage.document() == document)
        compare(stage, 'the scene is the same after closing and opening', first, look(stage))
        for level in ('low', 'mid', 'high', 'cinematic'):
            editor.op('lod.set', history=False, entity='Actor0', mode=level)
            wait_level(stage, level)
            now = look(stage)
            off = [apart(x['Actor0'], y['Actor0']) for x, y in zip(first[0], now[0], strict=True)]
            # Grips are fitted to the skin of the level, so hands on a prop may move by some millimetres.
            stage.check(f'{level} detail plays the same', max(o for o, f in zip(off, FRAMES) if f <= 20) == 0. and max(off) < .02, off)
        checks.update(stage.checks)
    with Session(out/'profile', 'empty.bsn', log='replay2.log', port=port, size=SMALL) as editor:
        stage = Stage(editor, folder)
        editor.open('acting.bsn', 'acting', 2)
        editor.measure(10)
        compare(stage, 'the scene is the same after a restart', first, look(stage))
        checks.update(stage.checks)
    return checks


def faces(out, folder, project, port):
    """Mannequins far from each other, each with a cut and an expression of its own. A cut to one has to look like a scene that opens on it."""
    models, scene = project/'assets/models/canonical', project/'assets/scenes/faces.bsn'
    before = set(models.rglob('*'))
    try:
        with tempfile.TemporaryDirectory() as made:
            # The parts of a face are not in the repository.
            subprocess.run([sys.executable, '-m', 'tools.generators.gen_canonical_v1'], cwd=REPO_ROOT, env=os.environ | dict(JACKDAW_WORKSPACE=made), check=True, capture_output=True)
            shutil.copytree(Path(made)/'demo-project/assets/models/canonical', models, dirs_exist_ok=True)
        return enter(out, folder, port, scene)
    finally:
        # The other checks list the models and search the scenes of the project.
        scene.unlink(missing_ok=True)
        for path in sorted(set(models.rglob('*'))-before, reverse=True):
            path.rmdir() if path.is_dir() else path.unlink()


def enter(out, folder, port, scene):
    looks = dict(first='happy', second='surprised', third='angry', fourth='crying')
    vec = lambda *v: 'glam::Vec3 { x: %.4f, y: %.4f, z: %.4f }' % v
    pieces = ['''#Key
bevy_light::directional_light::DirectionalLight { illuminance: 8000.0 }
bevy_transform::components::transform::Transform { rotation: glam::Quat { x: -0.35, y: 0.35, z: 0.14, w: 0.85 } }''']
    for i, cut in enumerate(looks):
        eye, target = vec(40*i, 1.62, 1.6), vec(40*i, 1.62, 0)
        pieces += [f'''#Actor{i}
jackdaw_scene_types::types::GltfSource {{ path: "{MANNEQUIN}", scene_index: 0 }}
bevy_transform::components::transform::Transform {{ translation: {vec(40*i, 0, 0)} }}
bevy_camera::visibility::Visibility::Inherited''', f'''#Shot{i}
il_teatrino::IlTeatrinoCut {{
 name: "{cut}", duration_frames: 2, start_eye: {eye}, end_eye: {eye}, start_target: {target}, end_target: {target}, start_fov: 14.0, end_fov: 14.0,
}}''']
    scene.write_text(EMPTY+'bevy_ecs::hierarchy::Children [\n'+'\n--\n'.join(pieces)+'\n]\n')
    checks, opened = {}, {}

    def picture(editor, name):
        editor.capture(folder/f'{name}.png', 320, 320)
        return pixels(folder/f'{name}.png')

    with Session(out/'profile', 'empty.bsn', log='faces.log', port=port, size=SMALL) as editor:
        editor.open('faces.bsn', 'first', 0)
        editor.measure(60)
        for i, look in enumerate(looks.values()):
            dress = lambda op, **params: editor.op(f'canonical.{op}', history=True, entity=f'Actor{i}', **params)
            dress('set_quality', quality='midground')
            for part in ('eye', 'mouth', 'nose'):
                dress(f'set_{part}_style', style=dict(nose='straight').get(part, 'standard'))
            dress('set_expression', preset=look, cut='scene')
        editor.measure(30)
        editor.client.call('save_scene')
    for cut in looks:
        with Session(out/'profile', 'empty.bsn', log='faces.log', port=port, size=SMALL) as editor:
            stage = Stage(editor, folder)
            editor.open('faces.bsn', cut, 0)
            # Nothing reports when a mannequin has all its parts.
            editor.measure(90)
            opened[cut] = picture(editor, f'{cut}-opened')
            if cut == 'fourth':
                differ = [int((opened[a] != opened[b]).any(axis=2).sum()) for a in looks for b in looks if a < b]
                stage.check('each expression is another one', min(differ) > 200, differ)
                # Every cut twice, so that each actor also leaves the picture and returns.
                for visit in (1, 2):
                    for other in looks:
                        stage.show(other, 0)
                        seen = int((picture(editor, f'{other}-cut-{visit}') != opened[other]).any(axis=2).sum())
                        stage.check(f'{other}: visit {visit} looks like the opened scene', seen == 0, f'{seen} other pixels')
            checks.update(stage.checks)
    return checks


def place(port, name):
    """Where the running scene has an object."""
    parts = ['bevy_ecs::name::Name', 'bevy_transform::components::global_transform::GlobalTransform', 'jackdaw_scene_types::node_id::SceneNodeId']
    body = json.dumps(dict(jsonrpc='2.0', id=1, method='world.query', params=dict(data=dict(components=parts)))).encode()
    request = urllib.request.Request(f'http://127.0.0.1:{port}/', body, {'Content-Type': 'application/json'})
    found, = [r['components'][parts[1]] for r in json.loads(urllib.request.urlopen(request, timeout=20).read())['result'] if r['components'][parts[0]] == name]
    return found[9:12]


def light(port, name):
    """The values that a directional light has now."""
    parts = ['bevy_ecs::name::Name', 'bevy_light::directional_light::DirectionalLight']
    body = json.dumps(dict(jsonrpc='2.0', id=1, method='world.query', params=dict(data=dict(components=parts)))).encode()
    request = urllib.request.Request(f'http://127.0.0.1:{port}/', body, {'Content-Type': 'application/json'})
    found, = [r['components'][parts[1]] for r in json.loads(urllib.request.urlopen(request, timeout=20).read())['result'] if r['components'][parts[0]] == name]
    return found


def two_cuts(project):
    """The scene of the other checks in its old form, whose tracks name their cut, with a second cut and an object with a clip."""
    text = (project/'assets/scenes/acting.bsn').read_text()
    start = text.index('#', text.rindex('--'))
    cut = text[start:text.rindex(']')].strip()
    assert 'IlTeatrinoCut' in cut and 'name: "acting"' in cut, cut
    second = cut.replace(cut.split()[0], '#Second', 1).replace('name: "acting"', 'name: "second"')
    keys = lambda kind, all: ' [\n'+'\n--\n'.join(f'jackdaw_animation::clip::{kind} {{ time: {t}, value: {v} }}' for t, v in all)+'\n]'
    vec = lambda x: f'glam::Vec3 {{ x: {x}, y: 0.5, z: 0.0 }}'
    transform, children = 'bevy_transform::components::transform::Transform', 'bevy_ecs::hierarchy::Children'
    track = lambda how, all: f'jackdaw_animation::clip::AnimationTrack {{ component_type_path: "{transform}", field_path: "translation", interpolation: jackdaw_animation::clip::Interpolation::{how} }}\n{children}{keys("Vec3Keyframe", all)}'
    # An actor without a track stands in every cut as its model is.
    third = f'''#Actor2
jackdaw_scene_types::types::GltfSource {{ path: "models/rocketbox/v2/Female_Child_01.mid.glb", scene_index: 0 }}
{transform} {{ translation: glam::Vec3 {{ x: 0.0, y: 0.0, z: -0.8 }} }}
bevy_camera::visibility::Visibility::Inherited
il_teatrino::IlTeatrinoPose
il_teatrino::humanoid::IlTeatrinoCharacter {{ avatar: "Female_Child_01", family: "female_child", clip: "walk", lod: "mid" }}'''
    cube = f'''#Cube
{transform} {{ translation: {vec(1.5)} }}
bevy_camera::visibility::Visibility::Inherited
{children} [
#Slide
jackdaw_animation::clip::Clip {{ duration: 2.0 }}
{children} [
#Way
{track('Cubic', [(0.0, vec(1.5)), (0.5, vec(2.5)), (2.0, vec(1.0))])}
]
]'''
    (project/'assets/scenes/two.bsn').write_text(text[:text.rindex(']')].rstrip()+'\n--\n'+second+'\n--\n'+third+'\n--\n'+cube+'\n]\n')


ELSEWHERE = dict(version=3, faceLimits=True, look=[dict(frame=0, at='camera')], tracks=dict(sad=[[0, 1]]), gestures=dict(R=[dict(frame=0, pose='victory')]),
                 grip={**BATON, 'position': [-.1, 1.0, .4]} | dict(holds=[dict(hand='L', start=20)]))


ME = dict(entity='Actor0')


def film(stage, cut):
    return [stage.joints(cut, f) for f in (0, 30, 60, 100)], [(stage.show(cut, f), stage.weights('Actor0'))[1] for f in (0, 60)]


def same(a, b, actors=('Actor0', 'Actor1', 'Actor2')):
    return a[1] == b[1] and all(apart(x[n], y[n]) == 0. and x[n]['settings'] == y[n]['settings'] for x, y in zip(a[0], b[0], strict=True) for n in actors if n in x or n in y)


def state(stage, cut):
    return stage.read('cut.get', cut=cut)


def changed_lines(a, b):
    """The lines that differ between two documents."""
    a, b = (json.loads(d).get('source', d) if d.startswith('{') else d for d in (a, b))
    lines = difflib.unified_diff(a.replace('\\n', '\n').splitlines(), b.replace('\\n', '\n').splitlines(), lineterm='', n=0)
    return [line[:300] for line in list(lines)[2:] if line[0] in '+-']


def report(said):
    """What an operator reports, from the answer to its call."""
    return json.loads(json.loads(said)['reports'][0])


def refused(stage, op, why, /, **params):
    try:
        said = stage.editor.op(op, **params)
    except RuntimeError as e:
        said = str(e)
    stage.check(f'{op} says: {why}', why in said, said[:300])


def cuts(out, folder, project, port):
    """What one cut changes must not reach the other one, whatever changes it."""
    checks = {}
    two_cuts(project)
    me = ME
    # The document comes inside JSON.
    names_cut = r'cut: \\*"\w'
    both = ('acting', 'second')

    def start(log):
        editor = Session(out/'profile', 'empty.bsn', log=log, port=port, size=SMALL)
        return editor, Stage(editor, folder)

    editor, stage = start('cuts.log')
    with editor:
        editor.open('two.bsn', 'acting', 2)
        document = stage.document()
        # Undo comes one step before the first edit, so the scene that was opened is there.
        stage.check('no track names a cut after opening an old scene', 'CutSettings' in document and not re.search(names_cut, document))
        before = film(stage, 'acting')
        stage.history('undo')
        old = stage.document()
        stage.check('the move is one undo step', 'CutSettings' not in old and re.search(names_cut, old))
        stage.check('and changes nothing that is seen', same(before, film(stage, 'acting')))
        stage.history('redo')
        stage.check('and can be redone', stage.document() == document and same(before, film(stage, 'acting')))
        stage.show('second', 0)
        stage.check('nobody is in the second cut', not any(n['shown'] for n in state(stage, 'second')['nodes'] if n['name'] in ('Actor0', 'Actor1')))
        refused(stage, 'face.set', 'not in the active cut second', **me, weights='JawOpen=0.5')
        changes = {'nodes': {'Actor0': {'shown': True, 'track': dict(start=[0, 0, 0], end=[.3, 0, .3], start_sec=0, end_sec=4),
                                        'character': dict(clip='wave', performance=ELSEWHERE, contacts='foot.L=0.1,0.1,0'), 'pose.bone_overrides': 'head=0,25,0'},
                             'Actor2': {'track': dict(start=[-.5, 0, 0], end=[-.5, 0, .4], end_sec=2), 'character.contacts': 'hand.L=0.2,0.9,0.3'}, 'Cube': {'clip.name': 'Slide'}}, 'cut': dict(notes='the other one')}
        print_of = state(stage, 'second')['fingerprint']
        first = film(stage, 'acting')
        old = stage.document()
        refused(stage, 'cut.change', 'has changed since', cut='second', changes=json.dumps(changes), expect='0'*16)
        refused(stage, 'cut.change', 'there is no field shoes', cut='second', changes=json.dumps({'nodes': {'Actor0': {'shown': False, 'character.shoes': 1}}}))
        stage.check('a refused change writes nothing', stage.document() == old)
        editor.op('cut.change', history=True, cut='second', changes=json.dumps(changes), expect=print_of)
        new = stage.document()
        there = film(stage, 'second')
        stage.check('one actor differs between two cuts', max(apart(x['Actor0'], y['Actor0']) for x, y in zip(first[0], there[0], strict=True)) > .3)
        stage.check('an actor without a track moves in the cut that gives it one', apart(there[0][1]['Actor2'], there[0][2]['Actor2']) > .1)
        stage.check('and the first cut is as before', same(first, film(stage, 'acting')))
        stage.history('undo')
        stage.check('a change of many things is one undo step', stage.document() == old)
        stage.history('redo')
        stage.check('and is redone', stage.document() == new and same(there, film(stage, 'second')))
        # The same commands as in the other checks, each in one of the two cuts.
        for op, params, frame in [
                ('performance.load', dict(json=json.dumps(SCORE)), 0), ('performance.set_keyframe', dict(channel='JawOpen', frame=12., weight=.4), 0), ('face.set', dict(weights='BrowDown=0.4', blink=True), 0),
                ('face.set_channel', dict(channel='JawOpen', weight=.5), 20), ('face.set_expression', dict(preset='sad'), 20), ('face.set_viseme', dict(viseme='aa'), 20), ('face.blend', dict(mix='happy=0.6'), 60),
                ('face.smile', {}, 0), ('gaze.look', dict(target='point', x=1., y=1., z=2.), 20), ('gaze.limits', dict(up=9.), 0), ('hand.gesture', dict(side='left', gesture='fist'), 20),
                ('hand.finger', dict(side='right', finger='index', base=30.), 0), ('hand.wrist', dict(side='left', twist=40.), 0), ('contact.set', dict(targets='hand.L=0.3,1.2,0.4'), 0),
                ('pose.set_bone', dict(bone='head', rx=20.), 0), ('pose.set_variation', dict(max_deg=5., seed=4), 0), ('animation.set', dict(clip='talk', speed=1.5), 0), ('animation.layer', dict(clip='wave', mask='hand.R'), 0),
                ('performance.reset', dict(region='face'), 0), ('performance.reset', dict(region='left_hand'), 0), ('pose.reset', {}, 0), ('performance.reset', {}, 0)]:
            name = op+(f' {params["region"]}' if 'region' in params else ' lift' if 'lift' in params else '')
            for here, other in (both, both[::-1]):
                stage.show(here, frame)
                # Something to reset.
                before = [('performance.load', dict(json=json.dumps(SCORE))), ('face.set', dict(weights='BrowDown=0.4')), ('hand.wrist', dict(side='left', twist=40.))] if 'reset' in op else []
                for step, more in before:
                    editor.op(step, history=True, **me, **more)
                fixed, was = state(stage, other)['fingerprint'], stage.document()
                editor.op(op, history=True, **me, **params)
                stage.check(f'{name} in {here} leaves {other} alone', state(stage, other)['fingerprint'] == fixed)
                now = stage.document()
                stage.history('undo')
                stage.check(f'{name} in {here} is one undo step', stage.document() == was)
                stage.history('redo')
                stage.check(f'{name} in {here} is redone', stage.document() == now)
                for _ in range(len(before)+1):
                    stage.history('undo')
        stage.show('acting', 0)
        for target, change in (('second', dict(cut='second')), ('scene', dict(cut='scene'))):
            prints = [state(stage, c)['fingerprint'] for c in both]
            editor.op('hand.wrist', history=True, **me, side='right', flexion=12., **change)
            changed = [a != state(stage, c)['fingerprint'] for a, c in zip(prints, both, strict=True)]
            # The second cut has a pose of its own, so the scene does not reach it.
            stage.check(f'cut={target} changes only that', changed == dict(second=[False, True], scene=[True, False])[target], changed)
            stage.history('undo')
        # The head is turned by 25 degrees on screen, and only the scene is meant.
        stage.show('second', 0)
        editor.op('pose.set_bone', history=True, **me, bone='head', rx=10., cut='scene')
        saved = [n for n in state(stage, 'acting')['nodes'] if n['name'] == 'Actor0'][0]['now']['pose']['bone_overrides']
        stage.check('an edit of the scene takes nothing from the cut on screen', np.allclose([float(v) for v in saved.removeprefix('head=').split(',')], [10, 0, 0], atol=1e-3), saved)
        stage.history('undo')
        stage.show('acting', 0)
        # A light without a key goes back to its own values, whichever way its cut is left.
        lamp = lambda cut: (stage.show(cut, 0), light(port, 'Key'))[1]
        own = lamp('second')
        editor.op('cut.change', history=True, cut='acting', changes='{"nodes":{"Key":{"light.start_intensity":123,"light.start_color":"#ff0000"}}}')
        changed = lamp('acting')
        stage.check('a cut changes a light, and not the one in the document', changed['illuminance'] == 123. and changed['color'] != own['color'] and 'illuminance: 8000' in stage.document(), changed)
        editor.client.call('save_scene')
        saved = (project/'assets/scenes/two.bsn').read_text()
        stage.check('and saving now keeps both apart', 'illuminance: 8000' in saved and re.search(r'light\.start_intensity\W+123\b', saved) and re.search(r'light\.start_color\W+ff0000', saved))
        stage.check('and the next cut has it as it was', lamp('second') == own, own)
        stage.show('acting', 0)
        stage.history('undo')
        stage.check('and so has the cut without the change', lamp('acting') == own)
        # Both cuts hold a prop in their own way, and an object follows its clip in one of them.
        editor.op('performance.load', history=True, **me, json=json.dumps(SCORE))
        at = lambda cut, frame: (stage.show(cut, frame), stage.read('grip.inspect', **me))[1]
        a, b = at('acting', 58), at('second', 58)
        stage.check('the prop and its hand differ between the cuts', a['carried_by'] == 'R' and b['carried_by'] != 'R' and b['hands']['L']['touches'] and not a['hands']['L']['touches'], [a['carried_by'], b['carried_by']])
        cut_state = state(stage, 'second')
        cube = [n for n in cut_state['nodes'] if n['name'] == 'Cube']
        stage.check('a cut plays the clip of an object', cube and not cut_state['problems'], cut_state['problems'])
        # Jackdaw plays the clip itself when it is asked to, so both can be compared.
        ours = []
        for t in (0., .3, .5, 1.1, 1.7, 2.):
            stage.show('second', t*30)
            ours.append(place(port, 'Cube'))
        stage.show('acting', 0)
        editor.client.call('select', names=['Cube'])
        for op in ('clip.select', 'clip.play', 'clip.pause'):
            editor.editor_op(op)
            editor.client.call('wait', frames=6)
        theirs = []
        for t in (0., .3, .5, 1.1, 1.7, 2.):
            editor.editor_op('clip.seek', time=t)
            editor.client.call('wait', frames=6)
            theirs.append(place(port, 'Cube'))
        editor.editor_op('clip.stop')
        off = float(np.abs(np.array(ours)-theirs).max())
        stage.check('a curved clip plays as in the timeline', off < 1e-4 and np.ptp(ours, axis=0).max() > 1, (off, ours, theirs))
        for op, why, params in [
                ('cut.apply', 'there is no cut x', dict(name='x')), ('cut.apply', 'which must be', dict(which='middle')), ('cut.record_key', 'there is no cut x', dict(name='x')), ('cut.set_lens', 'there is no cut x', dict(name='x')),
                ('cut.set_lens', 'above 0', dict(start_focal_mm=-1.)), ('cut.set_light_key', 'no single light', dict(entity='x')), ('cut.get', 'there is no cut x', dict(cut='x')), ('cut.change', 'not JSON', dict(changes='{')),
                ('cut.change', 'must be 1 or more', dict(changes='{"cut":{"duration_frames":0}}')), ('cut.change', 'taken', dict(changes='{"cut":{"name":"acting"}}')), ('cut.capture', 'end in .png', dict(path='/tmp/a.jpg')),
                ('cut.capture', 'from 1 to 4096', dict(path='/tmp/a.png', width=0)), ('cut.write_provenance', 'path is missing', {}), ('core.load_scene', 'cannot be loaded', dict(path='/nowhere.json')),
                ('material.set_slot', 'no single node', dict(entity='x', slot='a', value='')), ('pose.set_variation', 'from 0 to', dict(**me, max_deg=500.)), ('character.select', 'no actor x', dict(entity='x')),
                ('canonical.set_slot', 'no single canonical actor', dict(entity='x')), ('canonical.sheen_off', 'no single canonical actor', dict(entity='x')), ('post.set_preset', 'no preset x', dict(preset='x')),
                ('model.inspect', 'end in .json', dict(path='x')), ('performance.sample', 'end in .json', dict(path='x')), ('face.set', 'no cut x', dict(**me, cut='x', weights='JawOpen=1')),
                ('face.set_channel', 'works at the playhead', dict(**me, cut='acting')), ('grip.pick_up', 'works at the playhead', dict(**me, side='right', cut='acting')),
                ('grip.pick_up', 'only known in a cut', dict(**me, side='right', cut='scene')), ('animation.wave', 'works at the playhead', dict(**me, cut='acting')),
                ('pose.set_bone', 'needs the cut on screen', dict(**me, bone='head', relative=False, cut='acting')), ('cut.set_light_key', 'a light follows a cut', dict(entity='Key', cut='scene')),
                ('cut.change', 'as head=x,y,z', dict(changes='{"nodes":{"Actor0":{"pose.bone_overrides":"head=1"}}}'))]:
            stage.show('second', 0)
            refused(stage, op, why, **params)
        films = {c: film(stage, c) for c in both}
        prints = {c: state(stage, c)['fingerprint'] for c in both}
        document = stage.document()
        editor.client.call('save_scene')
        editor.client.call('open_scene', path='scenes/empty.bsn')
        editor.open('two.bsn', 'acting', 2)
        editor.measure(10)
        stage.check('nothing is moved again after saving', stage.document() == document)
        stage.check('both cuts are the same after closing and opening', all(same(films[c], film(stage, c)) and state(stage, c)['fingerprint'] == prints[c] for c in both))
        for c in both:
            stage.show(c, 58)
            editor.capture(folder/f'{c}.png', 600, 600)
        checks.update(stage.checks)
    editor, stage = start('cuts2.log')
    with editor:
        editor.open('two.bsn', 'acting', 2)
        editor.measure(10)
        stage.check('both cuts are the same after a restart', all(same(films[c], film(stage, c)) and state(stage, c)['fingerprint'] == prints[c] for c in both))
        checks.update(stage.checks)
    return checks


def takes(out, folder, project, port):
    """A photo keeps the whole cut as a take, and the take brings all of it back. Clone, erase and duplicate are one step each."""
    try:
        return use_takes(out, folder, project, port)
    finally:
        (project/'assets/scenes/way.bsn').unlink(missing_ok=True)


def use_takes(out, folder, project, port):
    two_cuts(project)
    photos = folder/'photos'
    for old in photos.glob('*'):
        old.unlink()
    photos.mkdir(exist_ok=True)
    checks = {}

    def photo(name, frame=30, **more):
        """The take that the photo went to, and its sidecar."""
        path = photos/f'{name}.png'
        stage.show('acting', frame)
        editor.op('cut.capture', path=str(path), width=480, height=480, **more)
        editor.wait_file(Path(f'{path}.sample.json'), 60)
        editor.measure(5)
        last = report(editor.op('cut.readiness'))['last_photo']
        stage.check(f'photo {name} is reported', last['path'] == str(path), last)
        return last['take'], json.loads(Path(f'{path}.sample.json').read_text())

    def pixels(name):
        return (photos/f'{name}.png').read_bytes()

    def one_step(name, act):
        """What the command gives, undone and done again."""
        old = stage.document()
        said = act()
        editor.measure(3)
        new = stage.document()
        stage.check(f'{name} changes the scene', new != old)
        stage.history('undo')
        stage.check(f'{name} is one undo step', stage.document() == old)
        stage.history('redo')
        stage.check(f'{name} is redone', stage.document() == new)
        return said

    def op(id, **params):
        return editor.op(id, history=True, **params)

    editor = Session(out/'profile', 'empty.bsn', log='takes.log', port=port, size=SMALL)
    stage = Stage(editor, folder)
    with editor:
        editor.open('two.bsn', 'acting', 2)
        op('performance.load', **ME, json=json.dumps(SCORE))
        op('hand.wrist', **ME, side='left', twist=30.)
        op('cut.set_lens', start_focal_mm=60., end_focal_mm=60.)
        op('cut.change', cut='acting', changes=json.dumps({'nodes': {'Key': {'light.start_intensity': 5000, 'light.end_intensity': 5000}, 'Cube': {'clip.name': 'Slide'}}}))
        editor.op('post.portrait')
        first = film(stage, 'acting')
        take, sample = photo('one')
        now = state(stage, 'acting')
        stage.check('a photo makes the first take', take == 1 and now['saved_as'] == 1 and [t['photos'][0]['path'] for t in now['takes']] == [str(photos/'one.png')], (take, now['takes']))
        stage.check('and undo removes the take, not the file', (stage.history('undo'), state(stage, 'acting')['takes'])[1] == [] and (photos/'one.png').exists())
        stage.history('redo')
        stage.check('the photo and its take have the same print', sample['settings'] == stage.read('take.get', cut='acting', take=1)['print'])
        stage.check('unchanged settings go to the same take', photo('two', 60)[0] == 1 and len(state(stage, 'acting')['takes'][0]['photos']) == 2)
        document = stage.document()
        refused(stage, 'cut.capture', 'a photo never replaces a file', path=str(photos/'one.png'), width=64, height=64)
        refused(stage, 'cut.capture', 'a preview replaces only another preview', path=str(photos/'one.png'), width=64, height=64, preview=True)
        editor.capture(photos/'trial.png', 64, 64)
        editor.op('cut.capture', path=str(photos/'trial.png'), width=96, height=96, preview=True)
        editor.measure(60)
        stage.check('a preview may replace a preview', json.loads((photos/'trial.png.sample.json').read_text())['png']['width'] == 96)
        refused(stage, 'cut.capture', 'a photo never replaces a file', path=str(photos/'trial.png'), width=64, height=64)
        stage.check('previews and refusals change nothing', stage.document() == document)

        for name, params in dict(small=dict(cel=True), large=dict(cel=True)).items():
            editor.op('cut.capture', path=str(photos/'set.png'), width=64 if name == 'small' else 96, height=64, preview=True, **params)
            editor.measure(60)
        stage.check('a preview replaces all images of another one', json.loads((photos/'set.png.sample.json').read_text())['cel']['width'] == 96)
        refused(stage, 'cut.capture', 'Use cel again', path=str(photos/'set.png'), width=64, height=64, preview=True)

        # Change something of every kind.
        op('performance.load', **ME, json=json.dumps(ELSEWHERE))
        op('hand.wrist', **ME, side='left', twist=-20.)
        op('cut.set_lens', start_focal_mm=35., end_focal_mm=35.)
        op('cut.change', cut='acting', changes=json.dumps({'cut': {'notes': 'keep me', 'start_eye': [.5, 1.6, 3]}, 'nodes': {
            'Actor1': {'shown': False}, 'Actor0': {'track.start': [.4, 0, .2], 'character.clip': 'walk'}, 'Key': {'light.start_intensity': 900}, 'Cube': {'clip.name': None}}}))
        editor.op('post.off')
        stage.check('then no take has the settings', state(stage, 'acting')['saved_as'] is None)
        second = film(stage, 'acting')
        stage.check('and they are another take', photo('three')[0] == 2)
        loaded = report(one_step('take.load', lambda: op('take.load', take=1)))['loaded']
        stage.check('the take brings back everything', loaded == dict(take=1, kept_as=None, replaced=None, problems=[]), loaded)
        now = state(stage, 'acting')
        stage.check('and its settings are those of the take', now['saved_as'] == 1 and now['cut']['notes'] == 'keep me', (now['saved_as'], now['cut']['notes']))
        stage.check('the film is that of the photo', same(first, film(stage, 'acting')))
        stage.show('acting', 30)
        editor.capture(photos/'again.png', 480, 480)
        stage.check('and the picture has the same pixels', pixels('again') == pixels('one'))
        held = {}
        for n in (1, 2):
            op('take.load', take=n)
            stage.show('acting', 58)
            held[n] = stage.read('grip.inspect', **ME)
        stage.check('a take has the prop and the hand that holds it', held[1]['carried_by'] == 'R' != held[2]['carried_by'], [h['carried_by'] for h in held.values()])
        stage.check('the other take is as it was', same(second, film(stage, 'acting')))

        # The scene changes, and the take does not.
        op('take.load', take=1)
        op('hand.finger', **ME, side='right', finger='index', base=25., cut='scene')
        op('animation.set', entity='Actor1', clip='walk', cut='scene')
        stage.check('a change of the scene reaches the cut', not same(first, film(stage, 'acting')))
        op('take.load', take=1)
        stage.check('but not the take', same(first, film(stage, 'acting')) and state(stage, 'acting')['saved_as'] == 1)

        refused(stage, 'take.retake', 'no take is chosen')
        refused(stage, 'take.load', 'there is no take 9', take=9)
        refused(stage, 'take.load', 'has no takes yet', cut='second', take=1)
        refused(stage, 'take.retake', 'not from both', take=1, scene=True)
        one_step('take.choose', lambda: op('take.choose', take=2))
        op('hand.wrist', **ME, side='right', flexion=15.)
        one_step('take.retake', lambda: op('take.retake'))
        now = state(stage, 'acting')
        stage.check('a retake starts from the chosen take and keeps the work before', now['saved_as'] == 2 and [t['take'] for t in now['takes']] == [1, 2, 3] and not now['takes'][2]['photos'], now['takes'])
        op('take.retake', scene=True)
        now = state(stage, 'acting')
        stage.check('or from the scene, with the same actors in shot', all(set(n['set_here']) <= {'shown'} for n in now['nodes']) and now['lens'] is not None, [n['set_here'] for n in now['nodes']])
        one_step('take.hide', lambda: op('take.hide', take=3))
        op('take.load', take=1)

        # An edit while a photo waits, and the number of a take after undo.
        stage.show('acting', 45)
        document = stage.document()
        editor.op('cut.capture', path=str(photos/'late.png'), width=2048, height=2048)
        op('hand.wrist', **ME, side='right', flexion=7.)
        editor.measure(60)
        said = report(editor.op('cut.readiness'))
        stage.check('an edit cancels a photo that waits', not (photos/'late.png').exists() and 'late.png' in (said['last_error'] or ''), said)
        stage.history('undo')
        stage.check('and leaves nothing behind', stage.document() == document)
        op('hand.wrist', **ME, side='right', flexion=8.)
        n, _ = photo('undone', 45)
        stage.history('undo')
        stage.check('a number is not given out again after undo', photo('next', 45)[0] == n+1, n)
        stage.history('undo')
        stage.history('undo')

        # A cut without a lens gets none from a take that had none.
        stage.show('second', 0)
        op('cut.capture', path=str(photos/'plain.png'), width=64, height=64)
        editor.wait_file(photos/'plain.png.sample.json', 60)
        editor.measure(5)
        op('cut.set_lens', start_focal_mm=80.)
        one_step('taking the lens off', lambda: op('take.load', cut='second', take=1))
        stage.check('a take without a lens takes it off', state(stage, 'second')['lens'] is None)

        # Whole cuts.
        editor.editor_op('entity.tag', entities=state(stage, 'acting')['node_name'], add='wide,night')
        source = state(stage, 'acting')
        one_step('cut.clone', lambda: op('cut.clone', cut='acting'))
        clone = state(stage, 'acting-2')
        stage.check('a clone has the settings and none of the takes and notes', clone['takes'] == [] and clone['cut']['notes'] == '' and clone['nodes'] == source['nodes'] and clone['lens'] == source['lens'])
        stage.check('the labels are copied', stage.document().count('night') == 2, stage.document().count('night'))
        stage.check('the clone plays the same', same(first, film(stage, 'acting-2')))
        op('hand.wrist', **ME, side='left', twist=5., cut='acting-2')
        stage.check('changing it leaves the first alone', state(stage, 'acting')['fingerprint'] == source['fingerprint'])
        refused(stage, 'cut.clone', 'taken', cut='acting', name='second')
        stage.show('acting-2', 0)
        said = report(one_step('cut.erase', lambda: op('cut.erase', cut='acting-2')))
        stage.check('erasing shows the next cut', said['active'] == 'second', said)
        stage.check('and the cut is gone', 'acting-2' not in stage.document())
        said = report(one_step('erasing a cut with takes', lambda: op('cut.erase', cut='acting')))
        stage.check('erasing names the files that stay', said['takes'] == 3 and str(photos/'one.png') in said['photos_kept'], said)
        stage.history('undo')
        stage.check('undo brings its takes back, and the files stayed', [t['take'] for t in state(stage, 'acting')['takes']] == [1, 2, 3] and (photos/'one.png').exists())

        # An actor with its settings.
        copy = report(one_step('character.duplicate', lambda: op('character.duplicate', entity='Actor0', offset='0,0,-1')))['name']
        nodes = {n['name']: n for n in state(stage, 'acting')['nodes']}
        stage.check('a copy of an actor is in shot, and stands beside it', nodes[copy]['shown'] and nodes[copy]['set_here'].keys() == nodes['Actor0']['set_here'].keys() and np.isclose(nodes[copy]['now']['track']['start'][2]-nodes['Actor0']['now']['track']['start'][2], -1), copy)
        stage.history('undo')
        op('take.load', take=1)
        document = stage.document()
        editor.client.call('save_scene')
        checks.update(stage.checks)
    editor = Session(out/'profile', 'empty.bsn', log='takes2.log', port=port, size=SMALL)
    stage = Stage(editor, folder)
    with editor:
        editor.open('two.bsn', 'acting', 2)
        editor.measure(10)
        # Jackdaw leaves the default visibility out of a file.
        other = [line for line in changed_lines(document, stage.document()) if 'Visibility::Inherited' not in line]
        stage.check('everything is there after a restart', not other, other)
        op('take.load', take=2)
        stage.check('a take can be loaded after a restart', same(second, film(stage, 'acting')))
        op('take.load', take=1)
        stage.check('and so can the first', same(first, film(stage, 'acting')))
        # A pose that is in no take. The photo says so if the actor is in shot.
        editor.op('canonical.apply_pose_json', entity='Actor1', json='{"id": "still"}')
        for n, frame in ((1, 90), (2, 91)):
            op('take.load', take=n)
            stage.show('acting', frame)
            said = editor.op('cut.capture', path=str(photos/f'pose{n}.png'), width=64, height=64)
            editor.wait_file(photos/f'pose{n}.png.sample.json', 60)
            editor.measure(5)
            stage.check('a pose outside of takes is named' if n == 1 else 'but not of someone who is not in shot', ('Actor1' in said) == (n == 1), said[:300])
        # A way of the actor itself, which the cut does not have. `search` looks at every scene, so it goes again below.
        text = (project/'assets/scenes/two.bsn').read_text()
        old = 'start: glam::Vec3 { x: 0.0, y: 0.0, z: 0.0 }'
        (project/'assets/scenes/way.bsn').write_text(text.replace(old, old.replace('x: 0.0', 'x: 0.25')))
        editor.client.call('save_scene')
        editor.open('way.bsn', 'acting', 2)
        op('cut.change', cut='acting', changes=json.dumps({'nodes': {'Actor0': {'track.start': None, 'track.end': None}}}))
        copy = report(op('character.duplicate', entity='Actor0', offset='0,0,-1'))['name']
        starts = {n['name']: n['now']['track']['start'] for n in state(stage, 'acting')['nodes'] if n['shown'] and 'track' in n['now']}
        stage.check('a copy moves the way of the actor itself', starts['Actor0'] == [.25, 0, 0] and starts[copy] == [.25, 0, -1], starts)
        checks.update(stage.checks)
    return checks


def pixels(path):
    with Image.open(path) as picture:
        return np.asarray(picture.convert('RGB')).astype(int)


def differences(a, b):
    """The pixels that differ between two complete exports of the same frames: file, column, row and both colours."""
    one, two = (encode.read(f) for f in (a, b))
    assert [f['file'] for f in one['frames']] == [f['file'] for f in two['frames']]
    found = {}
    for name in [f['file'] for f in one['frames']]:
        x, y = pixels(a/name), pixels(b/name)
        rows, columns = np.nonzero((x != y).any(axis=2))
        if len(rows):
            found[name] = [(int(c), int(r), x[r, c].tolist(), y[r, c].tolist()) for r, c in list(zip(rows, columns))[:20]], len(rows)
    return found


def setting(folder):
    """What an export was made from, without its pictures."""
    all = json.loads((folder/'sequence.json').read_text())
    return {**all, 'frames': [{k: f[k] for k in ('file', 'frame', 't', 'camera', 'levels')} for f in all['frames']]}


def export(out, folder, project, port):
    """Frames for a video are the same pictures as photos, and a folder without `.partial` is always complete."""
    two_cuts(project)
    folder = Path(tempfile.mkdtemp(prefix=time.strftime('%Y%m%d-%H%M%S-'), dir=folder))
    checks, size = {}, 480

    def start(log):
        editor = Session(out/'profile', 'empty.bsn', log=log, port=port, size='1500x1700')
        return editor, Stage(editor, folder)
    editor, stage = start('export1.log')
    with editor:
        editor.open('two.bsn', 'acting', 2)
        editor.measure(10)
        part = dict(cut='acting', width=size, height=size)
        # The nodes get lasting ids with the first save, and the settings of a cut name them.
        editor.client.call('save_scene')

        def wait(what, seconds=60):
            for _ in range(seconds*5):
                if what(now := editor.exported()):
                    return now
                time.sleep(.2)
            raise TimeoutError(now)
        refused(stage, 'cut.export_stop', 'no export is running')
        refused(stage, 'cut.export', 'there is no cut nobody', cut='nobody')
        refused(stage, 'cut.export', 'from 0 to 120', cut='acting', to=121)
        refused(stage, 'cut.export', 'must not be after', cut='acting', **{'from': 9}, to=3)
        refused(stage, 'cut.export', 'from 1 to 4096', cut='acting', width=5000)
        stage.show('second', 12)
        document, t = stage.document(), editor.measure()['t']
        said = editor.export(folder/'one', size, size, cut='acting', **{'from': 40, 'to': 59})
        stage.check('every frame is there', said['frames'] == 20 and len(encode.read(folder/'one')['frames']) == 20 and not (folder/'one.partial').exists(), said)
        print(f"{said['frames']} frames in {said['seconds']} s", flush=True)
        now = editor.measure()
        stage.check('the playhead goes back', (now['cut'], now['t']) == ('second', t), now)
        stage.check('no take is made, and the scene is as before', stage.document() == document and state(stage, 'acting')['takes'] == [])
        editor.export(folder/'two', size, size, cut='acting', **{'from': 40, 'to': 59})
        hashes = lambda name: [f['sha256'] for f in encode.read(folder/name)['frames']]
        stage.check('a repeated export is the same, byte for byte', hashes('one') == hashes('two') and setting(folder/'one') == setting(folder/'two'), differences(folder/'one', folder/'two'))
        moving = len(set(hashes('one')))
        stage.check('every frame is another picture', moving == 20, moving)
        for frame in (55, 40, 47):
            stage.show('acting', 119-frame)
            stage.show('acting', frame)
            editor.capture(folder/f'photo-{frame}.png', size, size)
            stage.check(f'frame {frame} is what a photo shows', (pixels(folder/f'photo-{frame}.png') == pixels(folder/f'one/{frame:04}.png')).all())
        refused(stage, 'cut.export', 'never replaces', path=str(folder/'one'))

        # While it runs.
        stage.show('acting', 0)
        editor.op('cut.export', path=str(folder/'edited'), **part)
        wait(lambda n: n['done'] >= 2)
        for op, more in [('cut.export', {}), ('cut.apply', dict(name='second')), ('cut.goto_end', {}), ('animation.play', {}), ('canonical.apply_pose_json', dict(entity='Actor0', json='{"id": "still"}')), ('cut.capture', dict(path=str(folder/'no.png'), preview=True))]:
            refused(stage, op, 'frames are being exported', **more)
        stage.check('a refusal does not stop it', editor.exported()['state'] == 'running')
        editor.op('cut.change', history=True, cut='acting', changes='{"cut":{"notes":"while it runs"}}')
        done = editor.exported()['done']
        wait(lambda n: n['state'] != 'running' or n['done'] >= done+2)
        stage.check('nor does a note', editor.exported()['state'] == 'running', editor.exported())
        stage.history('undo')
        editor.op('hand.wrist', history=True, **ME, side='right', flexion=9., cut='acting')
        end = wait(lambda n: n['state'] != 'running')
        left = sorted(p.name for p in (folder/'edited.partial').iterdir())
        why = json.loads((folder/'edited.partial/stopped.json').read_text())
        stage.check('an edit stops it and says why', end['state'] == 'stopped' and 'edited during the export' in why['reason'], why)
        stage.check('the frames so far stay, and nothing looks complete', left == [f'{i:04}.png' for i in range(why['done'])]+['stopped.json'] and not (folder/'edited').exists(), left)
        try:
            encode.encode(folder/'edited.partial', folder/'edited.mp4')
            stage.check('no video is made of them', False)
        except ValueError as e:
            stage.check('no video is made of them', 'not a complete export' in str(e), e)
        stage.history('undo')
        editor.op('cut.export', path=str(folder/'stopped'), **part)
        wait(lambda n: n['done'] >= 1)
        end = report(editor.op('cut.export_stop'))
        stage.check('it can be stopped', end['state'] == 'stopped' and (folder/'stopped.partial/stopped.json').exists() and stage.document() == document, end)

        # A camera that follows an actor on its way.
        follow = {'lens': {'follow_entity': 'Actor0'}, 'nodes': {'Actor0': {'track': {'start': [-.45, 0, 0], 'end': [1.5, 0, .5]}}}}
        editor.op('cut.change', history=True, cut='acting', changes=json.dumps(follow))
        editor.export(folder/'follow', size, size, cut='acting', **{'from': 58, 'to': 61})
        stage.show('acting', 60)
        editor.measure(6)
        editor.capture(folder/'follow.png', size, size)
        eyes = [f['camera']['eye'][0] for f in encode.read(folder/'follow')['frames']]
        stage.check('a camera that follows an actor moves with it', eyes == sorted(set(eyes)) and (pixels(folder/'follow.png') == pixels(folder/'follow/0060.png')).all(), eyes)
        stage.history('undo')

        # A cut of one frame, whose end is somewhere else.
        editor.op('cut.change', history=True, cut='second', changes='{"cut":{"duration_frames":1,"end_eye":[1,1.5,2.4]}}')
        editor.export(folder/'single', size, size, cut='second')
        editor.op('cut.apply', name='second', which='end')
        editor.measure(4)
        editor.capture(folder/'end.png', size, size)
        stage.check('a cut of one frame shows its end', (pixels(folder/'end.png') == pixels(folder/'single/0000.png')).all())
        stage.history('undo')

        # The buttons, in the project of the scene.
        exports = project/'exports/two'
        old = set(exports.glob('*'))
        stage.show('second', 0)
        editor.op('cut.change', history=True, cut='second', changes='{"cut":{"duration_frames":3}}')
        editor.editor_op('window.open', window_id='il_teatrino.panel')
        editor.client.call('wait', frames=30)
        mouse = Mouse(stage, port, ('Cuts',))
        lines = lambda words: any(words in r[0] for r in mouse.labels())
        mouse.open('Export')
        mouse.press('Export frames')
        wait(lambda n: n['state'] == 'complete')
        editor.client.call('wait', frames=6)
        new = set(exports.glob('*'))-old
        stage.check('the button exports to a new folder and says where', len(new) == 1 and len(encode.read(*new)['frames']) == 3 and lines('Exported 3 frames of second'), new)
        screenshot(project/'window/export.png')
        stage.history('undo')
        mouse.press('Export frames')
        mouse.press('Export frames')
        stage.check('a second press is refused with a reason', lines('frames are being exported') and lines('Exporting second'))
        mouse.press('Stop export')
        editor.client.call('wait', frames=6)
        stage.check('the other button stops it', editor.exported()['state'] == 'stopped' and lines('The export of second stopped'), editor.exported())
        made = encode.encode(folder/'one', folder/'one.mp4', 240)
        stage.check('the frames make a video', (made['nb_read_frames'], made['height'], made['avg_frame_rate']) == ('20', 240, '30/1'), made)
        checks.update(stage.checks)

    # Another session.
    editor, stage = start('export2.log')
    with editor:
        editor.open('two.bsn', 'acting', 2)
        editor.measure(10)
        editor.export(folder/'again', size, size, cut='acting', **{'from': 40, 'to': 59})
        found = differences(folder/'one', folder/'again')
        print('Another session:', found or 'every pixel is equal', flush=True)
        stage.check('another session has the same cameras, settings and files', setting(folder/'one') == setting(folder/'again'))
        stage.check('and the same pixels', not found, found)
        checks.update(stage.checks)
    return checks


def order(out, folder, project, port):
    """The order of the cuts is one undo step and in no take, playing all goes through it, and other programs can read the timeline."""
    import opentimelineio as otio
    two_cuts(project)
    folder = Path(tempfile.mkdtemp(prefix=time.strftime('%Y%m%d-%H%M%S-'), dir=folder))
    checks, small = {}, dict(width=160, height=160)
    editor = Session(out/'profile', 'empty.bsn', log='order1.log', port=port, size='1500x1700')
    stage = Stage(editor, folder)
    listed = lambda: report(editor.op('cut.list'))
    names = lambda: [c['cut'] for c in listed()['cuts']]
    change = lambda cut, **fields: editor.op('cut.change', history=True, cut=cut, changes=json.dumps(dict(cut=fields)))
    with editor:
        editor.open('two.bsn', 'acting', 2)
        editor.measure(10)
        editor.client.call('save_scene')
        document = stage.document()
        stage.check('an old scene has its cuts by name, and nothing is written', names() == ['acting', 'second'] and stage.document() == document and 'CutOrder' not in document)
        editor.op('cut.capture', path=str(folder/'photo.png'), **small)
        editor.wait_file(folder/'photo.png.sample.json', 60)
        editor.measure(5)
        before, document = state(stage, 'acting'), stage.document()
        for why, params in [('give its new place', {}), ('give its new place', dict(to=1, by=1)), ('already there', dict(to=1)), ('number 1 of 2, and cannot go there', dict(by=-1)), ('cannot go there', dict(to=3)), ('there is no cut nobody', dict(cut='nobody', to=1))]:
            refused(stage, 'cut.move', why, **{'cut': 'acting', **params})
        said = report(editor.op('cut.move', history=True, cut='second', to=1))
        stage.check('a cut is moved', names() == ['second', 'acting'] and [c['cut'] for c in said['cuts']] == names() and said['cuts'][1]['starts_at_frame'] == 121, said)
        after = state(stage, 'acting')
        stage.check('its take still counts', (after['saved_as'], after['fingerprint']) == (1, before['fingerprint']) and before['saved_as'] == 1, after['saved_as'])
        moved = stage.document()
        stage.history('undo')
        stage.check('one undo takes it back', stage.document() == document and names() == ['acting', 'second'])
        stage.history('redo')
        stage.check('and redo brings it again', stage.document() == moved and names() == ['second', 'acting'])
        editor.op('cut.clone', history=True, cut='second')
        stage.check('a clone comes right behind the first', names() == ['second', 'second-2', 'acting'], names())
        stage.history('undo')
        stage.check('in one undo step', stage.document() == moved)
        editor.op('cut.clone', history=True, cut='second')
        editor.op('cut.erase', history=True, cut='second-2')
        stage.check('erasing shows the next one in the order', editor.measure()['cut'] == 'acting')
        stage.history('undo')
        stage.history('undo')

        # Short cuts, because software rendering is slow. Each has a camera of its own.
        change('second', duration_frames=12, end_eye=[1, 1.5, 2.4])
        change('acting', duration_frames=9, end_eye=[-1, 1.7, 2.6])
        editor.op('cut.clone', history=True, cut='second', name='still')
        change('still', duration_frames=1)
        editor.op('cut.move', history=True, cut='still', to=3)
        editor.client.call('save_scene')
        refused(stage, 'animation.play_all', 'there is no cut nobody', **{'from': 'nobody'})

        def film(**params):
            """The cuts that were seen while all of them played."""
            seen, start = [], time.monotonic()
            editor.op('animation.play_all', **params)
            while (now := listed())['play_all']:
                active, = [c['cut'] for c in now['cuts'] if c['active']]
                if not seen or seen[-1] != active:
                    seen.append(active)
                if time.monotonic()-start > 90:
                    raise TimeoutError(now)
            return seen, editor.measure()
        seen, now = film()
        stage.check('all cuts play in their order, and stop at the end', seen == ['second', 'acting', 'still'] and (now['cut'], now['t']) == ('still', 1), (seen, now['cut'], now['t']))
        document = stage.document()
        editor.op('cut.create_from_camera', history=True, name='view')
        eye = state(stage, 'view')['cut']['start_eye']
        stage.history('undo')
        stage.check('through the camera of each cut', np.allclose(eye, [1, 1.5, 2.4], atol=1e-4) and stage.document() == document, eye)
        stage.check('or from one of them on', film(**{'from': 'acting'})[0] == ['acting', 'still'])
        editor.op('animation.play_all')
        editor.op('animation.pause')
        editor.client.call('wait', frames=4)
        first = editor.measure()['t']
        stage.check('Pause stops it', listed()['play_all'] is None and editor.measure(8)['t'] == first)
        editor.op('animation.play_all')
        editor.op('animation.play')
        editor.client.call('wait', frames=40)
        now = editor.measure()
        stage.check('and Play alone stays in its cut', (now['cut'], now['t']) == ('second', 1), (now['cut'], now['t']))
        editor.op('animation.pause')

        # The timeline.
        refused(stage, 'cut.export_otio', 'end in .otio', path=str(folder/'film.txt'))
        exports = project/'exports/two'
        editor.op('cut.export', cut='second', **small)
        refused(stage, 'animation.play_all', 'frames are being exported')
        for cut in ('acting', 'still'):
            while editor.exported()['state'] == 'running':
                time.sleep(.2)
            editor.op('cut.export', cut=cut, **small)
        while editor.exported()['state'] == 'running':
            time.sleep(.2)
        stage.show('acting', 3)
        path = folder/'my films/film.otio'
        said = report(editor.op('cut.export_otio', path=str(path)))
        stage.check('every cut has its frames', said['without_frames'] == [] and (said['cuts'], said['frames']) == (3, 22), said)
        refused(stage, 'cut.export_otio', 'never replaces a file', path=str(path))
        read = otio.adapters.read_from_file(str(path))
        clips = list(read.find_clips())
        stage.check('another program reads the cuts in their order', [c.name for c in clips] == ['second', 'acting', 'still'] and [c.duration().value for c in clips] == [12, 9, 1] and clips[0].duration().rate == 30)
        stage.check('and one after the other', [c.range_in_parent().start_time.value for c in clips] == [0, 12, 21])
        files = [Path(path.parent/c.media_reference.target_url_for_image_number(i)).resolve() for c in clips for i in range(int(c.duration().value))]
        stage.check('and finds every frame', len(files) == 22 and all(f.is_file() and f.is_relative_to(exports) for f in files), files[:2])
        made = encode.encode(path, folder/'film.mp4')
        stage.check('they make one film', made['nb_read_frames'] == '22', made)
        change('acting', end_fov=30)
        said = report(editor.op('cut.export_otio', path=str(folder/'later.otio')))
        stage.check('a cut that was changed is named', said['without_frames'] == [dict(cut='acting', reason='it was changed since its last export')], said)
        clips = list(otio.adapters.read_from_file(str(folder/'later.otio')).find_clips())
        stage.check('and has no frames in the timeline', [c.media_reference.is_missing_reference for c in clips] == [False, True, False])
        stage.history('undo')

        # The buttons.
        stage.show('acting', 0)
        editor.editor_op('window.open', window_id='il_teatrino.panel')
        editor.client.call('wait', frames=30)
        mouse = Mouse(stage, port, ('Cuts',))
        lines = lambda words: any(words in r[0] for r in mouse.labels())
        row = lambda: [r[0] for r in sorted(mouse.labels(), key=lambda r: r[1]) if r[0] in ('second', 'acting', 'still')]
        document = stage.document()
        mouse.press('Later')
        editor.client.call('wait', frames=6)
        stage.check('Later moves the active cut, also in the panel', names() == row() == ['second', 'still', 'acting'], (names(), row()))
        mouse.press('Later')
        editor.client.call('wait', frames=6)
        stage.check('and says why it cannot', lines('cannot go there'))
        mouse.press('Earlier')
        editor.client.call('wait', frames=6)
        stage.check('Earlier moves it back', names() == row() == ['second', 'acting', 'still'])
        stage.history('undo')
        stage.history('undo')
        stage.check('each press is one undo step', stage.document() == document)
        old = set(exports.glob('*.otio'))
        mouse.open('Export')
        mouse.press('Export timeline')
        editor.client.call('wait', frames=6)
        new = set(exports.glob('*.otio'))-old
        stage.check('the button writes a new timeline and says where', lines('The timeline is in') and lines(new and next(iter(new)).name) and len(new) == 1 and len(list(otio.adapters.read_from_file(str(*new)).find_clips())) == 3, new)
        change('still', end_fov=33)
        mouse.press('Export timeline')
        editor.client.call('wait', frames=6)
        stage.check('and which cuts have no frames', lines('Without frames: still: it was changed since its last export'))
        stage.history('undo')
        mouse.press('Play all')
        stage.check('the panel says what plays', lines('Playing all cuts:'))
        screenshot(project/'window/order.png')
        while listed()['play_all']:
            editor.client.call('wait', frames=5)
        stage.check('and nothing is written', stage.document() == document)
        stage.show('acting', 0)
        editor.op('animation.play_all', **{'from': 'acting'})
        mouse.press('Later')
        editor.client.call('wait', frames=6)
        stage.check('moving a cut stops it', listed()['play_all'] is None)
        checks.update(stage.checks)
    editor = Session(out/'profile', 'empty.bsn', log='order2.log', port=port, size=SMALL)
    stage = Stage(editor, folder)
    with editor:
        editor.open('two.bsn', 'acting', 2)
        stage.check('the order is there after a restart', names() == ['second', 'acting', 'still'], names())
        checks.update(stage.checks)
    return checks


def compare(out, folder, project, port):
    """Two takes side by side, takes whose scene or files changed, and settings for other cuts after a list. By MCP and with the mouse."""
    two_cuts(project)
    folder = Path(tempfile.mkdtemp(prefix=time.strftime('%Y%m%d-%H%M%S-'), dir=folder))
    for old in (project/'photos/two').glob('*'):
        old.unlink()
    editor = Session(out/'profile', 'empty.bsn', log='compare.log', port=port, size='1500x1700')
    stage = Stage(editor, folder)
    change = lambda target, **all: editor.op('cut.change', history=True, cut=target, changes=json.dumps(all))

    def photo(name, frame):
        stage.show('acting', frame)
        editor.op('cut.capture', path=str(folder/f'{name}.png'), width=240, height=160)
        editor.wait_file(folder/f'{name}.png.sample.json', 60)
        editor.measure(5)

    def brp(method, **params):
        body = json.dumps(dict(jsonrpc='2.0', id=1, method=method, params=params)).encode()
        answer = json.loads(urllib.request.urlopen(urllib.request.Request(f'http://127.0.0.1:{port}/', body, {'Content-Type': 'application/json'}), timeout=20).read())
        return answer['result'] if 'result' in answer else answer

    def files():
        """What the check of the files finds, once it is done."""
        editor.op('take.check', files=True)
        for _ in range(200):
            found = report(editor.op('take.check'))['files']
            if found['state'] == 'done':
                return found['takes']
            editor.client.call('wait', frames=5)
        raise TimeoutError('the check of the files')

    with editor:
        editor.open('two.bsn', 'acting', 2)
        editor.measure(10)
        refused(stage, 'take.compare', 'no take is chosen')
        refused(stage, 'take.check', 'the cut has no takes yet')
        photo('a30', 30)
        photo('a60', 60)
        change('acting', cut=dict(end_fov=20), nodes=dict(Actor0={'character.clip': 'wave', 'character.face': 'smile=1'}))
        photo('b60', 60)
        photo('b90', 90)
        editor.op('cut.set_lens', history=True, start_focal_mm=80., end_focal_mm=80.)
        photo('c10', 10)
        refused(stage, 'take.compare', 'name two different takes', a=2, b=2)
        refused(stage, 'take.compare', 'there is no take 9', a=1, b=9)
        refused(stage, 'take.compare', 'must end in .png', a=1, b=2, path=str(folder/'both.jpg'))
        document = stage.document()

        # Compare.
        both = folder/'new/both.png'
        said = report(editor.op('take.compare', a=1, b=2, path=str(both)))
        rows = {(d['node'], d['setting']): (d['a'], d['b']) for d in said['differences']}
        stage.check('it finds what differs, and nothing else', set(rows) == {(None, 'cut.end_fov'), ('Actor0', 'character.clip'), ('Actor0', 'character.face')} and rows['Actor0', 'character.clip'] == ('idle', 'wave'), rows)
        stage.check('and photos of the same frame', said['same_frame'] and [(said[k]['photo'], said[k]['frame']) for k in 'ab'] == [(str(folder/'a60.png'), 60), (str(folder/'b60.png'), 60)], said)
        joined = np.asarray(Image.open(both).convert('RGB'))
        left, right = (np.asarray(Image.open(folder/f'{n}60.png').convert('RGB')) for n in 'ab')
        stage.check('one picture has both', joined.shape == (160, 488, 3) and np.array_equal(joined[:, :240], left) and np.array_equal(joined[:, 248:], right) and not np.array_equal(left, right), joined.shape)
        refused(stage, 'take.compare', 'never replaces a file', a=1, b=2, path=str(both))
        said = report(editor.op('take.compare', a=1, b=3))
        stage.check('it says that frames differ', not said['same_frame'] and any('different ones' in n for n in said['notes']) and 'path' not in said, said['notes'])
        said = report(editor.op('take.check'))
        stage.check('nothing has changed yet', [t['changed'] for t in said['scene']] == [[]]*3 and said['files'] is None, said)
        stage.check('comparing and checking change nothing', stage.document() == document)

        # The files.
        found = files()
        stage.check('the files are as they were', [(t['changed'], t['unknown']) for t in found] == [([], [])]*3, found)
        assets = json.loads((folder/'a30.png.sample.json').read_text())['assets']
        name = next(n for n, a in assets.items() if a['role'] == 'clip')
        file = project/'assets'/name
        original = file.read_bytes()
        try:
            file.write_bytes(original+b'\0')
            found = files()
            stage.check('a changed file is named', any(name in w and 'was changed' in w for w in found[0]['changed']), found)
        finally:
            file.write_bytes(original)
        old = folder/'b90.png.sample.json'
        text = old.read_text()
        old.write_text(json.dumps({k: v for k, v in json.loads(text).items() if k != 'models'}))
        found = files()
        stage.check('an old photo says what it does not know', found[1]['changed'] == [] and 'another model since b90.png' in ' '.join(found[1]['unknown']), found)
        old.write_text(text)
        source = 'jackdaw_scene_types::types::GltfSource'
        actor = next(r for r in brp('world.query', data=dict(components=[source, 'bevy_ecs::name::Name'])) if r['components']['bevy_ecs::name::Name'] == 'Actor2')
        path = actor['components'][source]['path']
        brp('world.mutate_components', entity=actor['entity'], component=source, path='.path', value='models/other.glb')
        found = files()
        stage.check('another model is named', all(any('Actor2 has the model models/other.glb' in w for w in t['changed']) for t in found), found)
        brp('world.mutate_components', entity=actor['entity'], component=source, path='.path', value=path)
        editor.measure(20)

        # Settings for other cuts.
        change('second', cut=dict(end_fov=44), nodes=dict(Actor0={'shown': True, 'character.clip': 'talk'}, Actor1={'shown': True, 'character.face': 'smile=0.5'}))
        editor.op('cut.clone', history=True, cut='second', name='third')
        change('third', nodes=dict(Actor0={'character.clip': 'wave'}))
        stage.show('acting', 0)
        takes = {c: state(stage, c)['takes'] for c in ('acting', 'second', 'third')}
        document = stage.document()
        ask = dict(cut='acting', settings=json.dumps(dict(cut=['end_fov'], nodes=dict(Actor0=['character.clip'], Actor1=['character.face']))))
        listed = report(editor.op('cut.spread', **ask))
        rows = [(r['cut'], r['node'], r['setting'], r['old'], r['new'], r['from_the_scene']) for r in listed['changes']]
        wanted = [('second', None, 'cut.end_fov', 44, 20, False), ('second', 'Actor0', 'character.clip', 'talk', 'wave', False), ('second', 'Actor1', 'character.face', 'smile=0.5', '', True),
                  ('third', None, 'cut.end_fov', 44, 20, False), ('third', 'Actor1', 'character.face', 'smile=0.5', '', True)]
        stage.check('the list has every old and new value', rows == wanted and not listed['done'] and listed['cuts'] == 2, rows)
        stage.check('and changes nothing', stage.document() == document)
        refused(stage, 'cut.spread', 'something changed since the list', **ask, confirm='0123456789abcdef')
        refused(stage, 'cut.spread', 'something changed since the list', **ask, to='second', confirm=listed['confirm'])
        change('third', cut=dict(start_fov=50))
        refused(stage, 'cut.spread', 'something changed since the list', **ask, confirm=listed['confirm'])
        stage.history('undo')
        stage.check('a refusal changes nothing', stage.document() == document)
        done = report(editor.op('cut.spread', history=True, **ask, confirm=listed['confirm']))
        editor.measure(3)
        now = {c: {n['name']: n['now']['character'] for n in state(stage, c)['nodes'] if n['name'] in ('Actor0', 'Actor1')} for c in ('acting', 'second', 'third')}
        stage.check('with the code it is done', done['done'] and now['second'] == now['third'] and [now[c]['Actor0']['clip'] for c in now] == ['wave']*3 and now['second']['Actor1']['face'] == '' and state(stage, 'third')['cut']['end_fov'] == 20, now)
        stage.check('no take is touched', {c: state(stage, c)['takes'] for c in takes} == takes)
        after = stage.document()
        stage.history('undo')
        stage.check('it is one undo step', stage.document() == document)
        stage.history('redo')
        stage.check('and is redone', stage.document() == after)
        refused(stage, 'cut.spread', 'have these settings already', **ask)
        stage.history('undo')

        # The window.
        editor.op('take.choose', history=True, cut='acting', take=1)
        editor.op('take.load', history=True, cut='acting', take=2)
        document = stage.document()
        editor.client.call('select', names=['Actor0'])
        editor.editor_op('window.open', window_id='il_teatrino.compare')
        editor.client.call('wait', frames=40)
        mouse = Mouse(stage, port, ('Takes of ',), 1000)
        shows = lambda *words: all(any(w in r[0] for r in mouse.labels()) for w in words)

        def wait(*words):
            for _ in range(60):
                if shows(*words):
                    return True
                editor.client.call('wait', frames=5)
            return False

        def picture(name):
            # What is new is drawn a few frames later.
            editor.client.call('wait', frames=10)
            path = project/'window'/f'compare-{name}.png'
            screenshot(path)

        images = lambda: brp('world.query', data=dict(components=['bevy_ui::widget::image::ImageNode', Mouse.NODE]))
        stage.check('the window compares the good take with the current one', wait('Chosen: Take 1, frame 60', 'Take 2, frame 60') and shows('Actor0 character.clip: idle | wave'), [r[0] for r in mouse.labels()])
        sizes = [r['components'][Mouse.NODE]['size'] for r in images()]
        stage.check('with both pictures', len([s for s in sizes if s[0] > 300 and abs(s[0]/s[1]-1.5) < .02]) == 2, sizes)
        picture('takes')
        # The takes of each side stand above its picture.
        _, x, below, wide, _ = mouse.find('Right')
        right = x-wide/2
        mouse.press('Take 3', below, right)
        stage.check('another take is a click', wait('Take 3, frame 10', 'show different ones'))
        mouse.press('Take 2', below, right)
        wait('Take 2, frame 60')
        mouse.press('Save side by side')
        stage.check('the button writes the picture and says where', wait('Both photos are in') and (project/'photos/two/acting-takes-1-2-1.png').is_file())
        stage.check('so far nothing is written to the scene', stage.document() == document)
        mouse.press('Choose take 2')
        stage.check('a take is chosen below its picture', wait('Chosen: Take 2') and wait('Choose take 1'))
        stage.history('undo')
        wait('Chosen: Take 1')
        mouse.press('List changes')
        stage.check('the list needs a setting', wait('Choose a setting first'))
        mouse.press('Camera at the end')
        mouse.press('Actor0 character.clip')
        mouse.press('List changes')
        stage.check('and a cut', wait('Choose a cut to change first'))
        mouse.press('All cuts')
        mouse.press('List changes')
        stage.check('then it shows what would change', wait('second: Actor0 character.clip: talk -> wave', 'Change all 3') and stage.document() == document, [r[0] for r in mouse.labels()])
        picture('spread')
        mouse.press('Change all 3')
        editor.client.call('wait', frames=10)
        stage.check('and one more click does it', state(stage, 'second')['cut']['end_fov'] == 20 and not shows('Change all 3'))
        stage.history('undo')
        stage.check('as one undo step', stage.document() == document)
        mouse.press('List changes')
        wait('Change all 3')
        change('second', cut=dict(start_fov=51))
        mouse.press('Change all 3')
        stage.check('an old list is refused with the reason', wait('something changed since the list') and state(stage, 'second')['cut']['end_fov'] == 44)
        stage.history('undo')

        # The marks.
        wait('Take 1, frame 60')
        stage.check('a take of this scene has no mark', not shows('Scene changed'))
        editor.client.call('apply_bsn', source='#Stone\nbevy_transform::components::transform::Transform\n')
        stage.check('a take from before a scene change says so', wait('Scene changed: other objects of the scene were added'), [r[0] for r in mouse.labels()])
        picture('changed')
        said = report(editor.op('take.check'))
        loaded = report(editor.op('take.load', history=True, take=1))['loaded']['problems']
        stage.check('with the words of loading it', said['scene'][0]['changed'] == loaded != [], (said['scene'], loaded))
        stage.history('undo')
        editor.editor_op('window.open', window_id='il_teatrino.panel')
        editor.client.call('wait', frames=40)
        mouse = Mouse(stage, port, ('Cuts',))
        stage.check('the panel marks the takes', wait('Take 1, 2 photos, scene changed', 'Take 3, scene changed'), [r[0] for r in mouse.labels()])
        mouse.press('Check files')
        stage.check('and checks their files', wait('The files of all photos are as they were'))
        picture('panel')
    return stage.checks


def files(out, folder, project, port):
    """Labels, notes with ticks, a contact sheet, and a clean-up that only takes away what nothing uses. By MCP and with the mouse."""
    import opentimelineio as otio
    two_cuts(project)
    folder = Path(tempfile.mkdtemp(prefix=time.strftime('%Y%m%d-%H%M%S-'), dir=folder))
    # The project of this profile only has files of these checks.
    for kind in ('photos', 'exports'):
        shutil.rmtree(project/kind, ignore_errors=True)
    editor = Session(out/'profile', 'empty.bsn', log='files.log', port=port, size='1500x1700')
    stage = Stage(editor, folder)
    small = dict(width=240, height=160)
    listed = lambda **params: report(editor.op('cut.list', **params))['cuts']
    names = lambda **params: [c['cut'] for c in listed(**params)]
    notes = lambda cut='acting': state(stage, cut)['cut']['notes']
    everything = lambda: sorted(str(p.relative_to(project)) for p in project.rglob('*') if p.is_file() and p.parent.name != 'window')

    def photo(cut, frame=0, **more):
        """A photo with a name of its own in the photos folder."""
        stage.show(cut, frame)
        path = Path(report(editor.op('cut.capture', **small, **more))['path'])
        editor.wait_file(Path(f'{path}.sample.json'), 60)
        editor.measure(5)
        return path

    def exported(cut, **more):
        path = Path(report(editor.op('cut.export', cut=cut, width=64, height=64, **more))['folder'])
        until(lambda now: now['state'] != 'running')
        assert editor.exported()['state'] == 'complete', editor.exported()
        return path

    def until(there):
        for _ in range(300):
            if there(editor.exported()):
                return
            time.sleep(.1)
        raise TimeoutError(editor.exported())

    def one_step(name, act):
        old = stage.document()
        said = act()
        new = stage.document()
        stage.history('undo')
        back = stage.document() == old
        stage.history('redo')
        stage.check(f'{name} is one undo step', new != old and back and stage.document() == new)
        return report(said)

    with editor:
        editor.open('two.bsn', 'acting', 2)
        editor.op('cut.clone', history=True, cut='second', name='still')
        editor.op('cut.change', history=True, cut='still', changes='{"cut":{"duration_frames":2}}')
        editor.op('cut.change', history=True, cut='acting', changes='{"cut":{"duration_frames":4}}')
        editor.op('cut.change', history=True, cut='second', changes='{"cut":{"duration_frames":3,"beat":"Arrival"}}')
        first = photo('acting')

        # Labels and search.
        said = one_step('a label', lambda: editor.op('cut.label', history=True, cut='acting', add='roof'))
        editor.op('cut.label', history=True, cut='still', add='roof')
        editor.op('cut.label', history=True, cut='still', add='night')
        stage.check('cuts are found by label and text', said['labels'] == ['roof'] and names(label='roof') == ['acting', 'still'] and names(label='roof', text='ACT') == ['acting'] and names(text='arrival') == ['second'] and names(label='none') == [])
        stage.check('places and frames are those of the film', [(c['place'], c['starts_at_frame']) for c in listed(label='night')] == [(3, 7)], listed(label='night'))
        for why, params in [('name a label', {}), ('already', dict(add='roof')), ('a tag is ASCII letters', dict(add='two words')), ('has no label', dict(remove='x'))]:
            refused(stage, 'cut.label', why, cut='acting', **params)
        stage.check('a label and a take do not touch', state(stage, 'acting')['saved_as'] == 1)

        # Notes.
        editor.op('cut.change', history=True, cut='acting', changes=json.dumps(dict(cut=dict(notes='Slower here'))))
        one_step('a line to tick', lambda: editor.op('cut.note', history=True, cut='acting', add='fix the hand', frame=2))
        editor.op('cut.note', history=True, cut='acting', add='look up')
        said = one_step('a tick', lambda: editor.op('cut.note', history=True, cut='acting', tick=2))
        stage.check('it is in the text of the note', notes() == 'Slower here\n[x] fix the hand @2\n[ ] look up' and said['ticks'][0] == dict(line=2, done=True, text='fix the hand', frame=2), (notes(), said))
        for why, params in [('use one of', {}), ('line 1 has no tick', dict(tick=1)), ('line 9 has no tick', dict(remove=9)), ('from 0 to 3', dict(add='x', frame=4)), ('frame needs add', dict(tick=2, frame=1)), ('needs words', dict(add=' '))]:
            refused(stage, 'cut.note', why, cut='acting', **params)
        stage.check('a tick makes no take look old', state(stage, 'acting')['saved_as'] == 1)

        # Files that are used, and files that are not.
        editor.op('cut.change', history=True, cut='second', changes='{"cut":{"end_fov":30}}')
        kept = photo('second', 1)
        editor.op('take.choose', history=True, cut='second')
        editor.op('cut.change', history=True, cut='second', changes='{"cut":{"end_fov":50}}')
        lost = photo('second', 1)
        stage.history('undo')
        trial = first.with_name('trial.png')
        editor.op('cut.capture', path=str(trial), preview=True, cel=True, **small)
        editor.wait_file(Path(f'{trial}.sample.json'), 60)
        old, pinned = exported('acting'), exported('still')
        timeline = Path(report(editor.op('cut.export_otio'))['path'])
        newer = [exported('acting'), exported('still')]
        # So many frames that it cannot end before it is stopped.
        document = stage.document()
        editor.op('cut.change', history=True, cut='acting', changes='{"cut":{"duration_frames":3000}}')
        editor.op('cut.export', cut='acting', width=64, height=64)
        until(lambda now: now['done'] > 0)
        end = report(editor.op('cut.export_stop'))
        stopped = Path(end['folder'])
        stage.history('undo')
        stage.check('a long export is stopped halfway', end['state'] == 'stopped' and 0 < end['done'] < 3000 and (stopped/'stopped.json').is_file(), end)
        stage.check('and the scene is as before', stage.document() == document)
        mine = project/'photos/two/my own.png'
        mine.write_bytes(first.read_bytes())
        editor.client.call('save_scene')
        clip = next(c for c in otio.adapters.read_from_file(str(timeline)).find_clips() if c.name == 'acting')
        stage.check('a line with a frame is a marker', [(m.name, m.color, m.marked_range.start_time.value) for m in clip.markers] == [('fix the hand', 'GREEN', 2)], clip.markers)

        # The contact sheet.
        before = everything()
        said = report(editor.op('cut.contact_sheet', columns=2))
        sheet = Path(said['path'])
        picture = Image.open(sheet).convert('RGB')
        stage.check('the sheet has every cut in its order', [(t['cut'], t['take'], t['photo'] and Path(t['photo'])) for t in said['tiles']] == [('acting', 1, first), ('second', 1, kept), ('still', None, None)], said)
        stage.check('and it is the only new file', sorted(set(everything())-set(before)) == [str(sheet.relative_to(project))] and picture.width == 12+2*332, picture.size)
        refused(stage, 'cut.contact_sheet', 'never replaces a file', path=str(sheet))
        refused(stage, 'cut.contact_sheet', 'from 1 to 20', columns=0)

        # The clean-up.
        document, before = stage.document(), everything()
        said = report(editor.op('files.list'))
        found = {Path(t['path']).name: t['why'] for t in said['unused']}
        # The old export of still is in the timeline, and so is that of acting. Another scene names nothing.
        stage.check('it lists what nothing uses, and nothing else', set(found) == {lost.name, 'trial.png', stopped.name}, found)
        timeline.unlink()
        before = everything()
        said = report(editor.op('files.list'))
        found = {Path(t['path']).name: t['why'] for t in said['unused']}
        stage.check('without the timeline, old exports are in the list', set(found) == {lost.name, 'trial.png', stopped.name, old.name, pinned.name} and newer[0].name in found[old.name], found)
        stage.check('a list changes nothing', everything() == before and stage.document() == document)
        refused(stage, 'files.clean', 'confirm is missing')
        refused(stage, 'files.clean', 'something changed since the list', confirm='0123456789abcdef')
        # Another scene of the project uses the photo now.
        other = project/'assets/scenes/other.bsn'
        other.write_text(json.dumps(dict(path=str(lost))))
        refused(stage, 'files.clean', 'something changed since the list', confirm=said['confirm'])
        said = report(editor.op('files.list'))
        stage.check('a photo that another scene names is used', lost.name not in {Path(t['path']).name for t in said['unused']})
        other.unlink()
        # Another scene with the same folders could have takes that are not saved.
        twin = project/'assets/scenes/twin/two.bsn'
        twin.parent.mkdir(exist_ok=True)
        twin.write_text('x')
        refused(stage, 'files.list', 'has the same folders for photos and exports')
        shutil.rmtree(twin.parent)
        said = report(editor.op('files.list'))
        editor.op('files.clean', confirm=said['confirm'])
        gone = lambda f: Path(f).name.startswith((lost.name, 'trial.png')) or {stopped.name, old.name, pinned.name} & set(Path(f).parts)
        there = lambda f: f.replace('/two/', '/.trash/two/', 1) if gone(f) else f
        stage.check('exactly these files are in the trash', everything() == sorted(map(there, before)), sorted(set(everything()) ^ set(map(there, before))))
        stage.check('photos of takes and the last exports are there', all(p.exists() for p in [first, kept, mine, sheet, *newer]) and stage.document() == document)
        stage.check('then nothing is unused', report(editor.op('files.list'))['unused'] == [])
        refused(stage, 'files.empty_trash', 'something changed since the list', confirm=said['confirm'])
        other.write_text(str(lost))
        said = report(editor.op('files.list', trash=True))
        stage.check('what is used again stays out of it', sorted(Path(p).name for p in said['used_again']) == [lost.name, f'{lost.name}.sample.json'] and not any(lost.name in t['path'] for t in said['trash']), said['used_again'])
        other.unlink()
        said = report(editor.op('files.list', trash=True))
        inside = [f for f in everything() if '.trash' in f]
        stage.check('the trash is listed', sorted(str(Path(t['path']).relative_to(project)) for t in said['trash']) == inside, said)
        editor.op('files.empty_trash', confirm=said['confirm'])
        stage.check('and only the trash is emptied', everything() == [f for f in before if not gone(f)] and not (project/'photos/.trash').exists())

        # The panel.
        stage.show('acting', 0)
        editor.editor_op('window.open', window_id='il_teatrino.panel')
        editor.client.call('wait', frames=30)
        mouse = Mouse(stage, port, ('Cuts',))
        shows = lambda *words: all(any(w in r[0] for r in mouse.labels()) for w in words)

        def row():
            """The buttons of the cuts, between the search and the name. The selected node can have the same name."""
            rows = mouse.labels()
            top, end = (next(r[2] for r in rows if r[0] == label) for label in ('Find', 'Name'))
            return [r[0] for r in rows if top < r[2] < end and r[0] in ('acting', 'second', 'still')]

        def wait(*words):
            for _ in range(60):
                if shows(*words):
                    return True
                editor.client.call('wait', frames=5)
            return False

        def write(label, words, enter=True):
            """Type into the field beside a label."""
            _, x, y, wide, _ = mouse.find(label)
            mouse.click(x+wide/2+60, y)
            for key in words:
                # A space and the Shift of the next key in one slow frame would lose the space.
                mouse.do('type', key)
                mouse.settle()
            if enter:
                mouse.do('key', 'Return')
            editor.client.call('wait', frames=10)

        def picture(name):
            editor.client.call('wait', frames=10)
            path = project/'window'/f'files-{name}.png'
            screenshot(path)

        stage.check('a closed card says what is open', wait('1 of 2 open, 1 label'), [r[0] for r in mouse.labels()])
        mouse.open('Notes and labels')
        stage.check('the panel shows labels and lines to tick', wait('Remove label roof', '[x] fix the hand', '[ ] look up', '@2'), [r[0] for r in mouse.labels()])
        mouse.press('[ ] look up')
        stage.check('a click ticks a line', wait('[x] look up') and notes().endswith('[x] look up'), notes())
        mouse.press('@2')
        editor.client.call('wait', frames=4)
        stage.check('and one goes to its frame', round(editor.measure()['t']*3) == 2)
        write('New line to tick', 'wider @1')
        stage.check('a new line comes from its field', wait('[ ] wider', '@1') and notes().endswith('\n[ ] wider @1'), notes())
        write('New label', 'two words')
        stage.check('a wrong label is refused with the reason', wait('a tag is ASCII letters'))
        for _ in range(9):
            mouse.do('key', 'BackSpace')
        write('New label', 'wet')
        stage.check('a right one is added', wait('Remove label wet'), [r[0] for r in mouse.labels()])
        mouse.press('Remove label roof')
        editor.client.call('wait', frames=6)
        stage.check('and one is removed', next(c for c in listed() if c['cut'] == 'acting')['labels'] == ['wet'], listed())
        picture('panel')
        text = notes()
        # The field of the whole note is one line high. A note with several lines has to survive an edit there.
        _, x, y, *_ = mouse.find('Note of the cut')
        mouse.click(x+300, y+30)
        for key in ('End', 'z', 'Return'):
            mouse.do('key', key)
            mouse.settle()
        editor.client.call('wait', frames=10)
        stage.check('an edit in the note field keeps its lines', notes().replace('z', '') == text and 'z' in notes(), (text, notes()))
        write('Find', 'NIGHT', enter=False)
        stage.check('the search leaves out cuts, but not the active one', wait('2 of 3 cuts') and row() == ['acting', 'still'], row())
        picture('search')
        for _ in range(5):
            mouse.do('key', 'BackSpace')
        editor.client.call('wait', frames=10)
        stage.check('and an empty search shows all', row() == ['acting', 'second', 'still'] and not shows('of 3 cuts'), row())

        # The Compare window.
        editor.op('cut.change', history=True, cut='second', changes='{"cut":{"end_fov":61}}')
        again = photo('second', 2)
        stage.history('undo')
        editor.client.call('save_scene')
        document, before = stage.document(), everything()
        editor.editor_op('window.open', window_id='il_teatrino.compare')
        editor.client.call('wait', frames=40)
        mouse = Mouse(stage, port, ('Takes of ',), 1000)
        mouse.open('Files')
        mouse.press('List unused files')
        stage.check('the window lists unused files', wait(again.name, 'no take has this photo', 'Move 2 files to trash') and everything() == before, [r[0] for r in mouse.labels()])
        stage.check('and offers no delete before its list', not shows('for good'))
        mouse.press('Move 2 files to trash')
        stage.check('one click moves them', (editor.client.call('wait', frames=10), not again.exists() and (project/'photos/.trash/two'/again.name).is_file())[1])
        mouse.press('List trash')
        stage.check('the trash has its own list', wait('Delete 2 files for good'))
        picture('trash')
        mouse.press('Delete 2 files for good')
        editor.client.call('wait', frames=10)
        stage.check('and only then it is emptied', everything() == [f for f in before if again.name not in f], sorted(set(before) ^ set(everything())))
        mouse.open('Contact sheet')
        mouse.press('Make contact sheet')
        stage.check('a sheet is made and shown', wait('two-sheet-2.png') and (project/'photos/two/two-sheet-2.png').is_file())
        picture('sheet')
        stage.check('and nothing of it is in the scene', stage.document() == document)

        # A sheet from before the first save of its scene.
        early = folder/'early.png'
        editor.editor_op('scene.new')
        editor.op('cut.create_from_camera', history=True, name='early')
        editor.op('cut.apply', name='early')
        editor.op('cut.contact_sheet', path=str(early))
        stage.check('a scene without a file shows its sheet', wait('early.png'))
        # Without this scene, the tab of the next one would save to the same file again.
        editor.editor_op('scene.save', path='assets/scenes/early.bsn')
        stage.check('also after its first save', (project/'assets/scenes/early.bsn').is_file() and wait('early.png'))
        editor.open('two.bsn', 'acting', 2)
        editor.client.call('wait', frames=30)
        stage.check('another scene does not', shows('Make contact sheet') and not shows('early.png'))
        editor.client.call('save_scene')
        editor.client.call('open_scene', path='scenes/early.bsn')
        editor.op('cut.apply', name='early')
        stage.check('and the first one shows it again', wait('early.png'))
        picture('early')
        # A folder has the new name, so Jackdaw renames the scene and then cannot save it.
        (project/'assets/scenes/renamed.bsn').mkdir(exist_ok=True)
        try:
            editor.editor_op('scene.save', path='assets/scenes/renamed.bsn')
            said = 'saved'
        except RuntimeError as e:
            said = str(e)
        stage.check('a scene can be renamed without saving', 'saved' != said and (project/'assets/scenes/renamed.bsn').is_dir(), said[:300])
        editor.open('two.bsn', 'acting', 2)
        editor.client.call('wait', frames=30)
        stage.check('its sheet does not go to another scene', not shows('early.png'))
        # Its tab is beside this one, on one side or the other.
        for _ in range(4):
            editor.editor_op('scene.cycle_next')
            editor.client.call('wait', frames=30)
            if '"early"' in stage.document().replace('\\"', '"'):
                break
        editor.op('cut.apply', name='early')
        stage.check('and is there again with its scene', wait('early.png'), [r[0] for r in mouse.labels()])
        picture('renamed')
        shutil.rmtree(project/'assets/scenes/renamed.bsn')
    return stage.checks


def wait_level(stage, level):
    for _ in range(100):
        stage.editor.measure(5)
        if stage.read('face.inspect', entity='Actor0')['lod'] == level:
            return stage.editor.measure(10)
    raise TimeoutError(level)


def screenshot(path):
    """A picture of the whole screen for a person to look at, if ImageMagick is installed."""
    if shutil.which('import'):
        path.parent.mkdir(exist_ok=True)
        subprocess.run(['import', '-window', 'root', str(path)], check=False)


class Mouse:
    """A window of Il Teatrino, found by its labels and used with the pointer of the X server."""
    TEXT, PLACE, NODE = 'bevy_ui::widget::text::Text', 'bevy_ui::ui_transform::UiGlobalTransform', 'bevy_ui::ui_node::ComputedNode'

    def __init__(self, stage, port, titles=('Actor0, frame', 'Select an actor'), wide=0):
        self.stage, self.port, self.titles, self.wide = stage, port, titles, wide
        # Without a window manager, no window has the keyboard.
        ids = subprocess.run(['xdotool', 'search', '--onlyvisible', '--name', '.'], capture_output=True, text=True).stdout.split()
        self.do('windowfocus', '--sync', ids[-1])
        if titles == ('Cuts',) and not wide:
            # The titles of the cards are only as wide as their words, and the window has three fifths of the editor.
            about = subprocess.run(['xdotool', 'getwindowgeometry', '--shell', ids[-1]], capture_output=True, text=True).stdout
            self.wide = .6*int(re.search(r'WIDTH=(\d+)', about)[1])-40

    def rows(self):
        body = json.dumps(dict(jsonrpc='2.0', id=1, method='world.query', params=dict(data=dict(components=[self.TEXT, self.PLACE, self.NODE])))).encode()
        request = urllib.request.Request(f'http://127.0.0.1:{self.port}/', body, {'Content-Type': 'application/json'})
        found = json.loads(urllib.request.urlopen(request, timeout=20).read())['result']
        return [(c['components'][self.TEXT], *c['components'][self.PLACE][4:], *c['components'][self.NODE]['size']) for c in found]

    def labels(self):
        # A window that is being built again has no title for a moment.
        for _ in range(40):
            rows = self.rows()
            # The first line of the window is as wide as its cards.
            if title := next((r for r in rows if r[0].startswith(self.titles)), None):
                break
            self.settle()
        else:
            raise LookupError((self.titles, 'the window is not there', [r[0] for r in rows][:40]))
        # The title of the panel is only as wide as its words.
        self.left = title[1]-title[3]/2
        self.right = self.left+max(title[3], self.wide)
        return sorted([r for r in rows if r[0] and r[3] > 0 and self.left < r[1] < self.right], key=lambda r: (r[2], r[1]))

    def find(self, label, below=0., after=0.):
        """The first one below a height, and with its middle to the right of a place."""
        for _ in range(20):
            if found := [r for r in self.labels() if r[0] == label and r[2] > below and r[1] > after]:
                return found[0]
            self.settle()
        raise LookupError((label, [r[0] for r in self.labels()]))

    def do(self, *args):
        subprocess.run(['xdotool', *map(str, args)], check=True)
        time.sleep(.04)

    def settle(self):
        self.stage.editor.client.call('wait', frames=2)

    def click(self, x, y):
        self.do('mousemove', round(x), round(y))
        self.settle()
        self.do('mousedown', 1)
        self.settle()
        self.do('mouseup', 1)
        self.settle()

    def press(self, label, below=0., after=0.):
        _, x, y, *_ = self.find(label, below, after)
        self.click(x, y)

    def open(self, *cards):
        """Open cards that are closed."""
        for card in cards:
            self.press(card)
            self.stage.editor.client.call('wait', frames=6)

    def type(self, words):
        """One key after the other. In a slow frame, the editor would lose some."""
        for key in words:
            self.do('type', key)
            self.settle()

    def drag(self, label, to, low, high, now, below=0.):
        """Drag a slider from its value to another one."""
        # The value stands in the middle, and a long label makes the slider shorter.
        for _ in range(20):
            row = self.find(label, below)[2]
            # Closed lists have their entries in the same places, and a card that opens moves what is below.
            if found := [r[1] for r in self.labels() if abs(r[2]-row) < 6 and re.fullmatch(r'-?[\d.]+', r[0])]:
                break
            self.settle()
        if not found:
            raise LookupError((label, 'has no slider'))
        right, middle = self.right-6, max(found)
        left = 2*middle-right
        # The value follows the way of the pointer, so the press only has to be on the slider.
        start = min(max(left+(right-left)*(now-low)/(high-low), left+9), right-9)
        way = (right-left)*(to-now)/(high-low)
        self.do('mousemove', round(start), round(row))
        self.settle()
        self.do('mousedown', 1)
        self.settle()
        for part in (.3, .7, 1.):
            self.do('mousemove', round(start+way*part), round(row))
            self.settle()
        self.do('mouseup', 1)
        self.settle()

    def choose(self, label, entry, below=0.):
        y = self.find(label, below)[2]
        x = (self.left+self.right)/2
        self.click(x, y)
        self.stage.editor.client.call('wait', frames=6)
        for _ in range(12):
            # The list hangs over the rows below.
            found = [r for r in self.labels() if r[0] == entry and r[2] > y+8]
            if found:
                self.click(found[0][1], found[0][2])
                self.settle()
                shown = [r[0] for r in self.labels() if abs(r[2]-y) < 6]
                if entry not in shown:
                    raise LookupError((label, entry, 'was not chosen', shown))
                return
            self.do('mousemove', round(x), round(y)+60)
            self.do('click', 5)
            self.settle()
        raise LookupError((label, entry))

    def number(self, label, index, count, value, below=0.):
        """Type into one of the numbers of a row."""
        y = self.find(label, below)[2]
        x = self.left+76+(self.right-6-self.left-76)*(index+.5)/count
        self.click(x, y)
        self.settle()
        self.do('key', 'End', *['BackSpace']*8)
        # xdotool would read a minus as an option.
        self.do('key', *[dict([('-', 'minus'), ('.', 'period')]).get(c, c) for c in str(value)])
        self.settle()
        self.do('key', 'Return')
        self.settle()


def panel(stage, port):
    """Cuts, takes, playhead and note in the Il Teatrino panel, with the mouse and the keyboard."""
    editor, mouse = stage.editor, Mouse(stage, port, ('Cuts',))
    project = editor.project
    editor.open('two.bsn', 'acting', 2)
    editor.editor_op('window.open', window_id='il_teatrino.panel')
    editor.client.call('wait', frames=30)
    for old in (project/'photos/two').glob('*'):
        old.unlink()
    shows = lambda *words: all(any(w in r[0] for r in mouse.labels()) for w in words)

    def wait(words):
        for _ in range(60):
            if shows(words):
                return True
            editor.client.call('wait', frames=5)
        return False

    def picture(name):
        path = project/'window'/f'panel-{name}.png'
        screenshot(path)

    stage.check('the panel asks for a photo', wait('in no take yet'))
    mouse.press('Take photo')
    stage.check('a photo gets a name and makes a take', wait('Take 1') and (project/'photos/two/acting-f000-1.png').exists() and wait('as in take 1'))
    picture('photo')
    frame = lambda: round(editor.measure()['t']*120)
    mouse.press('+ 1 frame')
    mouse.press('+ 1 frame')
    mouse.press('- 1 frame')
    stage.check('the steps move the playhead', frame() == 1, frame())
    editor.op('cut.set_lens', history=True, start_focal_mm=80.)
    stage.check('the panel sees a change', wait('in no take yet'))
    mouse.press('Take photo')
    stage.check('and the next photo is another take', wait('as in take 2'))
    mouse.press('Take 1')
    stage.check('a take is loaded with a click', wait('as in take 1') and state(stage, 'acting')['saved_as'] == 1)
    mouse.press('Choose take')
    stage.check('and chosen', wait('Chosen: Take 1'))
    editor.op('cut.set_lens', history=True, start_focal_mm=20.)
    mouse.press('Retake')
    stage.check('a retake keeps the work before', wait('Take 3, no photo') and wait('as in take 1'))
    mouse.press('Take 3, no photo')
    wait('as in take 3')
    mouse.press('Hide take')
    stage.check('a hidden take leaves the panel', not any(shows('Take 3, no photo') for _ in range(3)) and state(stage, 'acting')['takes'][2]['hidden'])
    # The note is below its title.
    mouse.open('Notes and labels')
    _, x, y, w, h = mouse.find('Note of the cut')
    mouse.click(x-w/2+30, y+h/2+16)
    mouse.do('type', '--delay', '60', 'warmer light')
    editor.client.call('wait', frames=5)
    before = stage.document()
    mouse.do('key', 'Return')
    editor.client.call('wait', frames=6)
    stage.check('Enter writes the note', state(stage, 'acting')['cut']['notes'] == 'warmer light', state(stage, 'acting')['cut']['notes'])
    stage.history('undo')
    stage.check('as one undo step', stage.document() == before)
    stage.history('redo')
    picture('note')
    mouse.press('Clone cut')
    stage.check('a cut is cloned and shown', wait('acting-2') and editor.measure()['cut'] == 'acting-2')
    mouse.press('Retake')
    stage.check('a refused button says why', wait('no take is chosen'))
    picture('refused')
    mouse.press('Erase cut')
    editor.client.call('wait', frames=10)
    stage.check('and erased', editor.measure()['cut'] == 'second' and 'acting-2' not in stage.document())
    # Another name for the cut, with the field and then with the button.
    field = lambda: (lambda x, y, w: mouse.click(x+w/2+200, y))(*mouse.find('Name')[1:4])
    named = lambda: [c['cut'] for c in report(editor.op('cut.list'))['cuts']]
    field()
    mouse.do('key', 'End')
    mouse.settle()
    mouse.type(' night')
    mouse.do('key', 'Return')
    editor.client.call('wait', frames=10)
    stage.check('Enter gives the cut another name', named() == ['acting', 'second night'] and editor.measure()['cut'] == 'second night', named())
    stage.history('undo')
    editor.client.call('wait', frames=6)
    stage.check('undo gives the old one back, and the cut stays on screen', named() == ['acting', 'second'] and editor.measure()['cut'] == 'second' and shows('second, frame'))
    field()
    mouse.do('key', 'End')
    mouse.settle()
    mouse.type('x')
    editor.client.call('wait', frames=4)
    mouse.press('Rename')
    editor.client.call('wait', frames=10)
    stage.check('the button does it too', named() == ['acting', 'secondx'], named())
    field()
    mouse.do('key', 'End')
    for _ in 'secondx':
        mouse.do('key', 'BackSpace')
        mouse.settle()
    mouse.type('acting')
    mouse.do('key', 'Return')
    stage.check('a name that is taken is refused with the reason', wait('cannot be its name') and named() == ['acting', 'secondx'], named())
    picture('taken')
    stage.history('undo')
    mouse.press('acting')
    editor.client.call('wait', frames=6)
    # A window of a usual height, with an actor and its model report.
    ids = subprocess.run(['xdotool', 'search', '--onlyvisible', '--name', '.'], capture_output=True, text=True).stdout.split()
    mouse.do('windowsize', '--sync', ids[-1], 1500, 900)
    editor.client.call('select', names=['Actor0'])
    editor.client.call('wait', frames=20)
    takes = len(state(stage, 'acting')['takes'])
    editor.op('cut.set_lens', history=True, start_focal_mm=70.)
    # Below the panel, the click would land on another window.
    mouse.press('Take photo')
    stage.check('the photo needs no scrolling in a small window with an actor', wait(f'as in take {takes+1}') and len(state(stage, 'acting')['takes']) == takes+1)
    x, y = (mouse.left+mouse.right)/2, 600
    for _ in range(12):
        mouse.do('mousemove', round(x), y)
        mouse.do('click', 5)
        mouse.settle()
    before = stage.document()
    mouse.press('Smile')
    editor.client.call('wait', frames=6)
    stage.check('the panel scrolls to the tools for the actor', stage.document() != before)
    stage.history('undo')
    picture('small')
    for _ in range(12):
        mouse.do('click', 4)
        mouse.settle()
    # What the operator of a button of Jackdaw refuses is said too.
    editor.client.call('select', names=['Cube'])
    editor.client.call('wait', frames=20)
    mouse.press('Next actor')
    editor.client.call('wait', frames=10)
    stage.check('Next actor selects one', wait('Actor0, '))
    editor.client.call('select', names=['Shot'])
    editor.client.call('wait', frames=20)
    stage.check('tools for an actor are only there with one', not shows('Quick keys at the playhead'), [r[0] for r in mouse.labels()])


def layout(out, folder, project, port):
    """The three windows at 640 and at 1000 pixels, in an editor that is 900 high: what has to be in sight, and pictures of every state."""
    checks = {}
    long = 'A very long name of a cut in which the old friend walks slowly to the window'
    for wide, screen in ((640, 1070), (1000, 1670)):
        with Session(out/'profile', 'empty.bsn', log=f'layout{wide}.log', port=port, size=f'{screen}x900') as editor:
            stage = Stage(editor, folder)
            call = editor.client.call
            editor.open('two.bsn', 'acting', 2)
            (project/'photos/two').mkdir(parents=True, exist_ok=True)
            editor.editor_op('window.open', window_id='il_teatrino.panel')
            call('wait', frames=30)
            mouse = Mouse(stage, port, ('Cuts',), wide)

            def picture(name):
                call('wait', frames=20)
                screenshot(project/'window'/f'layout-{wide}-{name}.png')

            def in_sight(*labels):
                """Whether they are inside the window with all their edges."""
                rows = mouse.labels()
                # The tabs of the editor end above the window.
                top = 60
                # The title stands after the arrow of its card.
                left = mouse.left-30
                # The asset browser starts below the window.
                end = next(r[2]-r[4] for r in rows if r[0] == 'Assets')
                inside = lambda r: top <= r[2]-r[4]/2 and r[2]+r[4]/2 < end and left <= r[1]-r[3]/2 and r[1]+r[3]/2 <= mouse.right
                return all(any(r[0] == label and inside(r) for r in rows) for label in labels)

            need = ('Cuts', 'Frame', 'Play', 'Take photo')
            stage.check(f'{wide}: cuts, playhead and photo are in sight', in_sight(*need))
            picture('plain')
            for i in range(3):
                editor.op('cut.set_lens', history=True, start_focal_mm=35.+i*20)
                path = project/f'photos/two/layout-{wide}-{i}.png'
                for end in ('', '.sample.json'):
                    Path(f'{path}{end}').unlink(missing_ok=True)
                editor.op('cut.capture', path=str(path), width=240, height=135)
                editor.wait_file(Path(f'{path}.sample.json'), 60)
                call('wait', frames=5)
            editor.op('cut.create_from_camera', history=True, name=long)
            stage.check(f'{wide}: a long name fits', any(r[0].startswith('A very long') and '...' in r[0] and r[3] < 400 for r in mouse.labels()))
            picture('long')
            editor.op('cut.apply', name='acting', frame=40.)
            call('select', names=['Actor0'])
            call('wait', frames=40)
            stage.check(f'{wide}: so they are with an actor', in_sight(*need, 'acting', 'Take 3'))
            stage.check(f'{wide}: its report is one line, and its problems are in sight', any(r[0] == 'canonical_humanoid, 17 of 17 controls, 2 problems' and r[4] < 20 for r in mouse.labels())
                        and any(r[0].startswith('garments missing') for r in mouse.labels()))
            picture('actor')
            mouse.press('Retake')
            call('wait', frames=6)
            stage.check(f'{wide}: a refusal is in sight and moves nothing', in_sight('Take photo') and any('no take is chosen' in r[0] for r in mouse.labels()))
            picture('refused')
            for i in range(40):
                editor.op('cut.create_from_camera', history=True, name=f'more {i:02}')
            editor.op('cut.apply', name='more 37')
            call('select', names=['Actor0'])
            call('wait', frames=40)
            stage.check(f'{wide}: so they are with many cuts, and the active one is', in_sight(*need, 'more 37'), [r for r in mouse.labels() if r[0] in (*need, 'more 37')])
            picture('many')
            editor.op('cut.apply', name='acting', frame=40.)
            for window, first in (('acting', 'Actor0, frame'), ('compare', 'Takes of acting')):
                editor.editor_op('window.open', window_id=f'il_teatrino.{window}')
                call('wait', frames=60)
                seen = Mouse(stage, port, (first,), wide)
                end = screen*.754
                over = [r for r in seen.labels() if r[2] > 60 and r[1]-r[3]/2 < end < r[1]+r[3]/2]
                stage.check(f'{wide}: nothing of {window} is wider than its window', not over, over)
                picture(window)
            checks.update(stage.checks)
    return checks


def search(out, folder, project, port):
    """Cuts in all saved scenes, by name, beat, note and label, with the mouse and through MCP. No scene is changed, and no work is lost."""
    scenes = project/'assets/scenes'
    text = (scenes/'two.bsn').read_text()
    (scenes/'more').mkdir(exist_ok=True)
    (scenes/'more/rain.bsn').write_text(text.replace('name: "second"', 'name: "storm", beat: "Dawn", notes: "[ ] wet hair @3"'))
    (scenes/'broken.bsn').write_text('#Broken {')
    try:
        return find_cuts(out, folder, project, port, scenes)
    finally:
        # Every later check of files would refuse to call anything unused.
        (scenes/'broken.bsn').unlink()
        shutil.rmtree(scenes/'more')


def find_cuts(out, folder, project, port, scenes):
    with Session(out/'profile', 'empty.bsn', log='search.log', port=port, size='1500x1100') as editor:
        stage = Stage(editor, folder)
        call = editor.client.call
        editor.open('two.bsn', 'acting', 2)
        files = lambda: {str(p): p.read_bytes() for p in scenes.rglob('*.bsn')}
        editor.op('cut.label', history=True, cut='second', add='night')
        call('save_scene')
        disk, document = files(), stage.document()
        ask = lambda **more: report(editor.op('cut.list', all_scenes=True, **more))
        found = lambda said: {(s['scene'], c['cut']) for s in said['scenes'] for c in s['cuts']}
        rain, two = 'assets/scenes/more/rain.bsn', 'assets/scenes/two.bsn'
        said = ask(text='storm')
        stage.check('a cut of a closed scene is found by its name', found(said) == {(rain, 'storm')}, said)
        stage.check('and by its beat and its note', found(ask(text='dawn')) == found(ask(text='WET HAIR')) == {(rain, 'storm')})
        stage.check('and by a label', found(ask(label='night')) == found(ask(text='night')) == {(two, 'second')}, ask(label='night'))
        stage.check('the answer has what the file says', said['scenes'][0]['cuts'][0]['ticks'][0]['text'] == 'wet hair' and said['scenes'][0]['cuts'][0]['duration_frames'] == 121)
        stage.check('a file that cannot be read is named', [b['file'] for b in said['cannot_be_read']] == ['assets/scenes/broken.bsn'], said['cannot_be_read'])
        stage.check('and it says that only saved files count', 'not saved' in said['note'])
        editor.op('cut.label', history=True, cut='acting', add='unsaved')
        stage.check('what is not saved is not found', found(ask(label='unsaved')) == set())
        unsaved = stage.document()
        stage.check('nothing is opened or changed', files() == disk and unsaved != document)

        editor.editor_op('window.open', window_id='il_teatrino.panel')
        call('wait', frames=30)
        mouse = Mouse(stage, port, ('Cuts',))
        shows = lambda *words: all(any(w in r[0] for r in mouse.labels()) for w in words)

        def wait(*words):
            for _ in range(60):
                if shows(*words):
                    return True
                call('wait', frames=5)
            return False

        mouse.press('All scenes')
        _, x, y, wide, _ = mouse.find('Find')
        mouse.click(x+wide/2+60, y)
        mouse.type('storm')
        stage.check('the panel finds it too', wait('1 cut in 1 scene', 'more/rain', 'storm'), [r[0] for r in mouse.labels()])
        stage.check('says that unsaved changes are not searched, and names the broken file', shows('without changes that are not saved', 'broken.bsn cannot be read'))
        screenshot(project/'window/search-all.png')
        mouse.press('storm')
        for _ in range(60):
            call('wait', frames=5)
            if editor.measure()['cut'] == 'storm':
                break
        stage.check('a click opens the scene at that cut', editor.measure()['cut'] == 'storm' and '"storm"' in stage.document().replace('\\"', '"'), editor.measure()['cut'])
        screenshot(project/'window/search-opened.png')
        # The click on the cut took the keyboard from the field.
        mouse.click(x+wide/2+60, y)
        mouse.do('key', 'End')
        for _ in 'storm':
            mouse.do('key', 'BackSpace')
            mouse.settle()
        wait('second')
        mouse.press('second')
        for _ in range(60):
            call('wait', frames=5)
            if editor.measure()['cut'] == 'second':
                break
        stage.check('another click goes back, and the work that was not saved is still there', editor.measure()['cut'] == 'second' and stage.document() == unsaved)
        stage.check('no file was written', files() == disk)
        mouse.press('This scene')
        stage.check('the first button shows this scene again', wait('2 cuts') and not shows('Searched'))
    return stage.checks


def model_text(file, report, loaded):
    """What the panel has to say about a model, worked out from the report of the command line tool."""
    capabilities, lines = report['capabilities'], [f"Model {file}: {report['claim']['kind'] or 'no Il Teatrino tag'}"]
    if verified := [k for k, c in capabilities.items() if c['status'] == 'verified']:
        lines.append(f"Verified: {', '.join(verified)}")
    lines += [f"{k} {c['status']}: {c['evidence']}. {c['fix']}" for k, c in capabilities.items() if c['status'] != 'verified']
    if missing := capabilities['posing']['missing']:
        lines.append(f"Missing controls: {', '.join(missing)}")
    lines += [f"Problem: {p['message']}. {p['fix']}" for p in report['problems']]
    if loaded is None:
        return lines, 'Loaded: no rig bindings.'
    return lines, f"Loaded: {loaded['bound_controls']} of 17 controls, {len(loaded['morph_targets'])} morph targets"


def equal(a, b):
    """The same JSON. The tool reads decimals exactly and the editor does not, so the last digit of one can differ."""
    if isinstance(a, dict) and isinstance(b, dict):
        return a.keys() == b.keys() and all(equal(a[k], b[k]) for k in a)
    if isinstance(a, list) and isinstance(b, list):
        return len(a) == len(b) and all(map(equal, a, b))
    if isinstance(a, float) and isinstance(b, float):
        return abs(a-b) <= 1e-15*max(abs(a), abs(b))
    return type(a) is type(b) and a == b


def models(stage, port):
    """The model report in the panel and from the three commands is the one of `inspect`: for good models, one without a rig and one with errors."""
    editor, project = stage.editor, stage.editor.project
    # The broken model gets its joints a moment later, but plays no clip.
    editor.open('models.bsn', 'models', 1)
    for _ in range(60):
        if editor.measure(5)['rigs'] == 2:
            break
    editor.editor_op('window.open', window_id='il_teatrino.panel')
    mouse = Mouse(stage, port, ('Cuts',))
    document = stage.document()
    # What the file is like, and how many of the 17 controls the scene binds. The mannequin and the crate have no clip, so nothing is bound.
    cases = dict(Actor0=(True, 17), Mannequin=(True, None), Crate=(False, None), Broken=(False, 16))
    for name, (good, bound) in cases.items():
        file = MODELS[name]
        said = subprocess.run(['cargo', 'run', '-q', '--manifest-path', 'tools/Cargo.toml', '--locked', '--bin', 'inspect', '--', '--json', str(project/'assets'/file)],
                              cwd=REPO_ROOT, check=True, capture_output=True, text=True).stdout
        expected = json.loads(said)[0]['report']
        # Without a name, the commands take what is selected.
        editor.client.call('select', names=[name])
        answers = {op: stage.read(f'model.{op}', **more) for op, more in [('inspect', dict(entity=name)), ('capabilities', {}), ('validate', dict(entity=name))]}
        loaded = answers['inspect']['loaded']
        stage.check(f'{name}: inspect says the same as the command line', equal(answers['inspect'], dict(model=file, loaded=loaded, report=expected)))
        stage.check(f'{name}: so does capabilities', equal(answers['capabilities'], dict(model=file, loaded=loaded, capabilities=expected['capabilities'])))
        stage.check(f'{name}: and validate', equal(answers['validate'], dict(model=file, loaded=loaded, passed=good, problems=expected['problems'], needs_scene=expected['needs_scene']))
                    and expected['passed'] == good, answers['validate'])
        stage.check(f'{name}: what the scene has bound', bound == (loaded and loaded['bound_controls']), loaded)
        lines, last = model_text(file, expected, loaded)
        # Without a click, there is one line, and what is wrong.
        count = len([c for c in expected['capabilities'].values() if c['status'] != 'verified'])+len(expected['problems'])
        count += bool(loaded and loaded['missing_controls'])+bool(loaded and loaded['missing_finger_joints'])
        controls = f"{loaded['bound_controls']} of 17 controls" if loaded else 'no rig bindings'
        line = f"{expected['claim']['kind'] or 'no Il Teatrino tag'}, {controls}, {count or 'no'} problem{'' if count == 1 else 's'}"
        for _ in range(60):
            if any(r[0] == line for r in mouse.labels()):
                break
            editor.client.call('wait', frames=5)
        rows = [r[0] for r in mouse.labels()]
        stage.check(f'{name}: the report is one line', line in rows, (line, rows))
        stage.check(f'{name}: with its problems in sight', all(any(p['message'] in r for r in rows) for p in expected['problems'])
                    and all(any(r.startswith(f'{k} ') or f'\n{k} ' in r for r in rows) for k, c in expected['capabilities'].items() if c['status'] != 'verified'), rows)
        if name == 'Actor0':
            stage.check('the whole report waits for a click', not any(r.startswith('Model ') for r in rows))
            mouse.open('Model')
        for _ in range(60):
            shown = next((r[0] for r in mouse.labels() if r[0].startswith('Model ')), '')
            if last in shown and shown.startswith(lines[0]):
                break
            editor.client.call('wait', frames=5)
        stage.check(f'{name}: the panel says it too', shown.startswith('\n'.join([*lines, last])), shown)
        path = project/'window'/f'models-{name}.png'
        screenshot(path)
    codes = [p['code'] for p in stage.read('model.validate', entity='Broken')['problems']]
    stage.check('the errors are the ones that were made', codes == ['missing_resource', 'invalid_controls'], codes)
    refused(stage, 'model.validate', 'no single model with this name', entity='nobody', path='x.json')
    stage.check('and nothing of it is in the scene', stage.document() == document)


MODELS = dict(Actor0='models/rocketbox/v2/Female_Adult_01.mid.glb', Mannequin=MANNEQUIN, Crate='models/checks/crate.gltf', Broken='models/checks/broken.glb')


def model_scene(project):
    """An avatar, the mannequin, a crate without a rig, and an avatar whose head joint has another name and that lacks a texture."""
    checks = project/'assets/models/checks'
    shutil.rmtree(checks, ignore_errors=True)
    checks.mkdir(parents=True)
    source = REPO_ROOT/'tests/assets/models/rocketbox/v2'
    data = (source/'Female_Adult_01.low.glb').read_bytes()
    length = int.from_bytes(data[12:16], 'little')
    doc = json.loads(data[20:20+length])
    next(n for n in doc['nodes'] if n.get('name') == 'head')['name'] = 'skull'
    for image in doc['images'][1:]:
        shutil.copy(source/image['uri'], checks)
    text = json.dumps(doc).encode()
    text += b' '*(-len(text) % 4)
    rest = data[20+length:]
    (checks/'broken.glb').write_bytes(data[:8]+(20+len(text)+len(rest)).to_bytes(4, 'little')+len(text).to_bytes(4, 'little')+data[16:20]+text+rest)
    points = np.array([[0, 0, 0], [.5, 0, 0], [0, .5, 0]], '<f4')
    (checks/'crate.bin').write_bytes(points.tobytes())
    (checks/'crate.gltf').write_text(json.dumps(dict(
        asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(name='crate', mesh=0)], meshes=[dict(primitives=[dict(attributes=dict(POSITION=0))])],
        accessors=[dict(bufferView=0, componentType=5126, count=3, type='VEC3', min=[0, 0, 0], max=[.5, .5, 0])], bufferViews=[dict(buffer=0, byteLength=36)],
        buffers=[dict(uri='crate.bin', byteLength=36)])))
    rocketbox_scene(project, 'models', [ACTORS[0], ('Female_Adult_01', 'idle', (.45, 0., 0.), 'mid', 5)], (0., 1.5, 2.4), (0., 1.25, 0.))
    scene = project/'assets/scenes/models.bsn'
    text = scene.read_text()
    # An avatar without a head is not bound at all, and the name of one would load its other levels of detail too.
    first, second = text.split('#Actor1', 1)
    text = first+'#Broken'+second.replace(MODELS['Actor0'], MODELS['Broken'], 1).replace('avatar: "Female_Adult_01"', 'avatar: ""', 1)
    more = [f'''#{name}
jackdaw_scene_types::types::GltfSource {{ path: "{MODELS[name]}", scene_index: 0 }}
bevy_transform::components::transform::Transform {{ translation: glam::Vec3 {{ x: {x}, y: 0.0, z: -0.6 }} }}
bevy_camera::visibility::Visibility::Inherited''' for name, x in [('Mannequin', -1.2), ('Crate', 1.2)]]
    scene.write_text(text[:text.rindex(']')].rstrip()+'\n--\n'+'\n--\n'.join(more)+'\n]\n')


def window(stage, port):
    editor, mouse = stage.editor, Mouse(stage, port)
    editor.open('acting.bsn', 'acting', 2)
    editor.client.call('select', names=['Actor0'])
    editor.editor_op('window.open', window_id='il_teatrino.acting')
    editor.client.call('wait', frames=30)
    score = lambda: stage.read('performance.export', entity='Actor0')

    def use(name, act, expect):
        """Use a control, look at the score, and undo and redo it."""
        old = stage.document()
        try:
            act()
            editor.client.call('wait', frames=6)
            new = stage.document()
            ok = expect()
            stage.history('undo')
            undone = stage.document() == old
            stage.history('redo')
            stage.check(name, ok and new != old and undone and stage.document() == new, dict(expected=ok, changed=new != old, one_step=undone))
        except (LookupError, RuntimeError, KeyError, TypeError, subprocess.CalledProcessError) as e:
            stage.check(name, False, repr(e)[:400])
        picture(name)

    def picture(name):
        editor.client.call('screenshot', kind='window', path=f'window/{name}.png', max_px=64)

    near = lambda a, b, by=.02: abs(a-b) <= by
    last = lambda k: score()['tracks'][k][-1][1]
    stage.show('acting', 20)
    mouse.choose('Expression', 'happy')
    mouse.drag('Strength', .6, 0, 1, 1.)
    use('Key expression', lambda: mouse.press('Key expression'), lambda: near(last('happy'), .6))
    mouse.choose('Speech', 'aa')
    mouse.drag('Strength', .4, 0, 1, .7, mouse.find('Speech')[2])
    use('Key speech', lambda: mouse.press('Key speech'), lambda: near(last('aa'), .4))
    use('Remove expression key', lambda: mouse.press('Remove expression key'), lambda: 'happy' not in score()['tracks'])
    for card, shape in [('Brows, lids and cheeks', 'BrowInnerUp'), ('Mouth', 'MouthPucker'), ('Jaw and tongue', 'JawOpen'), ('Speech', 'PP')]:
        below = mouse.find('Mouth')[2] if card == 'Speech' else 0
        mouse.press(card, below)
        use(f'Slider {shape}', lambda: mouse.drag(shape, .5, 0, 1, 0., mouse.find(card, below)[2]), lambda: near(last(shape), .5))
        mouse.press(card, below)
    mouse.choose('Look at', 'Actor1: eyes')
    mouse.drag('Head turns', .8, 0, 1, .5)
    mouse.number('Eyes, head', 0, 2, 6)
    use('Key look', lambda: mouse.press('Key look'), lambda: (lambda k: k['at'] == dict(eyes='Actor1') and near(k['head'], .8) and k['ease'] == 6)(score()['look'][-1]))
    use('Remove look key', lambda: mouse.press('Remove look key'), lambda: 'look' not in score())
    mouse.choose('Look at', 'Point below')
    for i, v in enumerate(['0.5', '1.2', '2']):
        mouse.number('Point', i, 3, v)
    use('Key look at a point', lambda: mouse.press('Key look'), lambda: np.allclose(score()['look'][-1]['at'], [.5, 1.2, 2]))
    mouse.press('Move the eyes from there')
    for label, track in [('Both, side', 'gazeX'), ('Both, up', 'gazeY'), ('Left, side', 'gazeXL'), ('Left, up', 'gazeYL'), ('Right, side', 'gazeXR'), ('Right, up', 'gazeYR')]:
        use(f'Slider {label}', lambda: mouse.drag(label, -.5, -1, 1, 0.), lambda: near(last(track), -.5, .04))
    mouse.press('Limits in degrees')
    for label, key, now, to, high in [('Inward', 'in', 35, 20, 60), ('Outward', 'out', 35, 20, 60), ('Up', 'up', 20, 10, 60), ('Down', 'down', 20, 10, 60), ('Converge', 'converge', 1, .5, 1)]:
        use(f'Limit {label}', lambda: mouse.drag(label, to, 0, high, now, mouse.find('Limits in degrees')[2]), lambda: near(score()['eyes'][key], to, high*.02))
    # The rest is further down, so close what is done.
    mouse.press('Eyes and gaze')
    mouse.press('Face')
    mouse.press('Hands')
    hands = mouse.find('Hands')[2]
    mouse.choose('Hand', 'both', hands)
    mouse.choose('Gesture', 'point', hands)
    mouse.drag('Strength', .8, 0, 1, 1., hands)
    mouse.number('Frames', 0, 1, 7, hands)
    use('Key gesture', lambda: mouse.press('Key gesture'), lambda: all(near(k['weight'], .8) and k['ease'] == 7 and k['pose'] == 'point' for k in (score()['gestures'][h][-1] for h in 'LR')))
    use('Remove gesture key', lambda: mouse.press('Remove gesture key'), lambda: 'gestures' not in score() or not any(score()['gestures'].values()))
    mouse.press('Single fingers and wrist')
    mouse.choose('Finger', 'index', hands)
    for i, v in enumerate([20, 30, 10]):
        mouse.number('Bend', i, 3, v, hands)
    mouse.number('Spread, oppose', 0, 2, 5, hands)
    saved = lambda: stage.read('hand.inspect', entity='Actor0')['hands']['L']['offsets_deg']
    use('Set finger', lambda: mouse.press('Set finger'), lambda: np.allclose(saved()['fingers']['index'], [[0, 5, 20], [0, 0, 30], [0, 0, 10]]))
    for i, v in enumerate([15, 5, 20]):
        mouse.number('Wrist', i, 3, v, hands)
    use('Set wrist', lambda: mouse.press('Set wrist'), lambda: saved()['wrist'] is not None and saved()['forearm'] is not None)
    mouse.press('Hands')
    editor.op('performance.load', history=True, entity='Actor0', json=json.dumps(dict(version=2, grip=dict(BATON, position=[0, 1.1, .4]))))
    mouse.press('Grips')
    grips = mouse.find('Grips')[2]
    grip = lambda: score()['grip']
    mouse.choose('Hand', 'right', grips)
    mouse.drag('Strength', .9, 0, 1, 1., grips)
    mouse.number('Approach, leave', 0, 2, 12, grips)
    stage.show('acting', 30)
    use('Pick up', lambda: mouse.press('Pick up'), lambda: grip()['carry'][-1]['by'] == 'R' and near(grip()['holds'][-1]['strength'], .9) and grip()['holds'][-1]['approach'] == 12)
    stage.show('acting', 60)
    use('Hand over', lambda: mouse.press('Hand over'), lambda: grip()['carry'][-1]['by'] == 'L')
    stage.history('undo')
    use('Hand over in front', lambda: mouse.press('Hand over in front'), lambda: grip()['carry'][-1]['by'] == 'L' and 'meet' in grip()['holds'][-1])
    stage.history('undo')
    mouse.choose('Hand', 'left', grips)
    use('Hold in front', lambda: mouse.press('Hold in front'), lambda: grip()['carry'][-1]['by'] == 'R' and 'meet' in grip()['holds'][-1])
    stage.history('undo')
    use('Hand over again', lambda: mouse.press('Hand over'), lambda: grip()['carry'][-1]['by'] == 'L')
    stage.show('acting', 80)
    use('Release', lambda: mouse.press('Release'), lambda: grip()['carry'][-1]['by'] == 'world')
    for i, v in enumerate(['-0.4', '1', '0.5']):
        mouse.number('Move to', i, 3, v, grips)
    mouse.number('Frames', 0, 1, 10, grips)
    stage.show('acting', 95)
    use('Move prop', lambda: mouse.press('Move prop'), lambda: grip()['carry'][-1]['frame'] == 105 and np.allclose(grip()['carry'][-1]['position'], [-.4, 1, .5]))
    mouse.choose('Hand', 'right', grips)
    stage.show('acting', 115)
    use('Hold', lambda: mouse.press('Hold'), lambda: grip()['holds'][-1]['hand'] == 'R')
    old = stage.document()
    mouse.press('Hold')
    stage.check('a refused button says why', any('already holds' in r[0] for r in mouse.labels()) and stage.document() == old)
    picture('refused')


def cast(stage, port):
    """A scene from nothing: two actors, a cut, clips and a prop, without typing a name or JSON."""
    editor, project = stage.editor, stage.editor.project
    editor.editor_op('window.open', window_id='il_teatrino.acting')
    editor.client.call('wait', frames=30)
    # The first line says how the selected actor is in the cut.
    ways = [f'{name}_Adult_01{how}' for name in ('Female', 'Male') for how in (', frame', ' is not in', ' stands still')]
    mouse = Mouse(stage, port, ('Select an actor', 'Choose a cut', *ways))
    lines = lambda: [r[0] for r in mouse.labels()]

    def wait(words, frames=60):
        for _ in range(frames):
            if any(words in line for line in lines()):
                return True
            editor.client.call('wait', frames=5)
        return False

    def step(name, label, expect, below=0.):
        """Press a button, and undo and redo what it did."""
        old = stage.document()
        mouse.press(label, below)
        editor.client.call('wait', frames=20)
        new, ok = stage.document(), expect()
        stage.history('undo')
        editor.client.call('wait', frames=10)
        undone = stage.document() == old
        stage.history('redo')
        editor.client.call('wait', frames=20)
        stage.check(name, ok and new != old and undone and stage.document() == new, dict(expected=ok, changed=new != old, one_step=undone, says=lines()[:3]))
        editor.client.call('screenshot', kind='window', path=f'window/cast-{name}.png', max_px=64)

    def bound():
        """How many actors play. A model takes a while to load."""
        for _ in range(60):
            if (now := editor.measure(5)['bound']) == want:
                break
        return now

    stage.check('the window finds the models of the project', wait('Female_Adult_01'))
    # The first actor comes before there is a cut.
    want = 0
    mouse.choose('Avatar', 'Female_Adult_01')
    step('an actor without a cut', 'Add actor', lambda: '#"Female_Adult_01"' in stage.document().replace('\\"', '"') or '#Female_Adult_01' in stage.document())
    editor.editor_op('view.look_at', eye_x=.4, eye_y=1.45, eye_z=3.2, target_x=.4, target_y=1.1, target_z=0.)
    mouse.press('Put in this cut')
    stage.check('without a cut, the button says so', wait('make a cut first'))
    editor.op('cut.create_from_camera', history=True)
    editor.client.call('select', names=['Female_Adult_01'])
    stage.check('the window says what to do', wait('Press Put in this cut'))
    want = 1
    step('put in cut', 'Put in this cut', lambda: bound() == 1)
    old = stage.document()
    mouse.press('Put in this cut')
    stage.check('twice is refused', wait('plays in this cut already') and stage.document() == old)
    want = 2
    mouse.choose('Avatar', 'Male_Adult_01')
    step('an actor with a cut', 'Add actor', lambda: bound() == 2)
    place = lambda name: next(n for n in state(stage, 'CUT-01')['nodes'] if n['name'] == name)
    stage.check('the actors stand apart', abs(place('Male_Adult_01')['now']['track']['start'][0]-place('Female_Adult_01')['now']['track']['start'][0]) > .6)
    stage.check('the new actor is selected and breathes', wait('Male_Adult_01, frame') and place('Male_Adult_01')['now']['character']['clip'] == 'idle_breathe')
    mouse.choose('Clip', 'listen')
    step('clip', 'Set clip', lambda: place('Male_Adult_01')['set_here'].get('character', {}).get('clip') == 'listen' or place('Male_Adult_01')['now']['character']['clip'] == 'listen')
    step('take out', 'Take out of this cut', lambda: place('Male_Adult_01')['shown'] is False)
    step('put back', 'Put in this cut', lambda: place('Male_Adult_01')['shown'] is True)
    editor.client.call('select', names=['Female_Adult_01'])
    editor.client.call('wait', frames=20)
    # The other cards are longer than the window.
    for card in ('Actor', 'Face', 'Eyes and gaze', 'Grips'):
        mouse.press(card)
    grips = mouse.find('Grips')[2]

    def score():
        try:
            return stage.read('performance.export', entity='Female_Adult_01')
        except RuntimeError as e:
            # Nothing is left once the only prop is gone.
            if 'no performance' not in str(e):
                raise
            return {}

    def turned(degrees):
        """The matrix of a prop's rotation around X, Y and Z."""
        (a, b, c), (d, e, f) = np.cos(np.radians(degrees)), np.sin(np.radians(degrees))
        return np.array([[1, 0, 0], [0, a, -d], [0, d, a]])@np.array([[b, 0, e], [0, 1, 0], [-e, 0, b]])@np.array([[c, -f, 0], [f, c, 0], [0, 0, 1]])

    palms = {}

    def reach(name, frame):
        """What is wrong with the hands of an actor at a frame, and which of them are on the prop."""
        joints = stage.joints('CUT-01', frame)[name]
        grip, all = stage.read('grip.inspect', entity=name), stage.read('contact.inspect', entity=name)['residuals']
        wrong = [f"{r['limb']} {r['residual_m']*1000:.0f} mm" for r in all if r['residual_m'] > .003] + grip['problems']
        on = {side for side in 'LR' if grip['hands'][side]['touches']}
        prop = grip['prop']
        for side in on:
            # Where the palm has the grip point. A hand that carries the prop has no residual, so that has to stay the same.
            at = turned(prop['rotation'])@np.array(grip['grip'][side])+prop['position']
            at = (np.linalg.inv(joints[f'hand.{side}'].reshape(4, 4).T)@np.append(at, 1))[:3]
            key = name, side, grip['grip']['path']
            if f'hand.{side}' in {r['limb'] for r in all}:
                palms.setdefault(key, at)
            if key not in palms or np.abs(at-palms[key]).max() > .003:
                wrong.append(f'the palm {side} has the prop at {at.round(3)}, not {palms.get(key)}')
        return wrong, on

    for prop in ('acting_phone', 'prop_baton'):
        mouse.choose('Prop', prop, grips)
        step(f'add {prop}', 'Add prop', lambda: prop in score()['grip']['path'])
        old = stage.document()
        mouse.press('Add prop')
        stage.check(f'a second prop is refused over {prop}', wait('has a prop already') and stage.document() == old)
        if prop == 'acting_phone':
            step('remove prop', 'Remove prop', lambda: 'grip' not in score())
    stage.show('CUT-01', 25)
    step('pick up', 'Pick up', lambda: score()['grip']['carry'][-1]['by'] == 'R')
    stage.show('CUT-01', 75)
    step('hand over in front', 'Hand over in front', lambda: score()['grip']['carry'][-1]['by'] == 'L')
    for frame, side in ((0, ''), (25, 'R'), (50, 'R'), (62, 'R'), (75, 'L'), (85, 'L'), (100, 'L')):
        wrong, on = reach('Female_Adult_01', frame)
        stage.check(f'the hands reach the prop at frame {frame}, within the limits of the wrists', not wrong and set(side) <= on, (wrong, on))
        editor.capture(stage.folder/f'cast-{frame}.png', 960, 540)
    editor.client.call('save_scene')
    print_of = lambda: (state(stage, 'CUT-01')['fingerprint'], state(stage, 'CUT-01')['problems'])
    new, saved = print_of(), (project/'assets/scenes/empty.bsn').read_text()
    # Opening the same file only goes back to its tab. A copy has to be read.
    (project/'assets/scenes/copy.bsn').write_text(saved)
    editor.open('copy.bsn', 'CUT-01', 2)
    stage.check('the scene is the same after saving and reading it', print_of() == new and new[1] == [], (print_of(), new))
    # The first line of the file names the versions.
    stage.check('and has everything that was saved', json.loads(stage.document())['bsn'].splitlines() == saved.splitlines()[1:])
    # The same without the window, on every body. The second command comes before the first model is there.
    (project/'assets/scenes/bodies.bsn').write_text(EMPTY)
    editor.client.call('open_scene', path='scenes/bodies.bsn')
    editor.editor_op('view.look_at', eye_x=.45, eye_y=1.4, eye_z=3.6, target_x=.45, target_y=1., target_z=0.)
    editor.client.call('wait', frames=10)
    editor.op('cut.create_from_camera', history=True)
    folder = 'models/rocketbox/v2'
    for name in ('Male_Adult_01', 'Female_Child_01'):
        editor.op('character.add', history=True, model=f'{folder}/{name}.mid.glb')
    # As the asset browser does it.
    editor.editor_op('entity.place_gltf', history=True, path=f'{folder}/Male_Child_01.mid.glb', pos_x=1.8, pos_z=0.)
    editor.client.call('wait', frames=30)
    editor.op('cut.add_actor', history=True, entity='Male_Child_01.mid')
    want = 3
    stage.check('three more bodies play', bound() == 3)
    ways = [n['now']['track']['start'][0] for n in state(stage, 'CUT-01')['nodes'] if 'track' in n['now']]
    stage.check('nobody stands in another', len(ways) == 3 and min(abs(a-b) for i, a in enumerate(ways) for b in ways[:i]) > .6, ways)
    for name in ('Male_Adult_01', 'Female_Child_01', 'Male_Child_01.mid'):
        for prop in ('rocketbox/acting_phone', 'canonical/prop_baton'):
            stage.show('CUT-01', 0)
            editor.op('grip.add', history=True, entity=name, path=f'models/{prop}.glb')
            stage.show('CUT-01', 30)
            editor.measure(4)
            editor.op('grip.pick_up', history=True, entity=name, side='right')
            editor.measure(6)
            wrong, on = reach(name, 30)
            stage.check(f'{name} can take {prop}', not wrong and on == {'R'}, (wrong, on))
            editor.op('performance.reset', history=True, entity=name, region='grip')
    for op, params, reason in [('character.add', dict(model='models/canonical/prop_baton.glb'), 'is not an actor'), ('character.add', dict(model='../x.glb'), 'in the project'),
                               ('character.add', dict(model=f'{folder}/Male_Adult_01.mid.glb', clip='fly'), 'has no clip fly'), ('character.add', dict(model=f'{folder}/Male_Adult_01.mid.glb', cut='no'), 'no cut no'),
                               ('grip.add', dict(entity='Male_Adult_01', path=f'{folder}/male/walk.glb'), 'no mesh to hold')]:
        old = stage.document()
        try:
            said = editor.op(op, history=True, **params)
        except RuntimeError as e:
            said = str(e)
        stage.check(f'{op} says why: {reason}', reason in said and stage.document() == old, said[-300:])


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('out', type=Path)
    parser.add_argument('part', choices=['commands', 'scenes', 'replay', 'faces', 'cuts', 'takes', 'export', 'order', 'compare', 'files', 'search', 'layout', 'panel', 'models', 'cast', 'window'])
    parser.add_argument('--port', type=int, default=15740)
    args = parser.parse_args()
    out = args.out.resolve()
    folder = out/'acting'/args.part
    folder.mkdir(parents=True, exist_ok=True)
    project = prepare(out)
    parts = dict(replay=replay, faces=faces, cuts=cuts, takes=takes, export=export, order=order, compare=compare, files=files, search=search, layout=layout)
    if args.part in parts:
        if args.part in ('search', 'layout'):
            two_cuts(project)
        checks = parts[args.part](out, folder, project, args.port)
    else:
        (project/'assets/models/canonical/midground').mkdir(parents=True, exist_ok=True)
        source = REPO_ROOT/'tests/assets'/MANNEQUIN
        (project/'assets'/MANNEQUIN).write_bytes(source.read_bytes())
        size = '1500x1700' if args.part in ('panel', 'models', 'cast', 'window') else SMALL
        two_cuts(project)
        if args.part == 'models':
            model_scene(project)
        with Session(out/'profile', 'empty.bsn', log=f'{args.part}.log', port=args.port, size=size) as editor:
            stage = Stage(editor, folder)
            try:
                if args.part in ('panel', 'models', 'cast', 'window'):
                    dict(panel=panel, models=models, cast=cast, window=window)[args.part](stage, args.port)
                else:
                    dict(commands=commands, scenes=scenes)[args.part](stage, project)
            finally:
                checks = stage.checks
                (folder/'report.json').write_text(json.dumps(checks, indent=1)+'\n')
    (folder/'report.json').write_text(json.dumps(checks, indent=1)+'\n')
    failed = [k for k, ok in checks.items() if not ok]
    print(f'{len(checks)-len(failed)} of {len(checks)} checks passed')
    if failed:
        raise SystemExit(f'Failed: {failed}')


if __name__ == '__main__':
    main()
