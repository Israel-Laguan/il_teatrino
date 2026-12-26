"""Play the same scores in two versions of the extension and compare every joint, face weight and prop, frame by frame.

Each score plays in a scene of two cuts with their own actors, and the playhead goes from the first cut to the second and back.
A version with settings per cut first moves the scene to them.

python3 -m tools.verification.old_scores OUT --base origin/main
python3 -m tools.verification.old_scores OUT --base origin/main --models /path/to/heads/*.glb

Both versions must be commits, so commit your work first. It needs no editor and no models beyond the one in this repository. Each
version has its own checkout and build folder in OUT, which take about 6 GB. Scores whose name starts with `limits` use
`faceLimits`, and `--expect limits` allows them to differ. `--prove` breaks the new version on purpose and fails if nobody notices.
"""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess

import numpy as np

from tools.paths import REPO_ROOT

HERE = Path(__file__).parent
MODEL = REPO_ROOT/'tests/assets/models/rocketbox/v2/Female_Adult_01.low.glb'
# One thousandth more of every keyed weight.
BREAK = ('src/performance.rs', 'x + (y - x) * smooth((f - a) / (b - a))', 'x + (y - x) * smooth((f - a) / (b - a)) * 0.999')


def git(*args, cwd=REPO_ROOT):
    return subprocess.run(['git', *args], cwd=cwd, check=True, capture_output=True, text=True).stdout.strip()


def prop(path):
    """A prop only needs a scene. The grip has its size."""
    doc = json.dumps(dict(asset=dict(version='2.0'), scene=0, scenes=[dict(nodes=[0])], nodes=[dict(name='prop')])).encode()
    doc += b' '*(-len(doc) % 4)
    path.write_bytes(struct.pack('<III', 0x46546c67, 2, 20+len(doc))+struct.pack('<II', len(doc), 0x4e4f534a)+doc)


def build(out, label, commit, broken=False):
    """Check the commit out, add the player and build it. Returns the test program."""
    tree = out/label/'tree'
    if tree.exists():
        git('checkout', '-q', '--force', '--detach', commit, cwd=tree)
    else:
        git('worktree', 'add', '-q', '--force', '--detach', str(tree), commit)
    shutil.copy(HERE/'old_scores.rs', tree/'src/performance/old_scores.rs')
    # A version with settings per cut moves the scene to them, as the editor does when it opens an old scene.
    moved = '''pub fn install(app: &mut App) { cuts::resolve_in(app, PreUpdate); }
    pub fn migrate(world: &mut World) {
        let moves = cuts::migration(world);
        assert_eq!(moves.len(), 5, "two cuts and three actors");
        for m in moves {
            match m {
                cuts::Move::Settings(e, v) => _ = world.entity_mut(e).insert(v),
                cuts::Move::Track(e) => _ = world.entity_mut(e).insert(IlTeatrinoTrack::default()),
                _ => unreachable!(),
            }
        }
    }''' if (tree/'src/cuts.rs').exists() else 'pub fn install(_: &mut App) {}\n    pub fn migrate(_: &mut World) {}'
    player = tree/'src/performance/old_scores.rs'
    player.write_text(player.read_text()+f'\nmod moved {{\n    use super::*;\n    {moved}\n}}\n')
    source = tree/'src/performance.rs'
    source.write_text(source.read_text()+'\n#[cfg(test)]\nmod old_scores;\n')
    if broken:
        path, old, new = BREAK
        text = (tree/path).read_text()
        assert text.count(old) == 1, 'the line that --prove breaks has changed'
        (tree/path).write_text(text.replace(old, new))
    name = commit+('-broken' if broken else '')
    env = dict(os.environ, CARGO_TARGET_DIR=str(out/label/'target'), OLD_SCORES_COMMIT=name, CARGO_PROFILE_DEV_DEBUG='0', CARGO_INCREMENTAL='0')
    done = subprocess.run(['cargo', 'test', '--locked', '--lib', '--no-run', '--message-format=json'], cwd=tree, env=env, check=True, stdout=subprocess.PIPE, text=True)
    programs = [m['executable'] for m in map(json.loads, done.stdout.splitlines()) if m.get('executable') and m['target']['name'] == 'il_teatrino']
    program, = programs
    return Path(program), name


def play(out, label, built, assets, models, scores):
    program, name = built
    folder = out/label/'frames'
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)
    env = dict(os.environ, OLD_SCORES_OUT=str(folder), OLD_SCORES=str(scores), OLD_SCORES_ASSETS=str(assets), OLD_SCORES_MODELS=','.join(m.name for m in models))
    run = subprocess.run([str(program), 'performance::old_scores::dump', '--exact', '--ignored'], cwd=out/label/'tree', env=env, capture_output=True, text=True)
    if run.returncode or not (folder/'commit').exists():
        raise SystemExit(f'{label} did not play:\n{run.stdout[-3000:]}\n{run.stderr[-3000:]}')
    # The program itself says what it was built from.
    if (folder/'commit').read_text() != name:
        raise SystemExit(f'{label} was built from {(folder/"commit").read_text()}, not from {name}')
    return folder


def compare(a, b, count):
    report = {}
    files = sorted(p.name.removesuffix('.json') for p in a.glob('*.json'))
    if len(files) != count or files != sorted(p.name.removesuffix('.json') for p in b.glob('*.json')):
        raise SystemExit(f'{len(files)} of {count} scores were played, or the versions played different ones')
    for file in files:
        names = [json.loads((d/f'{file}.json').read_text()) for d in (a, b)]
        rows = [np.fromfile(d/f'{file}.f32', '<f4').reshape(-1, len(n)) for d, n in zip((a, b), names, strict=True)]
        if names[0] != names[1]:
            report[file] = dict(names=sorted(set(names[0]) ^ set(names[1])))
            continue
        if not all(np.isfinite(r).all() for r in rows):
            raise SystemExit(f'{file} has values that are no numbers')
        moving = int((np.ptp(rows[0], axis=0) > 1e-4).sum())
        # A quaternion and its negative are the same turn, but the systems are deterministic, so even that would be a change.
        off = np.abs(rows[0]-rows[1])
        entry = dict(frames=len(off), values=off.shape[1], moving=moving, largest=float(off.max()))
        if off.max() > 0:
            worst = np.argsort(-off.max(0))[:6]
            entry['where'] = {names[0][i]: dict(by=round(float(off[:, i].max()), 5), frame=int(off[:, i].argmax())) for i in worst if off[:, i].max() > 0}
            entry['frames_off'] = int((off.max(1) > 0).sum())
        report[file] = entry
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('out', type=Path)
    parser.add_argument('--base', default='origin/main')
    parser.add_argument('--new', default='HEAD')
    parser.add_argument('--models', type=Path, nargs='*', default=[MODEL], help='converted GLBs from one folder')
    parser.add_argument('--expect', nargs='*', default=[], help='beginnings of the names of scores that may differ')
    parser.add_argument('--prove', action='store_true')
    args = parser.parse_args()
    out = args.out.resolve()
    out.mkdir(parents=True, exist_ok=True)
    base, new = (git('rev-parse', '--verify', f'{c}^{{commit}}') for c in (args.base, args.new))
    if base == new and not args.prove:
        raise SystemExit(f'Both versions are {base}. There is nothing to compare')
    assets = out/'assets'
    shutil.rmtree(assets, ignore_errors=True)
    assets.mkdir()
    for path in {f for m in args.models for f in [m, *m.parent.glob('*.ktx2')]}:
        (assets/path.name).symlink_to(path.resolve())
    prop(assets/'prop.glb')
    built = [build(out, 'base', base)]
    if not (out/'new/target').exists():
        # The libraries are the same, so only the extension itself has to be built twice.
        shutil.copytree(out/'base/target', out/'new/target', symlinks=True)
    built.append(build(out, 'new', new, args.prove))
    hashes = [hashlib.sha256(p.read_bytes()).hexdigest() for p, _ in built]
    if hashes[0] == hashes[1]:
        raise SystemExit('Both programs are the same file')
    scores = HERE/'old_scores.json'
    with ThreadPoolExecutor() as pool:
        a, b = pool.map(lambda label, of: play(out, label, of, assets, args.models, scores), ('base', 'new'), built)
    report = compare(a, b, len(args.models)*len(json.loads(scores.read_text())))
    (out/'report.json').write_text(json.dumps(dict(base=built[0][1], new=built[1][1], programs=hashes, scores=report), indent=1)+'\n')
    differ = {k for k, v in report.items() if v.get('largest', 1) > 0}
    print(f'{built[0][1][:9]} and {built[1][1][:9]}: {len(report)} scores, {sum(v.get("frames", 0) for v in report.values())} frames')
    for k, v in report.items():
        print(f'  {k}:', 'equal' if k not in differ else {n: v[n] for n in ('largest', 'frames_off', 'where', 'names') if n in v})
    if args.prove:
        if not differ:
            raise SystemExit('The broken version was not noticed')
        print(f'The broken version was noticed in {len(differ)} scores')
    elif wrong := {k for k in differ if not k.split('~', 1)[1].startswith(tuple(args.expect) or ('\0',))}:
        raise SystemExit(f'{len(wrong)} scores play differently: {sorted(wrong)}')


if __name__ == '__main__':
    main()
