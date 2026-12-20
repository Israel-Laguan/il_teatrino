#!/usr/bin/env python3
"""Verify `body_hands` + `body_hands_fingers` across all 18 `highpoly` LOD0/LOD1 GLBs
and render an Ovoid vs 5-Finger hand toggle comparison sheet via `target/debug/ragatta-cli cuts --software`.
"""
import json
import struct
import subprocess
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[4]
ASSETS_ROOT = Path(__file__).resolve().parents[2] / "demo-project/assets"
CATALOG_PATH = ASSETS_ROOT / "models/canonical/catalog.json"
OUT_DIR = ROOT / "renders/compare/il-teatrino"
WORK = Path("/tmp/hands_toggle_compare")
WORK.mkdir(parents=True, exist_ok=True)

POSES = {
    "IDLE": {"upper_arm.L": [0, -5, -72], "forearm.L": [0, -10, 0], "upper_arm.R": [0, 5, 72], "forearm.R": [0, 10, 0]},
    "TPOSE": {},
    "AIM": {
        "spine": [2, 12, 0], "chest": [0, 8, 0], "neck": [0, -10, 0], "head": [0, -10, 0],
        "upper_arm.L": [0, -10, -72], "forearm.L": [0, -20, 0],
        "upper_arm.R": [0, 85, 5], "forearm.R": [0, 5, 0],
    },
}


def read_glb(path: Path):
    data = path.read_bytes()
    j_len, _ = struct.unpack_from("<II", data, 12)
    gltf = json.loads(data[20:20 + j_len].decode("utf-8"))
    b_off = 20 + j_len
    b_len, _ = struct.unpack_from("<II", data, b_off)
    return gltf, data[b_off + 8:b_off + 8 + b_len]


def read_acc(gltf, blob, idx):
    acc = gltf["accessors"][idx]
    bv = gltf["bufferViews"][acc["bufferView"]]
    start = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    dt = {5126: np.float32, 5123: np.uint16, 5125: np.uint32}[acc["componentType"]]
    ncomp = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[acc["type"]]
    arr = np.frombuffer(blob, dtype=dt, count=acc["count"] * ncomp, offset=start)
    return arr.reshape((acc["count"], ncomp)) if ncomp > 1 else arr


def verify(cat):
    print("Verifying body_hands + body_hands_fingers on all 18 highpoly archetypes...")
    cnt = 0
    for e in cat["entries"]:
        if e.get("category") == "imported":
            continue
        hp = e["packages"]["highpoly"]
        assert hp.get("supports_finger_hands") is True
        for lk in ("lod0", "lod1"):
            g, b = read_glb(ASSETS_ROOT / hp["lods"][lk])
            names = {m["name"] for m in g["meshes"]}
            assert "body_hands" in names and "body_hands_fingers" in names, f"{e['id']} {lk}: missing hand nodes"
            for m in g["meshes"]:
                if m["name"] in ("body_hands", "body_hands_fingers"):
                    p = m["primitives"][0]
                    assert "TEXCOORD_0" in p["attributes"]
                    nrm = read_acc(g, b, p["attributes"]["NORMAL"])
                    assert np.allclose(np.linalg.norm(nrm, axis=1), 1.0, atol=1e-2)
        cnt += 1
    print(f"  PASS: {cnt} highpoly archetypes carry both body_hands (ovoid) and body_hands_fingers (5-finger)")


def prov():
    return {"author": "Ragatta", "sourceUrl": "local://canonical", "version": "1", "license": "CC0-1.0"}


def main():
    cat = json.loads(CATALOG_PATH.read_text())
    verify(cat)
    man = next(e for e in cat["entries"] if e["id"] == "mannequin")
    hp = man["packages"]["highpoly"]

    lib = [
        {"id": "PROP-BATON", "kind": "Prop", "name": "Baton",
         "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
         "sourceUri": str(ASSETS_ROOT / "models/canonical/prop_baton.glb")},
        {
            "id": "MAN_HP0", "kind": "Character", "name": "Mannequin HP0",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / hp["lods"]["lod0"]),
            "boneMap": {"hand.R": "hand.R"},
            "poses": {pk: {"id": pk, "label": pk, "legacyEuler": POSES[pk]} for pk in POSES},
            "assembly": {
                "skeleton": "il_teatrino_humanoid_v1",
                "slots": {
                    "mask_hands": {"variants": {"show": {"kind": "node", "node": "body_hands", "provenance": prov()}, "hide": {"kind": "node", "node": "NonExistentNode", "provenance": prov()}}},
                    "mask_hands_fingers": {"variants": {"show": {"kind": "node", "node": "body_hands_fingers", "provenance": prov()}, "hide": {"kind": "node", "node": "NonExistentNode", "provenance": prov()}}},
                },
            },
        },
    ]

    rows = [
        ("OVOID", "Ovoid (has_fingers = false, PBR)", False, "pbr"),
        ("FING_PBR", "5-Finger (has_fingers = true, PBR)", True, "pbr"),
        ("FING_CEL", "5-Finger (has_fingers = true, Cel)", True, "cel"),
    ]
    cols = [
        ("FULL", "Full Body (Idle)", "IDLE", 0.65, 1.10, 3.55, 0.0, 0.94, 38.0, False),
        ("HAND_F", "Left Hand (Front +Z)", "TPOSE", 0.78, 1.42, 0.56, 0.75, 1.42, 55.0, False),
        ("HAND_34", "Left Hand (3/4 Top)", "TPOSE", 0.92, 1.62, 0.44, 0.75, 1.42, 55.0, False),
        ("AIM", "Aim + Baton Grip", "AIM", 0.72, 1.12, 3.55, 0.0, 0.94, 38.0, True),
    ]

    placements, cuts = {}, []
    idx = 0
    for rkey, _, has_f, _ in rows:
        choices = {"mask_hands": "hide", "mask_hands_fingers": "show"} if has_f else {"mask_hands": "show", "mask_hands_fingers": "hide"}
        for ckey, _, pk, cx, cy, cz, tx, ty, fl, baton in cols:
            x = idx * 12.0
            pid = f"{rkey}_{ckey}"
            p = {"id": pid, "assetId": "MAN_HP0", "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]},
                 "poseOrAnim": pk, "assemblyChoices": choices}
            if baton:
                bid = f"{pid}_baton"
                placements[bid] = {"id": bid, "assetId": "PROP-BATON", "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]}}
                p["sockets"] = [{"joint": "hand.R", "placementId": bid, "offsetM": man["sockets"]["hand_r"]["offset_m"], "rotDeg": [0, 0, 0]}]
            placements[pid] = p
            cuts.append({
                "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
                "start": {"camera": {"pos": [x + cx, cy, cz], "target": [x + tx, ty, 0], "focalLengthMm": fl}},
                "end": {"camera": {"pos": [x + cx, cy, cz], "target": [x + tx, ty, 0], "focalLengthMm": fl}},
            })
            idx += 1

    tw, th = 320, 340
    rdir = WORK / "renders"
    rdir.mkdir(parents=True, exist_ok=True)
    lp, sp = WORK / "library.json", WORK / "scene.json"
    lp.write_text(json.dumps(lib, indent=2))
    sp.write_text(json.dumps({"schemaVersion": 1, "id": "hands_toggle", "name": "hands_toggle", "fps": 24, "renderWidth": tw, "renderHeight": th, "renderPass": "pbr", "placements": placements, "cuts": cuts}, indent=2))
    print("Rendering canonical_highpoly_hands_toggle.png (12 cuts x 2 passes)...")
    res = subprocess.run([str(ROOT / "target/debug/ragatta-cli"), "cuts", "--library", str(lp), "--scene", str(sp), "--out-dir", str(rdir), "--pass", "pbr", "--pass", "cel", "--software"], cwd=str(ROOT), capture_output=True, text=True)
    if res.returncode != 0:
        print(res.stdout[-1500:])
        print(res.stderr[-2000:])
        sys.exit(res.returncode)

    lw, top_h = 240, 48
    sheet = Image.new("RGB", (lw + tw * len(cols), top_h + th * len(rows)), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 13)
        small = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 12)
    except OSError:
        font = small = ImageFont.load_default()
    for ci, (_, clbl, *_) in enumerate(cols):
        draw.text((lw + ci * tw + 10, 16), clbl, fill=(235, 238, 244), font=font)
    for ri, (rkey, rlbl, _, pk) in enumerate(rows):
        draw.text((10, top_h + ri * th + th // 2 - 8), rlbl, fill=(220, 224, 232), font=small)
        for ci, (ckey, *_) in enumerate(cols):
            p = rdir / f"{rkey}_{ckey}-start-{pk}.png"
            if p.exists():
                sheet.paste(Image.open(p).convert("RGB"), (lw + ci * tw, top_h + ri * th))
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out = OUT_DIR / "canonical_highpoly_hands_toggle.png"
    sheet.save(out)
    print(f"Saved: {out}")


if __name__ == "__main__":
    main()
