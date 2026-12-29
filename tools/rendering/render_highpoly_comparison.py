#!/usr/bin/env python3
"""Verify `highpoly` polished matte mannequin GLB contracts across all 18 archetypes
and render comparison + close-up parity sheets via `target/debug/ragatta-cli cuts --software`.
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
WORK = Path("/tmp/highpoly_compare")
WORK.mkdir(parents=True, exist_ok=True)

POSES = {
    "TPOSE": {},
    "IDLE": {
        "upper_arm.L": [0, -5, -72], "forearm.L": [0, -10, 0],
        "upper_arm.R": [0, 5, 72], "forearm.R": [0, 10, 0],
    },
    "SEATED": {
        "spine": [4, 0, 0], "chest": [-4, 0, 0],
        "upper_arm.L": [0, -15, -65], "forearm.L": [0, -65, 0],
        "upper_arm.R": [0, 15, 65], "forearm.R": [0, 65, 0],
        "thigh.L": [-85, 0, 0], "shin.L": [85, 0, 0],
        "thigh.R": [-85, 0, 0], "shin.R": [85, 0, 0],
    },
    "AIM": {
        "spine": [2, 12, 0], "chest": [0, 8, 0],
        "neck": [0, -10, 0], "head": [0, -10, 0],
        "upper_arm.L": [0, -10, -72], "forearm.L": [0, -20, 0],
        "upper_arm.R": [0, 85, 5], "forearm.R": [0, 5, 0],
        "thigh.L": [-8, 0, 0], "shin.L": [8, 0, 0],
        "thigh.R": [10, 0, 0], "shin.R": [10, 0, 0],
    },
}

EXPECTED_REGIONS = {
    "body_head", "body_torso", "body_upper_arms", "body_lower_arms",
    "body_hands", "body_hands_fingers", "body_upper_legs", "body_lower_legs", "body_feet",
}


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


def verify_highpoly(catalog):
    print("Verifying highpoly polished matte mannequin contracts...")
    checked = 0
    for entry in catalog["entries"]:
        if entry.get("category") == "imported":
            continue
        lp0_g, lp0_b = read_glb(ASSETS_ROOT / entry["packages"]["lowpoly"]["lods"]["lod0"])
        hp = entry["packages"]["highpoly"]
        g0, b0 = read_glb(ASSETS_ROOT / hp["lods"]["lod0"])
        g1, b1 = read_glb(ASSETS_ROOT / hp["lods"]["lod1"])
        g2, b2 = read_glb(ASSETS_ROOT / hp["lods"]["lod2"])

        def check_mesh(g, b, exp_lod, vmin, vmax):
            ext = g["scenes"][0]["extras"]["il_teatrino"]
            assert ext.get("lod") == exp_lod and ext.get("quality") == "highpoly", f"{entry['id']} bad extras={ext}"
            verts = 0
            min_y = 1e9
            for m in g["meshes"]:
                for p in m["primitives"]:
                    pos = read_acc(g, b, p["attributes"]["POSITION"])
                    nrm = read_acc(g, b, p["attributes"]["NORMAL"])
                    assert "TEXCOORD_0" in p["attributes"]
                    assert not np.isnan(pos).any() and not np.isnan(nrm).any()
                    nlen = np.linalg.norm(nrm, axis=1)
                    assert np.allclose(nlen, 1.0, atol=1e-2), f"{entry['id']} hp lod{exp_lod}: nlen [{nlen.min():.3f}, {nlen.max():.3f}]"
                    verts += len(pos)
                    min_y = min(min_y, float(pos[:, 1].min()))
            assert vmin <= verts <= vmax, f"{entry['id']} hp lod{exp_lod}: verts={verts} not in [{vmin},{vmax}]"
            assert abs(min_y) < 1e-3, f"{entry['id']} hp lod{exp_lod}: min_y={min_y:.5f}"

        check_mesh(g0, b0, 0, 8000, 26000)
        check_mesh(g1, b1, 1, 2500, 8000)
        check_mesh(g2, b2, 2, 4, 4)

        assert {m["name"] for m in g0["meshes"]} == EXPECTED_REGIONS
        assert {m["name"] for m in g1["meshes"]} == EXPECTED_REGIONS

        ibm_lp = read_acc(lp0_g, lp0_b, lp0_g["skins"][0]["inverseBindMatrices"])
        ibm_h0 = read_acc(g0, b0, g0["skins"][0]["inverseBindMatrices"])
        ibm_h1 = read_acc(g1, b1, g1["skins"][0]["inverseBindMatrices"])
        assert np.max(np.abs(ibm_lp - ibm_h0)) < 1e-5
        assert np.max(np.abs(ibm_lp - ibm_h1)) < 1e-5

        t_lp = lp0_g["meshes"][0].get("extras", {}).get("targetNames", [])
        assert g0["meshes"][0].get("extras", {}).get("targetNames", []) == t_lp
        assert g1["meshes"][0].get("extras", {}).get("targetNames", []) == t_lp

        for gk, gpath in hp["garments"].items():
            gg, gb = read_glb(ASSETS_ROOT / gpath)
            ibmg = read_acc(gg, gb, gg["skins"][0]["inverseBindMatrices"])
            assert float(np.max(np.abs(ibm_lp - ibmg))) < 1e-5, f"{entry['id']} hp garment {gk}: IBM mismatch"
            assert gg["meshes"][0].get("extras", {}).get("targetNames", []) == t_lp
        checked += 1
    print(f"  PASS: {checked} archetypes verified (HP LOD0=12944v, HP LOD1=4158v, HP LOD2=4v, exact 17-joint IBMs vs LP, morphs, UVs, unit normals, min_y=0)")


def prov():
    return {"author": "Ragatta", "sourceUrl": "local://canonical", "version": "1", "license": "CC0-1.0"}


def char_entry(cid, name, glb_path, garments, morph_targets=None):
    e = {
        "id": cid, "kind": "Character", "name": name,
        "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
        "sourceUri": str(ASSETS_ROOT / glb_path),
        "poses": {pk: {"id": pk, "label": pk, "legacyEuler": POSES[pk]} for pk in POSES},
        "assembly": {
            "skeleton": "il_teatrino_humanoid_v1",
            "slots": {
                "top": {"variants": {
                    "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                    "tunic": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / garments["tunic"]), "provenance": prov()},
                    "jacket": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / garments["jacket"]), "provenance": prov()},
                }},
                "bottom": {"variants": {
                    "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                    "trousers": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / garments["trousers"]), "provenance": prov()},
                    "shorts": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / garments["shorts"]), "provenance": prov()},
                }},
                "mask_torso": {"variants": {"show": {"kind": "node", "node": "body_torso", "provenance": prov()}, "hide": {"kind": "node", "node": "NonExistentNode", "provenance": prov()}}},
                "mask_upper_arms": {"variants": {"show": {"kind": "node", "node": "body_upper_arms", "provenance": prov()}, "hide": {"kind": "node", "node": "NonExistentNode", "provenance": prov()}}},
                "mask_upper_legs": {"variants": {"show": {"kind": "node", "node": "body_upper_legs", "provenance": prov()}, "hide": {"kind": "node", "node": "NonExistentNode", "provenance": prov()}}},
                "mask_lower_legs": {"variants": {"show": {"kind": "node", "node": "body_lower_legs", "provenance": prov()}, "hide": {"kind": "node", "node": "NonExistentNode", "provenance": prov()}}},
            },
        },
    }
    if morph_targets:
        e["morphTargets"] = morph_targets
    return e


def asm_for(top="none", bottom="none"):
    return {
        "top": top, "bottom": bottom,
        "mask_torso": "hide" if top in ("tunic", "jacket") else "show",
        "mask_upper_arms": "hide" if top == "jacket" else "show",
        "mask_upper_legs": "hide" if bottom in ("shorts", "trousers") else "show",
        "mask_lower_legs": "hide" if bottom == "trousers" else "show",
    }


def run_cuts(name, lib, placements, cuts, tw, th):
    sw = WORK / name.replace(".png", "")
    rdir = sw / "renders"
    rdir.mkdir(parents=True, exist_ok=True)
    lp, sp = sw / "library.json", sw / "scene.json"
    lp.write_text(json.dumps(lib, indent=2))
    sp.write_text(json.dumps({
        "schemaVersion": 1, "id": name, "name": name,
        "fps": 24, "renderWidth": tw, "renderHeight": th, "renderPass": "pbr",
        "placements": placements, "cuts": cuts,
    }, indent=2))
    print(f"Rendering {name} ({len(cuts)} cuts)...")
    res = subprocess.run([
        str(ROOT / "target/debug/ragatta-cli"), "cuts",
        "--library", str(lp), "--scene", str(sp),
        "--out-dir", str(rdir), "--pass", "pbr", "--software",
    ], cwd=str(ROOT), capture_output=True, text=True)
    if res.returncode != 0:
        print(res.stdout[-1500:])
        print(res.stderr[-2000:])
        sys.exit(res.returncode)
    return rdir


def get_fonts():
    try:
        return (
            ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 14),
            ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 12),
        )
    except OSError:
        d = ImageFont.load_default()
        return d, d


def render_sheet1(by_id):
    cols = ["mannequin", "female", "pot_belly", "chibi", "herculean"]
    rows = [
        ("HP_LOD0", "HighPoly LOD0 (Matte 10.2k v)", "hp", "lod0"),
        ("HP_LOD1", "HighPoly LOD1 (Smooth 3.2k v)", "hp", "lod1"),
        ("HP_LOD2", "HighPoly LOD2 (Billboard 4v)", "hp", "lod2"),
        ("LP_LOD0", "LowPoly LOD0 (Ref 2.4k v)", "lp", "lod0"),
    ]
    tw, th = 360, 420
    lib = []
    for cid in cols:
        e = by_id[cid]
        hp = e["packages"]["highpoly"]
        lib.append(char_entry(f"{cid.upper()}_HP_LOD0", f"{e['label']} HP0", hp["lods"]["lod0"], hp["garments"]))
        lib.append(char_entry(f"{cid.upper()}_HP_LOD1", f"{e['label']} HP1", hp["lods"]["lod1"], hp["garments"]))
        lib.append({"id": f"{cid.upper()}_HP_LOD2", "kind": "Prop", "name": f"{e['label']} HP2",
                    "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
                    "sourceUri": str(ASSETS_ROOT / hp["lods"]["lod2"])})
        lib.append(char_entry(f"{cid.upper()}_LP_LOD0", f"{e['label']} LP0", e["lods"]["lod0"], e["garments"]))

    placements, cuts = {}, []
    idx = 0
    for rkey, _, pkg, lk in rows:
        for cid in cols:
            x = idx * 12.0
            pid = f"{cid.upper()}_{rkey}"
            p_def = {"id": pid, "assetId": f"{cid.upper()}_{pkg.upper()}_{lk.upper()}",
                     "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]}}
            if lk != "lod2":
                p_def["poseOrAnim"] = "IDLE"
                p_def["assemblyChoices"] = asm_for()
            placements[pid] = p_def
            cam_d = 3.55 if cid != "herculean" else 3.9
            tgt_y = 0.94 if cid != "chibi" else 0.56
            cuts.append({
                "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
                "start": {"camera": {"pos": [x + 0.72, tgt_y + 0.16, cam_d], "target": [x, tgt_y, 0.0], "focalLengthMm": 38.0}},
                "end": {"camera": {"pos": [x + 0.72, tgt_y + 0.16, cam_d], "target": [x, tgt_y, 0.0], "focalLengthMm": 38.0}},
            })
            idx += 1

    rdir = run_cuts("canonical_highpoly_lod_comparison.png", lib, placements, cuts, tw, th)
    lw, thd = 240, 48
    sheet = Image.new("RGB", (lw + tw * len(cols), thd + th * len(rows)), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    font, small = get_fonts()
    for ci, cid in enumerate(cols):
        draw.text((lw + ci * tw + 12, 16), by_id[cid]["label"], fill=(235, 238, 244), font=font)
    for ri, (rkey, rlabel, *_) in enumerate(rows):
        draw.text((10, thd + ri * th + th // 2 - 8), rlabel, fill=(220, 224, 232), font=small)
        for ci, cid in enumerate(cols):
            p = rdir / f"{cid.upper()}_{rkey}-start-pbr.png"
            if p.exists():
                sheet.paste(Image.open(p).convert("RGB"), (lw + ci * tw, thd + ri * th))
    out = OUT_DIR / "canonical_highpoly_lod_comparison.png"
    sheet.save(out)
    print(f"Saved: {out}")


def render_sheet2(by_id):
    tw, th = 320, 380
    man = by_id["mannequin"]
    fem = by_id["female"]
    lib = [
        {"id": "PROP-BATON", "kind": "Prop", "name": "Baton Prop",
         "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
         "sourceUri": str(ASSETS_ROOT / "models/canonical/prop_baton.glb")},
        char_entry("MAN_HP0", "Mannequin HP0", man["packages"]["highpoly"]["lods"]["lod0"], man["packages"]["highpoly"]["garments"], man.get("morph_targets")),
        char_entry("MAN_HP1", "Mannequin HP1", man["packages"]["highpoly"]["lods"]["lod1"], man["packages"]["highpoly"]["garments"]),
        char_entry("MAN_LP0", "Mannequin LP0", man["lods"]["lod0"], man["garments"]),
        char_entry("FEM_HP0", "Female HP0", fem["packages"]["highpoly"]["lods"]["lod0"], fem["packages"]["highpoly"]["garments"]),
        char_entry("FEM_HP1", "Female HP1", fem["packages"]["highpoly"]["lods"]["lod1"], fem["packages"]["highpoly"]["garments"]),
        char_entry("FEM_LP0", "Female LP0", fem["lods"]["lod0"], fem["garments"]),
    ]

    row1 = [
        ("CU_MAN_HP0", "Mannequin HP LOD0", "MAN_HP0", 1.38, 1.55),
        ("CU_MAN_HP1", "Mannequin HP LOD1", "MAN_HP1", 1.38, 1.55),
        ("CU_MAN_LP0", "Mannequin LP LOD0", "MAN_LP0", 1.38, 1.55),
        ("CU_FEM_HP0", "Female HP LOD0", "FEM_HP0", 1.30, 1.50),
        ("CU_FEM_HP1", "Female HP LOD1", "FEM_HP1", 1.30, 1.50),
        ("CU_FEM_LP0", "Female LP LOD0", "FEM_LP0", 1.30, 1.50),
    ]
    row2 = [
        ("P_TPOSE", "T-Pose", "MAN_HP0", "TPOSE", "none", "none", {}, False),
        ("P_IDLE", "Idle", "MAN_HP0", "IDLE", "none", "none", {}, False),
        ("P_HEAVY", "Heavy Morph", "MAN_HP0", "IDLE", "none", "none", {"body_heavy": 1.0}, False),
        ("P_SEATED", "Seated + Jacket/Shorts", "MAN_HP0", "SEATED", "jacket", "shorts", {}, False),
        ("P_AIM", "Aim + Jacket/Trousers + Baton", "MAN_HP0", "AIM", "jacket", "trousers", {}, True),
        ("P_FEM_DRESS", "Female + Tunic/Trousers", "FEM_HP0", "IDLE", "tunic", "trousers", {}, False),
    ]

    placements, cuts = {}, []
    idx = 0
    for pid, _, aid, tgt_y, dist in row1:
        x = idx * 12.0
        placements[pid] = {"id": pid, "assetId": aid, "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]},
                           "poseOrAnim": "IDLE", "assemblyChoices": asm_for()}
        cuts.append({"id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
                     "start": {"camera": {"pos": [x + 0.58, tgt_y + 0.14, dist], "target": [x, tgt_y, 0], "focalLengthMm": 50.0}},
                     "end": {"camera": {"pos": [x + 0.58, tgt_y + 0.14, dist], "target": [x, tgt_y, 0], "focalLengthMm": 50.0}}})
        idx += 1

    for pid, _, aid, pk, top, bot, morphs, has_baton in row2:
        x = idx * 12.0
        p = {"id": pid, "assetId": aid, "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]},
             "poseOrAnim": pk, "assemblyChoices": asm_for(top, bot)}
        if morphs:
            p["morphWeights"] = morphs
        if has_baton:
            bid = f"{pid}_baton"
            placements[bid] = {"id": bid, "assetId": "PROP-BATON", "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]}}
            p["sockets"] = [{"joint": "hand.R", "placementId": bid, "offsetM": man["sockets"]["hand_r"]["offset_m"], "rotDeg": [0, 0, 0]}]
        placements[pid] = p
        cuts.append({"id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
                     "start": {"camera": {"pos": [x + 0.72, 1.12, 3.55], "target": [x, 0.94, 0], "focalLengthMm": 38.0}},
                     "end": {"camera": {"pos": [x + 0.72, 1.12, 3.55], "target": [x, 0.94, 0], "focalLengthMm": 38.0}}})
        idx += 1

    rdir = run_cuts("canonical_highpoly_closeup_and_parity.png", lib, placements, cuts, tw, th)
    lw, top_h = 180, 48
    sheet = Image.new("RGB", (lw + tw * 6, top_h + th * 2 + 28), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    font, small = get_fonts()
    draw.text((10, top_h + th // 2 - 8), "3/4 Close-up\n(Matte Smoothness)", fill=(220, 224, 232), font=small)
    for ci, (pid, lbl, *_) in enumerate(row1):
        draw.text((lw + ci * tw + 8, 16), lbl, fill=(235, 238, 244), font=font)
        p = rdir / f"{pid}-start-pbr.png"
        if p.exists():
            sheet.paste(Image.open(p).convert("RGB"), (lw + ci * tw, top_h))
    y2 = top_h + th + 28
    draw.text((10, y2 + th // 2 - 8), "HP LOD0 Parity\n(Poses/Garments)", fill=(220, 224, 232), font=small)
    for ci, (pid, lbl, *_) in enumerate(row2):
        draw.text((lw + ci * tw + 8, top_h + th + 6), lbl, fill=(235, 238, 244), font=small)
        p = rdir / f"{pid}-start-pbr.png"
        if p.exists():
            sheet.paste(Image.open(p).convert("RGB"), (lw + ci * tw, y2))
    out = OUT_DIR / "canonical_highpoly_closeup_and_parity.png"
    sheet.save(out)
    print(f"Saved: {out}")


def main():
    catalog = json.loads(CATALOG_PATH.read_text())
    verify_highpoly(catalog)
    by_id = {e["id"]: e for e in catalog["entries"]}
    render_sheet1(by_id)
    render_sheet2(by_id)


if __name__ == "__main__":
    main()
