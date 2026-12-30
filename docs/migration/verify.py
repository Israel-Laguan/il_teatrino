"""Run from the repository root. Pass --solvers for the Rust replay."""
from collections import Counter
import hashlib
import json
import math
from pathlib import Path
import re
import subprocess
import sys

here = Path(__file__).resolve().parent
root = here.parents[1]


def load(path):
    return json.loads(path.read_text())


def compare(actual, expected, path="root"):
    if isinstance(expected, float):
        assert math.isclose(actual, expected, abs_tol=1e-5, rel_tol=0), path
    elif isinstance(expected, dict):
        assert actual.keys() == expected.keys(), path
        for key, value in expected.items():
            compare(actual[key], value, path + "." + key)
    elif isinstance(expected, list):
        assert len(actual) == len(expected), path
        for i, value in enumerate(expected):
            compare(actual[i], value, f"{path}[{i}]")
    else:
        assert actual == expected, path


if not __debug__:
    raise RuntimeError("Enable Python assertions")
for file in here.rglob("*.json"):
    load(file)
for file in here.rglob("*.md"):
    for link in re.findall(r"\]\(([^)]+)\)", file.read_text()):
        if not link.startswith("https://"):
            assert (file.parent / link.split("#")[0]).exists(), (file, link)
handoff = load(here / "handoff.json")
inventory = load(here / "feature-inventory.json")
seen = set()
for unit in handoff["units"]:
    assert set(unit["depends_on"]) <= seen, unit
    assert unit["unit"] not in seen, unit
    seen.add(unit["unit"])
    assert (here / unit["package"]).is_file()
    if unit["issue"]:
        assert (here / unit["issue"]).is_file()
# A scheduler following dependencies may run tasks in parallel, even when the
# numbered list happens to put the Rocketbox motion adapter before the packer.
dependencies = {u["unit"]: u["depends_on"] for u in handoff["units"] if u["issue"]}
assert "motion" in dependencies["optimize"], "rocketbox_pack.py imports import_rocketbox_motion"
table = {}
for name, prerequisites in re.findall(r"^\[([^]]+)\]\(issues/[^)]+\) \| ([^|]+) \|",
                                      (here / "dependency-map.md").read_text(), re.M):
    assert name not in table, name
    table[name] = [] if prerequisites == "baseline" else prerequisites.split()
assert table == dependencies, "dependency-map.md differs from handoff.json"
for step, unit in enumerate((u for u in handoff["units"] if u["issue"]), 1):
    expected = " ".join(unit["depends_on"]) or "only the baseline"
    draft = (here / unit["issue"]).read_text()
    assert f"• Step {step} • Requires {expected}." in draft, unit["issue"]
for category in ["fixtures", "issues", "patches", "reference_diffs", "manifests", "verification"]:
    for item in handoff[category]:
        assert (here / item).is_file(), item
for group, status in [("patches", "APPLIES_AND_TESTED"), ("reference_diffs", "REFERENCE_DIFF")]:
    assert handoff[group] == [u["package"] for u in handoff["units"] if u["status"] == status]
assert handoff["issues"] == [u["issue"] for u in handoff["units"] if u["issue"]]
assert set(handoff["patch_sha256"]) == set(handoff["patches"] + handoff["reference_diffs"])
assert handoff["requiring_transfer"] == sum(handoff["counts"][key] for key in
                                             ("DIRECT_PORT", "EXTRACT_AND_ADAPT", "REIMPLEMENT"))
assert len(inventory) == handoff["capabilities"]
assert Counter(row["classification"] for row in inventory) == handoff["counts"]
results = load(here / "results.json")
for case in load(here / "fixtures/editor.json")["cases"]:
    assert any(name.endswith("::" + case["test"]) for name in results["root"]["passed_tests"])
    assert case["test"] in (root / case["source"]).read_text()
ids = [row["id"] for row in inventory]
assert len(set(ids)) == len(ids)
assert ids == [i for unit in handoff["units"] for i in unit["ids"]]
units = {u["unit"]: u for u in handoff["units"]}
for row in inventory:
    unit = units[row["unit"]]
    assert row["id"] in unit["ids"] and row["requires"] == unit["depends_on"], row["id"]
    assert (root / row["source"]).exists(), row["id"]
for name, digest in handoff["patch_sha256"].items():
    assert hashlib.sha256((here / name).read_bytes()).hexdigest() == digest, name
for asset in load(here / "asset-manifest.json"):
    if asset["location"].startswith("tests/assets/"):
        assert hashlib.sha256((root / asset["location"]).read_bytes()).hexdigest() == asset["sha256"]
manifest = load(root / "scenes/demos/manifest.json")
for name, expected in manifest["scenes"].items():
    sample = load(here / "fixtures" / (name + ".json"))
    scene = root / sample["source"]
    assert hashlib.sha256(scene.read_bytes()).hexdigest() == sample["sha256"] == expected["scene_sha256"]
    captures = re.findall(r'performance: ("(?:[^"\\]|\\.)*")', scene.read_text())
    assert [json.loads(json.loads(s) or "{}") for s in captures] == sample["scores"]
    assert sample["expected"] == expected
if "--solvers" in sys.argv:
    sample = load(here / "fixtures/solvers.json")
    result = subprocess.check_output(["cargo", "run", "--locked", "-q", "-p", "core", "--example", "preservation"], cwd=root)
    compare(json.loads(result), sample)
print(f"Checked {len(ids)} IDs, {len(manifest['scenes'])} demos and handoff paths")
