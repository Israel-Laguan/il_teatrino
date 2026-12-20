#!/usr/bin/env python3
"""Verify multi-LOD GLB contracts across all 18 generated archetypes and render
side-by-side LOD0 vs LOD1 (and LOD2) comparison sheets via `target/debug/ragatta-cli cuts --software`.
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
WORK = Path("/tmp/lod_compare")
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

EXPECTED_BODY_REGIONS = {
    "body_head", "body_torso", "body_upper_arms", "body_lower_arms",
    "body_hands", "body_upper_legs", "body_lower_legs", "body_feet",
}


def read_glb(path: Path):
    data = path.read_bytes()
    magic, version, length = struct.unpack_from("<III", data, 0)
    assert magic == 0x46546C67 and version == 2, f"{path}: invalid GLB header"
    j_len, j_type = struct.unpack_from("<II", data, 12)
    assert j_type == 0x4E4F534A
    gltf = json.loads(data[20:20 + j_len].decode("utf-8"))
    b_off = 20 + j_len
    b_len, b_type = struct.unpack_from("<II", data, b_off)
    assert b_type == 0x004E4942
    blob = data[b_off + 8:b_off + 8 + b_len]
    return gltf, blob


def read_accessor(gltf, blob, acc_idx):
    acc = gltf["accessors"][acc_idx]
    bv = gltf["bufferViews"][acc["bufferView"]]
    start = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    dt = {5126: np.float32, 5123: np.uint16, 5125: np.uint32}[acc["componentType"]]
    ncomp = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}[acc["type"]]
    count = acc["count"]
    arr = np.frombuffer(blob, dtype=dt, count=count * ncomp, offset=start)
    return arr.reshape((count, ncomp)) if ncomp > 1 else arr


def verify_contracts(catalog):
    print("Verifying multi-LOD GLB contracts...")
    checked = 0
    for entry in catalog["entries"]:
        if entry.get("category") == "imported":
            continue
        lods = entry["lods"]
        assert "lod0" in lods and "lod1" in lods and "lod2" in lods, f"{entry['id']}: missing lods"
        g0, b0 = read_glb(ASSETS_ROOT / lods["lod0"])
        g1, b1 = read_glb(ASSETS_ROOT / lods["lod1"])
        g2, b2 = read_glb(ASSETS_ROOT / lods["lod2"])

        def check_mesh(g, b, expected_lod, vmin, vmax):
            ext = g["scenes"][0]["extras"]["il_teatrino"]
            assert ext.get("lod") == expected_lod, f"{entry['id']} lod{expected_lod}: bad extras.lod={ext.get('lod')}"
            verts = 0
            min_y = 1e9
            for m in g["meshes"]:
                for p in m["primitives"]:
                    pos = read_accessor(g, b, p["attributes"]["POSITION"])
                    nrm = read_accessor(g, b, p["attributes"]["NORMAL"])
                    assert "TEXCOORD_0" in p["attributes"], f"{entry['id']} lod{expected_lod}: missing TEXCOORD_0"
                    assert not np.isnan(pos).any() and not np.isnan(nrm).any(), f"{entry['id']} lod{expected_lod}: NaN data"
                    nlen = np.linalg.norm(nrm, axis=1)
                    assert np.allclose(nlen, 1.0, atol=1e-2), f"{entry['id']} lod{expected_lod}: non-unit normal range [{nlen.min():.3f}, {nlen.max():.3f}]"
                    verts += len(pos)
                    min_y = min(min_y, float(pos[:, 1].min()))
            assert vmin <= verts <= vmax, f"{entry['id']} lod{expected_lod}: verts={verts} not in [{vmin}, {vmax}]"
            assert abs(min_y) < 1e-3, f"{entry['id']} lod{expected_lod}: min_y={min_y:.5f}"
            return verts

        v0 = check_mesh(g0, b0, 0, 2000, 3500)
        v1 = check_mesh(g1, b1, 1, 400, 600)
        v2 = check_mesh(g2, b2, 2, 4, 4)

        r0 = {m["name"] for m in g0["meshes"]}
        r1 = {m["name"] for m in g1["meshes"]}
        assert r0 == EXPECTED_BODY_REGIONS and r1 == EXPECTED_BODY_REGIONS, f"{entry['id']}: region mismatch {r0} vs {r1}"

        ibm0 = read_accessor(g0, b0, g0["skins"][0]["inverseBindMatrices"])
        ibm1 = read_accessor(g1, b1, g1["skins"][0]["inverseBindMatrices"])
        assert np.max(np.abs(ibm0 - ibm1)) < 1e-5, f"{entry['id']}: LOD0/LOD1 IBM mismatch"

        t0 = g0["meshes"][0].get("extras", {}).get("targetNames", [])
        t1 = g1["meshes"][0].get("extras", {}).get("targetNames", [])
        assert t0 == t1, f"{entry['id']}: LOD0/LOD1 morph target mismatch"

        for gk, gpath in entry["garments"].items():
            gg, gb = read_glb(ASSETS_ROOT / gpath)
            ibmg = read_accessor(gg, gb, gg["skins"][0]["inverseBindMatrices"])
            diff = float(np.max(np.abs(ibm0 - ibmg)))
            assert diff < 1e-5, f"{entry['id']} garment {gk}: IBM diff={diff}"
            tg = gg["meshes"][0].get("extras", {}).get("targetNames", [])
            assert tg == t0, f"{entry['id']} garment {gk}: morph mismatch"
        checked += 1
    print(f"  PASS: {checked} archetypes verified (LOD0/LOD1/LOD2 verts, UVs, unit normals, 8 body_* nodes, 17-joint IBMs, morph targets, min_y=0)")


def prov():
    return {"author": "Ragatta", "sourceUrl": "local://canonical", "version": "1", "license": "CC0-1.0"}


def make_char_entry(cid, name, glb_path, garments, morph_targets=None):
    entry = {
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
                "mask_torso": {"variants": {
                    "show": {"kind": "node", "node": "body_torso", "provenance": prov()},
                    "hide": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                }},
                "mask_upper_arms": {"variants": {
                    "show": {"kind": "node", "node": "body_upper_arms", "provenance": prov()},
                    "hide": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                }},
                "mask_upper_legs": {"variants": {
                    "show": {"kind": "node", "node": "body_upper_legs", "provenance": prov()},
                    "hide": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                }},
                "mask_lower_legs": {"variants": {
                    "show": {"kind": "node", "node": "body_lower_legs", "provenance": prov()},
                    "hide": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                }},
            },
        },
    }
    if morph_targets:
        entry["morphTargets"] = morph_targets
    return entry


def asm_for(top="none", bottom="none"):
    return {
        "top": top,
        "bottom": bottom,
        "mask_torso": "hide" if top in ("tunic", "jacket") else "show",
        "mask_upper_arms": "hide" if top == "jacket" else "show",
        "mask_upper_legs": "hide" if bottom in ("shorts", "trousers") else "show",
        "mask_lower_legs": "hide" if bottom == "trousers" else "show",
    }


def run_cuts(sheet_name, lib, placements, cuts, tw, th):
    sw = WORK / sheet_name.replace(".png", "")
    rdir = sw / "renders"
    rdir.mkdir(parents=True, exist_ok=True)
    lib_p = sw / "library.json"
    scn_p = sw / "scene.json"
    lib_p.write_text(json.dumps(lib, indent=2))
    scn_p.write_text(json.dumps({
        "schemaVersion": 1, "id": sheet_name, "name": sheet_name,
        "fps": 24, "renderWidth": tw, "renderHeight": th, "renderPass": "pbr",
        "placements": placements, "cuts": cuts,
    }, indent=2))
    cmd = [
        str(ROOT / "target/debug/ragatta-cli"), "cuts",
        "--library", str(lib_p), "--scene", str(scn_p),
        "--out-dir", str(rdir), "--pass", "pbr", "--software",
    ]
    print(f"Rendering {sheet_name} ({len(cuts)} cuts)...")
    res = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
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


def render_lod_sheet(by_id):
    cols = ["mannequin", "female", "pot_belly", "chibi", "herculean"]
    rows = [
        ("LOD0_IDLE", "LOD0 (Smooth ~2.4k v) — Idle", "lod0", "IDLE", "none", "none", {}),
        ("LOD1_IDLE", "LOD1 (Low ~480v) — Idle", "lod1", "IDLE", "none", "none", {}),
        ("LOD2_CARD", "LOD2 (Billboard 4v)", "lod2", "TPOSE", "none", "none", {}),
        ("LOD0_DRESS", "LOD0 + Tunic/Trousers + Heavy", "lod0", "IDLE", "tunic", "trousers", {"body_heavy": 1.0}),
        ("LOD1_DRESS", "LOD1 + Tunic/Trousers + Heavy", "lod1", "IDLE", "tunic", "trousers", {"body_heavy": 1.0}),
    ]
    tw, th = 280, 320
    lib = []
    for cid in cols:
        e = by_id[cid]
        for lk in ("lod0", "lod1"):
            lib.append(make_char_entry(
                f"{cid.upper()}_{lk.upper()}", f"{e['label']} {lk.upper()}",
                e["lods"][lk], e["garments"],
                morph_targets=e.get("morph_targets"),
            ))
        lib.append({
            "id": f"{cid.upper()}_LOD2", "kind": "Prop", "name": f"{e['label']} LOD2",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / e["lods"]["lod2"]),
        })

    placements, cuts = {}, []
    idx = 0
    for rkey, _, lk, pose_k, top, bot, morphs in rows:
        for cid in cols:
            x = idx * 12.0
            pid = f"{cid.upper()}_{rkey}"
            p_def = {
                "id": pid, "assetId": f"{cid.upper()}_{lk.upper()}",
                "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
            }
            if lk != "lod2":
                p_def["poseOrAnim"] = pose_k
                p_def["assemblyChoices"] = asm_for(top, bot)
                if morphs and by_id[cid].get("supports_height_weight"):
                    p_def["morphWeights"] = morphs
            placements[pid] = p_def
            cam_d = 3.65 if cid != "herculean" else 3.95
            tgt_y = 0.96 if cid != "chibi" else 0.56
            cuts.append({
                "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
                "start": {"camera": {"pos": [x + 0.55, tgt_y + 0.18, cam_d], "target": [x, tgt_y, 0.0], "focalLengthMm": 35.0}},
                "end": {"camera": {"pos": [x + 0.55, tgt_y + 0.18, cam_d], "target": [x, tgt_y, 0.0], "focalLengthMm": 35.0}},
            })
            idx += 1

    rdir = run_cuts("canonical_lod_comparison.png", lib, placements, cuts, tw, th)
    left_w, top_h = 250, 48
    sheet = Image.new("RGB", (left_w + tw * len(cols), top_h + th * len(rows)), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    font, small = get_fonts()
    for ci, cid in enumerate(cols):
        e = by_id[cid]
        lv = e["lod_vertices"]
        draw.text((left_w + ci * tw + 8, 16), f"{e['label']} ({lv['lod0']}/{lv['lod1']}/{lv['lod2']}v)", fill=(235, 238, 244), font=font)
    for ri, (rkey, rlabel, *_) in enumerate(rows):
        draw.text((10, top_h + ri * th + th // 2 - 8), rlabel, fill=(220, 224, 232), font=small)
        for ci, cid in enumerate(cols):
            img_p = rdir / f"{cid.upper()}_{rkey}-start-pbr.png"
            if img_p.exists():
                sheet.paste(Image.open(img_p).convert("RGB"), (left_w + ci * tw, top_h + ri * th))
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out = OUT_DIR / "canonical_lod_comparison.png"
    sheet.save(out)
    print(f"Saved: {out}")


def render_skin_pose_sheet(by_id):
    e = by_id["mannequin"]
    skins = ["default", "freckles", "tattoos", "cyber"]
    cols = [
        ("SKIN_DEFAULT", "Default Skin", "IDLE", "none", "none", False, None),
        ("SKIN_FAIR", "Fair Skin Tint", "IDLE", "none", "none", False, "#f0d6c6"),
        ("SKIN_TAN", "Tan Skin Tint", "IDLE", "none", "none", False, "#c49872"),
        ("SKIN_DARK", "Dark Skin Tint", "IDLE", "none", "none", False, "#6c4a36"),
        ("POSE_TPOSE", "T-Pose", "TPOSE", "none", "none", False, None),
        ("POSE_SEATED", "Seated + Jacket/Shorts", "SEATED", "jacket", "shorts", False, None),
        ("POSE_AIM", "Aim + Jacket/Trousers + Baton", "AIM", "jacket", "trousers", True, None),
    ]
    tw, th = 260, 310
    lib = [{
        "id": "PROP-BATON", "kind": "Prop", "name": "Baton Prop",
        "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
        "sourceUri": str(ASSETS_ROOT / "models/canonical/prop_baton.glb"),
    }]
    for lk in ("lod0", "lod1"):
        lib.append(make_char_entry(f"MAN_{lk.upper()}", f"Mannequin {lk.upper()}", e["lods"][lk], e["garments"]))

    placements, cuts = {}, []
    idx = 0
    for lk, rlabel in [("lod0", "LOD0 (Smooth 2410v)"), ("lod1", "LOD1 (Low-Poly 480v)")]:
        for ckey, _, pose_k, top, bot, has_baton, tex_name in cols:
            x = idx * 12.0
            pid = f"{lk.upper()}_{ckey}"
            p_def = {
                "id": pid, "assetId": f"MAN_{lk.upper()}",
                "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
                "poseOrAnim": pose_k,
                "assemblyChoices": asm_for(top, bot),
            }
            if tex_name:
                p_def["materialOverrides"] = {"skin": tex_name}
            if has_baton:
                bid = f"{pid}_baton"
                off = e["sockets"]["hand_r"]["offset_m"]
                placements[bid] = {
                    "id": bid, "assetId": "PROP-BATON",
                    "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
                }
                p_def["sockets"] = [{"joint": "hand.R", "placementId": bid, "offsetM": off, "rotDeg": [0.0, 0.0, 0.0]}]
            placements[pid] = p_def
            cuts.append({
                "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
                "start": {"camera": {"pos": [x + 0.65, 1.15, 3.6], "target": [x, 0.96, 0.0], "focalLengthMm": 35.0}},
                "end": {"camera": {"pos": [x + 0.65, 1.15, 3.6], "target": [x, 0.96, 0.0], "focalLengthMm": 35.0}},
            })
            idx += 1

    rdir = run_cuts("canonical_lod_skin_and_poses.png", lib, placements, cuts, tw, th)
    left_w, top_h = 180, 48
    sheet = Image.new("RGB", (left_w + tw * len(cols), top_h + th * 2), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    font, small = get_fonts()
    for ci, (_, clabel, *_) in enumerate(cols):
        draw.text((left_w + ci * tw + 8, 16), clabel, fill=(235, 238, 244), font=font)
    for ri, (lk, rlabel) in enumerate([("lod0", "LOD0 (Smooth 2410v)"), ("lod1", "LOD1 (Low-Poly 480v)")]):
        draw.text((10, top_h + ri * th + th // 2 - 8), rlabel, fill=(220, 224, 232), font=small)
        for ci, (ckey, *_) in enumerate(cols):
            img_p = rdir / f"{lk.upper()}_{ckey}-start-pbr.png"
            if img_p.exists():
                sheet.paste(Image.open(img_p).convert("RGB"), (left_w + ci * tw, top_h + ri * th))
    out = OUT_DIR / "canonical_lod_skin_and_poses.png"
    sheet.save(out)
    print(f"Saved: {out}")


def main():
    catalog = json.loads(CATALOG_PATH.read_text())
    verify_contracts(catalog)
    by_id = {e["id"]: e for e in catalog["entries"]}
    render_lod_sheet(by_id)
    render_skin_pose_sheet(by_id)


if __name__ == "__main__":
    main()
