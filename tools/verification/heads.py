"""Check tint, full-only expressions and gaze on the packaged heads in the live editor. Run after `matrix OUT prepare`.

python3 -m tools.verification.heads OUT

The checks compare pictures and weights. A person has to judge the sheet.
"""
import json
from pathlib import Path
import sys

from PIL import Image, ImageDraw, ImageFont

from tools.canonicalize.anatomy import world_positions
from tools.canonicalize.import_rocketbox import load_asset
from tools.verification.crowd import AVATARS, copy_rocketbox, rocketbox_scene, settle
from tools.verification.matrix import sha
from tools.verification.session import Session

SIZE = 512
TINT = '#50a0ff'
# Only the 175-target heads have this one.
FULL_ONLY = 'HB_12_TongueUp'
EXPRESSION = f'{FULL_ONLY}=0.8;JawOpen=0.5'
# Positive x is the actor's left.
GAZE = {'left': (1., 0., {'EyeLookOutLeft', 'EyeLookInRight'}), 'right': (-1., 0., {'EyeLookInLeft', 'EyeLookOutRight'}),
        'up': (0., 1., {'EyeLookUpLeft', 'EyeLookUpRight'}), 'down': (0., -1., {'EyeLookDownLeft', 'EyeLookDownRight'})}


def check(editor, out, avatar):
    name = f'head-{avatar}'
    editor.open(f'{name}.bsn', name, 1)
    folder = out/'heads'

    def shot(label):
        settle(editor, 1)
        editor.op('cut.apply', name=name, t=0.)
        path = folder/f'{avatar}-{label}.png'
        editor.capture(path, SIZE, SIZE)
        return sha(path)

    def state():
        """The current level and every morph target in use, by channel."""
        path = folder/f'{avatar}.json'
        path.unlink(missing_ok=True)
        editor.measure(5)
        editor.op('face.inspect', entity='Actor0', path=str(path))
        editor.wait_file(path, 10)
        data = json.loads(path.read_text())
        used = {n: w for f in data['faces'] for n, w in zip(f['names'], f['weights'], strict=True) if w}
        return data['lod'], {data['rig']['aliases'].get(n, n): w for n, w in used.items()}, max(len(f['names']) for f in data['faces'])

    face = lambda **values: editor.op('face.set', history=True, entity='Actor0', **values)
    checks = {}
    for level in ('low', 'mid', 'high', 'full', 'cinematic'):
        editor.op('lod.set', history=True, entity='Actor0', mode=level)
        plain = shot(level)
        face(tint=TINT)
        tinted = shot(f'{level}-tinted')
        face(tint='')
        checks[f'{level} tint shows'] = tinted != plain
        checks[f'{level} tint resets'] = shot(f'{level}-reset') == plain

    editor.op('lod.set', history=True, entity='Actor0', mode='mid')
    plain = shot('mid')
    face(weights=EXPRESSION)
    expression = shot('expression')
    level, used, targets = state()
    checks['full-only expression raises the detail'] = level == 'full' and targets == 175
    checks['full-only expression plays'] = abs(used.pop(FULL_ONLY, 0.)-.8) < 1e-3 and abs(used.pop('JawOpen', 0.)-.5) < 1e-3 and not used and expression != plain
    face(weights='')
    checks['clearing it restores detail and picture'] = shot('mid-again') == plain and state()[0] == 'mid'

    for way, (x, y, expected) in GAZE.items():
        face(gaze_x=x, gaze_y=y)
        picture = shot(f'gaze-{way}')
        used = state()[1]
        checks[f'gaze {way}'] = used.keys() == expected and all(abs(w-1.) < 1e-3 for w in used.values()) and picture != plain
    face(gaze_x=0., gaze_y=0.)
    checks['gaze resets'] = shot('gaze-reset') == plain
    return checks


def sheet(out):
    columns = ['low', 'mid', 'high', 'cinematic', 'cinematic-tinted', 'expression', *(f'gaze-{w}' for w in GAZE)]
    size, font = 256, ImageFont.truetype('DejaVuSans.ttf', 15)
    picture = Image.new('RGB', (size*len(columns), (size+24)*len(AVATARS)), '#141922')
    draw = ImageDraw.Draw(picture)
    for row, avatar in enumerate(AVATARS):
        for column, label in enumerate(columns):
            x, y = column*size, row*(size+24)
            with Image.open(out/f'heads/{avatar}-{label}.png') as image:
                picture.paste(image.convert('RGB').resize((size, size), Image.Resampling.LANCZOS), (x, y+24))
            draw.text((x+6, y+3), f'{avatar[:-3]} {label}'.replace('_', ' '), fill='#eeeeee', font=font)
    picture.save(out/'heads/sheet.png')


if __name__ == '__main__':
    out = Path(sys.argv[1]).resolve()
    (out/'heads').mkdir(exist_ok=True)
    project = out/'profile/project'
    copy_rocketbox(project)
    for avatar in AVATARS:
        doc = load_asset(project/f'assets/models/rocketbox/v2/{avatar}.mid.glb')[0]
        height = float(world_positions(doc)['Bip01 Head'][1])+.06
        rocketbox_scene(project, f'head-{avatar}', [(avatar, 'idle', (0., 0., 0.), 'mid', 0)], (0., height, .8), (0., height, 0.))
    report = {}
    with Session(out/'profile', f'head-{next(iter(AVATARS))}.bsn', log='heads.log') as editor:
        for avatar in AVATARS:
            report[avatar] = check(editor, out, avatar)
            print(avatar, 'failed:', [k for k, ok in report[avatar].items() if not ok], 'of', len(report[avatar]), flush=True)
            (out/'heads/report.json').write_text(json.dumps(report, indent=1)+'\n')
    sheet(out)
    if not all(all(c.values()) for c in report.values()):
        raise SystemExit('Failed')
