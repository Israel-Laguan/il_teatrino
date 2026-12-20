#!/usr/bin/env python3
"""Render a Fresnel rim light & matte subsurface wrap sheen comparison sheet
matching `src/shaders/mannequin_sheen.wesl` on `HighPoly LOD0` mannequins.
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
WORK = Path("/tmp/sheen_compare")
WORK.mkdir(parents=True, exist_ok=True)

PRESETS = [
    ("off", "Off (Standard PBR)", None, None, 3.0),
    ("studio_matte", "Studio Matte (Rim + SSS)", (0.92, 0.95, 1.0, 0.22), (1.0, 0.94, 0.88, 0.14), 3.2),
    ("warm_sss", "Warm SSS (Soft Wrap)", (1.0, 0.92, 0.82, 0.16), (1.0, 0.72, 0.56, 0.28), 2.8),
    ("rim_hero", "Hero Rim (Edge Key)", (0.88, 0.94, 1.0, 0.48), (1.0, 0.92, 0.86, 0.10), 2.6),
]

IDLE_POSE = {"upper_arm.L": [0, -5, -72], "forearm.L": [0, -10, 0], "upper_arm.R": [0, 5, 72], "forearm.R": [0, 10, 0]}


def apply_sheen(pbr_rgb: np.ndarray, depth_u16: np.ndarray, mask_rgb: np.ndarray, rim_rgba, sss_rgba, rim_power):
    if rim_rgba is None:
        return pbr_rgb
    fg = np.any(mask_rgb > 0, axis=2)
    z = (1.0 - depth_u16.astype(np.float32) / 65535.0) * 50.0
    # Smooth screen-space normals from metric depth inside mask
    dzdx = np.zeros_like(z)
    dzdy = np.zeros_like(z)
    dzdx[:, 1:-1] = (z[:, 2:] - z[:, :-2]) * 0.5
    dzdy[1:-1, :] = (z[2:, :] - z[:-2, :]) * 0.5
    scale = 260.0
    nx = -dzdx * scale
    ny = dzdy * scale
    nz = np.ones_like(z)
    nlen = np.sqrt(nx * nx + ny * ny + nz * nz) + 1e-6
    nx /= nlen
    ny /= nlen
    nz /= nlen

    ndotv = np.clip(nz, 0.0, 1.0)
    fresnel = np.power(1.0 - ndotv, max(rim_power, 0.5))
    up_wrap = np.clip(ny * 0.5 + 0.5, 0.0, 1.0)

    rgb = pbr_rgb.astype(np.float32) / 255.0
    lin = np.power(np.clip(rgb, 0.0, 1.0), 2.2)

    rim = np.array(rim_rgba[:3], np.float32)[None, None, :] * (rim_rgba[3] * fresnel[:, :, None])
    sss = np.array(sss_rgba[:3], np.float32)[None, None, :] * (
        sss_rgba[3] * (0.35 + 0.65 * up_wrap[:, :, None]) * (0.45 + 0.55 * (1.0 - ndotv[:, :, None]))
    )
    out_lin = lin.copy()
    out_lin[fg] = lin[fg] + (rim[fg] + sss[fg]) * lin[fg]
    out_srgb = np.power(np.clip(out_lin, 0.0, 1.0), 1.0 / 2.2)
    return (out_srgb * 255.0).astype(np.uint8)


def main():
    cat = json.loads(CATALOG_PATH.read_text())
    by_id = {e["id"]: e for e in cat["entries"]}
    man = by_id["mannequin"]
    fem = by_id["female"]

    lib = [
        {"id": "MAN_HP0", "kind": "Character", "name": "Mannequin HP0",
         "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
         "sourceUri": str(ASSETS_ROOT / man["packages"]["highpoly"]["lods"]["lod0"]),
         "poses": {"IDLE": {"id": "IDLE", "label": "IDLE", "legacyEuler": IDLE_POSE}}},
        {"id": "FEM_HP0", "kind": "Character", "name": "Female HP0",
         "attribution": {"author": "Ragatta", "license": "CC0-1.0", "sourceUrl": "local://canonical"},
         "sourceUri": str(ASSETS_ROOT / fem["packages"]["highpoly"]["lods"]["lod0"]),
         "poses": {"IDLE": {"id": "IDLE", "label": "IDLE", "legacyEuler": IDLE_POSE}}},
    ]

    cols = [
        ("MAN_FULL", "Mannequin HP LOD0", "MAN_HP0", 0.72, 1.12, 3.55, 0.94, 38.0),
        ("MAN_CU", "Mannequin 3/4 Close-Up", "MAN_HP0", 0.58, 1.52, 1.55, 1.38, 50.0),
        ("FEM_CU", "Female 3/4 Close-Up", "FEM_HP0", 0.58, 1.44, 1.50, 1.30, 50.0),
    ]
    placements, cuts = {}, []
    for idx, (pid, _, aid, cx, cy, cz, ty, fl) in enumerate(cols):
        x = idx * 12.0
        placements[pid] = {"id": pid, "assetId": aid, "transform": {"pos": [x, 0, 0], "rot": [0, 0, 0], "scale": [1, 1, 1]}, "poseOrAnim": "IDLE"}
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
        "schemaVersion": 1, "id": "sheen_compare", "name": "sheen_compare",
        "fps": 24, "renderWidth": tw, "renderHeight": th, "renderPass": "pbr",
        "placements": placements, "cuts": cuts,
    }, indent=2))

    print("Rendering base PBR + depth + mask passes for sheen preview...")
    res = subprocess.run([
        str(ROOT / "target/debug/ragatta-cli"), "cuts",
        "--library", str(lp), "--scene", str(sp),
        "--out-dir", str(rdir), "--pass", "pbr", "--pass", "depth", "--pass", "mask", "--software",
    ], cwd=str(ROOT), capture_output=True, text=True)
    if res.returncode != 0:
        print(res.stdout[-1500:])
        print(res.stderr[-2000:])
        sys.exit(res.returncode)

    lw, top_h = 220, 48
    sheet = Image.new("RGB", (lw + tw * len(cols), top_h + th * len(PRESETS)), (24, 26, 30))
    draw = ImageDraw.Draw(sheet)
    try:
        font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 14)
        small = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 12)
    except OSError:
        font = small = ImageFont.load_default()
    for ci, (_, clabel, *_) in enumerate(cols):
        draw.text((lw + ci * tw + 10, 16), clabel, fill=(235, 238, 244), font=font)
    for ri, (_, rlabel, rim, sss, rpow) in enumerate(PRESETS):
        draw.text((10, top_h + ri * th + th // 2 - 8), rlabel, fill=(220, 224, 232), font=small)
        for ci, (pid, *_) in enumerate(cols):
            pbr = np.array(Image.open(rdir / f"{pid}-start-pbr.png").convert("RGB"))
            dep = np.array(Image.open(rdir / f"{pid}-start-depth.png"))
            msk = np.array(Image.open(rdir / f"{pid}-start-mask.png").convert("RGB"))
            comp = apply_sheen(pbr, dep, msk, rim, sss, rpow)
            sheet.paste(Image.fromarray(comp), (lw + ci * tw, top_h + ri * th))

    OUT_DIR.mkdir(parents=True, exist_ok=True)
    out = OUT_DIR / "canonical_sheen_comparison.png"
    sheet.save(out)
    print(f"Saved: {out}")


if __name__ == "__main__":
    main()
