#!/usr/bin/env python3
"""Render a 4x4 Bevy PBR comparison contact sheet across 4 canonical humanoid meshes
and 4 pose / garment-slot / prop-socket configurations using `ragatta-cli cuts`.
"""
import json
import math
import subprocess
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[4]
CANON_DIR = Path(__file__).resolve().parents[2] / "demo-project/assets/models/canonical"
OUT_PNG = ROOT / "renders/compare/il-teatrino/canonical_meshes_comparison.png"
WORK = Path("/tmp/canonical_compare")
WORK.mkdir(parents=True, exist_ok=True)
RENDERS = WORK / "renders"
RENDERS.mkdir(parents=True, exist_ok=True)

MESHES = [
    ("MANNEQUIN", "Mannequin (v1 ref)", "il_teatrino_humanoid_v1.glb"),
    ("ANIMATED", "Animated-Human (CC0)", "canonical_animated_human.glb"),
    ("CESIUM", "CesiumMan (CC-BY)", "canonical_cesium_man.glb"),
    ("RIGGED", "RiggedFigure (CC-BY)", "canonical_rigged_figure.glb"),
]

# Bone poses in XYZ degrees on the canonical crosswalk skeleton
POSES = {
    "TPOSE": {},
    "IDLE": {
        "upper_arm.L": [0, -5, -72],
        "forearm.L": [0, -10, 0],
        "upper_arm.R": [0, 5, 72],
        "forearm.R": [0, 10, 0],
    },
    "SEATED": {
        "spine": [4, 0, 0],
        "chest": [-4, 0, 0],
        "upper_arm.L": [0, -15, -65],
        "forearm.L": [0, -65, 0],
        "upper_arm.R": [0, 15, 65],
        "forearm.R": [0, 65, 0],
        "thigh.L": [-85, 0, 0],
        "shin.L": [85, 0, 0],
        "thigh.R": [-85, 0, 0],
        "shin.R": [85, 0, 0],
    },
    "AIM": {
        "spine": [2, 12, 0],
        "chest": [0, 8, 0],
        "neck": [0, -10, 0],
        "head": [0, -10, 0],
        "upper_arm.L": [0, -10, -72],
        "forearm.L": [0, -20, 0],
        "upper_arm.R": [0, 85, 5],
        "forearm.R": [0, 5, 0],
        "thigh.L": [-8, 0, 0],
        "shin.L": [8, 0, 0],
        "thigh.R": [10, 0, 0],
        "shin.R": [10, 0, 0],
    },
}

ROWS = [
    ("TPOSE", "Row 1: T-Pose (Base Mesh)", {}, False),
    ("IDLE", "Row 2: Idle + Tunic/Trousers (Mannequin only)", {"top": "tunic", "bottom": "trousers"}, False),
    ("SEATED", "Row 3: Seated + Jacket/Shorts (Mannequin only)", {"top": "jacket", "bottom": "shorts"}, False),
    ("AIM", "Row 4: Aim + Jacket/Trousers + Baton (Mannequin only)", {"top": "jacket", "bottom": "trousers"}, True),
]


def prov():
    return {"author": "Ragatta", "sourceUrl": "local://canonical", "version": "1", "license": "CC0-1.0"}


def build_library():
    lib = [
        {
            "id": "PROP-BATON",
            "kind": "Prop",
            "name": "Baton Prop",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(CANON_DIR / "prop_baton.glb"),
        }
    ]
    for asset_id, label, filename in MESHES:
        lib.append({
            "id": asset_id,
            "kind": "Character",
            "name": label,
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(CANON_DIR / filename),
            "poses": {
                pk: {
                    "id": pk,
                    "label": pk,
                    "legacyEuler": POSES[pk],
                }
                for pk in ("TPOSE", "IDLE", "SEATED", "AIM")
            },
            "assembly": {
                "skeleton": "il_teatrino_humanoid_v1",
                "slots": {
                    "top": {
                        "variants": {
                            "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                            "tunic": {"kind": "skin", "sourceUri": str(CANON_DIR / "garment_top_tunic.glb"), "provenance": prov()},
                            "jacket": {"kind": "skin", "sourceUri": str(CANON_DIR / "garment_top_jacket.glb"), "provenance": prov()},
                        }
                    },
                    "bottom": {
                        "variants": {
                            "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                            "trousers": {"kind": "skin", "sourceUri": str(CANON_DIR / "garment_bottom_trousers.glb"), "provenance": prov()},
                            "shorts": {"kind": "skin", "sourceUri": str(CANON_DIR / "garment_bottom_shorts.glb"), "provenance": prov()},
                        }
                    },
                },
            },
        })
    lib_path = WORK / "library.json"
    lib_path.write_text(json.dumps(lib, indent=2))
    return lib_path


def build_scene():
    placements = {}
    cuts = []
    spacing_x = 4.0
    spacing_z = 4.0

    for r_idx, (pose_key, _, choices, has_baton) in enumerate(ROWS):
        for c_idx, (asset_id, _, _) in enumerate(MESHES):
            x = c_idx * spacing_x
            z = r_idx * spacing_z
            pid = f"{asset_id}_{pose_key}"
            bone_targets = [
                {"boneName": b, "rotDeg": xyz}
                for b, xyz in POSES[pose_key].items()
            ]
            # Default to "none" if slot not selected
            asm_choices = (
                {"top": choices.get("top", "none"), "bottom": choices.get("bottom", "none")}
                if asset_id == "MANNEQUIN" else {"top": "none", "bottom": "none"}
            )
            p_def = {
                "id": pid,
                "assetId": asset_id,
                "transform": {"pos": [x, 0.0, z], "rot": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
                "poseOrAnim": pose_key,
                "assemblyChoices": asm_choices,
            }
            if has_baton:
                baton_id = f"{pid}_baton"
                placements[baton_id] = {
                    "id": baton_id,
                    "assetId": "PROP-BATON",
                    "transform": {"pos": [x, 0.0, z], "rot": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
                }
                p_def["sockets"] = [{
                    "joint": "hand.R",
                    "placementId": baton_id,
                    "offsetM": [0.0, 0.0, 0.04],
                    "rotDeg": [0.0, 0.0, 0.0],
                }]
            placements[pid] = p_def

            cam_pos = [x + 0.65, 1.25, z + 2.75]
            cam_tgt = [x, 0.92, z]
            cuts.append({
                "id": pid,
                "name": pid,
                "order": r_idx * 4 + c_idx,
                "durationFrames": 1,
                "deterministicSeed": 0,
                "start": {"camera": {"pos": cam_pos, "target": cam_tgt, "focalLengthMm": 38.0}},
                "end": {"camera": {"pos": cam_pos, "target": cam_tgt, "focalLengthMm": 38.0}},
            })

    scene = {
        "schemaVersion": 1,
        "id": "canonical_compare",
        "name": "Canonical Humanoid 4x4 Comparison",
        "fps": 24,
        "renderWidth": 400,
        "renderHeight": 440,
        "renderPass": "pbr",
        "placements": placements,
        "cuts": cuts,
    }
    scene_path = WORK / "scene.json"
    scene_path.write_text(json.dumps(scene, indent=2))
    return scene_path


def stitch():
    tw, th = 400, 440
    left_w, top_h = 260, 48
    sheet = Image.new("RGB", (left_w + tw * 4, top_h + th * 4), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 16)
        small = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 13)
    except OSError:
        font = ImageFont.load_default()
        small = font

    for c_idx, (_, col_label, _) in enumerate(MESHES):
        draw.text((left_w + c_idx * tw + 16, 14), col_label, fill=(235, 238, 244), font=font)

    for r_idx, (pose_key, row_label, _, _) in enumerate(ROWS):
        draw.text((12, top_h + r_idx * th + th // 2 - 10), row_label, fill=(220, 224, 232), font=small)
        for c_idx, (asset_id, _, _) in enumerate(MESHES):
            pid = f"{asset_id}_{pose_key}"
            img_path = RENDERS / f"{pid}-start-pbr.png"
            if img_path.exists():
                tile = Image.open(img_path).convert("RGB")
                sheet.paste(tile, (left_w + c_idx * tw, top_h + r_idx * th))
            else:
                draw.rectangle([left_w + c_idx * tw, top_h + r_idx * th, left_w + (c_idx + 1) * tw, top_h + (r_idx + 1) * th], outline=(200, 60, 60))
                draw.text((left_w + c_idx * tw + 20, top_h + r_idx * th + 20), f"MISSING {pid}", fill=(255, 100, 100), font=small)

    OUT_PNG.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(OUT_PNG)
    print(f"Saved comparison sheet: {OUT_PNG}")


def main():
    lib_path = build_library()
    scene_path = build_scene()
    cmd = [
        str(ROOT / "target/debug/ragatta-cli"),
        "cuts",
        "--library", str(lib_path),
        "--scene", str(scene_path),
        "--out-dir", str(RENDERS),
        "--pass", "pbr",
        "--software",
    ]
    print("Running:", " ".join(cmd))
    res = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
    if res.returncode != 0:
        print("STDOUT:", res.stdout[-2000:])
        print("STDERR:", res.stderr[-2000:])
        sys.exit(res.returncode)
    stitch()


if __name__ == "__main__":
    main()
