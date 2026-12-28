"""Measure crowds in the live editor. Run after `matrix OUT prepare`.

python3 -m tools.verification.crowd OUT time | draws | report     92 and 336 CROSSWALK actors
python3 -m tools.verification.crowd OUT mixed | retention         25 and 50 Rocketbox actors at mixed detail
python3 -m tools.verification.crowd OUT playing                   50 of them while they play: who is held still to save time, and what faces and hands cost
"""
import argparse
import csv
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tempfile
import time

import numpy as np

from tools.canonicalize import rocketbox_profile
from tools.paths import DEMO_PROJECT, WORKSPACE
from tools.verification import matrix_scenes
from tools.verification.session import EMPTY, Session, memory

COUNTS = [92, 336]
TRIALS, WARMUP, FRAMES = 3, 30, 600
MIXED, KINDS, UNLOADS = [25, 50], ['mixed', 'strict', 'plain'], 24
# glibc then gives large buffers back at once, so what still grows is really in use.
STRICT = dict(MALLOC_ARENA_MAX='2', MALLOC_MMAP_THRESHOLD_='65536', MALLOC_TRIM_THRESHOLD_='65536')
AVATARS = {'Female_Adult_01': 'female', 'Male_Adult_01': 'male', 'Female_Child_01': 'female_child', 'Male_Child_01': 'male_child'}
TIERS = ['low', 'mid', 'high', 'full']
RESOURCES = ['bound', 'suspended', 'rigs', 'players', 'clips', 'graphs', 'meshes', 'materials', 'sheen_materials', 'images', 'visible_skinned_primitives', 'visible_triangles']


def scenes(out):
    """Returns how many actors of each crowd play a clip. The smaller crowd is the cast of the lab's reduced CROSSWALK: everyone near the camera's path."""
    project = out/'profile/project'
    shots = [s for s in json.loads((out/'samples.json').read_text()) if s['cut'] == 'CROSSWALK']
    names = json.loads((WORKSPACE/'matrix-lab/manifest.json').read_text())['CROSSWALK']['actors']
    small = {n.removeprefix('CROSSWALK_') for n in names}
    animated = {}
    for n, only in zip(COUNTS, [small, None], strict=True):
        segment, = matrix_scenes.generate(shots, project, only, f'-{n}')['segments']
        assert len(segment['actors']) == n, (n, len(segment['actors']))
        animated[n] = sum(a['clip'] for a in segment['actors'].values())
    (project/'assets/scenes/empty.bsn').write_text(EMPTY)
    return animated


def brief(state):
    return {k: state[k] for k in RESOURCES}


def timing(out, animated):
    folder = out/'crowd'
    folder.mkdir(exist_ok=True)
    for n in COUNTS:
        for trial in range(TRIALS):
            with Session(out/'profile', 'empty.bsn', log=f'crowd-{n}-{trial}.log') as editor:
                before = dict(memory(editor.proc.pid), **brief(editor.measure()))
                load = editor.open(f'CROSSWALK-{n}.bsn', 'CROSSWALK', animated[n])
                state = editor.measure(FRAMES, WARMUP, advance=True)
                result = dict(actors=n, animated=animated[n], trial=trial, load_average=os.getloadavg()[0], startup_ms=editor.startup_ms, load_ms=load, empty=before, loaded=dict(memory(editor.proc.pid), **brief(state)),
                              frame_ms=state['frame_ms'], animation_ms=state['animation_ms'], samples=state['frames_ms_animation_ms'])
                if trial == TRIALS-1:
                    # Counts must settle instead of growing with each reload.
                    result['reloads'] = []
                    for _ in range(3):
                        editor.client.call('open_scene', path='scenes/empty.bsn')
                        editor.measure(WARMUP)
                        empty = brief(editor.measure())
                        again = editor.open(f'CROSSWALK-{n}.bsn', 'CROSSWALK', animated[n])
                        result['reloads'].append(dict(empty=empty, load_ms=again, loaded=dict(memory(editor.proc.pid), **brief(editor.measure(1, WARMUP)))))
                (folder/f'{n}-{trial}.json').write_text(json.dumps(result))
                print(n, trial, 'load average', round(result['load_average'], 1), round(load), {k: round(v, 2) for k, v in state['frame_ms'].items()}, flush=True)


def draws(out, animated):
    """The layer slows submission, so its editor runs are never timed."""
    for n in COUNTS:
        path = out/f'crowd/draws-{n}.csv'
        config = ('no_display=1,draw=1,draw_indexed=1,draw_indirect=1,draw_indexed_indirect=1,draw_indirect_count=1,draw_indexed_indirect_count=1,'
                  f'fps_sampling_period=1,output_file={path}')
        env = dict(VK_INSTANCE_LAYERS='VK_LAYER_MESA_overlay', VK_LAYER_MESA_OVERLAY_CONFIG=config)
        with Session(out/'profile', 'empty.bsn', log=f'draws-{n}.log', env=env) as editor:
            editor.open(f'CROSSWALK-{n}.bsn', 'CROSSWALK', animated[n])
            editor.measure(300, WARMUP, advance=True)
        print(n, path.stat().st_size, flush=True)


def report(out):
    folder = out/'crowd'
    rows = []
    for n in COUNTS:
        trials = [json.loads((folder/f'{n}-{t}.json').read_text()) for t in range(TRIALS)]
        for t in trials:
            del t['samples']
        # The last rows belong to the measured window, after loading.
        lines = [row for row in csv.DictReader((folder/f'draws-{n}.csv').read_text().splitlines()) if row]
        window = lines[-250:-10]
        calls = sorted(sum(float(v) for k, v in row.items() if k.strip().startswith('draw')) for row in window)
        rows.append(dict(actors=n, trials=trials, draw_commands_per_submission=dict(rows=len(window), p50=calls[len(calls)//2], max=calls[-1])))
    gpu = subprocess.run(['vulkaninfo', '--summary'], capture_output=True, text=True).stdout
    result = dict(warmup_frames=WARMUP, measured_frames=FRAMES, kernel=platform.release(),
                  gpu=sorted({l.split('=')[1].strip() for l in gpu.splitlines() if 'deviceName' in l or 'driverInfo' in l}),
                  memory='gtt_mib is system memory shared with the GPU. vram_mib is null when the driver reports no dedicated memory.', crowds=rows)
    (folder/'report.json').write_text(json.dumps(result, indent=1)+'\n')
    for r in rows:
        for t in r['trials']:
            print(r['actors'], t['trial'], {k: round(v, 2) for k, v in t['frame_ms'].items()}, round(t['load_ms']), t['loaded'])
        print(r['draw_commands_per_submission'])


def copy_rocketbox(project):
    """Copy the packaged avatars and give them today's rig profile, because the package may be older."""
    source, target = DEMO_PROJECT/'assets/models/rocketbox/v2', project/'assets/models/rocketbox/v2'
    shutil.copytree(source, target, dirs_exist_ok=True)
    with tempfile.TemporaryDirectory(dir=project) as upgraded:
        rocketbox_profile.run('--out', upgraded, *source.glob('*.glb'))
        shutil.copytree(upgraded, target, dirs_exist_ok=True)


def rocketbox_scene(project, name, actors, eye, target, plain=False, fov=36.):
    """Actors are (avatar, clip, position, tier, seed). `plain` leaves out every Il Teatrino component except the cut and loads the tier directly."""
    vec = lambda v: 'glam::Vec3 { x: %.4f, y: %.4f, z: %.4f }' % tuple(v)
    pieces = []
    for i, (avatar, clip, position, tier, seed) in enumerate(actors):
        family = AVATARS[avatar]
        piece = f'''#Actor{i}
jackdaw_scene_types::types::GltfSource {{ path: "models/rocketbox/v2/{avatar}.{tier if plain else 'mid'}.glb", scene_index: 0 }}
bevy_transform::components::transform::Transform {{ translation: {vec(position)} }}
bevy_camera::visibility::Visibility::Inherited'''
        if not plain:
            piece += f'''
il_teatrino::IlTeatrinoPose {{ preset: "clip", bone_overrides: "" }}
il_teatrino::stage::IlTeatrinoTrack {{
 cut: "{name}", start: {vec(position)}, end: {vec(position)}, clip: "models/rocketbox/v2/{family}/{clip}.glb#Animation0", start_sec: 0.0, end_sec: 4.0,
}}
il_teatrino::humanoid::IlTeatrinoCharacter {{ avatar: "{avatar}", family: "{family}", clip: "{clip}", lod: "{tier}", in_place: true, seed: {seed} }}'''
        pieces.append(piece)
    pieces.append('''#Key
bevy_light::directional_light::DirectionalLight { illuminance: 8000.0 }
bevy_transform::components::transform::Transform { rotation: glam::Quat { x: -0.35, y: 0.35, z: 0.14, w: 0.85 } }''')
    pieces.append(f'''#Shot
il_teatrino::IlTeatrinoCut {{
 name: "{name}", duration_frames: 121, start_eye: {vec(eye)}, end_eye: {vec(eye)},
 start_target: {vec(target)}, end_target: {vec(target)}, start_fov: {fov}, end_fov: {fov},
}}''')
    (project/f'assets/scenes/{name}.bsn').write_text(EMPTY+'bevy_ecs::hierarchy::Children [\n'+'\n--\n'.join(pieces)+'\n]\n')


def crowd_scenes(out):
    """Rows of five from close to far, so that the automatic detail uses every level. The control loads the same files as plain models."""
    project = out/'profile/project'
    copy_rocketbox(project)
    (project/'assets/scenes/empty.bsn').write_text(EMPTY)
    names = list(AVATARS)
    for n in MIXED:
        rows = np.geomspace(2.6, 34., n//5)
        actors = [(names[i % 4], ['idle', 'walk', 'talk', 'listen'][i//4 % 4], ((i % 5-2)*rows[i//5]*.19, 0., -rows[i//5]), 'auto', i+1) for i in range(n)]
        rocketbox_scene(project, f'mixed-{n}', actors, (0., 1.3, 0.), (0., .9, -4.))
        actors = [(a, c, p, TIERS[i % 4], s) for i, (a, c, p, _, s) in enumerate(actors)]
        rocketbox_scene(project, f'plain-{n}', actors, (0., 1.3, 0.), (0., .9, -4.), plain=True)


def settle(editor, count, seconds=60):
    """Wait until every actor shows the detail it wants. Returns how many use each level."""
    deadline = time.monotonic()+seconds
    while True:
        lod = editor.measure(5)['lod']
        if len(lod) == count and all(a['ready'] and a['level'] == a['desired'] for a in lod):
            levels = [a['level'] for a in lod]
            return {k: levels.count(k) for k in sorted(set(levels))}
        if any(a['error'] for a in lod) or time.monotonic() > deadline:
            raise RuntimeError([a for a in lod if a['error'] or not a['ready']] or lod)


def mixed(out):
    crowd_scenes(out)
    folder = out/'crowd'
    folder.mkdir(exist_ok=True)
    trials = []
    for n in MIXED:
        for trial in range(TRIALS):
            with Session(out/'profile', 'empty.bsn', log=f'mixed-{n}-{trial}.log') as editor:
                load = editor.open(f'mixed-{n}.bsn', f'mixed-{n}', n)
                levels = settle(editor, n)
                assert len(levels) >= 3, levels
                state = editor.measure(FRAMES, WARMUP, advance=True)
                trials.append(dict(actors=n, trial=trial, load_average=os.getloadavg()[0], load_ms=load, levels=levels, loaded=dict(memory(editor.proc.pid), **brief(state)),
                                   frame_ms=state['frame_ms'], animation_ms=state['animation_ms']))
                print(n, trial, 'load average', round(trials[-1]['load_average'], 1), levels, {k: round(v, 1) for k, v in state['frame_ms'].items()}, flush=True)
    (folder/'mixed.json').write_text(json.dumps(dict(warmup_frames=WARMUP, measured_frames=FRAMES, trials=trials), indent=1)+'\n')


PLAYING = 50


def playing(out):
    """Actors far away or out of sight keep their pose for some frames while a cut plays, and never while it is scrubbed. Needs only `session`."""
    folder = out/'crowd'
    folder.mkdir(exist_ok=True)
    project = out/'profile/project'
    copy_rocketbox(project)
    # The software driver has no room for the shapes of all four avatars at every level.
    names, rows, scene = list(AVATARS)[:2], np.geomspace(2., 34., PLAYING//5), 'playing'
    actors = [(names[i % 2], ['idle', 'walk', 'talk', 'listen'][i//4 % 4], ((i % 5-2)*rows[i//5]*.19, 0., -rows[i//5]), 'auto', i+1) for i in range(PLAYING)]
    # One stands behind the camera.
    actors[0] = (*actors[0][:2], (0., 0., 6.), *actors[0][3:])
    rocketbox_scene(project, scene, actors, (0., 1.3, 0.), (0., .9, -4.))
    # Long enough for a slow computer.
    path = project/f'assets/scenes/{scene}.bsn'
    # The clips keep their speed, 4 s in 120 frames.
    path.write_text(path.read_text().replace('duration_frames: 121', 'duration_frames: 100001').replace('end_sec: 4.0', f'end_sec: {100000/30:.3f}'))
    with Session(out/'profile', 'empty.bsn', log='playing.log', size='1024x600') as editor:
        editor.open(f'{scene}.bsn', scene, PLAYING)
        levels = settle(editor, PLAYING)
        ask = lambda n, **how: editor.measure(n, 5, **how)
        plain = ask(40, advance=True)
        # Half of them act with face and hands.
        score = dict(version=3, faceLimits=True, look=[dict(frame=0, at='camera')], tracks=dict(happy=[[0, 0], [50, 1]], autoBlink=[[0, 1]]),
                     gestures=dict(R=[dict(frame=0, pose='relaxed'), dict(frame=40, pose='point')], L=[dict(frame=0, pose='talk')]))
        for i in range(0, PLAYING, 2):
            editor.op('performance.load', entity=f'Actor{i}', json=json.dumps(score))
        editor.measure(10)
        acting = ask(40, advance=True)
        editor.op('animation.play')
        played = ask(120)
        editor.op('animation.pause')
    share = {a['name']: a['held_frames']/played['frame_ms']['count'] for a in played['lod']}
    size = {a['name']: a['pixels'] for a in played['lod']}
    # The limits of an actor that has none of its own.
    kinds = {'below 100 pixels': ([n for n in size if n != 'Actor0' and size[n] < 100], 3/4),
             'below 300 pixels': ([n for n in size if n != 'Actor0' and 100 <= size[n] < 300], 1/2), 'close': ([n for n in size if n != 'Actor0' and size[n] >= 300], 0.)}
    held = {k: (len(names), wanted, float(np.mean([share[n] for n in names]))) for k, (names, wanted) in kinds.items() if names}
    checks = {f'{k}: {wanted:.0%} of the frames are left out': abs(got-wanted) < .05 for k, (_, wanted, got) in held.items()}
    # After a second out of sight, an actor is not animated at all.
    checks['the one behind the camera is suspended'] = played['suspended'] == 1
    checks['nobody is held while a cut is scrubbed'] = not any(a['held_frames'] for s in (plain, acting) for a in s['lod'])
    checks['there are actors at every distance'] = len(held) == len(kinds)
    costs = {k: {p: round(s[p]['p50'], 3) for p in ('frame_ms', 'animation_ms', 'faces_ms', 'hands_ms')} for k, s in dict(no_scores=plain, half_act=acting, playing=played).items()}
    (folder/'playing.json').write_text(json.dumps(dict(actors=PLAYING, levels=levels, held=held, p50=costs, checks=checks), indent=1)+'\n')
    print(json.dumps(dict(levels=levels, held=held, p50=costs), indent=1))
    failed = [k for k, ok in checks.items() if not ok]
    print(f'{len(checks)-len(failed)} of {len(checks)} checks passed')
    if failed:
        raise SystemExit(f'Failed: {failed}')


def growth(samples, key):
    """MiB per unload between the medians of the first and last third. The first load fills caches, and single samples vary by more than 100 MiB."""
    values = [s[key] for s in samples][1:]
    third = len(values)//3
    return float(np.median(values[-third:])-np.median(values[:third]))/(len(values)-third)


def retention(out):
    """Load and unload repeatedly. Resource counts must return to the empty scene. Memory is compared with a strict allocator, which shows leaks, and with plain models."""
    crowd_scenes(out)
    folder = out/'crowd'
    folder.mkdir(exist_ok=True)
    runs = []
    for n in MIXED:
        for kind in KINDS:
            scene = 'plain' if kind == 'plain' else 'mixed'
            with Session(out/'profile', 'empty.bsn', log=f'retention-{kind}-{n}.log', env=STRICT if kind == 'strict' else ()) as editor:
                first = dict(memory(editor.proc.pid), **brief(editor.measure(1, WARMUP)))
                unloads = []
                for _ in range(UNLOADS):
                    editor.open(f'{scene}-{n}.bsn', f'{scene}-{n}', n if scene == 'mixed' else 0)
                    if scene == 'mixed':
                        settle(editor, n)
                    else:
                        deadline = time.monotonic()+60
                        while (state := editor.measure(5))['players'] != n or not state['visible_skinned_primitives']:
                            if time.monotonic() > deadline:
                                raise TimeoutError(brief(state))
                    loaded = memory(editor.proc.pid)['rss_mib']
                    editor.client.call('open_scene', path='scenes/empty.bsn')
                    editor.measure(1, WARMUP)
                    unloads.append(dict(memory(editor.proc.pid), loaded_rss_mib=loaded, **brief(editor.measure())))
                changed = {k: [first[k], sorted({u[k] for u in unloads})] for k in RESOURCES if any(u[k] != first[k] for u in unloads)}
                run = dict(actors=n, kind=kind, changed_counts=changed, mib_per_unload={k: growth(unloads, k) for k in ('rss_mib', 'anonymous_mib', 'file_mib', 'gtt_mib') if first[k] is not None},
                           first=first, unloads=unloads)
                runs.append(run)
                print(n, kind, 'counts that changed:', changed, [round(u['rss_mib']) for u in unloads], {k: round(v, 2) for k, v in run['mib_per_unload'].items()}, flush=True)
    (folder/'retention.json').write_text(json.dumps(runs, indent=1)+'\n')
    if leaks := [f"{r['kind']}-{r['actors']}" for r in runs if r['changed_counts']]:
        raise SystemExit(f'resource counts did not return to the empty scene: {", ".join(leaks)}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('out', type=Path)
    parser.add_argument('step', choices=['time', 'draws', 'report', 'mixed', 'playing', 'retention'])
    args = parser.parse_args()
    out = args.out.resolve()
    if args.step in ('time', 'draws'):
        (timing if args.step == 'time' else draws)(out, scenes(out))
    else:
        dict(report=report, mixed=mixed, playing=playing, retention=retention)[args.step](out)
