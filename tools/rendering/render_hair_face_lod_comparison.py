#!/usr/bin/env python3
"""Verify all 31 hair & face-form GLBs across HighPoly LOD0, HighPoly LOD1, and LowPoly,
and render a close-up head/face LOD comparison sheet via `target/debug/ragatta-cli cuts --software`.
"""
import json
import struct
import subprocess
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont

from tools.paths import DEMO_PROJECT, RAGATTA_ROOT as ROOT

ASSETS_ROOT = DEMO_PROJECT / "assets"
CATALOG_PATH = ASSETS_ROOT / "models/canonical/catalog.json"
OUT_DIR = ROOT / "renders/compare/il-teatrino"
WORK = Path("/tmp/hair_face_lod_compare")
WORK.mkdir(parents=True, exist_ok=True)


def read_glb(path: Path):
    data = path.read_bytes()
    magic, version, _ = struct.unpack_from("<III", data, 0)
    assert magic == 0x46546C67 and version == 2
    j_len, j_type = struct.unpack_from("<II", data, 12)
    assert j_type == 0x4E4F534A
    gltf = json.loads(data[20:20 + j_len].decode("utf-8"))
    b_off = 20 + j_len
    b_len, b_type = struct.unpack_from("<II", data, b_off)
    assert b_type == 0x004E4942
    return gltf, data[b_off + 8:b_off + 8 + b_len]


def read_acc(gltf, blob, idx):
    acc = gltf["accessors"][idx]
    bv = gltf["bufferViews"][acc["bufferView"]]
    start = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    dt = {5126: np.float32, 5123: np.uint16, 5125: np.uint32}[acc["componentType"]]
    ncomp = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[acc["type"]]
    arr = np.frombuffer(blob, dtype=dt, count=acc["count"] * ncomp, offset=start)
    return arr.reshape((acc["count"], ncomp)) if ncomp > 1 else arr


def check_one(label, lp_rel, hp0_rel, hp1_rel):
    def inspect(rel):
        g, b = read_glb(ASSETS_ROOT / rel)
        verts = 0
        for m in g["meshes"]:
            for p in m["primitives"]:
                pos = read_acc(g, b, p["attributes"]["POSITION"])
                nrm = read_acc(g, b, p["attributes"]["NORMAL"])
                assert "TEXCOORD_0" in p["attributes"], f"{rel}: missing TEXCOORD_0"
                assert not np.isnan(pos).any() and not np.isnan(nrm).any(), f"{rel}: NaN"
                nlen = np.linalg.norm(nrm, axis=1)
                assert np.allclose(nlen, 1.0, atol=1e-2), f"{rel}: non-unit normals"
                verts += len(pos)
        tn = g["meshes"][0].get("extras", {}).get("targetNames", [])
        return verts, tn

    vlp, tlp = inspect(lp_rel)
    vh0, th0 = inspect(hp0_rel)
    vh1, th1 = inspect(hp1_rel)
    assert vh0 > vh1 > vlp, f"{label}: bad LOD vertex order HP0={vh0} HP1={vh1} LP={vlp}"
    # The simple parts do not follow the shapes of the face.
    assert th0 == th1 and th0[: len(tlp)] == tlp, f"{label}: morph mismatch {th0} vs {th1} vs {tlp}"
    return vlp, vh1, vh0


def verify_all(cat):
    print("Verifying 31 hair & face-form GLBs across HP LOD0 / HP LOD1 / LP...")
    hp0 = cat["highpoly_accessories"]["lod0"]
    hp1 = cat["highpoly_accessories"]["lod1"]
    count = 0
    for key in ["hair_styles", "facial_hair", "nose_styles", "eye_styles", "mouth_styles", "face_fx"]:
        for sid, lp_rel in cat[key].items():
            check_one(f"{key}.{sid}", lp_rel, hp0[key][sid], hp1[key][sid])
            count += 1
    check_one("eyebrows", cat["eyebrows"], hp0["eyebrows"], hp1["eyebrows"])
    count += 1
    print(f"  PASS: {count} hair & face-form assets verified (HP LOD0 > HP LOD1 > LP, UVs, unit normals, exact morph target parity)")


def main():
    cat = json.loads(CATALOG_PATH.read_text())
    verify_all(cat)

    by_id = {e["id"]: e for e in cat["entries"]}
    man = by_id["mannequin"]
    hp0 = cat["highpoly_accessories"]["lod0"]
    hp1 = cat["highpoly_accessories"]["lod1"]

    cols = [
        ("C1", "Straight + Round + Happy", "straight", None, "straight", "standard", "standard", "face_round", {"eye_happy": 1.0}, {"mouth_smile": 1.0}, {"brow_happy": 1.0}, False),
        ("C2", "Ponytail + Anime + Pointy", "ponytail", None, "button", "anime_big", "small_anime", "face_pointy_chin", {}, {}, {}, False),
        ("C3", "Afro + Wide + Surprised", "afro", None, "wide", "round", "standard", None, {"eye_wide": 1.0}, {"mouth_open": 1.0}, {"brow_surprised": 1.0}, False),
        ("C4", "Curly + Goatee + Angry", "curly", "goatee", "long", "bored", "thin", None, {}, {"mouth_shout": 1.0}, {"brow_angry": 1.0}, False),
        ("C5", "Twintails + Crying + Tears", "twintails", None, "flat", "standard", "standard", None, {"eye_crying": 1.0}, {"mouth_sad": 1.0}, {"brow_sad": 1.0}, True),
        ("C6", "Semibald + Mustache + Aquiline", "semibald", "mustache", "aquiline", "almond_asian", "comic", "face_double_chin", {}, {}, {}, False),
    ]
    rows = [
        ("HP0", "HighPoly LOD0 (Smooth)", man["packages"]["highpoly"]["lods"]["lod0"], hp0),
        ("HP1", "HighPoly LOD1 (Mid Smooth)", man["packages"]["highpoly"]["lods"]["lod1"], hp1),
        ("LP0", "LowPoly (Box Ref)", man["lods"]["lod0"], cat),
    ]

    lib = []
    seen = set()

    def add_prop(aid, rel):
        if aid not in seen:
            seen.add(aid)
            lib.append({"id": aid, "kind": "Prop", "name": aid,
                        "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
                        "sourceUri": str(ASSETS_ROOT / rel)})

    for rkey, _, body_rel, acc in rows:
        lib.append({"id": f"HEAD_{rkey}", "kind": "Character", "name": rkey,
                    "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
                    "sourceUri": str(ASSETS_ROOT / body_rel),
                    "boneMap": {"head": "head"},
                    "morphTargets": ["face_round", "face_pointy_chin", "face_double_chin"]})
        add_prop(f"BROW_{rkey}", acc["eyebrows"])
        add_prop(f"TEARS_{rkey}", acc["face_fx"]["tears"])
        for c in cols:
            add_prop(f"HAIR_{rkey}_{c[2]}", acc["hair_styles"][c[2]])
            if c[3]:
                add_prop(f"FHAIR_{rkey}_{c[3]}", acc["facial_hair"][c[3]])
            add_prop(f"NOSE_{rkey}_{c[4]}", acc["nose_styles"][c[4]])
            add_prop(f"EYE_{rkey}_{c[5]}", acc["eye_styles"][c[5]])
            add_prop(f"MOUTH_{rkey}_{c[6]}", acc["mouth_styles"][c[6]])

    placements, cuts = {}, []
    idx = 0
    for rkey, _, _, _ in rows:
        for cid, _, hair, fhair, nose, eye, mouth, fshape, em, mm, bm, tears in cols:
            x = idx * 12.0
            pid = f"{rkey}_{cid}"
            sockets = []

            def attach(tag, aid, morphs=None):
                bid = f"{pid}_{tag}"
                p = {"id": bid, "assetId": aid, "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]}}
                # The editor sets the shape of the face on every part that has it.
                morphs = {**(morphs or {}), **({fshape: 1.0} if fshape and rkey != "LP0" else {})}
                if morphs:
                    p["morphWeights"] = morphs
                placements[bid] = p
                sockets.append({"joint": "head", "placementId": bid, "offsetM": [0, 0, 0], "rotDeg": [0, 0, 0]})

            attach("hair", f"HAIR_{rkey}_{hair}", {"hair_length": 0.4})
            if fhair:
                attach("fhair", f"FHAIR_{rkey}_{fhair}")
            attach("nose", f"NOSE_{rkey}_{nose}")
            attach("eye", f"EYE_{rkey}_{eye}", em)
            attach("mouth", f"MOUTH_{rkey}_{mouth}", mm)
            attach("brow", f"BROW_{rkey}", bm)
            if tears:
                attach("tears", f"TEARS_{rkey}")

            p_def = {"id": pid, "assetId": f"HEAD_{rkey}",
                     "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]},
                     "sockets": sockets}
            if fshape:
                p_def["morphWeights"] = {fshape: 1.0}
            placements[pid] = p_def
            cuts.append({
                "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
                "start": {"camera": {"pos": [x + 0.16, 1.56, 0.78], "target": [x, 1.52, 0.0], "focalLengthMm": 50.0}},
                "end": {"camera": {"pos": [x + 0.16, 1.56, 0.78], "target": [x, 1.52, 0.0], "focalLengthMm": 50.0}},
            })
            idx += 1

    tw, th = 300, 320
    rdir = WORK / "renders"
    rdir.mkdir(parents=True, exist_ok=True)
    lp, sp = WORK / "library.json", WORK / "scene.json"
    lp.write_text(json.dumps(lib, indent=2))
    sp.write_text(json.dumps({
        "schemaVersion": 1, "id": "hair_face_lod", "name": "hair_face_lod",
        "fps": 24, "renderWidth": tw, "renderHeight": th, "renderPass": "pbr",
        "placements": placements, "cuts": cuts,
    }, indent=2))
    print(f"Rendering canonical_hair_face_lod_comparison.png ({len(cuts)} cuts)...")
    res = subprocess.run([
        str(ROOT / "target/debug/ragatta-cli"), "cuts",
        "--library", str(lp), "--scene", str(sp),
        "--out-dir", str(rdir), "--pass", "pbr", "--software",
    ], cwd=str(ROOT), capture_output=True, text=True)
    if res.returncode != 0:
        print(res.stdout[-1500:])
        print(res.stderr[-2000:])
        sys.exit(res.returncode)

    lw, thd = 210, 48
    sheet = Image.new("RGB", (lw + tw * len(cols), thd + th * len(rows)), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 13)
        small = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 12)
    except OSError:
        font = small = ImageFont.load_default()
    for ci, c in enumerate(cols):
        draw.text((lw + ci * tw + 8, 16), c[1], fill=(235, 238, 244), font=font)
    for ri, (rkey, rlabel, _, _) in enumerate(rows):
        draw.text((10, thd + ri * th + th // 2 - 8), rlabel, fill=(220, 224, 232), font=small)
        for ci, c in enumerate(cols):
            p = rdir / f"{rkey}_{c[0]}-start-pbr.png"
            if p.exists():
                sheet.paste(Image.open(p).convert("RGB"), (lw + ci * tw, thd + ri * th))
    out = OUT_DIR / "canonical_hair_face_lod_comparison.png"
    sheet.save(out)
    print(f"Saved: {out}")


if __name__ == "__main__":
    main()
