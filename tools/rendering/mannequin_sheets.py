#!/usr/bin/env python3
"""Pictures of the generated mannequins for a person to review: heads, expressions, styles, hair and bodies.

python3 -m tools.rendering.mannequin_sheets ASSETS OUT [--quality highpoly midground] [--sheets heads faces ...]

ASSETS is the `models/canonical` folder that `tools.generators.gen_canonical_v1` writes. Ragatta draws the pictures, so
RAGATTA_ROOT needs a built `ragatta-cli`. Run it with the old and the new shapes, and `compare` puts both into one picture:

python3 -m tools.rendering.mannequin_sheets compare BEFORE AFTER OUT
"""
import argparse
import json
from pathlib import Path
import re
import subprocess
import tempfile

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from tools.canonicalize.retarget_to_canonical_v1 import load_asset
from tools.paths import RAGATTA_ROOT, REPO_ROOT

FONT = '/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf'
VIEWS = dict(front=0., three_quarter=40., side=90.)
SHAPES = ['face_round', 'face_pointy_chin', 'face_double_chin', 'face_wide', 'face_square']
SHAPED = ['mannequin', 'female', 'young', 'female_young', 'old', 'female_old']
HAIR = ['straight', 'semibald', 'ponytail', 'twintails', 'afro', 'curly']
NOSES = ['straight', 'button', 'wide', 'long', 'aquiline', 'flat']
EYES = ['standard', 'anime_big', 'almond_asian', 'comic', 'bored', 'round']
MOUTHS = ['standard', 'full', 'thin', 'small_anime', 'comic']
EYE_STATES = ['open', 'eye_closed', 'eye_sleepy', 'eye_wide', 'eye_happy', 'eye_crying']
MOUTH_STATES = ['neutral', 'mouth_smile', 'mouth_sad', 'mouth_open', 'mouth_shout', 'mouth_smirk']
# The presets of `il_teatrino.canonical.set_expression`: eyes, mouth, brows and what lies on the skin.
EXPRESSIONS = {
    'neutral': ('open', 'neutral', 'neutral', []), 'happy': ('eye_happy', 'mouth_smile', 'brow_happy', []),
    'sad': ('open', 'mouth_sad', 'brow_sad', []), 'angry': ('open', 'mouth_shout', 'brow_angry', []),
    'surprised': ('eye_wide', 'mouth_open', 'brow_surprised', []), 'sleepy': ('eye_sleepy', 'neutral', 'brow_sleepy', []),
    'crying': ('eye_crying', 'mouth_sad', 'brow_sad', ['tears']), 'embarrassed': ('eye_closed', 'mouth_smile', 'brow_sad', ['blush', 'sweat']),
}
# No editor pose bends a wrist or an ankle, so each gets one here.
POSES = ['stand_idle', 'seated', 'aim_pistol', 'write_pad_knee']
BENDS = {'hand.L': [0, 0, -45], 'hand.R': [0, 0, 45], 'foot.L': [30, 0, 0], 'foot.R': [-25, 0, 0]}
BUILDS = {'plain': {}, 'heavy': {'body_heavy': 1.}, 'muscular': {'muscularity': 1.}, 'heavy and muscular': {'body_heavy': 1., 'muscularity': 1.}}


def editor_poses():
    """The presets of the extension, with the bends."""
    source = (REPO_ROOT/'src/canonical/poses.rs').read_text()
    out = {}
    for name in POSES:
        spec = re.search(rf'"{name}" => Some\(\s*"([^"]+)"', source)[1]
        out[name] = {k: [float(v) for v in values.split(',')] for k, values in (item.split('=') for item in spec.split(';'))} | BENDS
    return out


class Stage:
    """Collects pictures, each at a place of its own, and draws all of them in one run."""

    def __init__(self, assets, quality, lod=0):
        self.assets, self.quality, self.lod = assets, quality, lod
        self.library, self.placements, self.cuts, self.names = {}, {}, [], []
        self.poses = editor_poses()

    def body(self, name):
        stem = 'il_teatrino_humanoid_v1' if name == 'mannequin' else f'archetypes/body_{name}'
        return self.assets/self.quality/f"{stem}_{'hp' if self.quality == 'highpoly' else 'mg'}_lod{self.lod}.glb"

    def asset(self, path, **extra):
        name = path.relative_to(self.assets).as_posix()
        self.library[name] = dict(id=name, kind='Prop', name=name, sourceUri=str(path), attribution=dict(author='Il Teatrino', license='CC0-1.0', sourceUrl='local://canonical'), **extra)
        return name

    def shot(self, body, view, *, hair='', length=0., nose='straight', eyes='standard', mouth='standard', eye='open', lips='neutral', brow='neutral',
             fx=(), morphs=None, pose=None, zoom=1., aim=.55):
        path = self.body(body)
        doc, _, _ = load_asset(path)
        tag = doc['scenes'][0]['extras']['il_teatrino']
        nodes = {n.get('name'): n for n in doc['nodes']}
        head = np.sum([nodes[n]['translation'] for n in ('pelvis', 'spine', 'chest', 'neck', 'head')], axis=0)
        asset = self.asset(path, boneMap={'head': 'head'}, morphTargets=doc['meshes'][0]['extras']['targetNames'] if doc['meshes'][0].get('extras') else [],
                           poses={k: dict(id=k, label=k, legacyEuler=v) for k, v in self.poses.items()})
        self.library[asset]['kind'] = 'Character'
        n = len(self.cuts)
        x, me = n*12., f'S{n:04d}'
        place = lambda scale=(1, 1, 1): dict(pos=[x, 0, 0], rot=[0, 0, 0], scale=list(scale))
        sockets = []

        def wear(kind, stem, weights):
            part = self.asset(self.assets/self.quality/f"{stem}{'_lod1' if self.lod else ''}.glb")
            self.placements[f'{me}-{kind}'] = dict(id=f'{me}-{kind}', assetId=part, transform=place(tag['head_scale']), **(dict(morphWeights=weights) if weights else {}))
            sockets.append(dict(joint='head', placementId=f'{me}-{kind}', offsetM=[0, 0, 0], rotDeg=[0, 0, 0]))

        weigh = lambda state: {} if state in ('open', 'neutral') else {state: 1.}
        # What the editor would add for the shape of the face, if the part has it.
        fit = {k: v for k, v in (morphs or {}).items() if k in SHAPES}
        parts = [('nose', f'face/nose_{nose}', {}), ('eyes', f'face/eyes_{eyes}', weigh(eye)), ('mouth', f'face/mouth_{mouth}', weigh(lips)),
                 ('brows', 'face/eyebrows', weigh(brow))]
        parts += [('hair', f'hair/hair_{hair}', {'hair_length': length})] if hair else []
        parts += [(f'fx-{f}', f'face/fx_{f}', {}) for f in fx]
        for kind, stem, weights in parts:
            wear(kind, stem, weights | {k: v for k, v in fit.items() if k in self.targets(stem)})
        self.placements[me] = dict(id=me, assetId=asset, transform=place(), sockets=sockets, **(dict(morphWeights=morphs) if morphs else {}), **(dict(poseOrAnim=pose) if pose else {}))
        size = tag['head_size_m']
        if pose:
            middle, height = np.array([x, tag['hip_height_m']*1.02, .05]), tag['hip_height_m']*2.35/zoom
        else:
            middle, height = np.array([x, head[1]+size*aim, head[2]+.01]), size*2.25/zoom
        focal, turn = 85., np.radians(VIEWS[view])
        away = height*focal/24.
        eye_at = middle+[np.sin(turn)*away, height*.04, np.cos(turn)*away]
        camera = dict(camera=dict(pos=eye_at.tolist(), target=middle.tolist(), focalLengthMm=focal))
        self.cuts.append(dict(id=me, name=me, order=n, durationFrames=1, deterministicSeed=0, start=camera, end=camera))
        return me

    def targets(self, stem):
        doc, _, _ = load_asset(self.assets/self.quality/f"{stem}{'_lod1' if self.lod else ''}.glb")
        return doc['meshes'][0].get('extras', {}).get('targetNames', [])

    def draw(self, folder, size):
        lights = {name: dict(id=name, kind='directional', colorHex=color, intensity=power, pos=pos, target=[0, 0, 0], castShadow=False)
                  for name, color, power, pos in [('key', '#FFF4E8', 1.15, [4, 6, 7]), ('fill', '#DDE8FF', 0.4, [-6, 3, 5]), ('rim', '#FFFFFF', 0.6, [5, 4, -6])]}
        scene = dict(schemaVersion=1, id='mannequins', name='mannequins', fps=24, renderWidth=size[0], renderHeight=size[1], renderPass='pbr',
                     placements=self.placements, lights=lights, cuts=self.cuts)
        for name, data in (('library', list(self.library.values())), ('scene', scene)):
            (folder/f'{name}.json').write_text(json.dumps(data))
        done = subprocess.run([RAGATTA_ROOT/'target/debug/ragatta-cli', 'cuts', '--library', folder/'library.json', '--scene', folder/'scene.json',
                               '--out-dir', folder/'out', '--pass', 'pbr', '--software'], cwd=RAGATTA_ROOT, capture_output=True, text=True)
        if done.returncode:
            raise SystemExit((done.stdout+done.stderr)[-3000:])
        return {c['id']: Image.open(folder/'out'/f"{c['id']}-start-pbr.png").convert('RGB') for c in self.cuts}


def rows(kind, stage):
    """Each row has a label and its pictures."""
    face = dict(hair='straight', length=.2)
    if kind == 'heads':
        names = sorted(re.fullmatch(r'body_(.+)_(hp|mg)_lod0\.glb', p.name)[1] for p in (stage.assets/stage.quality/'archetypes').glob('body_*_lod0.glb'))
        for name in ['mannequin', *names]:
            yield name, [(v, stage.shot(name, v)) for v in VIEWS]+[(f'{v}, hair', stage.shot(name, v, **face)) for v in VIEWS]
    elif kind == 'shapes':
        for name in SHAPED:
            for shape in SHAPES:
                yield f'{name}\n{shape[5:]}', [(v, stage.shot(name, v, morphs={shape: 1.})) for v in VIEWS]+[(f'{v}, hair', stage.shot(name, v, morphs={shape: 1.}, **face)) for v in VIEWS]
    elif kind == 'faces':
        for name in ('mannequin', 'female'):
            for label, (eye, lips, brow, fx) in EXPRESSIONS.items():
                yield f'{name}\n{label}', [(v, stage.shot(name, v, eye=eye, lips=lips, brow=brow, fx=fx, zoom=1.7)) for v in VIEWS]
    elif kind == 'eyes':
        for style in EYES:
            yield style, [(f'{s}, {v}', stage.shot('mannequin', v, eyes=style, eye=s, zoom=2.4)) for s in EYE_STATES for v in ('front', 'three_quarter')]
    elif kind == 'mouths':
        for style in MOUTHS:
            yield style, [(f'{s}, {v}', stage.shot('mannequin', v, mouth=style, lips=s, zoom=3., aim=.24)) for s in MOUTH_STATES for v in ('front', 'three_quarter')]
    elif kind == 'hair':
        for style in HAIR:
            for length in (0., 1.):
                yield f'{style}\nlength {length:g}', [(v, stage.shot('female', v, hair=style, length=length, zoom=.8)) for v in VIEWS]
    elif kind == 'bodies':
        for name in ('mannequin', 'female'):
            for build, weights in BUILDS.items():
                yield f'{name}\n{build}', [(f'{p}, {v}', stage.shot(name, v, pose=p, morphs=weights)) for p in POSES for v in ('front', 'three_quarter')]


def sheet(path, title, table, pictures, size):
    font, w, h = ImageFont.truetype(FONT, 14), *size
    page = Image.new('RGB', (130+w*max(len(r) for _, r in table), 34+(h+20)*len(table)), '#181a1e')
    draw = ImageDraw.Draw(page)
    draw.text((8, 8), title, '#f0f3ee', font)
    for y, (label, row) in enumerate(table):
        draw.text((8, 60+y*(h+20)), label, '#97d5b3', font)
        for x, (name, shot) in enumerate(row):
            page.paste(pictures[shot], (130+x*w, 54+y*(h+20)))
            draw.text((136+x*w, 36+y*(h+20)), name, '#b3c0bb', font)
    page.save(path)
    print(path, flush=True)


SHEETS = dict(heads=(240, 270), shapes=(200, 225), faces=(280, 280), eyes=(200, 170), mouths=(220, 190), hair=(260, 320), bodies=(200, 270))


def compare(before, after, out):
    out.mkdir(parents=True, exist_ok=True)
    for new in sorted(after.glob('*.png')):
        pages = [Image.open(before/new.name), Image.open(new)] if (before/new.name).exists() else [Image.open(new)]
        page = Image.new('RGB', (sum(p.width for p in pages)+20*(len(pages)-1), 30+max(p.height for p in pages)), '#000000')
        x = 0
        for name, p in zip(['BEFORE', 'AFTER'][-len(pages):], pages):
            ImageDraw.Draw(page).text((x+8, 6), name, '#ffd479', ImageFont.truetype(FONT, 18))
            page.paste(p, (x, 30))
            x += p.width+20
        page.save(out/new.name)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('paths', nargs='+', type=Path)
    parser.add_argument('--quality', nargs='+', default=['highpoly', 'midground'], choices=['highpoly', 'midground'])
    parser.add_argument('--sheets', nargs='+', default=list(SHEETS), choices=list(SHEETS))
    parser.add_argument('--lod', nargs='+', type=int, default=[0], choices=[0, 1])
    args = parser.parse_args()
    if args.paths[0].name == 'compare' and len(args.paths) == 4:
        return compare(*args.paths[1:])
    if len(args.paths) != 2:
        parser.error('give ASSETS and OUT')
    assets, out = (p.resolve() for p in args.paths)
    out.mkdir(parents=True, exist_ok=True)
    for quality in args.quality:
        for lod in args.lod:
            for kind in args.sheets:
                stage = Stage(assets, quality, lod)
                table = list(rows(kind, stage))
                with tempfile.TemporaryDirectory() as folder:
                    pictures = stage.draw(Path(folder), SHEETS[kind])
                    sheet(out/f'{quality}-lod{lod}-{kind}.png', f'{quality}, LOD{lod}: {kind}', table, pictures, SHEETS[kind])


if __name__ == '__main__':
    main()
