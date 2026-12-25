"""Check acting in the live editor. Run `session OUT` first.

python3 -m tools.verification.acting OUT commands     Each command is one undo step, undo and redo bring everything back, and inspecting changes nothing
python3 -m tools.verification.acting OUT scenes       The same for creating a cut, changing a model and editing the cut of a core scene
python3 -m tools.verification.acting OUT replay       Save, close, open again, restart and change the detail level, with two actors
python3 -m tools.verification.acting OUT window       Use every control of the Acting window with the mouse. Needs X11 and xdotool

It looks at the document, at the joints that the editor shows and at its answers. A person has to judge the pictures.
"""
import argparse
import json
from pathlib import Path
import re
import subprocess
import time
import urllib.request

import numpy as np

from tools.generators import props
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
        ('grip.reposition', dict(me, x=-.4, y=1., z=.5), [plain], 20), ('grip.handoff', me, carried, 60), ('grip.release', dict(me, side='right'), carried, 60),
        ('contact.set', dict(me, targets='hand.L=0.3,1.2,0.4;elbow.L=0.8,1.3,0.2'), [], 0), ('pose.set_bone', dict(me, bone='head', rx=20.), [], 0), ('pose.reset', me, [('hand.wrist', dict(me, side='left', twist=30.))], 0),
        ('animation.set', dict(me, clip='wave', speed=1.5), [], 0), ('lod.set', dict(me, mode='mid'), [], 0), ('cut.set_lens', dict(name='acting', start_focal_mm=85.), [], 0),
        ('cut.record_key', dict(name='acting', which='end'), [], 0),
    ]
    editor.open('acting.bsn', 'acting', 2)
    live = lambda: {k: v['settings'] for k, v in stage.joints('acting', 20).items()}
    base = (stage.document(), live())
    for op, params, setup, frame in cases:
        name = op+(f' {params["region"]}' if 'region' in params else '')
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


def wait_level(stage, level):
    for _ in range(100):
        stage.editor.measure(5)
        if stage.read('face.inspect', entity='Actor0')['lod'] == level:
            return stage.editor.measure(10)
    raise TimeoutError(level)


class Mouse:
    """The Acting window, found by its labels and used with the pointer of the X server."""
    TEXT, PLACE, NODE = 'bevy_ui::widget::text::Text', 'bevy_ui::ui_transform::UiGlobalTransform', 'bevy_ui::ui_node::ComputedNode'

    def __init__(self, stage, port):
        self.stage, self.port = stage, port
        # Without a window manager, no window has the keyboard.
        ids = subprocess.run(['xdotool', 'search', '--onlyvisible', '--name', '.'], capture_output=True, text=True).stdout.split()
        self.do('windowfocus', '--sync', ids[-1])

    def labels(self):
        body = json.dumps(dict(jsonrpc='2.0', id=1, method='world.query', params=dict(data=dict(components=[self.TEXT, self.PLACE, self.NODE])))).encode()
        request = urllib.request.Request(f'http://127.0.0.1:{self.port}/', body, {'Content-Type': 'application/json'})
        found = json.loads(urllib.request.urlopen(request, timeout=20).read())['result']
        rows = [(c['components'][self.TEXT], *c['components'][self.PLACE][4:], *c['components'][self.NODE]['size']) for c in found]
        # The first line of the window is as wide as its cards.
        title = next(r for r in rows if r[0].startswith(('Actor0, frame', 'Select an actor')))
        self.left, self.right = title[1]-title[3]/2, title[1]+title[3]/2
        return sorted([r for r in rows if r[0] and r[3] > 0 and self.left < r[1] < self.right], key=lambda r: (r[2], r[1]))

    def find(self, label, below=0.):
        for _ in range(20):
            if found := [r for r in self.labels() if r[0] == label and r[2] > below]:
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

    def press(self, label, below=0.):
        _, x, y, *_ = self.find(label, below)
        self.click(x, y)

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
    mouse.press('Single fingers and wrist, for every cut')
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
    mouse.choose('Hand', 'left', grips)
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


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('out', type=Path)
    parser.add_argument('part', choices=['commands', 'scenes', 'replay', 'window'])
    parser.add_argument('--port', type=int, default=15740)
    args = parser.parse_args()
    out = args.out.resolve()
    folder = out/'acting'/args.part
    folder.mkdir(parents=True, exist_ok=True)
    project = prepare(out)
    if args.part == 'replay':
        checks = replay(out, folder, project, args.port)
    else:
        (project/'assets/models/canonical/midground').mkdir(parents=True, exist_ok=True)
        source = Path(__file__).resolve().parents[2]/'tests/assets'/MANNEQUIN
        (project/'assets'/MANNEQUIN).write_bytes(source.read_bytes())
        size = '1500x1700' if args.part == 'window' else SMALL
        with Session(out/'profile', 'empty.bsn', log=f'{args.part}.log', port=args.port, size=size) as editor:
            stage = Stage(editor, folder)
            try:
                if args.part == 'window':
                    window(stage, args.port)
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
