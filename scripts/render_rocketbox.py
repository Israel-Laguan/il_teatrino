"""Render the actual five Ragatta presets on two converted adult avatars."""
import argparse
import re
import json
import subprocess
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = (Path(__file__).resolve().parent / '../../../..').resolve()
MODELS = Path(__file__).resolve().parents[2] / 'demo-project/assets/models/rocketbox'
OUT = ROOT / 'renders/compare/il-teatrino/rocketbox'
POSES = ['stand_idle', 'stand_talk', 'seated', 'aim_pistol', 'write_pad_knee']
ACTORS = ['Female', 'Male']
W, H = 400, 520


def load_pose(key):
    names = dict(spine='spine', chest='chest', head='head', neck='neck')
    for side in ['left', 'right']:
        for part, name in zip(['UpperArm', 'LowerArm', 'UpperLeg', 'LowerLeg'],
                              ['upper_arm', 'forearm', 'thigh', 'shin']):
            names[side + part] = name + '.' + side[0].upper()
    pose = json.loads((ROOT / f'assets/poses/{key}.json').read_text())
    return dict(id=key, label=key, legacyEuler={names[k]: v for k, v in pose['bones'].items()})


def editor_pose(key):
    source = (Path(__file__).resolve().parents[1] / 'src/canonical.rs').read_text()
    match = re.search(r'"' + re.escape(key) + r'"\s*=>\s*Some\(\s*"([^"]*)",?\s*\)', source)
    if not match:
        raise ValueError(f'Cannot find editor pose {key!r} in src/canonical.rs')
    spec = match.group(1)
    values = {}
    for term in spec.split(';'):
        name, angles = term.split('=')
        values[name] = list(map(float, angles.split(',')))
    return dict(id=key, label=key, legacyEuler=values)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--editor', action='store_true', help='Use il_teatrino presets')
    editor = parser.parse_args().editor
    output = OUT / 'editor' if editor else OUT
    preset = editor_pose if editor else load_pose
    output.mkdir(parents=True, exist_ok=True)
    library, placements, cuts = [], {}, []
    for row, actor in enumerate(ACTORS):
        path = MODELS / f'{actor}_Adult_01.mid.canonical.glb'
        library.append(dict(id=actor, kind='Character', name=actor, sourceUri=str(path),
                            attribution=dict(author='Microsoft', license='MIT',
                                             sourceUrl='https://github.com/ch-bas/rocketbox-threejs'),
                            poses={k: preset(k) for k in POSES}))
        for col, key in enumerate(POSES):
            pid = actor + '_' + key
            x = len(cuts) * 6.
            placements[pid] = dict(id=pid, assetId=actor, poseOrAnim=key,
                                   transform=dict(pos=[x, 0, 0], rot=[0]*3, scale=[1]*3))
            seated = key == 'seated' or (editor and key == 'write_pad_knee')
            y = 1.09 if seated else 0.9
            camera = dict(pos=[x-1.55, y+0.34, 2.35], target=[x, y, 0.14 if seated else 0],
                          focalLengthMm=32.)
            cuts.append(dict(id=pid, name=pid, order=len(cuts), durationFrames=1,
                             deterministicSeed=0, start=dict(camera=camera), end=dict(camera=camera)))
    scene = dict(schemaVersion=1, id='rocketbox', name='Rocketbox', fps=24,
                 renderWidth=W, renderHeight=H, renderPass='pbr', placements=placements, cuts=cuts)
    for name, data in [('scene', scene), ('library', library)]:
        (output / f'{name}.json').write_text(json.dumps(data, indent=2))
    subprocess.run([ROOT / 'target/debug/ragatta-cli', 'cuts', '--library', output / 'library.json',
                    '--scene', output / 'scene.json', '--out-dir', output, '--pass', 'pbr', '--software'], check=True)
    sheet = Image.new('RGB', (W*len(POSES), H*2+48), '#161a22')
    draw = ImageDraw.Draw(sheet)
    font = ImageFont.truetype('DejaVuSans.ttf', 21)
    for col, pose in enumerate(POSES):
        draw.text((W*col+16, 10), pose, font=font)
        for row, actor in enumerate(ACTORS):
            tile = Image.open(output / f'{actor}_{pose}-start-pbr.png')
            sheet.paste(tile, (W*col, 48+row*H))
    sheet.save(output / 'comparison.png')


if __name__ == '__main__':
    main()
