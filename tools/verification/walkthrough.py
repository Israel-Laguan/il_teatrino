"""Follow the cut and character tutorials in the live dock with Jackdaw's synthetic pointer. Run after `matrix OUT prepare`.

python3 -m tools.verification.walkthrough OUT
"""
import json
from pathlib import Path
import re
import shutil
import sys

from tools.paths import REPO_ROOT
from tools.verification.crowd import EMPTY
from tools.verification.matrix import SMALL, sha
from tools.verification.session import Session

# shortcut: positions belong to a 1920x1080 window with one cut in the list, update them when the panel layout changes.
# The first and the pose slider are below the model report, which shows while the mannequin is selected.
CREATE, SECOND_CUT, FIRST_CUT = (382, 598), (438, 374), (342, 374)
RECORD_END, START, MID, END = (447, 460), (327, 488), (380, 488), (430, 488)
FRAME = (375, 1425, 403)
AXIS_X = (883, 795)
MODEL = 'models/canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb'


class Walk:
    def __init__(self, editor, out, checks):
        self.editor, self.client, self.out, self.checks = editor, editor.client, out, checks

    def pointer(self, action, at, **params):
        self.editor.editor_op('input.pointer', action=action, x=float(at[0]), y=float(at[1]), **params)
        self.client.call('wait', until='idle')
        self.client.call('wait', frames=6)

    def click(self, at):
        self.pointer('click', at)

    def drag(self, start, end):
        self.pointer('press', start)
        self.pointer('drag_to', end)
        self.pointer('release', end)

    def look(self, x, y, z):
        self.editor.editor_op('view.look_at', eye_x=x, eye_y=y, eye_z=z, target_x=0., target_y=1., target_z=0.)
        self.client.call('wait', frames=4)

    def history(self, op):
        self.editor.editor_op(f'history.{op}')
        self.client.call('wait', frames=10)

    def document(self):
        return self.client.call('scene_bsn').replace('\\n', '\n').replace('\\"', '"')

    def field(self, name):
        return re.search(rf'{name}: (.*?),?\n', self.document())[1]

    def overrides(self):
        found = re.search(r'bone_overrides: "([^"]*)"', self.document())
        return found[1] if found else ''

    def state(self):
        s = self.editor.measure()
        return s['cut'], s['t']

    def check(self, name, ok):
        self.checks[name] = bool(ok)
        print('ok  ' if ok else 'FAIL', name, flush=True)

    def picture(self, name):
        self.client.call('screenshot', kind='window', path=f'walk/{name}.png', max_px=64)

    def capture(self, name):
        path = self.out/'walkthrough'/f'{name}.png'
        self.editor.op('cut.write_provenance', path=str(path.with_suffix('')))
        self.editor.capture(path, *SMALL)
        return sha(path)

    def run(self):
        e, c = self.editor, self.client
        e.editor_op('window.open', window_id='il_teatrino.panel')
        c.call('apply_bsn', source=f'''#Mannequin
jackdaw_scene_types::types::GltfSource {{ path: "{MODEL}", scene_index: 0 }}
bevy_transform::components::transform::Transform
bevy_camera::visibility::Visibility::Inherited
''')
        c.call('apply_bsn', source='''#Key
bevy_light::directional_light::DirectionalLight { illuminance: 4000.0 }
bevy_transform::components::transform::Transform { rotation: glam::Quat { x: -0.38, y: 0.0, z: 0.0, w: 0.925 } }
bevy_camera::visibility::Visibility::Inherited
''')
        c.call('select', names=['Mannequin'])
        c.call('wait', frames=60)
        # The panel shows no frame slider and no cut list until a cut exists.
        self.look(0., 1.5, 4.)
        self.click(CREATE)
        c.call('wait', frames=20)
        self.picture('cut')
        self.check('create a cut from the dock', 'il_teatrino::IlTeatrinoCut' in self.document() and self.state()[0] == 'CUT-01')

        before = self.field('end_eye')
        self.look(2., 1.7, 3.)
        self.click(RECORD_END)
        after = self.field('end_eye')
        self.check('record the end', after != before)
        self.history('undo')
        self.check('undo the recording', self.field('end_eye') == before)
        # Back to the scene before the cut, whose settings and node are two steps.
        texts = [self.document()]
        for _ in range(2):
            self.history('undo')
            texts.append(self.document())
        self.check('every undo step changes the scene', len(set(texts)) == 3 and 'CUT-01' not in texts[-1])
        for _ in range(3):
            self.history('redo')
        self.check('redo the cut and its recording', self.field('end_eye') == after)
        seen = []
        for button in (START, MID, END):
            self.click(button)
            seen.append(self.state()[1])
        self.check('start, mid and end buttons', seen[0] == 0 and abs(seen[1]-.5) < .01 and seen[2] == 1)

        left, right, y = FRAME
        self.click(START)
        text = self.document()
        self.pointer('press', (left, y))
        times = []
        for x in (left+300, left+600, left+900):
            self.pointer('drag_to', (x, y))
            times.append(self.state()[1])
        self.pointer('release', (left+900, y))
        self.check('scrub the frame slider', 0 < times[0] < times[1] < times[2] <= 1)
        self.check('scrubbing leaves the document alone', self.document() == text)

        # Adding the cut selected it.
        c.call('select', names=['Mannequin'])
        c.call('wait', frames=20)
        self.drag(AXIS_X, (AXIS_X[0]+150, AXIS_X[1]))
        posed = self.overrides()
        self.picture('pose')
        self.check('drag a pose slider', 'head=' in posed)
        self.history('undo')
        self.check('one undo reverts the whole drag', not self.overrides())
        self.history('redo')
        self.check('redo the drag', self.overrides() == posed)

        e.op('cut.set_lens', history=True, name='CUT-01', start_focal_mm=35., end_focal_mm=50.)
        e.op('cut.set_light_key', history=True, entity='Key', start_intensity=2000., end_intensity=6000.)
        e.op('pose.set_variation', history=True, entity='Mannequin', seed=7, max_deg=2.)
        text = self.document()
        self.check('lens, light key and variation reach the document', all(k in text for k in ('IlTeatrinoLens', 'IlTeatrinoLightKey', 'IlTeatrinoPoseVariation')))
        self.history('undo')
        self.check('undo removes only the variation', 'IlTeatrinoPoseVariation' not in self.document() and 'IlTeatrinoLightKey' in self.document())
        self.check('undo keeps the character controls', 'CanonicalHumanoidActor' in c.call('scene_tree', filter='Mannequin'))
        self.history('redo')

        e.op('canonical.set_sheen', history=True, entity='Mannequin', preset='rim_hero')
        sheen = 'sheen_preset: "rim_hero"' in self.document()
        self.history('undo')
        self.check('the sheen reaches the document and one undo removes it', sheen and self.document() == text)

        e.op('cut.apply', name='CUT-01', t=.5)
        first = self.capture('first')
        # Deleting and undoing respawns every child of the model.
        c.call('select', names=['Mannequin'])
        e.editor_op('entity.delete', history=True)
        c.call('wait', frames=20)
        gone = 'GltfSource' not in self.document()
        self.history('undo')
        c.call('wait', frames=60)
        e.op('cut.apply', name='CUT-01', t=.5)
        self.check('a respawned model keeps its pose', gone and self.capture('respawned') == first)

        self.look(-2., 1.5, 3.)
        e.op('cut.create_from_camera', history=True, name='CUT-02')
        c.call('wait', frames=20)
        self.click(FIRST_CUT)
        chosen = [self.state()[0]]
        self.click(SECOND_CUT)
        chosen.append(self.state()[0])
        self.check('choose cuts in the dock', chosen == ['CUT-01', 'CUT-02'])

        c.call('save_scene')
        c.call('open_scene', path='scenes/empty.bsn')
        e.measure()
        c.call('open_scene', path='scenes/walk.bsn')
        c.call('wait', frames=60)
        e.op('cut.apply', name='CUT-01', t=.5)
        self.check('save and reopen give the same picture', self.capture('reopened') == first)
        c.call('select', names=['Mannequin'])
        # Reports `running` until the model has loaded.
        c.call('call_operator', id='il_teatrino.canonical.set_base_mesh', params=dict(entity='Mannequin', path=MODEL.replace('midground', 'other')), history=True)
        c.call('wait', frames=60)
        e.op('cut.apply', name='CUT-01', t=.5)
        source = lambda: re.search(r'GltfSource[^}]*path: "([^"]*)"', self.document())[1]
        self.check('replace the base mesh', 'canonical/other/' in source() and self.capture('replaced') == first)
        self.history('undo')
        c.call('wait', frames=60)
        e.op('cut.apply', name='CUT-01', t=.5)
        self.check('undo the base mesh', source() == MODEL and self.capture('replaced-undo') == first)
        # The file still holds the first model.
        return first, self.cuts()

    def cuts(self):
        return re.findall(r'(?:start|end)_(?:eye|target): .*', self.document())

    def restarted(self, first, cuts):
        self.client.call('wait', frames=60)
        self.check('cuts have equal values after a restart', len(cuts) == 8 and self.cuts() == cuts)
        self.editor.op('cut.apply', name='CUT-01', t=.5)
        self.check('a restarted editor gives the same picture', self.capture('restarted') == first)


if __name__ == '__main__':
    out = Path(sys.argv[1]).resolve()
    (out/'walkthrough').mkdir(exist_ok=True)
    project = out/'profile/project'
    (project/'walk').mkdir(exist_ok=True)
    shutil.copytree(REPO_ROOT/'tests/assets', project/'assets', dirs_exist_ok=True)
    for name in ('empty', 'walk'):
        (project/f'assets/scenes/{name}.bsn').write_text(EMPTY)
    # A second path to the same model.
    shutil.copytree(project/'assets/models/canonical/midground', project/'assets/models/canonical/other', dirs_exist_ok=True)
    checks = {}
    try:
        with Session(out/'profile', 'walk.bsn', log='walkthrough.log') as editor:
            walk = Walk(editor, out, checks)
            try:
                saved = walk.run()
            finally:
                walk.picture('last')
        with Session(out/'profile', 'walk.bsn', log='walkthrough-restart.log') as editor:
            Walk(editor, out, checks).restarted(*saved)
    finally:
        (out/'walkthrough/report.json').write_text(json.dumps(checks, indent=1)+'\n')
    if not all(checks.values()):
        raise SystemExit('Some steps failed')
