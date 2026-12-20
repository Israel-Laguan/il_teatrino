#!/usr/bin/env python3
"""Render a 4x4 multi-pass post-processing comparison sheet (PBR / Cel Outline / Depth / Mask)
on `highpoly` polished matte mannequins via `target/debug/ragatta-cli cuts --software`.
"""
import json
import subprocess
import sys
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[4]
ASSETS_ROOT = Path(__file__).resolve().parents[2] / "demo-project/assets"
CATALOG_PATH = ASSETS_ROOT / "models/canonical/catalog.json"
OUT_DIR = ROOT / "renders/compare/il-teatrino"
WORK = Path("/tmp/postprocess_compare")
WORK.mkdir(parents=True, exist_ok=True)

POSES = {
    "IDLE": {"upper_arm.L": [0, -5, -72], "forearm.L": [0, -10, 0], "upper_arm.R": [0, 5, 72], "forearm.R": [0, 10, 0]},
    "AIM": {
        "spine": [2, 12, 0], "chest": [0, 8, 0], "neck": [0, -10, 0], "head": [0, -10, 0],
        "upper_arm.L": [0, -10, -72], "forearm.L": [0, -20, 0],
        "upper_arm.R": [0, 85, 5], "forearm.R": [0, 5, 0],
        "thigh.L": [-8, 0, 0], "shin.L": [8, 0, 0], "thigh.R": [10, 0, 0], "shin.R": [10, 0, 0],
    },
}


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
                    "jacket": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / garments["jacket"]), "provenance": prov()},
                }},
                "bottom": {"variants": {
                    "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                    "trousers": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / garments["trousers"]), "provenance": prov()},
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
        "mask_torso": "hide" if top == "jacket" else "show",
        "mask_upper_arms": "hide" if top == "jacket" else "show",
        "mask_upper_legs": "hide" if bottom == "trousers" else "show",
        "mask_lower_legs": "hide" if bottom == "trousers" else "show",
    }


def main():
    cat = json.loads(CATALOG_PATH.read_text())
    by_id = {e["id"]: e for e in cat["entries"]}
    man = by_id["mannequin"]
    fem = by_id["female"]
    hp_acc = cat["highpoly_accessories"]["lod0"]

    lib = [
        {"id": "PROP-BATON", "kind": "Prop", "name": "Baton",
         "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
         "sourceUri": str(ASSETS_ROOT / "models/canonical/prop_baton.glb")},
        {"id": "HP_HAIR", "kind": "Prop", "name": "Hair",
         "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
         "sourceUri": str(ASSETS_ROOT / hp_acc["hair_styles"]["curly"])},
        {"id": "HP_NOSE", "kind": "Prop", "name": "Nose",
         "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
         "sourceUri": str(ASSETS_ROOT / hp_acc["nose_styles"]["straight"])},
        {"id": "HP_EYES", "kind": "Prop", "name": "Eyes",
         "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
         "sourceUri": str(ASSETS_ROOT / hp_acc["eye_styles"]["anime_big"])},
        {"id": "HP_MOUTH", "kind": "Prop", "name": "Mouth",
         "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
         "sourceUri": str(ASSETS_ROOT / hp_acc["mouth_styles"]["standard"])},
        {"id": "HP_BROW", "kind": "Prop", "name": "Eyebrows",
         "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
         "sourceUri": str(ASSETS_ROOT / hp_acc["eyebrows"])},
        char_entry("MAN_HP0", "Mannequin HP0", man["packages"]["highpoly"]["lods"]["lod0"], man["packages"]["highpoly"]["garments"]),
        char_entry("FEM_HP0", "Female HP0", fem["packages"]["highpoly"]["lods"]["lod0"], fem["packages"]["highpoly"]["garments"]),
    ]

    cols = [
        ("MAN_IDLE", "Mannequin HP LOD0", "MAN_HP0", "IDLE", "none", "none", False, False, 0.72, 1.12, 3.55, 0.94, 38.0),
        ("FEM_IDLE", "Female HP LOD0", "FEM_HP0", "IDLE", "none", "none", False, False, 0.72, 1.06, 3.45, 0.90, 38.0),
        ("MAN_AIM", "Aim + Jacket/Trousers + Baton", "MAN_HP0", "AIM", "jacket", "trousers", True, False, 0.72, 1.12, 3.55, 0.94, 38.0),
        ("MAN_HEAD", "Close-Up + Hair/Face Forms", "MAN_HP0", "IDLE", "none", "none", False, True, 0.16, 1.56, 0.78, 1.52, 50.0),
    ]

    placements, cuts = {}, []
    for idx, (pid, _, aid, pk, top, bot, has_baton, has_face, cx, cy, cz, ty, fl) in enumerate(cols):
        x = idx * 12.0
        p = {"id": pid, "assetId": aid, "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]},
             "poseOrAnim": pk, "assemblyChoices": asm_for(top, bot)}
        sockets = []
        if has_baton:
            bid = f"{pid}_baton"
            placements[bid] = {"id": bid, "assetId": "PROP-BATON", "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]}}
            sockets.append({"joint": "hand.R", "placementId": bid, "offsetM": man["sockets"]["hand_r"]["offset_m"], "rotDeg": [0, 0, 0]})
        if has_face:
            for tag, faid in [("hair", "HP_HAIR"), ("nose", "HP_NOSE"), ("eyes", "HP_EYES"), ("mouth", "HP_MOUTH"), ("brow", "HP_BROW")]:
                bid = f"{pid}_{tag}"
                placements[bid] = {"id": bid, "assetId": faid, "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]}}
                sockets.append({"joint": "head", "placementId": bid, "offsetM": [0, 0, 0], "rotDeg": [0, 0, 0]})
        if sockets:
            p["sockets"] = sockets
        placements[pid] = p
        cuts.append({
            "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
            "start": {"camera": {"pos": [x + cx, cy, cz], "target": [x, ty, 0], "focalLengthMm": fl}},
            "end": {"camera": {"pos": [x + cx, cy, cz], "target": [x, ty, 0], "focalLengthMm": fl}},
        })

    tw, th = 320, 360
    rdir = WORK / "renders"
    rdir.mkdir(parents=True, exist_ok=True)
    lp, sp = WORK / "library.json", WORK / "scene.json"
    lp.write_text(json.dumps(lib, indent=2))
    sp.write_text(json.dumps({
        "schemaVersion": 1, "id": "postprocess_compare", "name": "postprocess_compare",
        "fps": 24, "renderWidth": tw, "renderHeight": th, "renderPass": "pbr",
        "placements": placements, "cuts": cuts,
    }, indent=2))

    passes = [("pbr", "PBR (Polished Matte)"), ("cel", "Cel + Silhouette/Depth Outline"), ("depth", "Depth Prepass (16-bit)"), ("mask", "Semantic ID Mask")]
    cmd = [str(ROOT / "target/debug/ragatta-cli"), "cuts", "--library", str(lp), "--scene", str(sp), "--out-dir", str(rdir), "--software"]
    for pk, _ in passes:
        cmd.extend(["--pass", pk])
    print("Rendering 4 passes x 4 subjects (16 frames)...")
    res = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
    if res.returncode != 0:
        print(res.stdout[-1500:])
        print(res.stderr[-2000:])
        sys.exit(res.returncode)

    lw, top_h = 220, 48
    sheet = Image.new("RGB", (lw + tw * len(cols), top_h + th * len(passes)), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 14)
        small = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 12)
    except OSError:
        font = small = ImageFont.load_default()
    for ci, (_, clabel, *_) in enumerate(cols):
        draw.text((lw + ci * tw + 10, 16), clabel, fill=(235, 238, 244), font=font)
    for ri, (pk, rlabel) in enumerate(passes):
        draw.text((10, top_h + ri * th + th // 2 - 8), rlabel, fill=(220, 224, 232), font=small)
        for ci, (pid, *_) in enumerate(cols):
            p = rdir / f"{pid}-start-{pk}.png"
            if p.exists():
                im = Image.open(p)
                if pk == "depth":
                    arr = np.array(im, dtype=np.float32)
                    lo, hi = float(arr.min()), float(arr.max())
                    if hi > lo:
                        arr = (arr - lo) / (hi - lo) * 255.0
                    im = Image.fromarray(arr.astype(np.uint8)).convert("RGB")
                else:
                    im = im.convert("RGB")
                sheet.paste(im, (lw + ci * tw, top_h + ri * th))
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out = OUT_DIR / "canonical_postprocess_comparison.png"
    sheet.save(out)
    print(f"Saved: {out}")


if __name__ == "__main__":
    main()
