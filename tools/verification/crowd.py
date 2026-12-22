"""Measure 92 and 336 CROSSWALK actors in the live editor. Run after `matrix OUT prepare`.

python3 -m tools.verification.crowd OUT time | draws | report
"""
import argparse
import csv
import json
import os
from pathlib import Path
import platform
import subprocess

from tools.paths import WORKSPACE
from tools.verification import matrix_scenes
from tools.verification.session import Session, memory

COUNTS = [92, 336]
TRIALS, WARMUP, FRAMES = 3, 30, 600
RESOURCES = ['bound', 'suspended', 'rigs', 'players', 'clips', 'graphs', 'meshes', 'materials', 'sheen_materials', 'images', 'visible_skinned_primitives', 'visible_triangles']
EMPTY = '''// jackdaw 0.20.2 | bevy 0.20
#SceneRoot
bevy_transform::components::transform::Transform
bevy_camera::visibility::Visibility::Visible
'''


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


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('out', type=Path)
    parser.add_argument('step', choices=['time', 'draws', 'report'])
    args = parser.parse_args()
    out = args.out.resolve()
    if args.step != 'report':
        (timing if args.step == 'time' else draws)(out, scenes(out))
    else:
        report(out)
