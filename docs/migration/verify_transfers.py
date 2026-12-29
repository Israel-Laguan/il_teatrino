"""Check the three Git trees and patch payloads without editing either checkout."""
from pathlib import Path
import json
import subprocess
import sys
import tempfile


def git(repo, *args):
    return subprocess.check_output(["git", "-C", repo, *args], text=True).splitlines()


def tree(repo, revision):
    result = {}
    for line in git(repo, "ls-tree", "-r", revision):
        meta, path = line.split("\t", 1)
        mode, _, oid = meta.split()
        result[path] = mode, oid
    return result


def check_comparison(here, historical, source, destination):
    # The table uses the original core path and lists source files only.
    rows = {}
    for line in (here / "destination-comparison.md").read_text().splitlines():
        if line.startswith("crates/"):
            path, *hashes, status = line.split(" | ")
            assert path not in rows, path
            rows[path] = hashes
    paths = {p for p in historical.keys() | source.keys()
             if p.startswith(("crates/core/src/", "crates/model/src/"))}
    assert rows.keys() == paths, paths ^ rows.keys()
    for path, recorded in rows.items():
        target = path.replace("crates/core/", "crates/ragatta-core/")
        observed = [files[key][1][:10] if key in files else "absent"
                    for files, key in [(historical, path), (source, path), (destination, target)]]
        assert recorded == observed, (path, recorded, observed)
    assert "crates/ragatta-core/src/playback.rs" in destination
    print(f"Verified {len(rows)} three-way comparisons and destination playback")


def verify(destination):
    here = Path(__file__).resolve().parent
    root = here.parents[1]
    h = json.loads((here / "handoff.json").read_text())
    source = tree(root, h["source"])
    check_comparison(here, tree(root, h["historical_source"]), source,
                     tree(destination, h["destination"]))
    with tempfile.TemporaryDirectory() as temp:
        scratch = Path(temp) / "check"
        # A local clone borrows only Git objects. All index and object writes stay here.
        git(temp, "clone", "-q", "--shared", "--no-checkout", "--", destination, scratch)
        for patch in h["patches"]:
            git(scratch, "read-tree", h["destination"])
            git(scratch, "apply", "--cached", "--check", here / patch)
        git(scratch, "read-tree", h["destination"])
        for patch in h["patches"]:
            git(scratch, "apply", "--cached", here / patch)
        print("Direct patches apply independently and together at the pin")
        for package in h["reference_diffs"]:
            git(scratch, "read-tree", "--empty")
            git(scratch, "apply", "--cached", here / package)
            entries = git(scratch, "ls-files", "--stage")
            assert entries, package
            for entry in entries:
                meta, path = entry.split("\t", 1)
                mode, oid, stage = meta.split()
                assert stage == "0" and source.get(path) == (mode, oid), (package, path)
        print(f"Verified file modes and blobs for {len(h['reference_diffs'])} source snapshots")


if __name__ == "__main__":
    if not __debug__ or len(sys.argv) != 2:
        raise SystemExit("Run python3 verify_transfers.py PATH_TO_SCENE_CLI without -O")
    verify(Path(sys.argv[1]).resolve(strict=True))
