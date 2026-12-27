"""Ten short scenes that show silent acting, and a sheet of pictures for each: the clip alone above the same frames with acting.

python3 -m tools.rendering.demos assets FOLDER             Download the avatars, check them and convert them for JACKDAW_WORKSPACE=FOLDER
python3 -m tools.rendering.demos scenes [--check]          Write the scenes to scenes/demos, or compare them with what is there
python3 -m tools.rendering.demos capture OUT [NAME ...]    Capture them in the live editor. The sheets go to dist/demos
python3 -m tools.rendering.demos videos OUT [NAME ...]     Export the acting of each scene as frames and make a silent MP4 of it. They go to dist/demos
python3 -m tools.rendering.demos overview OUT              Make docs/images/acting-demos.jpg and the manifest from the last captures

`capture` needs the profile that `tools.verification.session OUT` makes, and the avatars. The scenes only refer to their models, which
stay out of git. The avatars are from Microsoft Rocketbox under the MIT license. The baton and the phone are made here.
"""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys
import time

from PIL import Image, ImageDraw, ImageFont

from tools.generators import props
from tools.paths import REPO_ROOT
from tools.rendering.encode import encode

RELEASE = 'https://github.com/ch-bas/rocketbox-threejs/releases/download/v0.1.5/rocketbox-threejs-'
KTX = 'https://github.com/KhronosGroup/KTX-Software/releases/download/v4.4.2/KTX-Software-4.4.2-Linux-x86_64.tar.bz2'
SHA256 = {
    'mid.zip': '888440e6a7eadec8133ba3dff52b7f5bb85dd8941751752a4225e1d9d7735359',
    'low.zip': '62cd6a94a89cf39b881d3d277c6d2214c310b610c608070031d9f223abc20a3e',
    'high.zip': '5fec4dc9c4005ea9a24739f97d4c716301e0b8eccd9d0e15a1bc3044a6d2e5e5',
    'full.zip': 'a9c6b53e496c389498ad7db5bf4418f7cb5aaaa36af4c8136f9a4b13d5d1cfa1',
    'animations.zip': '7a7393b4a99b693ed82b77b6f24e0bed4c73ed591253f4b87b5b5aaf144e1d63',
    'ktx.tar.bz2': 'a8781bad05f9624edbf910b7f258cd0a4ba7d3e63b49ecc0a0ab440bf6a0a245',
}
SCENES, SHEETS = REPO_ROOT/'scenes/demos', REPO_ROOT/'dist/demos'
SIZE = 600
# Height and width of the videos.
VIDEO = 720
FAMILY = dict(Female_Adult_01='female', Male_Adult_01='male', Female_Child_01='female_child', Male_Child_01='male_child')
BATON = dict(path='models/canonical/prop_baton.glb', half=[.015, .015, .18])
PHONE = dict(path='models/rocketbox/acting_phone.glb', half=[.036, .006, .073])
# The joints of the right arm, for a gesture on top of a walk.
ARM = ','.join(['upper_arm.R', 'forearm.R', 'hand.R'])
BLINKS = dict(autoBlink=[[0, 1]], saccade=[[0, 1]])


def mix(*steps):
    """Expression tracks as `face.blend` writes them. Each step is a frame, the expressions with their weights, and the frames to get there."""
    tracks, now = {}, {}
    for frame, wanted, ease in steps:
        for name in {**now, **wanted}:
            before, after = now.get(name, 0), wanted.get(name, 0)
            keys = tracks.setdefault(name, [])
            start = max(frame-ease, keys[-1][0] if keys else 0)
            if start < frame and not (keys and keys[-1][0] == start):
                keys.append([start, before])
            keys.append([frame, after])
        now = dict(wanted)
    return tracks


def talk(start, words, length=.16):
    """Speech shapes one after the other."""
    return [dict(startSec=round(start+i*length, 3), endSec=round(start+(i+1)*length, 3), viseme=v, weight=.9) for i, v in enumerate(words.split())]


def look(*keys):
    return [dict(frame=f, at=at, **more) for f, at, more in keys]


def score(tracks=None, **fields):
    return dict(version=3, faceLimits=True, **fields, tracks={**BLINKS, **(tracks or {})})


def actor(avatar, clip, performance, at=(0, 0, 0), to=None, turn=0., seconds=(0., 4.), pose='', contacts='', in_place=True, seed=0, layer=''):
    return dict(avatar=avatar, clip=clip, performance=performance, at=at, to=to or at, turn=turn, seconds=seconds, pose=pose, contacts=contacts, in_place=in_place, seed=seed, layer=layer)


# A hand takes a prop from above. So the phone lies on its screen, and the screen is up when the palm turns up.
# Turned and tilted so that the wrist can take it.
LYING = dict(position=[-.12, 1.1, .34], rotation=[-30, -30, 180])
LINE = 'PP aa nn E FF O DD I PP U SS aa RR E TH O CH I PP aa'
DEMOS = {
    'wave': dict(
        title='Look, smile and wave', frames=[0, 30, 42, 52, 62, 112], length=121, eye=(.02, 1.6, 1.6), target=(-.17, 1.56, 0), fov=39,
        actors=[actor('Female_Adult_01', 'wave', score(mix((40, dict(broad_smile=1), 18)), look=look((0, [1.5, 1.2, 2], dict(head=.7)), (28, 'camera', dict(head=.7)))), seconds=(.3, 4.3))]),
    'walk': dict(
        title='Walk and talk', frames=[0, 24, 48, 72, 96, 120], length=121, eye=(.3, 1.5, -1.), end_eye=(.3, 1.5, 2.2), target=(-.12, 1.38, -2.75), end_target=(-.12, 1.38, .45), fov=40,
        actors=[actor('Male_Adult_01', 'walk', score(
            mix((30, dict(happy=.45), 15)), visemes=talk(.6, LINE),
            look=look((0, 'none', {}), (24, 'camera', dict(head=.6)), (84, 'none', {}), (108, 'camera', {})),
            gestures=dict(R=[dict(frame=0, pose='relaxed'), dict(frame=30, pose='talk'), dict(frame=60, pose='present', ease=14), dict(frame=100, pose='relaxed', ease=14)], L=[dict(frame=0, pose='relaxed')])),
            at=(0, 0, -2.8), to=(0, 0, .4), seconds=(0., 4.), layer='talk')]),
    'phone-read': dict(
        title='Pick up a phone and read', frames=[0, 26, 40, 58, 78, 116], length=121, eye=(-.75, 1.5, 1.45), target=(-.06, 1.27, .15), fov=38,
        actors=[actor('Female_Adult_01', 'phone_text', score(
            mix((96, dict(concentrating=.6), 20)), look=look((0, 'camera', {}), (14, 'prop', dict(head=.4))),
            grip=dict(PHONE, R=[0, 0, -.02], holds=[dict(hand='R', start=40, approach=22)],
                      carry=[dict(frame=0, by='world', **LYING), dict(frame=42, by='R', settle=24, **LYING)])), seconds=(0., 4.))]),
    'phone-react': dict(
        title='React to a message', frames=[0, 34, 48, 70, 92, 116], length=121, eye=(-.35, 1.45, 1.2), target=(-.04, 1.42, .1), fov=40,
        actors=[actor('Male_Adult_01', 'phone_text', score(
            mix((0, dict(concentrating=.5), 0), (44, dict(surprised=1), 8), (80, dict(broad_smile=1), 14)),
            look=look((0, 'prop', dict(head=.2)), (84, 'camera', dict(head=.9))),
            grip=dict(PHONE, R=[0, 0, -.02], rotation=[0, 0, 180], holds=[dict(hand='R', start=0)], carry=[dict(frame=0, by='R')])), seconds=(4., 8.))]),
    'baton': dict(
        title='A baton in both hands', frames=[0, 24, 48, 72, 96, 120], length=121, eye=(.5, 1.5, 1.6), target=(0, 1.32, .1), fov=38,
        actors=[actor('Male_Adult_01', 'idle_breathe', score(
            mix((60, dict(determined=1), 25)), look=look((0, 'prop', dict(head=.7)), (62, 'camera', dict(head=.6))),
            grip=dict(BATON, L=[0, 0, .24], R=[0, 0, .08], holds=[dict(hand='L', start=0), dict(hand='R', start=0)],
                      carry=[dict(frame=0, by='world', position=[-.16, 1.12, .42], rotation=[0, 90, 30]), dict(frame=20, by='world', position=[-.16, 1.12, .42], rotation=[0, 90, 30]),
                             dict(frame=60, by='world', position=[-.16, 1.33, .42], rotation=[0, 90, 15])])))]),
    'eye-contact': dict(
        title='One looks away and back', frames=[0, 30, 52, 66, 90, 116], length=121, eye=(0, 1.55, 1.75), target=(0, 1.45, 0), fov=40,
        actors=[actor('Female_Adult_01', 'talk', score(
            mix((40, dict(worried=.6), 15), (100, dict(subtle_smile=1), 18)), visemes=talk(.2, LINE), look=look((0, dict(eyes='Actor1'), dict(head=.4))),
            gestures=dict(R=[dict(frame=0, pose='talk'), dict(frame=70, pose='relaxed')], L=[dict(frame=0, pose='relaxed')])), at=(-.36, 0, 0), turn=48., seconds=(3., 7.)),
                actor('Male_Adult_01', 'listen', score(
                    mix((46, dict(embarrassed=.9), 12), (104, dict(happy=.6), 15)),
                    look=look((0, dict(eyes='Actor0'), dict(head=.4)), (46, [1.1, .7, 1.7], dict(head=.7)), (84, dict(eyes='Actor0'), dict(head=.5)))), at=(.36, 0, 0), turn=-48., seconds=(2., 6.), seed=8)]),
    'point': dict(
        title='A child follows a pointing hand', frames=[0, 28, 40, 58, 84, 116], length=121, eye=(-.44, 1.4, 2.3), target=(-.44, 1.22, 0), fov=46, sign=(-1.32, 1.3, .15),
        actors=[actor('Male_Adult_01', 'idle_breathe', score(
            mix((44, dict(happy=.6), 15)), look=look((0, dict(eyes='Actor1'), dict(head=.5)), (32, dict(object='Sign'), dict(head=.7)), (88, dict(eyes='Actor1'), dict(head=.5))),
            gestures=dict(R=[dict(frame=0, pose='open'), dict(frame=38, pose='point', ease=14)])), at=(-.15, 0, 0), pose='upper_arm.R=0,0,-80'),
                actor('Female_Child_01', 'idle_breathe', score(
                    mix((66, dict(surprised=.55, happy=.4), 12)), look=look((0, dict(eyes='Actor0'), dict(head=.7)), (50, dict(object='Sign'), dict(head=.8))),
                    gestures=dict(R=[dict(frame=0, pose='relaxed')], L=[dict(frame=0, pose='relaxed'), dict(frame=70, pose='open')])), at=(.26, 0, .2), seed=5)]),
    'handoff': dict(
        title='From hand to hand and down', frames=[0, 30, 46, 66, 90, 120], length=121, eye=(0, 1.5, 1.7), target=(0, 1.28, .15), fov=38,
        actors=[actor('Female_Adult_01', 'idle_breathe', score(
            mix((110, dict(subtle_smile=1), 12)), look=look((0, 'prop', dict(head=.8)), (112, 'camera', {})),
            grip=dict(BATON, L=[0, 0, .24], R=[0, 0, .08], holds=[dict(hand='R', start=30, end=68, approach=20), dict(hand='L', start=62, end=98, approach=18, release=14)],
                      carry=[dict(frame=0, by='world', position=[-.34, 1.16, .37], rotation=[15, 90, 0]), dict(frame=34, by='world', position=[-.34, 1.16, .37], rotation=[15, 90, 0]),
                             dict(frame=58, by='world', position=[-.16, 1.35, .37], rotation=[15, 90, 0]), dict(frame=70, by='world', position=[-.16, 1.35, .37], rotation=[15, 90, 0]),
                             dict(frame=94, by='world', position=[.02, 1.16, .37], rotation=[15, 90, 0])])))]),
    'talk': dict(
        title='Silent talking in close-up', frames=[8, 22, 40, 58, 80, 108], length=121, eye=(.1, 1.56, 1.05), target=(0, 1.48, 0), fov=32,
        actors=[actor('Female_Adult_01', 'talk', score(
            mix((30, dict(happy=.4), 15), (76, dict(surprised=.4), 10), (104, dict(happy=.7), 15)), visemes=talk(.15, LINE, .18), look=look((0, 'camera', {}), (62, [.8, 1.3, 1.5], dict(head=.6)), (78, 'camera', {})),
            gestures=dict(R=[dict(frame=0, pose='talk'), dict(frame=50, pose='present', ease=12), dict(frame=95, pose='talk', ease=12)], L=[dict(frame=0, pose='talk')])), seconds=(8., 12.))]),
    'news': dict(
        title='Good news turns bad', frames=[0, 26, 46, 66, 90, 120], length=121, eye=(.2, 1.55, 1.5), target=(0, 1.36, .05), fov=38,
        actors=[actor('Male_Adult_01', 'talk', score(
            mix((22, dict(broad_smile=.9), 14), (46, dict(surprised=.8), 8), (72, dict(worried=.9), 14), (104, dict(sad=1), 18)), look=look((0, 'camera', {}), (80, [.15, .4, 1.], dict(head=.8, follow=22))),
            gestures=dict(R=[dict(frame=0, pose='talk'), dict(frame=44, pose='open'), dict(frame=84, pose='fist', ease=24)], L='mirror')), seconds=(9., 13.))]),
}


def vec(v):
    return 'glam::Vec3 { x: %.4f, y: %.4f, z: %.4f }' % tuple(v)


def turned(degrees):
    from math import cos, radians, sin
    return 'glam::Quat { x: 0.0, y: %.5f, z: 0.0, w: %.5f }' % (sin(radians(degrees)/2), cos(radians(degrees)/2))


def bsn(name):
    """The document of a scene, as Jackdaw opens it."""
    demo, pieces = DEMOS[name], []
    for i, a in enumerate(demo['actors']):
        family = FAMILY[a['avatar']]
        layer = f'''layer: "{a['layer']}", mask: "{ARM}", weight: 1.0, ''' if a['layer'] else ''
        performance = json.dumps(json.dumps(a['performance'], separators=(',', ':')))
        pieces.append(f'''#Actor{i}
jackdaw_scene_types::types::GltfSource {{ path: "models/rocketbox/v2/{a['avatar']}.mid.glb", scene_index: 0 }}
bevy_transform::components::transform::Transform {{ translation: {vec(a['at'])}, rotation: {turned(a['turn'])} }}
bevy_camera::visibility::Visibility::Inherited
il_teatrino::IlTeatrinoPose {{ preset: "clip", bone_overrides: "{a['pose']}" }}
il_teatrino::stage::IlTeatrinoTrack {{ cut: "{name}", start: {vec(a['at'])}, end: {vec(a['to'])}, start_sec: {a['seconds'][0]}, end_sec: {a['seconds'][1]} }}
il_teatrino::humanoid::IlTeatrinoCharacter {{ avatar: "{a['avatar']}", family: "{family}", clip: "{a['clip']}", lod: "cinematic", in_place: {str(a['in_place']).lower()}, {layer}seed: {a['seed']}, contacts: "{a['contacts']}", performance: {performance} }}''')
    if 'sign' in demo:
        pieces.append(f'''#Sign
jackdaw_scene_types::types::GltfSource {{ path: "{BATON['path']}", scene_index: 0 }}
bevy_transform::components::transform::Transform {{ translation: {vec(demo['sign'])} }}
bevy_camera::visibility::Visibility::Inherited''')
    for light, power, q in [('Key', 7000., (-.35, .35, .14, .85)), ('Fill', 2200., (-.2, -.5, -.12, .83))]:
        pieces.append(f'''#{light}
bevy_light::directional_light::DirectionalLight {{ illuminance: {power} }}
bevy_transform::components::transform::Transform {{ rotation: glam::Quat {{ x: {q[0]}, y: {q[1]}, z: {q[2]}, w: {q[3]} }} }}''')
    pieces.append(f'''#Shot
il_teatrino::IlTeatrinoCut {{
 name: "{name}", beat: "{demo['title']}", duration_frames: {demo['length']}, start_eye: {vec(demo['eye'])}, end_eye: {vec(demo.get('end_eye', demo['eye']))},
 start_target: {vec(demo['target'])}, end_target: {vec(demo.get('end_target', demo['target']))}, start_fov: {float(demo['fov'])}, end_fov: {float(demo['fov'])},
}}''')
    from tools.verification.session import EMPTY
    return EMPTY+'bevy_ecs::hierarchy::Children [\n'+'\n--\n'.join(pieces)+'\n]\n'


def sheet(folder, name):
    demo = DEMOS[name]
    font, small = ImageFont.truetype('DejaVuSans-Bold.ttf', 26), ImageFont.truetype('DejaVuSans.ttf', 18)
    out = Image.new('RGB', (SIZE*len(demo['frames']), 48+2*(SIZE+26)), '#141922')
    draw = ImageDraw.Draw(out)
    draw.text((12, 8), demo['title'], fill='#ffffff', font=font)
    for row, (kind, words) in enumerate([('clip', 'clip alone'), ('acting', 'with acting')]):
        for i, frame in enumerate(demo['frames']):
            x, y = i*SIZE, 48+row*(SIZE+26)
            draw.text((x+12, y+2), f'{words}, frame {frame}', fill='#c8d0dc', font=small)
            with Image.open(folder/f'{name}-{kind}-{frame}.png') as picture:
                out.paste(picture.convert('RGB').resize((SIZE, SIZE), Image.Resampling.LANCZOS), (x, y+26))
    out.save(SHEETS/f'{name}.png')


def prepare(out, names):
    from tools.verification.crowd import copy_rocketbox
    project, folder = out/'profile/project', out/'demos'
    folder.mkdir(parents=True, exist_ok=True)
    SHEETS.mkdir(parents=True, exist_ok=True)
    copy_rocketbox(project)
    props.build(project/'assets/models')
    for name in names:
        (project/'assets/scenes'/f'{name}.bsn').write_text((SCENES/f'{name}.bsn').read_text())
    return folder


def capture(out, names, port):
    from tools.verification.session import Session
    folder = prepare(out, names)
    with Session(out/'profile', 'empty.bsn', port=port, size='800x600', log=f'demos-{port}.log') as editor:
        for name in names:
            started = time.monotonic()
            demo = DEMOS[name]
            editor.open(f'{name}.bsn', name, len(demo['actors']), seconds=90)
            report = {}
            for kind in ('acting', 'clip'):
                if kind == 'clip':
                    # The scene is not saved, so this only counts for the pictures.
                    for i in range(len(demo['actors'])):
                        editor.op('performance.reset', history=True, entity=f'Actor{i}')
                        editor.op('pose.reset', history=True, entity=f'Actor{i}')
                        editor.op('contact.set', history=True, entity=f'Actor{i}', targets='')
                for frame in demo['frames']:
                    editor.op('cut.apply', name=name, frame=float(frame))
                    editor.measure(4)
                    # Twice the size, because captures have no antialiasing.
                    editor.capture(folder/f'{name}-{kind}-{frame}.png', SIZE*2, SIZE*2)
                    if kind == 'acting':
                        for i in range(len(demo['actors'])):
                            path = folder/'contacts.json'
                            editor.op('contact.inspect', entity=f'Actor{i}', path=str(path))
                            found = json.loads(path.read_text())
                            far = [f"{r['limb']} {r['residual_m']*1000:.0f} mm" for r in found['residuals'] if r['residual_m'] > .003]
                            if found['problems'] or far:
                                report[f'frame {frame}, Actor{i}'] = [*found['problems'], *far]
                if kind == 'acting':
                    for i in range(len(demo['actors'])):
                        path = folder/'face.json'
                        editor.op('face.inspect', entity=f'Actor{i}', path=str(path))
                        if missing := json.loads(path.read_text())['missing_channels']:
                            report[f'Actor{i} cannot play'] = missing
            sheet(folder, name)
            print(f'{name}: {time.monotonic()-started:.0f} s', json.dumps(report, indent=1) if report else 'no problems', flush=True)


def videos(out, names, port):
    """The frames take much space, so they are removed once the video is checked."""
    from tools.verification.session import Session
    folder = prepare(out, names)
    if old := [n for n in names if (SHEETS/f'{n}.mp4').exists()]:
        raise SystemExit(f'{SHEETS} already has {", ".join(old)}. Move the videos away first')
    with Session(out/'profile', 'empty.bsn', port=port, size='800x600', log=f'videos-{port}.log') as editor:
        for name in names:
            started = time.monotonic()
            editor.open(f'{name}.bsn', name, len(DEMOS[name]['actors']), seconds=90)
            frames = folder/f'{name}-video-{time.strftime("%Y%m%d-%H%M%S")}'
            # Twice the size, because captures have no antialiasing.
            done = editor.export(frames, VIDEO*2, VIDEO*2, cut=name)
            encode(frames, SHEETS/f'{name}.mp4', VIDEO)
            shutil.rmtree(frames)
            print(f"{name}: {done['frames']} frames in {done['seconds']} s, {time.monotonic()-started:.0f} s with the video", flush=True)


def overview(folder):
    """Two frames of every scene for the guide, and what the sheets were when a person last looked at them."""
    tile, font = 320, ImageFont.truetype('DejaVuSans.ttf', 15)
    out = Image.new('RGB', (tile*4, (tile+24)*5), '#141922')
    draw = ImageDraw.Draw(out)
    manifest = {}
    for i, (name, demo) in enumerate(DEMOS.items()):
        x, y = i % 2*tile*2, i//2*(tile+24)
        draw.text((x+8, y+3), demo['title'], fill='#e6eaf0', font=font)
        for k, frame in enumerate([demo['frames'][2], demo['frames'][4]]):
            with Image.open(folder/f'{name}-acting-{frame}.png') as picture:
                out.paste(picture.convert('RGB').resize((tile, tile), Image.Resampling.LANCZOS), (x+k*tile, y+24))
        manifest[name] = dict(title=demo['title'], frames=demo['frames'], scene_sha256=digest(SCENES/f'{name}.bsn'), sheet_sha256=digest(SHEETS/f'{name}.png'))
    out.save(REPO_ROOT/'docs/images/acting-demos.jpg', quality=85, optimize=True)
    note = 'The sheets are not in git. Another graphics driver draws them with other checksums.'
    (SCENES/'manifest.json').write_text(json.dumps(dict(note=note, downloads=SHA256, scenes=manifest), indent=1)+'\n')


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def assets(folder):
    """The files are only used if they are the ones that these scenes were made with."""
    from tools.optimize import rocketbox_pack
    downloads = folder/'downloads'
    downloads.mkdir(parents=True, exist_ok=True)
    for name, expected in SHA256.items():
        path, url = downloads/name, KTX if name.endswith('.bz2') else RELEASE+name
        if not path.exists():
            print('download', url, flush=True)
            # A download that stops halfway leaves no file that looks complete.
            part = path.with_name(name+'.part')
            subprocess.run(['curl', '-fsSL', '--retry', '3', '--output', part, url], check=True)
            if (found := digest(part)) != expected:
                raise SystemExit(f'{url} has the checksum {found}, not {expected}')
            part.rename(path)
        if (found := digest(path)) != expected:
            raise SystemExit(f'{path} has the checksum {found}, not {expected}')
    source, decoder = downloads/'meshoptimizer', downloads/'decoder.so'
    if not source.exists():
        subprocess.run(['git', 'clone', '-q', '--depth', '1', '--branch', 'v0.25', 'https://github.com/zeux/meshoptimizer', source], check=True)
    subprocess.run(['g++', '-O2', '-shared', '-fPIC', *(source/f'src/{n}.cpp' for n in ('vertexcodec', 'indexcodec', 'vertexfilter')), '-o', decoder], check=True)
    subprocess.run(['tar', 'xjf', next(downloads.glob('*.bz2')), '-C', downloads], check=True)
    toktx = next(downloads.glob('KTX-Software-*/bin/toktx'))
    pack = folder/'demo-project/assets/models/rocketbox/v2'
    subprocess.run([sys.executable, '-m', rocketbox_pack.__name__, downloads, '--decoder', decoder, '--toktx', toktx, '--out', pack], cwd=REPO_ROOT, check=True)
    print(f'Use them with JACKDAW_WORKSPACE={folder}')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest='command', required=True)
    commands.add_parser('assets').add_argument('folder', type=Path)
    commands.add_parser('scenes').add_argument('--check', action='store_true')
    shots = commands.add_parser('capture')
    shots.add_argument('out', type=Path)
    shots.add_argument('names', nargs='*', metavar='NAME')
    shots.add_argument('--port', type=int, default=15740)
    films = commands.add_parser('videos')
    films.add_argument('out', type=Path)
    films.add_argument('names', nargs='*', metavar='NAME')
    films.add_argument('--port', type=int, default=15740)
    commands.add_parser('overview').add_argument('out', type=Path)
    args = parser.parse_args()
    if args.command == 'overview':
        return overview(args.out.resolve()/'demos')
    if args.command == 'assets':
        return assets(args.folder.resolve())
    if args.command in ('capture', 'videos'):
        if unknown := set(args.names)-set(DEMOS):
            parser.error(f'there is no {", ".join(sorted(unknown))}. Use {", ".join(DEMOS)}')
        return dict(capture=capture, videos=videos)[args.command](args.out.resolve(), list(dict.fromkeys(args.names)) or list(DEMOS), args.port)
    SCENES.mkdir(parents=True, exist_ok=True)
    for name in DEMOS:
        path = SCENES/f'{name}.bsn'
        if not args.check:
            path.write_text(bsn(name))
        elif not path.exists() or path.read_text() != bsn(name):
            raise SystemExit(f'{path.name} is not what this tool writes. Run it without --check')


if __name__ == '__main__':
    main()
