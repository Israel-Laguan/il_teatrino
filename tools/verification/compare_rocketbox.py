"""Compare two local mid-tier archives without changing the release pack."""
import argparse
import hashlib
import json
from pathlib import Path
from zipfile import ZipFile


def catalog(archive):
    index = json.loads(archive.read('index.json'))
    models = {}
    for avatar in index['avatars']:
        entry = avatar['levels']['mid']
        name = Path(entry['file']).name
        digest = hashlib.sha256(archive.read(name)).hexdigest()
        if digest != entry['sha256'] or avatar['id'] in models:
            raise ValueError(f"Invalid digest or duplicate ID for {name}")
        models[avatar['id']] = digest
    return index, models


def compare(before, after):
    with ZipFile(before) as old, ZipFile(after) as new:
        a, left = catalog(old)
        b, right = catalog(new)
    shared = left.keys() & right.keys()
    return {
        'versions': [a['version'], b['version']],
        'different_metadata_keys': sorted(k for k in a.keys() | b.keys() if a.get(k) != b.get(k)),
        'identical_mid_models': sum(left[k] == right[k] for k in shared),
        'changed': sorted(k for k in shared if left[k] != right[k]),
        'added': sorted(right.keys() - left.keys()),
        'removed': sorted(left.keys() - right.keys()),
    }


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('before', type=Path)
    parser.add_argument('after', type=Path)
    args = parser.parse_args()
    print(json.dumps(compare(args.before, args.after), indent=2))
