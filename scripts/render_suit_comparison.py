#!/usr/bin/env python3
"""Render a clean, zero-photobomb 4x4 Bevy PBR comparison sheet testing the
retargeted multi-mesh PBR SUIT character and its extracted garment across rigs.
"""
import json
import subprocess
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[4]
CANON_DIR = Path(__file__).resolve().parents[2] / "demo-project/assets/models/canonical"
OUT_PNG = ROOT / "renders/compare/il-teatrino/canonical_suit_comparison.png"
WORK = Path("/tmp/suit_compare")
WORK.mkdir(parents=True, exist_ok=True)
RENDERS = WORK / "renders"
RENDERS.mkdir(parents=True, exist_ok=True)

COLS = [
    ("SUIT_FULL", "SUIT Full (3 meshes, 3 PBR)", "canonical_suit_full.glb"),
    ("SUIT_BODY", "SUIT Body + Garment Slots", "canonical_suit_body.glb"),
    ("ANIMATED", "Animated-Human + SUIT Outfit", "canonical_animated_human.glb"),
    ("CESIUM", "CesiumMan + SUIT Outfit", "canonical_cesium_man.glb"),
]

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

ROWS = [
    ("TPOSE", "Row 1: T-Pose"),
    ("IDLE", "Row 2: Stand Idle"),
    ("SEATED", "Row 3: Seated"),
    ("AIM", "Row 4: Aim + Baton (hand.R)"),
]


def prov():
    return {"author": "Ragatta", "sourceUrl": "local://canonical", "version": "1", "license": "CC0-1.0"}


def choices_for(col_id, pose_key):
    if col_id == "SUIT_FULL":
        return {"top": "none", "bottom": "none"}
    if col_id == "SUIT_BODY":
        if pose_key == "TPOSE":
            return {"top": "none", "bottom": "none"}
        if pose_key == "IDLE":
            return {"top": "tunic", "bottom": "trousers"}
        if pose_key == "SEATED":
            return {"top": "jacket", "bottom": "shorts"}
        return {"top": "suit", "bottom": "none"}
    # Cross-mesh: Animated-Human and CesiumMan wear the SUIT garment!
    return {"top": "suit", "bottom": "none"}


def build_library():
    lib = [{
        "id": "PROP-BATON", "kind": "Prop", "name": "Baton Prop",
        "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
        "sourceUri": str(CANON_DIR / "prop_baton.glb"),
    }]
    for cid, label, fn in COLS:
        lib.append({
            "id": cid, "kind": "Character", "name": label,
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(CANON_DIR / fn),
            "poses": {pk: {"id": pk, "label": pk, "legacyEuler": POSES[pk]} for pk in POSES},
            "assembly": {
                "skeleton": "il_teatrino_humanoid_v1",
                "slots": {
                    "top": {"variants": {
                        "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                        "tunic": {"kind": "skin", "sourceUri": str(CANON_DIR / "garment_top_tunic.glb"), "provenance": prov()},
                        "jacket": {"kind": "skin", "sourceUri": str(CANON_DIR / "garment_top_jacket.glb"), "provenance": prov()},
                        "suit": {"kind": "skin", "sourceUri": str(CANON_DIR / "garment_suit_outfit.glb"), "provenance": prov()},
                    }},
                    "bottom": {"variants": {
                        "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                        "trousers": {"kind": "skin", "sourceUri": str(CANON_DIR / "garment_bottom_trousers.glb"), "provenance": prov()},
                        "shorts": {"kind": "skin", "sourceUri": str(CANON_DIR / "garment_bottom_shorts.glb"), "provenance": prov()},
                    }},
                },
            },
        })
    p = WORK / "library.json"
    p.write_text(json.dumps(lib, indent=2))
    return p


def build_scene():
    placements, cuts = {}, []
    idx = 0
    for pose_key, _ in ROWS:
        for cid, _, _ in COLS:
            x = idx * 12.0  # wide line: zero photobombing!
            pid = f"{cid}_{pose_key}"
            p_def = {
                "id": pid,
                "assetId": cid,
                "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
                "poseOrAnim": pose_key,
                "assemblyChoices": choices_for(cid, pose_key),
            }
            if pose_key == "AIM":
                bid = f"{pid}_baton"
                placements[bid] = {"id": bid, "assetId": "PROP-BATON", "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]}}
                p_def["sockets"] = [{"joint": "hand.R", "placementId": bid, "offsetM": [0.0, 0.0, 0.04], "rotDeg": [0.0, 0.0, 0.0]}]
            placements[pid] = p_def
            cuts.append({
                "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
                "start": {"camera": {"pos": [x + 0.55, 1.15, 3.15], "target": [x, 0.90, 0.0], "focalLengthMm": 36.0}},
                "end": {"camera": {"pos": [x + 0.55, 1.15, 3.15], "target": [x, 0.90, 0.0], "focalLengthMm": 36.0}},
            })
            idx += 1
    scene = {
        "schemaVersion": 1, "id": "suit_compare", "name": "SUIT Canonical Comparison",
        "fps": 24, "renderWidth": 400, "renderHeight": 440, "renderPass": "pbr",
        "placements": placements, "cuts": cuts,
    }
    p = WORK / "scene.json"
    p.write_text(json.dumps(scene, indent=2))
    return p


def stitch():
    tw, th, left_w, top_h = 400, 440, 240, 48
    sheet = Image.new("RGB", (left_w + tw * 4, top_h + th * 4), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 15)
        small = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 13)
    except OSError:
        font = small = ImageFont.load_default()
    for c_idx, (_, col_label, _) in enumerate(COLS):
        draw.text((left_w + c_idx * tw + 12, 15), col_label, fill=(235, 238, 244), font=font)
    for r_idx, (pose_key, row_label) in enumerate(ROWS):
        draw.text((12, top_h + r_idx * th + th // 2 - 10), row_label, fill=(220, 224, 232), font=small)
        for c_idx, (cid, _, _) in enumerate(COLS):
            img_path = RENDERS / f"{cid}_{pose_key}-start-pbr.png"
            if img_path.exists():
                sheet.paste(Image.open(img_path).convert("RGB"), (left_w + c_idx * tw, top_h + r_idx * th))
    OUT_PNG.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(OUT_PNG)
    print(f"Saved: {OUT_PNG}")


def main():
    lib_path, scene_path = build_library(), build_scene()
    cmd = [
        str(ROOT / "target/debug/ragatta-cli"), "cuts",
        "--library", str(lib_path), "--scene", str(scene_path),
        "--out-dir", str(RENDERS), "--pass", "pbr", "--software",
    ]
    res = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
    if res.returncode != 0:
        print(res.stderr[-2000:])
        sys.exit(res.returncode)
    stitch()


if __name__ == "__main__":
    main()
