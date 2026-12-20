#!/usr/bin/env python3
"""Render 3 Bevy PBR comparison contact sheets across all 17 canonical archetypes
in 4 poses (T-Pose, Stand Idle + Tunic + Trousers, Seated + Jacket + Shorts,
Aim + Jacket + Trousers + Baton) using `target/debug/ragatta-cli cuts --software`.
"""
import json
import subprocess
import sys
from pathlib import Path
from PIL import Image, ImageDraw, ImageFont

ROOT = Path(__file__).resolve().parents[4]
ASSETS_ROOT = Path(__file__).resolve().parents[2] / "demo-project/assets"
CATALOG_PATH = ASSETS_ROOT / "models/canonical/catalog.json"
OUT_DIR = ROOT / "renders/compare/il-teatrino"
WORK = Path("/tmp/archetypes_compare")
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

ROWS = [
    ("TPOSE", "Row 1: T-Pose (Base)", {}, False),
    ("IDLE", "Row 2: Idle + Tunic + Trousers", {"top": "tunic", "bottom": "trousers"}, False),
    ("SEATED", "Row 3: Seated + Jacket + Shorts", {"top": "jacket", "bottom": "shorts"}, False),
    ("AIM", "Row 4: Aim + Jacket + Trousers + Baton", {"top": "jacket", "bottom": "trousers"}, True),
]

SHEETS = [
    (
        "canonical_archetypes_lifecycle.png",
        ["baby", "kid", "young", "female_young", "mannequin", "female", "old", "female_old", "decrepit"],
        3.55, 0.96, 280, 320,
    ),
    (
        "canonical_archetypes_edge_cases.png",
        ["mannequin", "dwarfism", "hunchback", "pot_belly", "gigantism"],
        4.25, 1.18, 320, 360,
    ),
    (
        "canonical_archetypes_stylized.png",
        ["mannequin", "chibi", "anime_young", "female_anime", "herculean", "female_herculean"],
        3.65, 1.00, 320, 360,
    ),
]

HW_ROWS = [
    ("young", "Young (M)"),
    ("female_young", "Young (F)"),
    ("mannequin", "Adult (M)"),
    ("female", "Adult (F)"),
]

HW_COLS = [
    ("SHORT", "Short (0.88x)", 0.88, {}, "IDLE", {"top": "tunic", "bottom": "trousers"}, False),
    ("AVG", "Avg (1.00x)", 1.00, {}, "IDLE", {"top": "tunic", "bottom": "trousers"}, False),
    ("TALL", "Tall (1.15x)", 1.15, {}, "IDLE", {"top": "tunic", "bottom": "trousers"}, False),
    ("SLIM", "Slim (morph)", 1.00, {"body_slim": 1.0}, "IDLE", {"top": "tunic", "bottom": "trousers"}, False),
    ("HEAVY", "Heavy (morph)", 1.00, {"body_heavy": 1.0}, "IDLE", {"top": "tunic", "bottom": "trousers"}, False),
    ("MUSC", "Muscular (morph)", 1.00, {"muscularity": 1.0}, "IDLE", {"top": "tunic", "bottom": "trousers"}, False),
    ("COMBO", "Heavy+Tall+Aim", 1.15, {"body_heavy": 1.0}, "AIM", {"top": "jacket", "bottom": "trousers"}, True),
]


def prov():
    return {"author": "Ragatta", "sourceUrl": "local://canonical", "version": "1", "license": "CC0-1.0"}


def render_sheet(catalog_by_id, out_name, ids, cam_dist, cam_tgt_y, tw, th):
    sheet_work = WORK / out_name.replace(".png", "")
    renders_dir = sheet_work / "renders"
    renders_dir.mkdir(parents=True, exist_ok=True)

    lib = [{
        "id": "PROP-BATON", "kind": "Prop", "name": "Baton Prop",
        "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
        "sourceUri": str(ASSETS_ROOT / "models/canonical/prop_baton.glb"),
    }]
    for cid in ids:
        e = catalog_by_id[cid]
        g = e["garments"]
        lib.append({
            "id": cid.upper(), "kind": "Character", "name": e["label"],
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / e["path"]),
            "poses": {pk: {"id": pk, "label": pk, "legacyEuler": POSES[pk]} for pk in POSES},
            "assembly": {
                "skeleton": "il_teatrino_humanoid_v1",
                "slots": {
                    "top": {"variants": {
                        "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                        "tunic": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / g["tunic"]), "provenance": prov()},
                        "jacket": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / g["jacket"]), "provenance": prov()},
                    }},
                    "bottom": {"variants": {
                        "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                        "trousers": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / g["trousers"]), "provenance": prov()},
                        "shorts": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / g["shorts"]), "provenance": prov()},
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
        })

    placements, cuts = {}, []
    idx = 0
    for pose_key, _, choices, has_baton in ROWS:
        top = choices.get("top", "none")
        bottom = choices.get("bottom", "none")
        asm_choices = {
            "top": top,
            "bottom": bottom,
            "mask_torso": "hide" if top in ("tunic", "jacket") else "show",
            "mask_upper_arms": "hide" if top == "jacket" else "show",
            "mask_upper_legs": "hide" if bottom in ("shorts", "trousers") else "show",
            "mask_lower_legs": "hide" if bottom == "trousers" else "show",
        }
        for cid in ids:
            e = catalog_by_id[cid]
            x = idx * 12.0
            pid = f"{cid.upper()}_{pose_key}"
            p_def = {
                "id": pid,
                "assetId": cid.upper(),
                "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
                "poseOrAnim": pose_key,
                "assemblyChoices": asm_choices,
            }
            if has_baton:
                bid = f"{pid}_baton"
                ps = float(e.get("prop_scale", 1.0))
                off = e.get("sockets", {}).get("hand_r", {}).get("offset_m", [0.0, 0.0, 0.04])
                placements[bid] = {
                    "id": bid, "assetId": "PROP-BATON",
                    "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": [ps, ps, ps]},
                }
                p_def["sockets"] = [{"joint": "hand.R", "placementId": bid, "offsetM": off, "rotDeg": [0.0, 0.0, 0.0]}]
            placements[pid] = p_def
            cuts.append({
                "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
                "start": {"camera": {"pos": [x + 0.85, cam_tgt_y + 0.25, cam_dist], "target": [x, cam_tgt_y, 0.0], "focalLengthMm": 35.0}},
                "end": {"camera": {"pos": [x + 0.85, cam_tgt_y + 0.25, cam_dist], "target": [x, cam_tgt_y, 0.0], "focalLengthMm": 35.0}},
            })
            idx += 1

    lib_path = sheet_work / "library.json"
    scene_path = sheet_work / "scene.json"
    lib_path.write_text(json.dumps(lib, indent=2))
    scene_path.write_text(json.dumps({
        "schemaVersion": 1, "id": out_name, "name": out_name,
        "fps": 24, "renderWidth": tw, "renderHeight": th, "renderPass": "pbr",
        "placements": placements, "cuts": cuts,
    }, indent=2))

    cmd = [
        str(ROOT / "target/debug/ragatta-cli"), "cuts",
        "--library", str(lib_path), "--scene", str(scene_path),
        "--out-dir", str(renders_dir), "--pass", "pbr", "--software",
    ]
    print(f"Rendering {out_name} ({len(ids)}x{len(ROWS)} = {idx} cuts)...")
    res = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
    if res.returncode != 0:
        print(res.stdout[-1500:])
        print(res.stderr[-2000:])
        sys.exit(res.returncode)

    left_w, top_h = 240, 48
    sheet = Image.new("RGB", (left_w + tw * len(ids), top_h + th * len(ROWS)), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 14)
        small = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 12)
    except OSError:
        font = small = ImageFont.load_default()

    for c_idx, cid in enumerate(ids):
        e = catalog_by_id[cid]
        label = f"{e['label']} ({e['height_m']:.2f}m)"
        draw.text((left_w + c_idx * tw + 8, 16), label, fill=(235, 238, 244), font=font)
    for r_idx, (pose_key, row_label, _, _) in enumerate(ROWS):
        draw.text((10, top_h + r_idx * th + th // 2 - 8), row_label, fill=(220, 224, 232), font=small)
        for c_idx, cid in enumerate(ids):
            img_path = renders_dir / f"{cid.upper()}_{pose_key}-start-pbr.png"
            if img_path.exists():
                sheet.paste(Image.open(img_path).convert("RGB"), (left_w + c_idx * tw, top_h + r_idx * th))
            else:
                draw.rectangle([left_w + c_idx * tw, top_h + r_idx * th, left_w + (c_idx + 1) * tw, top_h + (r_idx + 1) * th], outline=(200, 60, 60))
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out_path = OUT_DIR / out_name
    sheet.save(out_path)
    print(f"Saved: {out_path}")


def render_height_weight_grid(catalog_by_id):
    out_name = "canonical_height_weight_grid.png"
    sheet_work = WORK / "canonical_height_weight_grid"
    renders_dir = sheet_work / "renders"
    renders_dir.mkdir(parents=True, exist_ok=True)
    tw, th = 280, 320

    lib = [{
        "id": "PROP-BATON", "kind": "Prop", "name": "Baton Prop",
        "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
        "sourceUri": str(ASSETS_ROOT / "models/canonical/prop_baton.glb"),
    }]
    for cid, _ in HW_ROWS:
        e = catalog_by_id[cid]
        g = e["garments"]
        lib.append({
            "id": cid.upper(), "kind": "Character", "name": e["label"],
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / e["path"]),
            "morphTargets": ["body_slim", "body_heavy", "muscularity"],
            "poses": {pk: {"id": pk, "label": pk, "legacyEuler": POSES[pk]} for pk in POSES},
            "assembly": {
                "skeleton": "il_teatrino_humanoid_v1",
                "slots": {
                    "top": {"variants": {
                        "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                        "tunic": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / g["tunic"]), "provenance": prov()},
                        "jacket": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / g["jacket"]), "provenance": prov()},
                    }},
                    "bottom": {"variants": {
                        "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                        "trousers": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / g["trousers"]), "provenance": prov()},
                        "shorts": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / g["shorts"]), "provenance": prov()},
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
        })

    placements, cuts = {}, []
    idx = 0
    for cid, _ in HW_ROWS:
        e = catalog_by_id[cid]
        for col_id, _, h_scale, morphs, pose_key, choices, has_baton in HW_COLS:
            x = idx * 12.0
            pid = f"{cid.upper()}_{col_id}"
            top, bottom = choices["top"], choices["bottom"]
            p_def = {
                "id": pid,
                "assetId": cid.upper(),
                "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": [h_scale, h_scale, h_scale]},
                "poseOrAnim": pose_key,
                "assemblyChoices": {
                    "top": top,
                    "bottom": bottom,
                    "mask_torso": "hide" if top in ("tunic", "jacket") else "show",
                    "mask_upper_arms": "hide" if top == "jacket" else "show",
                    "mask_upper_legs": "hide" if bottom in ("shorts", "trousers") else "show",
                    "mask_lower_legs": "hide" if bottom == "trousers" else "show",
                },
            }
            if morphs:
                p_def["morphWeights"] = morphs
            if has_baton:
                bid = f"{pid}_baton"
                ps = float(e.get("prop_scale", 1.0)) * h_scale
                off = e.get("sockets", {}).get("hand_r", {}).get("offset_m", [0.0, 0.0, 0.04])
                placements[bid] = {
                    "id": bid, "assetId": "PROP-BATON",
                    "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": [ps, ps, ps]},
                }
                p_def["sockets"] = [{"joint": "hand.R", "placementId": bid, "offsetM": off, "rotDeg": [0.0, 0.0, 0.0]}]
            placements[pid] = p_def
            cuts.append({
                "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
                "start": {"camera": {"pos": [x + 0.85, 1.25, 3.65], "target": [x, 0.98, 0.0], "focalLengthMm": 35.0}},
                "end": {"camera": {"pos": [x + 0.85, 1.25, 3.65], "target": [x, 0.98, 0.0], "focalLengthMm": 35.0}},
            })
            idx += 1

    lib_path = sheet_work / "library.json"
    scene_path = sheet_work / "scene.json"
    lib_path.write_text(json.dumps(lib, indent=2))
    scene_path.write_text(json.dumps({
        "schemaVersion": 1, "id": out_name, "name": out_name,
        "fps": 24, "renderWidth": tw, "renderHeight": th, "renderPass": "pbr",
        "placements": placements, "cuts": cuts,
    }, indent=2))

    cmd = [
        str(ROOT / "target/debug/ragatta-cli"), "cuts",
        "--library", str(lib_path), "--scene", str(scene_path),
        "--out-dir", str(renders_dir), "--pass", "pbr", "--software",
    ]
    print(f"Rendering {out_name} ({len(HW_COLS)}x{len(HW_ROWS)} = {idx} cuts)...")
    res = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
    if res.returncode != 0:
        print(res.stdout[-1500:])
        print(res.stderr[-2000:])
        sys.exit(res.returncode)

    left_w, top_h = 160, 48
    sheet = Image.new("RGB", (left_w + tw * len(HW_COLS), top_h + th * len(HW_ROWS)), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 14)
        small = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 13)
    except OSError:
        font = small = ImageFont.load_default()
    for c_idx, (_, label, *_) in enumerate(HW_COLS):
        draw.text((left_w + c_idx * tw + 10, 16), label, fill=(235, 238, 244), font=font)
    for r_idx, (cid, rlabel) in enumerate(HW_ROWS):
        draw.text((12, top_h + r_idx * th + th // 2 - 8), rlabel, fill=(220, 224, 232), font=small)
        for c_idx, (col_id, *_) in enumerate(HW_COLS):
            img_path = renders_dir / f"{cid.upper()}_{col_id}-start-pbr.png"
            if img_path.exists():
                sheet.paste(Image.open(img_path).convert("RGB"), (left_w + c_idx * tw, top_h + r_idx * th))
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out_path = OUT_DIR / out_name
    sheet.save(out_path)
    print(f"Saved: {out_path}")


BWH_COLS = [
    ("BALD", "Bald (Base)", False, {}, {}),
    ("H_SHORT", "Short Hair (0.0)", True, {"hair_length": 0.0}, {}),
    ("H_MED", "Med Hair (0.5)", True, {"hair_length": 0.5}, {}),
    ("H_LONG", "Long Hair (1.0)", True, {"hair_length": 1.0}, {}),
    ("WAIST", "Waist Cinch (1.0)", True, {"waist_narrow": 1.0, "hair_length": 0.3}, {"top": "tunic", "bottom": "trousers"}),
    ("BUST_S", "Bust 0.0 + Tunic", True, {"hair_length": 0.5, "bust": 0.0}, {"top": "tunic", "bottom": "trousers"}),
    ("BUST_L", "Bust 1.0 + Tunic", True, {"hair_length": 1.0, "bust": 1.0}, {"top": "tunic", "bottom": "trousers"}),
]


def render_bust_waist_hair_grid(catalog_by_id):
    out_name = "canonical_bust_waist_hair.png"
    sheet_work = WORK / "canonical_bust_waist_hair"
    renders_dir = sheet_work / "renders"
    renders_dir.mkdir(parents=True, exist_ok=True)
    tw, th = 280, 320

    lib = []
    for cid, _ in HW_ROWS:
        e = catalog_by_id[cid]
        g = e["garments"]
        lib.append({
            "id": cid.upper(), "kind": "Character", "name": e["label"],
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / e["path"]),
            "morphTargets": e.get("morph_targets", ["body_slim", "body_heavy", "muscularity", "waist_narrow", "hair_length"]),
            "poses": {pk: {"id": pk, "label": pk, "legacyEuler": POSES[pk]} for pk in POSES},
            "assembly": {
                "skeleton": "il_teatrino_humanoid_v1",
                "slots": {
                    "top": {"variants": {
                        "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                        "tunic": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / g["tunic"]), "provenance": prov()},
                    }},
                    "bottom": {"variants": {
                        "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                        "trousers": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / g["trousers"]), "provenance": prov()},
                    }},
                    "mask_torso": {"variants": {
                        "show": {"kind": "node", "node": "body_torso", "provenance": prov()},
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
                    "mask_hair": {"variants": {
                        "show": {"kind": "node", "node": "body_hair", "provenance": prov()},
                        "hide": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                    }},
                },
            },
        })

    placements, cuts = {}, []
    idx = 0
    for cid, _ in HW_ROWS:
        is_female = catalog_by_id[cid].get("sex") == "female"
        for col_id, _, show_hair, morphs, choices in BWH_COLS:
            x = idx * 12.0
            pid = f"{cid.upper()}_{col_id}"
            top = choices.get("top", "none")
            bottom = choices.get("bottom", "none")
            m = {k: v for k, v in morphs.items() if k != "bust" or is_female}
            p_def = {
                "id": pid,
                "assetId": cid.upper(),
                "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
                "poseOrAnim": "IDLE",
                "assemblyChoices": {
                    "top": top,
                    "bottom": bottom,
                    "mask_torso": "hide" if top == "tunic" else "show",
                    "mask_upper_legs": "hide" if bottom == "trousers" else "show",
                    "mask_lower_legs": "hide" if bottom == "trousers" else "show",
                    "mask_hair": "show" if show_hair else "hide",
                },
            }
            if m:
                p_def["morphWeights"] = m
            placements[pid] = p_def
            cuts.append({
                "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
                "start": {"camera": {"pos": [x + 1.45, 1.32, 2.85], "target": [x, 1.08, 0.0], "focalLengthMm": 38.0}},
                "end": {"camera": {"pos": [x + 1.45, 1.32, 2.85], "target": [x, 1.08, 0.0], "focalLengthMm": 38.0}},
            })
            idx += 1

    lib_path = sheet_work / "library.json"
    scene_path = sheet_work / "scene.json"
    lib_path.write_text(json.dumps(lib, indent=2))
    scene_path.write_text(json.dumps({
        "schemaVersion": 1, "id": out_name, "name": out_name,
        "fps": 24, "renderWidth": tw, "renderHeight": th, "renderPass": "pbr",
        "placements": placements, "cuts": cuts,
    }, indent=2))

    cmd = [
        str(ROOT / "target/debug/ragatta-cli"), "cuts",
        "--library", str(lib_path), "--scene", str(scene_path),
        "--out-dir", str(renders_dir), "--pass", "pbr", "--software",
    ]
    print(f"Rendering {out_name} ({len(BWH_COLS)}x{len(HW_ROWS)} = {idx} cuts)...")
    res = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
    if res.returncode != 0:
        print(res.stdout[-1500:])
        print(res.stderr[-2000:])
        sys.exit(res.returncode)

    left_w, top_h = 160, 48
    sheet = Image.new("RGB", (left_w + tw * len(BWH_COLS), top_h + th * len(HW_ROWS)), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 14)
        small = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 13)
    except OSError:
        font = small = ImageFont.load_default()
    for c_idx, (_, label, *_) in enumerate(BWH_COLS):
        draw.text((left_w + c_idx * tw + 10, 16), label, fill=(235, 238, 244), font=font)
    for r_idx, (cid, rlabel) in enumerate(HW_ROWS):
        draw.text((12, top_h + r_idx * th + th // 2 - 8), rlabel, fill=(220, 224, 232), font=small)
        for c_idx, (col_id, *_) in enumerate(BWH_COLS):
            img_path = renders_dir / f"{cid.upper()}_{col_id}-start-pbr.png"
            if img_path.exists():
                sheet.paste(Image.open(img_path).convert("RGB"), (left_w + c_idx * tw, top_h + r_idx * th))
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out_path = OUT_DIR / out_name
    sheet.save(out_path)
    print(f"Saved: {out_path}")


HF_ROWS = [
    ("Adult M — Hair Styles", [
        ("mannequin", "Bald", None, 0.0, None, False, 0.0),
        ("mannequin", "Straight (0.4)", "straight", 0.4, None, False, 0.0),
        ("mannequin", "Semibald", "semibald", 0.0, None, False, 0.0),
        ("mannequin", "Ponytail (0.8)", "ponytail", 0.8, None, False, 0.0),
        ("mannequin", "Twintails (0.8)", "twintails", 0.8, None, False, 0.0),
        ("mannequin", "Afro (0.8)", "afro", 0.8, None, False, 0.0),
        ("mannequin", "Curly (0.8)", "curly", 0.8, None, False, 0.0),
    ]),
    ("Adult F — Hair Styles", [
        ("female", "Bald", None, 0.0, None, False, 0.5),
        ("female", "Straight (0.8)", "straight", 0.8, None, False, 0.5),
        ("female", "Ponytail (0.8)", "ponytail", 0.8, None, False, 0.5),
        ("female", "Twintails (0.8)", "twintails", 0.8, None, False, 0.5),
        ("female", "Afro (0.8)", "afro", 0.8, None, False, 0.5),
        ("female", "Curly (0.8)", "curly", 0.8, None, False, 0.5),
        ("female", "Straight (0.0)", "straight", 0.0, None, False, 0.5),
    ]),
    ("Adult M — Facial Hair", [
        ("mannequin", "None (Short)", "straight", 0.0, None, False, 0.0),
        ("mannequin", "Light Stubble", "straight", 0.0, "light_stubble", False, 0.0),
        ("mannequin", "Mustache", "straight", 0.0, "mustache", False, 0.0),
        ("mannequin", "Goatee", "straight", 0.0, "goatee", False, 0.0),
        ("mannequin", "Chin", "straight", 0.0, "chin", False, 0.0),
        ("mannequin", "Semibald+Stache", "semibald", 0.0, "mustache", False, 0.0),
        ("mannequin", "Afro+Goatee", "afro", 0.5, "goatee", False, 0.0),
    ]),
    ("Young & Combos", [
        ("young", "Young M Straight", "straight", 0.3, None, False, 0.0),
        ("young", "Young M Curly+Stb", "curly", 0.6, "light_stubble", False, 0.0),
        ("female_young", "Young F Ponytail", "ponytail", 0.8, None, False, 0.4),
        ("female_young", "Young F Twintails", "twintails", 0.8, None, False, 0.4),
        ("female", "F Afro+Tunic", "afro", 0.7, None, True, 0.5),
        ("mannequin", "M Semibald+Goatee", "semibald", 0.2, "goatee", True, 0.0),
        ("female", "F Curly+Bust1", "curly", 0.9, None, True, 1.0),
    ]),
]


def render_hair_and_facial_grid(catalog):
    catalog_by_id = {e["id"]: e for e in catalog["entries"]}
    out_name = "canonical_hair_and_facial.png"
    sheet_work = WORK / "canonical_hair_and_facial"
    renders_dir = sheet_work / "renders"
    renders_dir.mkdir(parents=True, exist_ok=True)
    tw, th = 280, 300

    lib = []
    for style_id, rel_path in catalog["hair_styles"].items():
        lib.append({
            "id": f"HAIR_{style_id.upper()}", "kind": "Prop", "name": f"Hair {style_id}",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / rel_path),
            "morphTargets": ["hair_length"],
        })
    for style_id, rel_path in catalog["facial_hair"].items():
        lib.append({
            "id": f"FACIAL_{style_id.upper()}", "kind": "Prop", "name": f"Facial {style_id}",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / rel_path),
        })
    for cid in ("mannequin", "female", "young", "female_young"):
        e = catalog_by_id[cid]
        g = e["garments"]
        lib.append({
            "id": cid.upper(), "kind": "Character", "name": e["label"],
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / e["path"]),
            "morphTargets": e.get("morph_targets", ["body_slim", "body_heavy", "muscularity", "waist_narrow", "hair_length"]),
            "poses": {pk: {"id": pk, "label": pk, "legacyEuler": POSES[pk]} for pk in POSES},
            "assembly": {
                "skeleton": "il_teatrino_humanoid_v1",
                "slots": {
                    "top": {"variants": {
                        "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                        "tunic": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / g["tunic"]), "provenance": prov()},
                    }},
                    "bottom": {"variants": {
                        "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                        "trousers": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / g["trousers"]), "provenance": prov()},
                    }},
                    "mask_torso": {"variants": {
                        "show": {"kind": "node", "node": "body_torso", "provenance": prov()},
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
        })

    placements, cuts = {}, []
    labels_grid = []
    idx = 0
    for r_label, cells in HF_ROWS:
        row_labels = []
        for cid, label, h_style, h_len, f_style, wear_tunic, bust in cells:
            e = catalog_by_id[cid]
            hs = e.get("head_scale", [1.0, 1.0, 1.0])
            x = idx * 12.0
            pid = f"HF_{idx:02d}"
            sockets = []
            if h_style:
                hid = f"{pid}_hair"
                placements[hid] = {
                    "id": hid, "assetId": f"HAIR_{h_style.upper()}",
                    "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": hs},
                    "morphWeights": {"hair_length": h_len},
                }
                sockets.append({"joint": "head", "placementId": hid, "offsetM": [0.0, 0.0, 0.0], "rotDeg": [0.0, 0.0, 0.0]})
            if f_style:
                fid = f"{pid}_facial"
                placements[fid] = {
                    "id": fid, "assetId": f"FACIAL_{f_style.upper()}",
                    "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": hs},
                }
                sockets.append({"joint": "head", "placementId": fid, "offsetM": [0.0, 0.0, 0.0], "rotDeg": [0.0, 0.0, 0.0]})

            p_def = {
                "id": pid,
                "assetId": cid.upper(),
                "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
                "poseOrAnim": "IDLE",
                "assemblyChoices": {
                    "top": "tunic" if wear_tunic else "none",
                    "bottom": "trousers" if wear_tunic else "none",
                    "mask_torso": "hide" if wear_tunic else "show",
                    "mask_upper_legs": "hide" if wear_tunic else "show",
                    "mask_lower_legs": "hide" if wear_tunic else "show",
                },
            }
            if sockets:
                p_def["sockets"] = sockets
            if e.get("sex") == "female":
                p_def["morphWeights"] = {"bust": bust}
            placements[pid] = p_def
            cuts.append({
                "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
                "start": {"camera": {"pos": [x + 1.05, 1.48, 2.15], "target": [x, 1.32, 0.0], "focalLengthMm": 40.0}},
                "end": {"camera": {"pos": [x + 1.05, 1.48, 2.15], "target": [x, 1.32, 0.0], "focalLengthMm": 40.0}},
            })
            row_labels.append((pid, label))
            idx += 1
        labels_grid.append((r_label, row_labels))

    lib_path = sheet_work / "library.json"
    scene_path = sheet_work / "scene.json"
    lib_path.write_text(json.dumps(lib, indent=2))
    scene_path.write_text(json.dumps({
        "schemaVersion": 1, "id": out_name, "name": out_name,
        "fps": 24, "renderWidth": tw, "renderHeight": th, "renderPass": "pbr",
        "placements": placements, "cuts": cuts,
    }, indent=2))

    cmd = [
        str(ROOT / "target/debug/ragatta-cli"), "cuts",
        "--library", str(lib_path), "--scene", str(scene_path),
        "--out-dir", str(renders_dir), "--pass", "pbr", "--software",
    ]
    print(f"Rendering {out_name} (7x4 = {idx} cuts)...")
    res = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
    if res.returncode != 0:
        print(res.stdout[-1500:])
        print(res.stderr[-2000:])
        sys.exit(res.returncode)

    left_w, top_h = 200, 28
    sheet = Image.new("RGB", (left_w + tw * 7, top_h + (th + 24) * len(labels_grid)), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 13)
        small = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 12)
    except OSError:
        font = small = ImageFont.load_default()
    for r_idx, (r_label, row_labels) in enumerate(labels_grid):
        ry = top_h + r_idx * (th + 24)
        draw.text((10, ry + th // 2), r_label, fill=(225, 229, 238), font=font)
        for c_idx, (pid, clabel) in enumerate(row_labels):
            cx = left_w + c_idx * tw
            draw.text((cx + 8, ry + 4), clabel, fill=(210, 215, 224), font=small)
            img_path = renders_dir / f"{pid}-start-pbr.png"
            if img_path.exists():
                sheet.paste(Image.open(img_path).convert("RGB"), (cx, ry + 22))
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out_path = OUT_DIR / out_name
    sheet.save(out_path)
    print(f"Saved: {out_path}")


FN_ROWS = [
    ("Adult M — Face Shapes", False, [
        ("mannequin", "Default", {}, "straight", "straight", 0.0),
        ("mannequin", "Round", {"face_round": 1.0}, "straight", "straight", 0.0),
        ("mannequin", "Pointy Chin", {"face_pointy_chin": 1.0}, "straight", "straight", 0.0),
        ("mannequin", "Double Chin", {"face_double_chin": 1.0}, "straight", "straight", 0.0),
        ("mannequin", "Wide", {"face_wide": 1.0}, "straight", "straight", 0.0),
        ("mannequin", "Square", {"face_square": 1.0}, "straight", "straight", 0.0),
        ("mannequin", "Wide+Square", {"face_wide": 0.7, "face_square": 0.8}, "straight", "straight", 0.0),
    ]),
    ("Adult F — Face Shapes", False, [
        ("female", "Default", {}, "button", "ponytail", 0.4),
        ("female", "Round", {"face_round": 1.0}, "button", "ponytail", 0.4),
        ("female", "Pointy Chin", {"face_pointy_chin": 1.0}, "button", "ponytail", 0.4),
        ("female", "Double Chin", {"face_double_chin": 1.0}, "button", "ponytail", 0.4),
        ("female", "Wide", {"face_wide": 1.0}, "button", "ponytail", 0.4),
        ("female", "Square", {"face_square": 1.0}, "button", "ponytail", 0.4),
        ("female", "Pointy+Round", {"face_pointy_chin": 0.8, "face_round": 0.5}, "button", "ponytail", 0.4),
    ]),
    ("Adult M — Nose Types", True, [
        ("mannequin", "None", {}, None, "straight", 0.0),
        ("mannequin", "Straight", {}, "straight", "straight", 0.0),
        ("mannequin", "Button", {}, "button", "straight", 0.0),
        ("mannequin", "Wide", {}, "wide", "straight", 0.0),
        ("mannequin", "Long", {}, "long", "straight", 0.0),
        ("mannequin", "Aquiline", {}, "aquiline", "straight", 0.0),
        ("mannequin", "Flat", {}, "flat", "straight", 0.0),
    ]),
    ("Adult F — Nose Types", True, [
        ("female", "None", {}, None, "ponytail", 0.4),
        ("female", "Straight", {}, "straight", "ponytail", 0.4),
        ("female", "Button", {}, "button", "ponytail", 0.4),
        ("female", "Wide", {}, "wide", "ponytail", 0.4),
        ("female", "Long", {}, "long", "ponytail", 0.4),
        ("female", "Aquiline", {}, "aquiline", "ponytail", 0.4),
        ("female", "Flat", {}, "flat", "ponytail", 0.4),
    ]),
]


def render_face_and_nose_grid(catalog):
    catalog_by_id = {e["id"]: e for e in catalog["entries"]}
    out_name = "canonical_face_and_nose.png"
    sheet_work = WORK / "canonical_face_and_nose"
    renders_dir = sheet_work / "renders"
    renders_dir.mkdir(parents=True, exist_ok=True)
    tw, th = 260, 260

    lib = []
    for style_id, rel_path in catalog["hair_styles"].items():
        lib.append({
            "id": f"HAIR_{style_id.upper()}", "kind": "Prop", "name": f"Hair {style_id}",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / rel_path),
            "morphTargets": ["hair_length"],
        })
    for style_id, rel_path in catalog["nose_styles"].items():
        lib.append({
            "id": f"NOSE_{style_id.upper()}", "kind": "Prop", "name": f"Nose {style_id}",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / rel_path),
        })
    for cid in ("mannequin", "female"):
        e = catalog_by_id[cid]
        lib.append({
            "id": cid.upper(), "kind": "Character", "name": e["label"],
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / e["path"]),
            "morphTargets": e.get("morph_targets", []),
            "poses": {pk: {"id": pk, "label": pk, "legacyEuler": POSES[pk]} for pk in POSES},
        })

    placements, cuts = {}, []
    labels_grid = []
    idx = 0
    for r_label, side_view, cells in FN_ROWS:
        row_labels = []
        for cid, label, face_morphs, nose_style, hair_style, hair_len in cells:
            e = catalog_by_id[cid]
            hs = e.get("head_scale", [1.0, 1.0, 1.0])
            x = idx * 12.0
            pid = f"FN_{idx:02d}"
            sockets = []
            if hair_style:
                hid = f"{pid}_hair"
                placements[hid] = {
                    "id": hid, "assetId": f"HAIR_{hair_style.upper()}",
                    "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": hs},
                    "morphWeights": {"hair_length": hair_len},
                }
                sockets.append({"joint": "head", "placementId": hid, "offsetM": [0.0, 0.0, 0.0], "rotDeg": [0.0, 0.0, 0.0]})
            if nose_style:
                nid = f"{pid}_nose"
                placements[nid] = {
                    "id": nid, "assetId": f"NOSE_{nose_style.upper()}",
                    "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": hs},
                }
                sockets.append({"joint": "head", "placementId": nid, "offsetM": [0.0, 0.0, 0.0], "rotDeg": [0.0, 0.0, 0.0]})
            p_def = {
                "id": pid,
                "assetId": cid.upper(),
                "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
                "poseOrAnim": "IDLE",
            }
            if sockets:
                p_def["sockets"] = sockets
            if face_morphs:
                p_def["morphWeights"] = face_morphs
            placements[pid] = p_def

            head_y = e["height_m"] - e["head_size_m"] * 0.55
            if side_view:
                cam_pos = [x + 0.62, head_y + 0.04, 0.34]
            else:
                cam_pos = [x + 0.28, head_y + 0.03, 0.72]
            cuts.append({
                "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
                "start": {"camera": {"pos": cam_pos, "target": [x, head_y, 0.02], "focalLengthMm": 52.0}},
                "end": {"camera": {"pos": cam_pos, "target": [x, head_y, 0.02], "focalLengthMm": 52.0}},
            })
            row_labels.append((pid, label))
            idx += 1
        labels_grid.append((r_label, row_labels))

    lib_path = sheet_work / "library.json"
    scene_path = sheet_work / "scene.json"
    lib_path.write_text(json.dumps(lib, indent=2))
    scene_path.write_text(json.dumps({
        "schemaVersion": 1, "id": out_name, "name": out_name,
        "fps": 24, "renderWidth": tw, "renderHeight": th, "renderPass": "pbr",
        "placements": placements, "cuts": cuts,
    }, indent=2))

    cmd = [
        str(ROOT / "target/debug/ragatta-cli"), "cuts",
        "--library", str(lib_path), "--scene", str(scene_path),
        "--out-dir", str(renders_dir), "--pass", "pbr", "--software",
    ]
    print(f"Rendering {out_name} (7x4 = {idx} cuts)...")
    res = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
    if res.returncode != 0:
        print(res.stdout[-1500:])
        print(res.stderr[-2000:])
        sys.exit(res.returncode)

    left_w, top_h = 200, 28
    sheet = Image.new("RGB", (left_w + tw * 7, top_h + (th + 24) * len(labels_grid)), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 13)
        small = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 12)
    except OSError:
        font = small = ImageFont.load_default()
    for r_idx, (r_label, row_labels) in enumerate(labels_grid):
        ry = top_h + r_idx * (th + 24)
        draw.text((10, ry + th // 2), r_label, fill=(225, 229, 238), font=font)
        for c_idx, (pid, clabel) in enumerate(row_labels):
            cx = left_w + c_idx * tw
            draw.text((cx + 8, ry + 4), clabel, fill=(210, 215, 224), font=small)
            img_path = renders_dir / f"{pid}-start-pbr.png"
            if img_path.exists():
                sheet.paste(Image.open(img_path).convert("RGB"), (cx, ry + 22))
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out_path = OUT_DIR / out_name
    sheet.save(out_path)
    print(f"Saved: {out_path}")


EME_ROWS = [
    ("Eye Styles — Adult F", [
        ("female", "Standard", "standard", "standard", "straight", "ponytail", 0.4, {}, {}, {}, []),
        ("female", "Anime Big", "anime_big", "small_anime", "button", "ponytail", 0.4, {}, {}, {}, []),
        ("female", "Almond/Asian", "almond_asian", "standard", "flat", "ponytail", 0.4, {}, {}, {}, []),
        ("female", "Comic", "comic", "comic", "button", "ponytail", 0.4, {}, {}, {}, []),
        ("female", "Bored", "bored", "thin", "straight", "ponytail", 0.4, {}, {}, {}, []),
        ("female", "Round", "round", "full", "button", "ponytail", 0.4, {}, {}, {}, []),
        ("female", "Anime+Blush", "anime_big", "small_anime", "button", "twintails", 0.6, {}, {"mouth_smile": 1.0}, {}, ["blush"]),
    ]),
    ("Mouth / Lip Styles", [
        ("mannequin", "Standard (M)", "standard", "standard", "straight", "straight", 0.0, {}, {}, {}, []),
        ("female", "Full (F)", "standard", "full", "button", "ponytail", 0.4, {}, {}, {}, []),
        ("mannequin", "Thin (M)", "standard", "thin", "straight", "straight", 0.0, {}, {}, {}, []),
        ("female", "Small Anime (F)", "anime_big", "small_anime", "button", "ponytail", 0.4, {}, {}, {}, []),
        ("mannequin", "Comic (M)", "comic", "comic", "straight", "straight", 0.0, {}, {}, {}, []),
        ("female", "Full+Smile (F)", "round", "full", "button", "ponytail", 0.4, {"eye_happy": 1.0}, {"mouth_smile": 1.0}, {"brow_happy": 1.0}, []),
        ("mannequin", "Comic+Shout (M)", "comic", "comic", "straight", "straight", 0.0, {"eye_wide": 1.0}, {"mouth_shout": 1.0}, {"brow_angry": 1.0}, []),
    ]),
    ("Linked Expr — Adult F", [
        ("female", "Neutral", "anime_big", "full", "button", "ponytail", 0.5, {}, {}, {}, []),
        ("female", "Happy", "anime_big", "full", "button", "ponytail", 0.5, {"eye_happy": 1.0}, {"mouth_smile": 1.0}, {"brow_happy": 1.0}, []),
        ("female", "Sad", "anime_big", "full", "button", "ponytail", 0.5, {}, {"mouth_sad": 1.0}, {"brow_sad": 1.0}, []),
        ("female", "Angry", "anime_big", "full", "button", "ponytail", 0.5, {}, {"mouth_shout": 1.0}, {"brow_angry": 1.0}, []),
        ("female", "Surprised", "anime_big", "full", "button", "ponytail", 0.5, {"eye_wide": 1.0}, {"mouth_open": 1.0}, {"brow_surprised": 1.0}, []),
        ("female", "Sleepy", "anime_big", "full", "button", "ponytail", 0.5, {"eye_sleepy": 1.0}, {}, {"brow_sleepy": 1.0}, []),
        ("female", "Crying+Tears", "anime_big", "full", "button", "ponytail", 0.5, {"eye_crying": 1.0}, {"mouth_sad": 1.0}, {"brow_sad": 1.0}, ["tears"]),
    ]),
    ("Linked Expr+FX — Adult M", [
        ("mannequin", "Neutral", "standard", "standard", "straight", "straight", 0.0, {}, {}, {}, []),
        ("mannequin", "Happy", "standard", "standard", "straight", "straight", 0.0, {"eye_happy": 1.0}, {"mouth_smile": 1.0}, {"brow_happy": 1.0}, []),
        ("mannequin", "Sad+Tears", "standard", "standard", "straight", "straight", 0.0, {"eye_crying": 1.0}, {"mouth_sad": 1.0}, {"brow_sad": 1.0}, ["tears"]),
        ("mannequin", "Angry", "standard", "standard", "straight", "straight", 0.0, {}, {"mouth_shout": 1.0}, {"brow_angry": 1.0}, []),
        ("mannequin", "Sleepy", "standard", "standard", "straight", "straight", 0.0, {"eye_sleepy": 1.0}, {}, {"brow_sleepy": 1.0}, []),
        ("mannequin", "Embarrassed", "standard", "standard", "straight", "straight", 0.0, {"eye_closed": 1.0}, {"mouth_smile": 1.0}, {"brow_sad": 1.0}, ["blush", "sweat"]),
        ("mannequin", "Smirk+Sweat", "standard", "standard", "straight", "straight", 0.0, {"eye_sleepy": 0.4}, {"mouth_smirk": 1.0}, {"brow_angry": 0.4}, ["sweat"]),
    ]),
]


def render_eyes_mouth_expressions_grid(catalog):
    catalog_by_id = {e["id"]: e for e in catalog["entries"]}
    out_name = "canonical_eyes_mouth_expressions.png"
    sheet_work = WORK / "canonical_eyes_mouth_expressions"
    renders_dir = sheet_work / "renders"
    renders_dir.mkdir(parents=True, exist_ok=True)
    tw, th = 260, 260

    lib = [
        {
            "id": "EYEBROWS", "kind": "Prop", "name": "Eyebrows",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / catalog["eyebrows"]),
            "morphTargets": ["brow_happy", "brow_sad", "brow_angry", "brow_surprised", "brow_sleepy"],
        }
    ]
    for k, rel in catalog["hair_styles"].items():
        lib.append({
            "id": f"HAIR_{k.upper()}", "kind": "Prop", "name": f"Hair {k}",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / rel), "morphTargets": ["hair_length"],
        })
    for k, rel in catalog["nose_styles"].items():
        lib.append({
            "id": f"NOSE_{k.upper()}", "kind": "Prop", "name": f"Nose {k}",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / rel),
        })
    for k, rel in catalog["eye_styles"].items():
        lib.append({
            "id": f"EYES_{k.upper()}", "kind": "Prop", "name": f"Eyes {k}",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / rel),
            "morphTargets": ["eye_closed", "eye_sleepy", "eye_wide", "eye_happy", "eye_crying"],
        })
    for k, rel in catalog["mouth_styles"].items():
        lib.append({
            "id": f"MOUTH_{k.upper()}", "kind": "Prop", "name": f"Mouth {k}",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / rel),
            "morphTargets": ["mouth_smile", "mouth_sad", "mouth_open", "mouth_shout", "mouth_smirk"],
        })
    for k, rel in catalog["face_fx"].items():
        lib.append({
            "id": f"FX_{k.upper()}", "kind": "Prop", "name": f"FX {k}",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / rel),
        })
    for cid in ("mannequin", "female"):
        e = catalog_by_id[cid]
        lib.append({
            "id": cid.upper(), "kind": "Character", "name": e["label"],
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / e["path"]),
            "morphTargets": e.get("morph_targets", []),
            "poses": {pk: {"id": pk, "label": pk, "legacyEuler": POSES[pk]} for pk in POSES},
        })

    placements, cuts = {}, []
    labels_grid = []
    idx = 0
    for r_label, cells in EME_ROWS:
        row_labels = []
        for cid, label, eye_s, mouth_s, nose_s, hair_s, hair_l, eye_m, mouth_m, brow_m, fxs in cells:
            e = catalog_by_id[cid]
            hs = e.get("head_scale", [1.0, 1.0, 1.0])
            x = idx * 12.0
            pid = f"EME_{idx:02d}"
            sockets = []

            def add_head_prop(suffix, asset_id, morphs=None):
                aid = f"{pid}_{suffix}"
                d = {"id": aid, "assetId": asset_id, "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": hs}}
                if morphs:
                    d["morphWeights"] = morphs
                placements[aid] = d
                sockets.append({"joint": "head", "placementId": aid, "offsetM": [0.0, 0.0, 0.0], "rotDeg": [0.0, 0.0, 0.0]})

            add_head_prop("hair", f"HAIR_{hair_s.upper()}", {"hair_length": hair_l})
            add_head_prop("nose", f"NOSE_{nose_s.upper()}")
            add_head_prop("eyes", f"EYES_{eye_s.upper()}", eye_m)
            add_head_prop("mouth", f"MOUTH_{mouth_s.upper()}", mouth_m)
            add_head_prop("brows", "EYEBROWS", brow_m)
            for fx in fxs:
                add_head_prop(f"fx_{fx}", f"FX_{fx.upper()}")

            placements[pid] = {
                "id": pid, "assetId": cid.upper(),
                "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
                "poseOrAnim": "IDLE",
                "sockets": sockets,
            }
            head_y = e["height_m"] - e["head_size_m"] * 0.55
            cam_pos = [x + 0.16, head_y + 0.02, 0.72]
            cuts.append({
                "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
                "start": {"camera": {"pos": cam_pos, "target": [x, head_y, 0.02], "focalLengthMm": 52.0}},
                "end": {"camera": {"pos": cam_pos, "target": [x, head_y, 0.02], "focalLengthMm": 52.0}},
            })
            row_labels.append((pid, label))
            idx += 1
        labels_grid.append((r_label, row_labels))

    lib_path = sheet_work / "library.json"
    scene_path = sheet_work / "scene.json"
    lib_path.write_text(json.dumps(lib, indent=2))
    scene_path.write_text(json.dumps({
        "schemaVersion": 1, "id": out_name, "name": out_name,
        "fps": 24, "renderWidth": tw, "renderHeight": th, "renderPass": "pbr",
        "placements": placements, "cuts": cuts,
    }, indent=2))

    cmd = [
        str(ROOT / "target/debug/ragatta-cli"), "cuts",
        "--library", str(lib_path), "--scene", str(scene_path),
        "--out-dir", str(renders_dir), "--pass", "pbr", "--software",
    ]
    print(f"Rendering {out_name} (7x4 = {idx} cuts)...")
    res = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
    if res.returncode != 0:
        print(res.stdout[-1500:])
        print(res.stderr[-2000:])
        sys.exit(res.returncode)

    left_w, top_h = 200, 28
    sheet = Image.new("RGB", (left_w + tw * 7, top_h + (th + 24) * len(labels_grid)), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 13)
        small = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 12)
    except OSError:
        font = small = ImageFont.load_default()
    for r_idx, (r_label, row_labels) in enumerate(labels_grid):
        ry = top_h + r_idx * (th + 24)
        draw.text((10, ry + th // 2), r_label, fill=(225, 229, 238), font=font)
        for c_idx, (pid, clabel) in enumerate(row_labels):
            cx = left_w + c_idx * tw
            draw.text((cx + 8, ry + 4), clabel, fill=(210, 215, 224), font=small)
            img_path = renders_dir / f"{pid}-start-pbr.png"
            if img_path.exists():
                sheet.paste(Image.open(img_path).convert("RGB"), (cx, ry + 22))
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out_path = OUT_DIR / out_name
    sheet.save(out_path)
    print(f"Saved: {out_path}")


CS_SKINS = ["default", "fair", "tan", "dark", "freckles", "tattoos", "cyber"]
CS_HAIR_COLS = ["#1b1714", "#d8b268", "#a63a24", "#2d5da8", "#e6e8ec", "#7b3fa0", "#2699a8"]
CS_EYE_COLS = ["#28446b", "#3a7d44", "#4a3520", "#5c7c99", "#8c3b7a", "#c97a2b", "#26d0e6"]
CS_LIP_COLS = ["#ad5752", "#d47d72", "#c84654", "#9e4b62", "#c86872", "#7a3b3e", "#38889e"]
CS_PALETTES = [
    ("mannequin", "Warm+Navy", "#d6c7b8", "#3a281c", "#28446b", "#ad5752", "#2b5c85", "#2e333b"),
    ("female", "Fair+Blonde", "#f0d6c6", "#d8b268", "#3a7d44", "#d47d72", "#9e292b", "#38404a"),
    ("mannequin", "Tan+Forest", "#c49872", "#1b1714", "#4a3520", "#9e4b62", "#486b4a", "#52463a"),
    ("female", "Dark+Gold", "#6c4a36", "#181412", "#c97a2b", "#7a3b3e", "#b08c57", "#222428"),
    ("female", "Anime+Purple", "#f2dcd0", "#7b3fa0", "#8c3b7a", "#c84654", "#78538a", "#d9d4cc"),
    ("mannequin", "Redhead+Olive", "#eccab4", "#a63a24", "#3a7d44", "#ad5752", "#5a6b42", "#2c2824"),
    ("female", "Silver+Slate", "#d8dadf", "#e6e8ec", "#5c7c99", "#9e4b62", "#4a5b70", "#1e2228"),
]


def render_colors_and_skins_grid(catalog):
    catalog_by_id = {e["id"]: e for e in catalog["entries"]}
    out_name = "canonical_colors_and_skins.png"
    sheet_work = WORK / "canonical_colors_and_skins"
    renders_dir = sheet_work / "renders"
    renders_dir.mkdir(parents=True, exist_ok=True)
    tw, th = 260, 300
    hp_acc = catalog["highpoly_accessories"]["lod0"]

    lib = [
        {
            "id": "EYEBROWS", "kind": "Prop", "name": "Eyebrows",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / hp_acc["eyebrows"]),
        },
        {
            "id": "NOSE_STD", "kind": "Prop", "name": "Nose Straight",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / hp_acc["nose_styles"]["straight"]),
        },
        {
            "id": "EYES_STD", "kind": "Prop", "name": "Eyes Standard",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / hp_acc["eye_styles"]["standard"]),
        },
        {
            "id": "EYES_ANIME", "kind": "Prop", "name": "Eyes Anime",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / hp_acc["eye_styles"]["anime_big"]),
        },
        {
            "id": "MOUTH_STD", "kind": "Prop", "name": "Mouth Standard",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / hp_acc["mouth_styles"]["standard"]),
        },
        {
            "id": "MOUTH_FULL", "kind": "Prop", "name": "Mouth Full",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / hp_acc["mouth_styles"]["full"]),
        },
        {
            "id": "HAIR_STRAIGHT", "kind": "Prop", "name": "Hair Straight",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / hp_acc["hair_styles"]["straight"]),
            "morphTargets": ["hair_length"],
        },
        {
            "id": "HAIR_PONYTAIL", "kind": "Prop", "name": "Hair Ponytail",
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / hp_acc["hair_styles"]["ponytail"]),
            "morphTargets": ["hair_length"],
        },
    ]
    for cid in ("mannequin", "female"):
        e = catalog_by_id[cid]
        g = e["packages"]["highpoly"]["garments"]
        lib.append({
            "id": cid.upper(), "kind": "Character", "name": e["label"],
            "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
            "sourceUri": str(ASSETS_ROOT / e["packages"]["highpoly"]["lods"]["lod0"]),
            "poses": {pk: {"id": pk, "label": pk, "legacyEuler": POSES[pk]} for pk in POSES},
            "assembly": {
                "skeleton": "il_teatrino_humanoid_v1",
                "slots": {
                    "top": {"variants": {
                        "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                        "tunic": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / g["tunic"]), "provenance": prov()},
                    }},
                    "bottom": {"variants": {
                        "none": {"kind": "node", "node": "NonExistentNode", "provenance": prov()},
                        "trousers": {"kind": "skin", "sourceUri": str(ASSETS_ROOT / g["trousers"]), "provenance": prov()},
                    }},
                    "mask_torso": {"variants": {
                        "show": {"kind": "node", "node": "body_torso", "provenance": prov()},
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
        })

    placements, cuts = {}, []
    labels_grid = []
    idx = 0

    def add_cell(cid, skin_ovr, hair_col, eye_col, lip_col, wear_garments, top_col=None, bot_col=None):
        nonlocal idx
        e = catalog_by_id[cid]
        hs = e.get("head_scale", [1.0, 1.0, 1.0])
        x = idx * 12.0
        pid = f"CS_{idx:02d}"
        sockets = []

        def attach(suffix, aid, mat_ovr=None, morphs=None):
            oid = f"{pid}_{suffix}"
            d = {"id": oid, "assetId": aid, "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": hs}}
            if mat_ovr:
                d["materialOverrides"] = mat_ovr
            if morphs:
                d["morphWeights"] = morphs
            placements[oid] = d
            sockets.append({"joint": "head", "placementId": oid, "offsetM": [0.0, 0.0, 0.0], "rotDeg": [0.0, 0.0, 0.0]})

        is_f = cid == "female"
        attach("hair", "HAIR_PONYTAIL" if is_f else "HAIR_STRAIGHT", {"hair": hair_col} if hair_col else None, {"hair_length": 0.6 if is_f else 0.1})
        # Nose is a separate prop with no skin UV layout. Use the requested
        # flat color directly, or sample the matching skin texture's average
        # base tone so its generic prop UVs cannot pick an unrelated atlas texel.
        nose_skin = skin_ovr
        if skin_ovr and not skin_ovr.startswith("#"):
            try:
                with Image.open(skin_ovr) as skin_image:
                    r, g, b = skin_image.convert("RGB").resize((1, 1), Image.Resampling.BOX).getpixel((0, 0))
                nose_skin = f"#{r:02X}{g:02X}{b:02X}"
            except (OSError, ValueError):
                nose_skin = None
        attach("nose", "NOSE_STD", {"skin": nose_skin} if nose_skin else None)
        attach("eyes", "EYES_ANIME" if is_f else "EYES_STD", {"eye_iris": eye_col} if eye_col else None)
        attach("mouth", "MOUTH_FULL" if is_f else "MOUTH_STD", {"lips": lip_col} if lip_col else None)
        attach("brows", "EYEBROWS", {"hair": hair_col} if hair_col else None)

        mat_ovr = {}
        if skin_ovr:
            mat_ovr["skin"] = skin_ovr
        if top_col:
            mat_ovr["garment_top"] = top_col
        if bot_col:
            mat_ovr["garment_bottom"] = bot_col

        p_def = {
            "id": pid, "assetId": cid.upper(),
            "transform": {"pos": [x, 0.0, 0.0], "rot": [0.0, 0.0, 0.0], "scale": [1.0, 1.0, 1.0]},
            "poseOrAnim": "IDLE",
            "sockets": sockets,
            "assemblyChoices": {
                "top": "tunic" if wear_garments else "none",
                "bottom": "trousers" if wear_garments else "none",
                "mask_torso": "hide" if wear_garments else "show",
                "mask_upper_legs": "hide" if wear_garments else "show",
                "mask_lower_legs": "hide" if wear_garments else "show",
            },
        }
        if mat_ovr:
            p_def["materialOverrides"] = mat_ovr
        placements[pid] = p_def
        cuts.append({
            "id": pid, "name": pid, "order": idx, "durationFrames": 1, "deterministicSeed": 0,
            "start": {"camera": {"pos": [x + 0.45, 1.38, 2.05], "target": [x, 1.18, 0.0], "focalLengthMm": 40.0}},
            "end": {"camera": {"pos": [x + 0.45, 1.38, 2.05], "target": [x, 1.18, 0.0], "focalLengthMm": 40.0}},
        })
        idx += 1
        return pid

    # Row 1: PNG skin textures on Adult M
    r1 = []
    for sk in CS_SKINS:
        skin_png = str(ASSETS_ROOT / catalog["skin_textures"][sk])
        r1.append((add_cell("mannequin", skin_png, None, None, None, False), f"skin_{sk}.png"))
    labels_grid.append(("PNG Skins — Adult M", r1))

    # Row 2: PNG skin textures + styled hair/eyes/lips on Adult F
    r2 = []
    for i, sk in enumerate(CS_SKINS):
        skin_png = str(ASSETS_ROOT / catalog["skin_textures"][sk])
        r2.append((add_cell("female", skin_png, CS_HAIR_COLS[i], CS_EYE_COLS[i], CS_LIP_COLS[i], False), f"{sk}+styled"))
    labels_grid.append(("PNG + Styled — Adult F", r2))

    # Row 3: Flat color palettes + garment recolor
    r3 = []
    for cid, label, sk_c, hr_c, ey_c, lp_c, tp_c, bt_c in CS_PALETTES:
        r3.append((add_cell(cid, sk_c, hr_c, ey_c, lp_c, True, tp_c, bt_c), label))
    labels_grid.append(("Color Palettes + Clothes", r3))

    lib_path = sheet_work / "library.json"
    scene_path = sheet_work / "scene.json"
    lib_path.write_text(json.dumps(lib, indent=2))
    scene_path.write_text(json.dumps({
        "schemaVersion": 1, "id": out_name, "name": out_name,
        "fps": 24, "renderWidth": tw, "renderHeight": th, "renderPass": "pbr",
        "placements": placements, "cuts": cuts,
    }, indent=2))

    cmd = [
        str(ROOT / "target/debug/ragatta-cli"), "cuts",
        "--library", str(lib_path), "--scene", str(scene_path),
        "--out-dir", str(renders_dir), "--pass", "pbr", "--software",
    ]
    print(f"Rendering {out_name} (7x3 = {idx} cuts)...")
    res = subprocess.run(cmd, cwd=str(ROOT), capture_output=True, text=True)
    if res.returncode != 0:
        print(res.stdout[-1500:])
        print(res.stderr[-2000:])
        sys.exit(res.returncode)

    left_w, top_h = 200, 28
    sheet = Image.new("RGB", (left_w + tw * 7, top_h + (th + 24) * len(labels_grid)), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 13)
        small = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 12)
    except OSError:
        font = small = ImageFont.load_default()
    for r_idx, (r_label, row_labels) in enumerate(labels_grid):
        ry = top_h + r_idx * (th + 24)
        draw.text((10, ry + th // 2), r_label, fill=(225, 229, 238), font=font)
        for c_idx, (pid, clabel) in enumerate(row_labels):
            cx = left_w + c_idx * tw
            draw.text((cx + 8, ry + 4), clabel, fill=(210, 215, 224), font=small)
            img_path = renders_dir / f"{pid}-start-pbr.png"
            if img_path.exists():
                sheet.paste(Image.open(img_path).convert("RGB"), (cx, ry + 22))
    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out_path = OUT_DIR / out_name
    sheet.save(out_path)
    print(f"Saved: {out_path}")


def main():
    catalog = json.loads(CATALOG_PATH.read_text())
    by_id = {e["id"]: e for e in catalog["entries"]}
    wanted = set(sys.argv[1:])
    for args in SHEETS:
        if wanted and args[0] not in wanted:
            continue
        render_sheet(by_id, *args)
    if not wanted or "canonical_height_weight_grid.png" in wanted:
        render_height_weight_grid(by_id)
    if not wanted or "canonical_bust_waist_hair.png" in wanted:
        render_bust_waist_hair_grid(by_id)
    if not wanted or "canonical_hair_and_facial.png" in wanted:
        render_hair_and_facial_grid(catalog)
    if not wanted or "canonical_face_and_nose.png" in wanted:
        render_face_and_nose_grid(catalog)
    if not wanted or "canonical_eyes_mouth_expressions.png" in wanted:
        render_eyes_mouth_expressions_grid(catalog)
    if not wanted or "canonical_colors_and_skins.png" in wanted:
        render_colors_and_skins_grid(catalog)


if __name__ == "__main__":
    main()
