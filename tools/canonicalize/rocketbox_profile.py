"""Use the standalone Rust profile tool from the Python conversion pipeline."""
import argparse
import json
from pathlib import Path
import subprocess

MANIFEST = Path(__file__).resolve().parents[1] / 'Cargo.toml'
RULES = Path(__file__).with_name('rocketbox.json')
PROFILE_SOURCES = [Path(__file__), Path(__file__).with_suffix('.rs'), RULES, MANIFEST, MANIFEST.with_name('Cargo.lock')]
IN_PLACE_CLIPS = json.loads(RULES.read_text())['in_place_clips']


def run(*args, document=None):
    return subprocess.run(
        ['cargo', 'run', '--quiet', '--locked', '--manifest-path', MANIFEST, '--bin', 'rocketbox-profile', '--', *args],
        input=json.dumps(document) if document is not None else None,
        text=True, stdout=subprocess.PIPE, check=True,
    ).stdout


def rig_profile(doc, family=''):
    return json.loads(run('--profile', family, document=doc))


def upgrade(source, out):
    target = out / source.name
    if target.exists():
        raise FileExistsError(target)
    try:
        run('--out', out, source)
    except subprocess.CalledProcessError as error:
        raise ValueError(f'Could not upgrade {source}') from error
    return target


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, required=True, help='Output directory for GLBs only. Keep external textures alongside them.')
    parser.add_argument('models', type=Path, nargs='+')
    args = parser.parse_args()
    print(run('--out', args.out, *args.models), end='')
