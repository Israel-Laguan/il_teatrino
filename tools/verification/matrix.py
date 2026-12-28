"""Compare Matrix cuts rendered by Ragatta and by the live editor. Nothing here accepts a result: a person reviews the sheets.

python3 -m tools.verification.matrix OUT prepare | install | scenes | reference | capture | compare | repeat
"""
import argparse
import hashlib
import json
from pathlib import Path
import platform
import subprocess
import time

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from tools.paths import RAGATTA_ROOT
from tools.verification import matrix_scenes
from tools.verification.session import SMALL as WINDOW, Session, create_profile, install_extension, memory

CLI = RAGATTA_ROOT/'target/debug/ragatta-cli'
SMALL, LARGE = (960, 402), (1920, 804)


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def sizes(samples, sample):
    """Every frame at 960x402. The middle sample of a cut also at 1920x804."""
    return [SMALL, LARGE] if sample is samples[len(samples)//2] else [SMALL]


def shots(out):
    """Samples of a cut in frame order, each with its document."""
    cuts = {}
    for seg in json.loads((out/'manifest.json').read_text())['segments']:
        cuts.setdefault(seg['cut'], []).extend((seg, s) for s in seg['samples'])
    return cuts


def prepare(out):
    out.mkdir(parents=True, exist_ok=True)
    project = create_profile(out/'profile')
    generate(out, project)


def generate(out, project):
    manifest = matrix_scenes.generate(matrix_scenes.evaluate(out/'samples.json'), project)
    (out/'manifest.json').write_text(json.dumps(manifest, indent=1))
    print(len(manifest['segments']), 'documents,', sum(len(s['samples']) for s in manifest['segments']), 'frames')


def reference(out, only):
    folder = out/'ragatta'
    folder.mkdir(exist_ok=True)
    for cut, pairs in shots(out).items():
        if only and cut not in only:
            continue
        samples = [s for _, s in pairs]
        for sample in samples:
            for width, height in sizes(samples, sample):
                dest = folder/f'{width}x{height}'
                frame = str(sample['frame'])
                subprocess.run([CLI, 'sequence', '--library', matrix_scenes.SPIKE/'library.json', '--scene', pairs[0][0]['source'], '--cut', cut, '--from', frame,
                                '--to', frame, '--width', str(width), '--height', str(height), '--pass', 'pbr', '--pass', 'cel', '--out-dir', dest],
                               cwd=RAGATTA_ROOT, check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                print('ragatta', cut, frame, width, flush=True)


def check_state(data, seg, sample):
    """The editor must evaluate the same camera and cast as the source scene before a picture counts."""
    cut = data['cut']
    assert (cut['name'], cut['frame']) == (seg['cut'], sample['local']), cut
    assert np.allclose(cut['eye'], sample['eye'], atol=2e-4) and np.allclose(cut['target'], sample['target'], atol=2e-4), cut
    assert abs(cut['fov_degrees']-sample['fov']) < 1e-3, (cut['fov_degrees'], sample['fov'])
    poses = {p['entity']: p for p in data['poses']}
    assert poses.keys() == sample['actors'].keys(), poses.keys() ^ sample['actors'].keys()
    for name, pos in sample['actors'].items():
        p, expected = poses[name], seg['actors'][name]
        assert np.allclose(p['pos'], pos, atol=2e-4), (name, p['pos'], pos)
        assert p['applied_bones'] == expected['bones'] and bool(p['players']) == expected['clip'], (name, p)


def capture(out, only, label):
    folder = out/label
    folder.mkdir(exist_ok=True)
    groups = {}
    for cut, pairs in shots(out).items():
        for seg, sample in pairs:
            if not only or cut in only:
                groups.setdefault(seg['scene'], []).append((seg, sample, sizes([s for _, s in pairs], sample)))
    log = []
    first = next(iter(groups))
    with Session(out/'profile', first, size=WINDOW, log=f'{label}.log') as editor:
        for scene, items in groups.items():
            seg = items[0][0]
            scene_sha256 = sha(out/'profile/project/assets/scenes'/scene)
            load = editor.open(scene, seg['cut'], sum(a['clip'] for a in seg['actors'].values()))
            for seg, sample, wanted in items:
                editor.op('cut.apply', name=seg['cut'], frame=sample['local'])
                name = f"{seg['cut']}-{sample['frame']:05d}"
                # Absent until the whole frame is in place, so compare refuses an interrupted refresh.
                record = folder/f'{name}.scene.sha256'
                record.unlink(missing_ok=True)
                for width, height in wanted:
                    dest = folder/f'{width}x{height}'
                    dest.mkdir(exist_ok=True)
                    start = time.perf_counter()
                    # Cel input is rendered without dithering, in both renderers, so PBR needs its own capture.
                    for kind in ('pbr', 'cel'):
                        result = editor.capture(dest/f'{name}-{kind}.png', width, height, cel=kind == 'cel')
                        assert result['digest_status'] == 'complete', result
                    ms = (time.perf_counter()-start)*1000
                    log.append(dict(cut=seg['cut'], frame=sample['frame'], size=[width, height], load_ms=load, capture_ms=ms))
                state = folder/f'{name}.state'
                editor.op('cut.write_provenance', path=str(state))
                check_state(json.loads(Path(f'{state}.provenance.json').read_text()), seg, sample)
                record.write_text(scene_sha256)
                print(label, name, round(ms), 'ms', flush=True)
        renderer = [line for line in editor.log.read_text().splitlines() if 'AdapterInfo' in line][:1]
        (folder/'run.json').write_text(json.dumps(dict(captures=log, memory=memory(editor.proc.pid), renderer=renderer, kernel=platform.release()), indent=1))


def difference(a, b):
    a, b = [np.asarray(Image.open(p).convert('RGB'), dtype=np.int16) for p in (a, b)]
    if a.shape != b.shape:
        raise ValueError((a.shape, b.shape))
    delta = abs(a-b)
    peak = delta.max(axis=2)
    return delta, dict(rgb_mae=float(delta.mean()), max_channel_difference=int(peak.max()), pixels_above_10_percent=float(100*(peak > 10).mean()))


def sheet(path, title, rows):
    """Ragatta, Jackdaw and the difference amplified eight times, at half size."""
    w, h = 640, 268
    font = ImageFont.truetype('DejaVuSans.ttf', 18)
    page = Image.new('RGB', (3*w+80, 90+len(rows)*(h+44)), '#101614')
    draw = ImageDraw.Draw(page)
    draw.text((20, 14), title, '#f0f3ee', font)
    for i, name in enumerate(['Ragatta', 'Jackdaw', 'Difference x8']):
        draw.text((20+i*(w+20), 50), name, '#97d5b3', font)
    for i, (label, a, b, diff) in enumerate(rows):
        y = 84+i*(h+44)
        draw.text((20, y), label, '#b3c0bb', font)
        for x, p in enumerate((a, b, diff)):
            page.paste(Image.open(p).convert('RGB').resize((w, h), Image.LANCZOS), (20+x*(w+20), y+26))
    page.save(path)


def compare(out):
    report = {}
    images = out/'difference'
    images.mkdir(exist_ok=True)
    for cut, pairs in shots(out).items():
        samples = [s for _, s in pairs]
        rows = {'pbr': [], 'cel': []}
        for seg, sample in pairs:
            record = out/'jackdaw'/f"{cut}-{sample['frame']:05d}.scene.sha256"
            if not record.exists():
                raise SystemExit(f"{cut} frame {sample['frame']} has no complete capture. Run capture again.")
            scene_sha256 = record.read_text()
            if scene_sha256 != sha(out/'profile/project/assets/scenes'/seg['scene']):
                raise SystemExit(f"{seg['scene']} changed after frame {sample['frame']} was captured. Run capture again.")
            for width, height in sizes(samples, sample):
                size = f'{width}x{height}'
                name = f"{cut}-{sample['frame']:05d}"
                for kind, suffix in [('pbr', '-pbr.png'), ('cel', '-cel.png.cel.png')]:
                    a, b = out/'ragatta'/size/f'{name}-{kind}.png', out/'jackdaw'/size/f'{name}{suffix}'
                    delta, metrics = difference(a, b)
                    diff = images/f'{name}-{kind}-{size}.png'
                    Image.fromarray(np.minimum(delta*8, 255).astype('uint8')).save(diff)
                    report.setdefault(kind, {}).setdefault(size, []).append(dict(
                        cut=cut, frame=sample['frame'], **metrics, ragatta_sha256=sha(a), jackdaw_sha256=sha(b), difference_sha256=sha(diff),
                        scene_sha256=scene_sha256))
                    label = f"Frame {sample['frame']}, {size}: mean {metrics['rgb_mae']:.4f}, largest {metrics['max_channel_difference']}, above 10: {metrics['pixels_above_10_percent']:.3f}%"
                    rows[kind].append((label, a, b, diff))
        for kind, values in rows.items():
            sheet(out/f'sheet-{cut}-{kind}.png', f'{cut}  {kind}', values)
    summary = {kind: {size: dict(frames=len(v), worst_rgb_mae=max(r['rgb_mae'] for r in v), max_channel_difference=max(r['max_channel_difference'] for r in v),
                                 worst_pixels_above_10_percent=max(r['pixels_above_10_percent'] for r in v)) for size, v in groups.items()} for kind, groups in report.items()}
    manifest = json.loads((out/'manifest.json').read_text())
    (out/'metrics.json').write_text(json.dumps(dict(accepted=None, review='Requires manual visual review', summary=summary, frames=report, credits=manifest['credits']), indent=1)+'\n')
    print(json.dumps(summary, indent=1))


def repeat(out, first, second):
    """Independent editor processes must produce the same bytes."""
    a, b = [{p.relative_to(out/run).as_posix(): sha(p) for p in sorted((out/run).rglob('*.png'))} for run in (first, second)]
    if not a or not b:
        raise SystemExit(f'No captures to compare in {out/first if not a else out/second}')
    both, only = a.keys() & b.keys(), sorted(a.keys() ^ b.keys())
    changed = sorted(k for k in both if a[k] != b[k])
    (out/f'repeat-{second}.json').write_text(json.dumps(dict(compared=len(both), changed=changed, only_in_one_run=only, sha256=a), indent=1))
    print(len(both), 'files compared,', len(changed), 'changed', changed[:5], len(only), 'in only one run', only[:5])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('out', type=Path)
    parser.add_argument('step', choices=['prepare', 'install', 'scenes', 'reference', 'capture', 'compare', 'repeat'])
    parser.add_argument('--cuts', nargs='+')
    parser.add_argument('--label', default='jackdaw', help='Capture folder. Use another name for a repeat run.')
    args = parser.parse_args()
    out = args.out.resolve()
    if args.step == 'repeat' and (out/args.label).resolve() == (out/'jackdaw').resolve():
        parser.error('repeat needs --label with the folder of a second capture')
    if args.step == 'install':
        install_extension(out/'profile')
    elif args.step == 'scenes':
        generate(out, out/'profile/project')
    elif args.step == 'prepare':
        prepare(out)
    elif args.step == 'reference':
        reference(out, args.cuts)
    elif args.step == 'capture':
        capture(out, args.cuts, args.label)
    elif args.step == 'compare':
        compare(out)
    else:
        repeat(out, 'jackdaw', args.label)
