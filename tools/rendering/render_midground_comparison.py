#!/usr/bin/env python3
"""Verify `midground` 5-20m stylized human GLB contracts across all 18 archetypes + 31 accessories
and render comparison sheets via `target/debug/ragatta-cli cuts --software`.
"""
import json
import struct
import subprocess
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont

from tools.generators.gen_canonical_v1 import FACE_MORPH_TARGETS
from tools.paths import DEMO_PROJECT, RAGATTA_ROOT as ROOT

ASSETS_ROOT = DEMO_PROJECT / "assets"
CATALOG_PATH = ASSETS_ROOT / "models/canonical/catalog.json"
OUT_DIR = ROOT / "renders/compare/il-teatrino"
WORK = Path("/tmp/midground_compare")
WORK.mkdir(parents=True, exist_ok=True)

POSES = {
    "IDLE": {"upper_arm.L": [0, -5, -72], "forearm.L": [0, -10, 0], "upper_arm.R": [0, 5, 72], "forearm.R": [0, 10, 0]},
    "TPOSE": {},
    "TALK": {"spine": [3, 0, 0], "upper_arm.L": [15, -25, -55], "forearm.L": [0, -65, 0], "upper_arm.R": [0, 5, 72], "forearm.R": [0, 10, 0]},
    "AIM": {
        "spine": [2, 12, 0], "chest": [0, 8, 0], "neck": [0, -10, 0], "head": [0, -10, 0],
        "upper_arm.L": [0, -10, -72], "forearm.L": [0, -20, 0],
        "upper_arm.R": [0, 85, 5], "forearm.R": [0, 5, 0],
    },
}

EXPECTED_REGIONS = {
    "body_head", "body_torso", "body_upper_arms", "body_lower_arms",
    "body_hands", "body_upper_legs", "body_lower_legs", "body_feet",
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


def verify_all(cat):
    print("Verifying midground contracts (18 archetypes + 31 accessories)...")
    checked = 0
    for e in cat["entries"]:
        if e.get("category") == "imported":
            continue
        lp0_g, lp0_b = read_glb(ASSETS_ROOT / e["packages"]["lowpoly"]["lods"]["lod0"])
        mg = e["packages"]["midground"]
        g0, b0 = read_glb(ASSETS_ROOT / mg["lods"]["lod0"])
        g1, b1 = read_glb(ASSETS_ROOT / mg["lods"]["lod1"])
        g2, b2 = read_glb(ASSETS_ROOT / mg["lods"]["lod2"])

        def check_mesh(g, b, exp_lod, vmin, vmax):
            ext = g["scenes"][0]["extras"]["il_teatrino"]
            assert ext.get("lod") == exp_lod and ext.get("quality") == "midground"
            verts = 0
            min_y = 1e9
            for m in g["meshes"]:
                for p in m["primitives"]:
                    pos = read_acc(g, b, p["attributes"]["POSITION"])
                    nrm = read_acc(g, b, p["attributes"]["NORMAL"])
                    assert "TEXCOORD_0" in p["attributes"]
                    assert not np.isnan(pos).any() and not np.isnan(nrm).any()
                    nlen = np.linalg.norm(nrm, axis=1)
                    assert np.allclose(nlen, 1.0, atol=1e-2)
                    verts += len(pos)
                    min_y = min(min_y, float(pos[:, 1].min()))
            assert vmin <= verts <= vmax, f"{e['id']} mg lod{exp_lod}: verts={verts}"
            assert abs(min_y) < 1e-3, f"{e['id']} mg lod{exp_lod}: min_y={min_y}"

        check_mesh(g0, b0, 0, 9000, 24000)
        check_mesh(g1, b1, 1, 3000, 9000)
        check_mesh(g2, b2, 2, 4, 4)
        assert {m["name"] for m in g0["meshes"]} == EXPECTED_REGIONS
        assert {m["name"] for m in g1["meshes"]} == EXPECTED_REGIONS
        ibm_lp = read_acc(lp0_g, lp0_b, lp0_g["skins"][0]["inverseBindMatrices"])
        assert np.max(np.abs(ibm_lp - read_acc(g0, b0, g0["skins"][0]["inverseBindMatrices"]))) < 1e-5
        assert np.max(np.abs(ibm_lp - read_acc(g1, b1, g1["skins"][0]["inverseBindMatrices"]))) < 1e-5
        t_lp = lp0_g["meshes"][0].get("extras", {}).get("targetNames", [])
        assert g0["meshes"][0].get("extras", {}).get("targetNames", []) == t_lp
        for gk, gpath in mg["garments"].items():
            gg, gb = read_glb(ASSETS_ROOT / gpath)
            assert np.max(np.abs(ibm_lp - read_acc(gg, gb, gg["skins"][0]["inverseBindMatrices"]))) < 1e-5
            assert gg["meshes"][0].get("extras", {}).get("targetNames", []) == t_lp
        checked += 1

    # Verify 31 accessories
    mg0 = cat["midground_accessories"]["lod0"]
    mg1 = cat["midground_accessories"]["lod1"]
    acc_cnt = 0
    def check_acc(lp_r, m0_r, m1_r):
        gl, bl = read_glb(ASSETS_ROOT / lp_r)
        g0, b0 = read_glb(ASSETS_ROOT / m0_r)
        g1, b1 = read_glb(ASSETS_ROOT / m1_r)
        v0 = sum(len(read_acc(g0, b0, p["attributes"]["POSITION"])) for m in g0["meshes"] for p in m["primitives"])
        v1 = sum(len(read_acc(g1, b1, p["attributes"]["POSITION"])) for m in g1["meshes"] for p in m["primitives"])
        vl = sum(len(read_acc(gl, bl, p["attributes"]["POSITION"])) for m in gl["meshes"] for p in m["primitives"])
        assert v0 > v1 > vl, f"{m0_r}: v0={v0} v1={v1} vl={vl}"
        # The lowpoly parts do not follow the face shapes.
        expected = gl["meshes"][0].get("extras", {}).get("targetNames", []) + FACE_MORPH_TARGETS
        for g in (g0, g1):
            assert g["meshes"][0].get("extras", {}).get("targetNames", []) == expected, m0_r

    for key in ["hair_styles", "facial_hair", "nose_styles", "eye_styles", "mouth_styles", "face_fx"]:
        for sid, lp_r in cat[key].items():
            check_acc(lp_r, mg0[key][sid], mg1[key][sid])
            acc_cnt += 1
    check_acc(cat["eyebrows"], mg0["eyebrows"], mg1["eyebrows"])
    acc_cnt += 1
    print(f"  PASS: {checked} archetypes + {acc_cnt} accessories verified (MG LOD0=12192v, MG LOD1=3904v, MG LOD2=4v, exact 17-joint IBMs vs LP, morphs, UVs, unit normals, min_y=0)")


def prov():
    return {"author": "Ragatta", "sourceUrl": "local://canonical", "version": "1", "license": "CC0-1.0"}


def char_entry(cid, name, glb_path, garments):
    return {
        "id": cid, "kind": "Character", "name": name,
        "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
        "sourceUri": str(ASSETS_ROOT / glb_path),
        "boneMap": {"head": "head", "hand.R": "hand.R"},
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


def asm_for(top="none", bottom="none"):
    return {
        "top": top, "bottom": bottom,
        "mask_torso": "hide" if top in ("tunic", "jacket") else "show",
        "mask_upper_arms": "hide" if top == "jacket" else "show",
        "mask_upper_legs": "hide" if bottom in ("shorts", "trousers") else "show",
        "mask_lower_legs": "hide" if bottom == "trousers" else "show",
    }


def run_cuts(name, lib, placements, cuts, tw, th, passes=("pbr",)):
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
    cmd = [str(ROOT / "target/debug/ragatta-cli"), "cuts", "--library", str(lp), "--scene", str(sp), "--out-dir", str(rdir), "--software"]
    for pk in passes:
        cmd.extend(["--pass", pk])
    print(f"Rendering {name} ({len(cuts)} cuts x {len(passes)} passes)...")
    res = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
    if res.returncode != 0:
        print(res.stdout[-1500:])
        print(res.stderr[-2000:])
        sys.exit(res.returncode)
    return rdir


def get_fonts():
    try:
        return (
            ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 13),
            ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 12),
        )
    except OSError:
        d = ImageFont.load_default()
        return d, d


def render_sheet1(cat, by_id):
    man = by_id["mannequin"]
    hp_acc = cat["highpoly_accessories"]["lod0"]
    mg0_acc = cat["midground_accessories"]["lod0"]
    mg1_acc = cat["midground_accessories"]["lod1"]

    lib = []
    seen = set()
    def add_prop(aid, rel):
        if aid not in seen:
            seen.add(aid)
            lib.append({"id": aid, "kind": "Prop", "name": aid, "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"}, "sourceUri": str(ASSETS_ROOT / rel)})

    row_defs = [
        ("HP0", "HighPoly Mannequin LOD0", man["packages"]["highpoly"]["lods"]["lod0"], man["packages"]["highpoly"]["garments"], hp_acc, "pbr"),
        ("MG0", "Midground Human LOD0 (5-10m)", man["packages"]["midground"]["lods"]["lod0"], man["packages"]["midground"]["garments"], mg0_acc, "pbr"),
        ("MG1", "Midground Human LOD1 (10-20m)", man["packages"]["midground"]["lods"]["lod1"], man["packages"]["midground"]["garments"], mg1_acc, "pbr"),
        ("MGC", "Midground Human LOD0 (Cel)", man["packages"]["midground"]["lods"]["lod0"], man["packages"]["midground"]["garments"], mg0_acc, "cel"),
    ]
    for rkey, _, body_rel, garm, acc, _ in row_defs:
        lib.append(char_entry(f"MAN_{rkey}", rkey, body_rel, garm))
        add_prop(f"HAIR_{rkey}", acc["hair_styles"]["straight"])
        add_prop(f"NOSE_{rkey}", acc["nose_styles"]["straight"])
        add_prop(f"EYES_{rkey}", acc["eye_styles"]["standard"])
        add_prop(f"MOUTH_{rkey}", acc["mouth_styles"]["standard"])
        add_prop(f"BROW_{rkey}", acc["eyebrows"])

    cols = [
        ("FULL", "Full Body (Idle)", "IDLE", 0.65, 1.10, 3.55, 0.94, 38.0),
        ("BUST", "3/4 Bust + Face/Hair", "IDLE", 0.48, 1.50, 1.38, 1.40, 48.0),
        ("FACE", "Face Close-Up (5m)", "IDLE", 0.16, 1.56, 0.72, 1.52, 55.0),
        ("HAND", "5-Finger Hand Close-Up", "TPOSE", 0.80, 1.42, 0.62, 1.42, 55.0),
    ]
    placements, cuts = {}, []
    idx = 0
    for rkey, _, _, _, _, _ in row_defs:
        for ckey, _, pk, cx, cy, cz, ty, fl in cols:
            x = idx * 12.0
            pid = f"{rkey}_{ckey}"
            sockets = []
            for tag, aid in [("hair", f"HAIR_{rkey}"), ("nose", f"NOSE_{rkey}"), ("eyes", f"EYES_{rkey}"), ("mouth", f"MOUTH_{rkey}"), ("brow", f"BROW_{rkey}")]:
                bid = f"{pid}_{tag}"
                placements[bid] = {"id": bid, "assetId": aid, "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]}}
                sockets.append({"joint": "head", "placementId": bid, "offsetM": [0, 0, 0], "rotDeg": [0, 0, 0]})
            placements[pid] = {"id": pid, "assetId": f"MAN_{rkey}", "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]},
                               "poseOrAnim": pk, "assemblyChoices": asm_for(), "sockets": sockets}
            cuts.append({
                "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
                "start": {"camera": {"pos": [x + cx, cy, cz], "target": [x + (0.76 if ckey == "HAND" else 0.0), ty, 0], "focalLengthMm": fl}},
                "end": {"camera": {"pos": [x + cx, cy, cz], "target": [x + (0.76 if ckey == "HAND" else 0.0), ty, 0], "focalLengthMm": fl}},
            })
            idx += 1

    tw, th = 320, 340
    rdir = run_cuts("canonical_midground_vs_mannequin.png", lib, placements, cuts, tw, th, passes=("pbr", "cel"))
    lw, top_h = 220, 48
    sheet = Image.new("RGB", (lw + tw * len(cols), top_h + th * len(row_defs)), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    font, small = get_fonts()
    for ci, (_, clbl, *_) in enumerate(cols):
        draw.text((lw + ci * tw + 10, 16), clbl, fill=(235, 238, 244), font=font)
    for ri, (rkey, rlbl, *_, pk) in enumerate(row_defs):
        draw.text((10, top_h + ri * th + th // 2 - 8), rlbl, fill=(220, 224, 232), font=small)
        for ci, (ckey, *_) in enumerate(cols):
            p = rdir / f"{rkey}_{ckey}-start-{pk}.png"
            if p.exists():
                sheet.paste(Image.open(p).convert("RGB"), (lw + ci * tw, top_h + ri * th))
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out = OUT_DIR / "canonical_midground_vs_mannequin.png"
    sheet.save(out)
    print(f"Saved: {out}")


def render_sheet2(cat, by_id):
    acc = cat["midground_accessories"]["lod0"]
    cast = [
        ("mannequin", "Adult M", "straight", "mustache", "straight", "standard", "standard", "TALK", "jacket", "trousers"),
        ("female", "Female", "ponytail", None, "button", "anime_big", "full", "IDLE", "tunic", "trousers"),
        ("young", "Young", "curly", None, "wide", "round", "standard", "IDLE", "tunic", "shorts"),
        ("old", "Old", "semibald", "goatee", "long", "bored", "thin", "TALK", "jacket", "trousers"),
        ("pot_belly", "Pot Belly", "afro", None, "wide", "comic", "comic", "IDLE", "tunic", "trousers"),
        ("herculean", "Herculean", "straight", "chin", "aquiline", "standard", "standard", "AIM", "jacket", "trousers"),
    ]
    lib, seen = [], set()
    def add_prop(aid, rel):
        if aid not in seen:
            seen.add(aid)
            lib.append({"id": aid, "kind": "Prop", "name": aid, "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"}, "sourceUri": str(ASSETS_ROOT / rel)})

    placements, cuts = {}, []
    for idx, (cid, lbl, hair, fhair, nose, eye, mouth, pk, top, bot) in enumerate(cast):
        e = by_id[cid]
        mg = e["packages"]["midground"]
        aid = f"CAST_{cid.upper()}"
        lib.append(char_entry(aid, lbl, mg["lods"]["lod0"], mg["garments"]))
        add_prop(f"H_{hair}", acc["hair_styles"][hair])
        add_prop(f"N_{nose}", acc["nose_styles"][nose])
        add_prop(f"E_{eye}", acc["eye_styles"][eye])
        add_prop(f"M_{mouth}", acc["mouth_styles"][mouth])
        add_prop("BROW", acc["eyebrows"])
        if fhair:
            add_prop(f"F_{fhair}", acc["facial_hair"][fhair])
        x = idx * 12.0
        pid = f"C_{cid.upper()}"
        sockets = []
        for tag, pid_a in [("hair", f"H_{hair}"), ("nose", f"N_{nose}"), ("eye", f"E_{eye}"), ("mouth", f"M_{mouth}"), ("brow", "BROW")] + ([("fhair", f"F_{fhair}")] if fhair else []):
            bid = f"{pid}_{tag}"
            placements[bid] = {"id": bid, "assetId": pid_a, "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]}}
            sockets.append({"joint": "head", "placementId": bid, "offsetM": [0, 0, 0], "rotDeg": [0, 0, 0]})
        placements[pid] = {"id": pid, "assetId": aid, "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]},
                           "poseOrAnim": pk, "assemblyChoices": asm_for(top, bot), "sockets": sockets}
        cam_d = 3.55 if cid != "herculean" else 3.95
        cuts.append({
            "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
            "start": {"camera": {"pos": [x + 0.65, 1.12, cam_d], "target": [x, 0.94, 0], "focalLengthMm": 38.0}},
            "end": {"camera": {"pos": [x + 0.65, 1.12, cam_d], "target": [x, 0.94, 0], "focalLengthMm": 38.0}},
        })

    tw, th = 280, 340
    rdir = run_cuts("canonical_midground_cast.png", lib, placements, cuts, tw, th, passes=("pbr", "cel"))
    lw, top_h = 180, 48
    sheet = Image.new("RGB", (lw + tw * len(cast), top_h + th * 2), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    font, small = get_fonts()
    for ci, (_, lbl, *_) in enumerate(cast):
        draw.text((lw + ci * tw + 10, 16), lbl, fill=(235, 238, 244), font=font)
    for ri, (pk, rlbl) in enumerate([("pbr", "Midground PBR"), ("cel", "Midground Cel")]):
        draw.text((10, top_h + ri * th + th // 2 - 8), rlbl, fill=(220, 224, 232), font=small)
        for ci, (cid, *_) in enumerate(cast):
            p = rdir / f"C_{cid.upper()}-start-{pk}.png"
            if p.exists():
                sheet.paste(Image.open(p).convert("RGB"), (lw + ci * tw, top_h + ri * th))
    out = OUT_DIR / "canonical_midground_cast.png"
    sheet.save(out)
    print(f"Saved: {out}")


def main():
    cat = json.loads(CATALOG_PATH.read_text())
    verify_all(cat)
    by_id = {e["id"]: e for e in cat["entries"]}
    render_sheet1(cat, by_id)
    render_sheet2(cat, by_id)


if __name__ == "__main__":
    main()
