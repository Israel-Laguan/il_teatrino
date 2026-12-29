#!/usr/bin/env python3
"""Deterministic glTF 2.0 (.glb) generator for `il_teatrino_humanoid_v1`:
- 17 parametric body archetypes across 3 categories (lifecycle/builds, edge cases, fantasy/stylized)
- 8 named skinned body-region mesh nodes (`body_head`, `body_torso`, `body_upper_arms`,
  `body_lower_arms`, `body_hands`, `body_upper_legs`, `body_lower_legs`, `body_feet`) for
  `hide_body_regions` masking
- Refitted skinned garments (`tunic`, `jacket`, `shorts`, `trousers`) per archetype with
  exact 17-joint IBMs (max IBM diff = 0.0)
- Calibrated per-archetype sockets (`hand_r`, `hand_l`, `head_top`) & `prop_scale`
- `catalog.json` base mesh collection (default: `mannequin` / `il_teatrino_humanoid_v1.glb`)
"""
from dataclasses import dataclass
import io
import json
import math
import shutil
import struct
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw

from tools.paths import DEMO_PROJECT

OUT_DIR = DEMO_PROJECT / "assets/models/canonical"
ARCH_DIR = OUT_DIR / "archetypes"
GARMENT_ARCH_DIR = ARCH_DIR / "garments"
HAIR_DIR = OUT_DIR / "hair"
FACE_DIR = OUT_DIR / "face"
TEX_DIR = OUT_DIR / "textures"

REGION_UV_RECT = {
    "body_head": (0.02, 0.02, 0.48, 0.48),
    "body_torso": (0.52, 0.02, 0.98, 0.48),
    "body_upper_arms": (0.02, 0.52, 0.48, 0.98),
    "body_lower_arms": (0.02, 0.52, 0.48, 0.98),
    "body_hands": (0.02, 0.52, 0.48, 0.98),
    "body_upper_legs": (0.52, 0.52, 0.98, 0.98),
    "body_lower_legs": (0.52, 0.52, 0.98, 0.98),
    "body_feet": (0.52, 0.52, 0.98, 0.98),
}

FACE_MORPH_TARGETS = ["face_round", "face_pointy_chin", "face_double_chin", "face_wide", "face_square"]
EYE_EXPR_MORPHS = ["eye_closed", "eye_sleepy", "eye_wide", "eye_happy", "eye_crying"]
MOUTH_EXPR_MORPHS = ["mouth_smile", "mouth_sad", "mouth_open", "mouth_shout", "mouth_smirk"]
BROW_EXPR_MORPHS = ["brow_happy", "brow_sad", "brow_angry", "brow_surprised", "brow_sleepy"]
SHARED_MORPH_TARGETS = ["body_slim", "body_heavy", "muscularity", "waist_narrow", "hair_length"] + FACE_MORPH_TARGETS
FEMALE_MORPH_TARGETS = SHARED_MORPH_TARGETS + ["bust"]
HEIGHT_PRESETS = {"short": 0.88, "average": 1.0, "tall": 1.15}
MORPH_ENABLED_IDS = {"young", "female_young", "adult", "female", "old", "female_old"}

BODY_REGIONS = [
    ("body_head", {"neck", "head"}),
    ("body_torso", {"pelvis", "spine", "chest"}),
    ("body_upper_arms", {"upper_arm.L", "upper_arm.R"}),
    ("body_lower_arms", {"forearm.L", "forearm.R"}),
    ("body_hands", {"hand.L", "hand.R"}),
    ("body_upper_legs", {"thigh.L", "thigh.R"}),
    ("body_lower_legs", {"shin.L", "shin.R"}),
    ("body_feet", {"foot.L", "foot.R"}),
]

JOINT_ORDER = [
    ("pelvis", None),
    ("spine", "pelvis"),
    ("chest", "spine"),
    ("neck", "chest"),
    ("head", "neck"),
    ("upper_arm.L", "chest"),
    ("forearm.L", "upper_arm.L"),
    ("hand.L", "forearm.L"),
    ("upper_arm.R", "chest"),
    ("forearm.R", "upper_arm.R"),
    ("hand.R", "forearm.R"),
    ("thigh.L", "pelvis"),
    ("shin.L", "thigh.L"),
    ("foot.L", "shin.L"),
    ("thigh.R", "pelvis"),
    ("shin.R", "thigh.R"),
    ("foot.R", "shin.R"),
]
JOINT_INDEX = {name: i for i, (name, _) in enumerate(JOINT_ORDER)}


@dataclass(frozen=True)
class ArchetypeSpec:
    id: str
    label: str
    category: str  # "lifecycle", "edge_case", "stylized"
    # Vertical heights (bottom-up from y=0.0)
    foot_h: float
    shin_len: float
    thigh_len: float
    pelvis_h: float
    spine_h: float
    chest_h: float
    neck_h: float
    head_h: float
    # Widths / depths (X, Z)
    pelvis_w: float
    pelvis_d: float
    spine_w: float
    spine_d: float
    chest_w: float
    chest_d: float
    neck_w: float
    neck_d: float
    head_w: float
    head_d: float
    # Arms
    upper_arm_len: float
    forearm_len: float
    hand_len: float
    upper_arm_t: float
    forearm_t: float
    hand_t: float
    hand_d: float
    # Legs & feet
    thigh_t: float
    shin_t: float
    foot_w: float
    foot_len: float
    # Optional spacing overrides (auto-enforced minimum clearance)
    hip_x_min: float = 0.0
    shoulder_x_min: float = 0.0
    # Kyphotic spine offsets (translation-only +Z forward shift)
    spine_z: float = 0.0
    chest_z: float = 0.0
    neck_z: float = 0.0
    head_z: float = 0.0
    # Extra anatomical volumes
    belly_bulge_z: float = 0.0  # anterior +Z protrusion on pelvis/spine
    belly_extra_w: float = 0.0
    bust_z: float = 0.0  # anterior +Z chest contour on chest
    hump_dorsal_z: float = 0.0  # posterior -Z thoracic hump on chest
    hump_h_scale: float = 1.0
    body_rgba: tuple = (0.84, 0.78, 0.72, 1.0)


ARCHETYPES = [
    # --- Standard human lifecycle & builds (9) ---
    ArchetypeSpec(
        id="adult", label="Mannequin (Adult v1)", category="lifecycle",
        foot_h=0.06, shin_len=0.42, thigh_len=0.42, pelvis_h=0.14, spine_h=0.20, chest_h=0.22, neck_h=0.10, head_h=0.21,
        pelvis_w=0.26, pelvis_d=0.16, spine_w=0.24, spine_d=0.15, chest_w=0.30, chest_d=0.18, neck_w=0.10, neck_d=0.10, head_w=0.17, head_d=0.19,
        upper_arm_len=0.28, forearm_len=0.25, hand_len=0.10, upper_arm_t=0.08, forearm_t=0.07, hand_t=0.05, hand_d=0.08,
        thigh_t=0.12, shin_t=0.10, foot_w=0.10, foot_len=0.20, hip_x_min=0.10, shoulder_x_min=0.18,
    ),
    ArchetypeSpec(
        id="baby", label="Baby", category="lifecycle",
        foot_h=0.035, shin_len=0.13, thigh_len=0.14, pelvis_h=0.09, spine_h=0.10, chest_h=0.11, neck_h=0.03, head_h=0.19,
        pelvis_w=0.19, pelvis_d=0.14, spine_w=0.18, spine_d=0.14, chest_w=0.20, chest_d=0.15, neck_w=0.08, neck_d=0.08, head_w=0.16, head_d=0.17,
        upper_arm_len=0.11, forearm_len=0.10, hand_len=0.055, upper_arm_t=0.065, forearm_t=0.055, hand_t=0.04, hand_d=0.055,
        thigh_t=0.08, shin_t=0.068, foot_w=0.06, foot_len=0.10, belly_bulge_z=0.035,
    ),
    ArchetypeSpec(
        id="kid", label="Kid", category="lifecycle",
        foot_h=0.045, shin_len=0.26, thigh_len=0.27, pelvis_h=0.11, spine_h=0.15, chest_h=0.16, neck_h=0.06, head_h=0.21,
        pelvis_w=0.20, pelvis_d=0.13, spine_w=0.19, spine_d=0.12, chest_w=0.23, chest_d=0.14, neck_w=0.08, neck_d=0.08, head_w=0.17, head_d=0.18,
        upper_arm_len=0.20, forearm_len=0.18, hand_len=0.075, upper_arm_t=0.062, forearm_t=0.054, hand_t=0.042, hand_d=0.062,
        thigh_t=0.09, shin_t=0.075, foot_w=0.075, foot_len=0.145,
    ),
    ArchetypeSpec(
        id="young", label="Young", category="lifecycle",
        foot_h=0.055, shin_len=0.39, thigh_len=0.40, pelvis_h=0.13, spine_h=0.19, chest_h=0.21, neck_h=0.09, head_h=0.21,
        pelvis_w=0.24, pelvis_d=0.15, spine_w=0.22, spine_d=0.14, chest_w=0.28, chest_d=0.17, neck_w=0.09, neck_d=0.09, head_w=0.165, head_d=0.185,
        upper_arm_len=0.26, forearm_len=0.235, hand_len=0.092, upper_arm_t=0.072, forearm_t=0.062, hand_t=0.046, hand_d=0.072,
        thigh_t=0.11, shin_t=0.09, foot_w=0.09, foot_len=0.185,
    ),
    ArchetypeSpec(
        id="old", label="Old", category="lifecycle",
        foot_h=0.058, shin_len=0.39, thigh_len=0.39, pelvis_h=0.14, spine_h=0.18, chest_h=0.21, neck_h=0.09, head_h=0.21,
        pelvis_w=0.27, pelvis_d=0.17, spine_w=0.26, spine_d=0.17, chest_w=0.29, chest_d=0.19, neck_w=0.095, neck_d=0.095, head_w=0.17, head_d=0.19,
        upper_arm_len=0.27, forearm_len=0.24, hand_len=0.098, upper_arm_t=0.075, forearm_t=0.065, hand_t=0.048, hand_d=0.078,
        thigh_t=0.115, shin_t=0.095, foot_w=0.10, foot_len=0.20,
        spine_z=0.025, chest_z=0.06, neck_z=0.095, head_z=0.125, belly_bulge_z=0.03,
    ),
    ArchetypeSpec(
        id="decrepit", label="Decrepit", category="lifecycle",
        foot_h=0.055, shin_len=0.37, thigh_len=0.36, pelvis_h=0.13, spine_h=0.16, chest_h=0.19, neck_h=0.085, head_h=0.205,
        pelvis_w=0.23, pelvis_d=0.14, spine_w=0.20, spine_d=0.13, chest_w=0.24, chest_d=0.15, neck_w=0.078, neck_d=0.078, head_w=0.16, head_d=0.18,
        upper_arm_len=0.26, forearm_len=0.235, hand_len=0.095, upper_arm_t=0.058, forearm_t=0.050, hand_t=0.042, hand_d=0.07,
        thigh_t=0.088, shin_t=0.072, foot_w=0.09, foot_len=0.19,
        spine_z=0.055, chest_z=0.125, neck_z=0.185, head_z=0.235, hump_dorsal_z=0.06, hump_h_scale=0.9,
    ),
    # --- Human edge cases (4) ---
    ArchetypeSpec(
        id="dwarfism", label="Dwarfism", category="edge_case",
        foot_h=0.05, shin_len=0.21, thigh_len=0.21, pelvis_h=0.14, spine_h=0.19, chest_h=0.21, neck_h=0.075, head_h=0.22,
        pelvis_w=0.27, pelvis_d=0.17, spine_w=0.25, spine_d=0.16, chest_w=0.31, chest_d=0.19, neck_w=0.11, neck_d=0.105, head_w=0.185, head_d=0.20,
        upper_arm_len=0.17, forearm_len=0.15, hand_len=0.088, upper_arm_t=0.088, forearm_t=0.078, hand_t=0.052, hand_d=0.082,
        thigh_t=0.128, shin_t=0.105, foot_w=0.10, foot_len=0.17,
    ),
    ArchetypeSpec(
        id="hunchback", label="Hunchback", category="edge_case",
        foot_h=0.06, shin_len=0.39, thigh_len=0.39, pelvis_h=0.14, spine_h=0.18, chest_h=0.21, neck_h=0.08, head_h=0.21,
        pelvis_w=0.26, pelvis_d=0.16, spine_w=0.25, spine_d=0.17, chest_w=0.31, chest_d=0.22, neck_w=0.105, neck_d=0.105, head_w=0.17, head_d=0.19,
        upper_arm_len=0.28, forearm_len=0.25, hand_len=0.10, upper_arm_t=0.082, forearm_t=0.072, hand_t=0.05, hand_d=0.08,
        thigh_t=0.12, shin_t=0.10, foot_w=0.10, foot_len=0.20,
        spine_z=0.06, chest_z=0.15, neck_z=0.23, head_z=0.28, hump_dorsal_z=0.14, hump_h_scale=1.15,
    ),
    ArchetypeSpec(
        id="pot_belly", label="Pot Belly", category="edge_case",
        foot_h=0.06, shin_len=0.41, thigh_len=0.41, pelvis_h=0.15, spine_h=0.21, chest_h=0.22, neck_h=0.095, head_h=0.21,
        pelvis_w=0.29, pelvis_d=0.22, spine_w=0.32, spine_d=0.24, chest_w=0.30, chest_d=0.19, neck_w=0.105, neck_d=0.105, head_w=0.17, head_d=0.19,
        upper_arm_len=0.28, forearm_len=0.25, hand_len=0.10, upper_arm_t=0.08, forearm_t=0.07, hand_t=0.05, hand_d=0.08,
        thigh_t=0.125, shin_t=0.102, foot_w=0.10, foot_len=0.20, belly_bulge_z=0.19, belly_extra_w=0.07,
    ),
    ArchetypeSpec(
        id="gigantism", label="Gigantism", category="edge_case",
        foot_h=0.085, shin_len=0.61, thigh_len=0.61, pelvis_h=0.19, spine_h=0.27, chest_h=0.30, neck_h=0.135, head_h=0.26,
        pelvis_w=0.36, pelvis_d=0.22, spine_w=0.34, spine_d=0.21, chest_w=0.44, chest_d=0.26, neck_w=0.14, neck_d=0.14, head_w=0.21, head_d=0.235,
        upper_arm_len=0.41, forearm_len=0.365, hand_len=0.138, upper_arm_t=0.115, forearm_t=0.098, hand_t=0.072, hand_d=0.115,
        thigh_t=0.17, shin_t=0.142, foot_w=0.145, foot_len=0.30,
    ),
    # --- Common fantasy / stylized proportions (3) ---
    ArchetypeSpec(
        id="chibi", label="Chibi", category="stylized",
        foot_h=0.045, shin_len=0.13, thigh_len=0.13, pelvis_h=0.09, spine_h=0.10, chest_h=0.12, neck_h=0.025, head_h=0.38,
        pelvis_w=0.20, pelvis_d=0.14, spine_w=0.18, spine_d=0.13, chest_w=0.22, chest_d=0.15, neck_w=0.09, neck_d=0.09, head_w=0.35, head_d=0.33,
        upper_arm_len=0.12, forearm_len=0.10, hand_len=0.065, upper_arm_t=0.068, forearm_t=0.06, hand_t=0.048, hand_d=0.065,
        thigh_t=0.088, shin_t=0.075, foot_w=0.08, foot_len=0.13,
    ),
    ArchetypeSpec(
        id="anime_young", label="Anime Young", category="stylized",
        foot_h=0.055, shin_len=0.43, thigh_len=0.44, pelvis_h=0.12, spine_h=0.17, chest_h=0.19, neck_h=0.085, head_h=0.245,
        pelvis_w=0.21, pelvis_d=0.13, spine_w=0.175, spine_d=0.115, chest_w=0.24, chest_d=0.145, neck_w=0.075, neck_d=0.075, head_w=0.195, head_d=0.20,
        upper_arm_len=0.26, forearm_len=0.24, hand_len=0.088, upper_arm_t=0.06, forearm_t=0.052, hand_t=0.042, hand_d=0.068,
        thigh_t=0.095, shin_t=0.078, foot_w=0.085, foot_len=0.175,
    ),
    ArchetypeSpec(
        id="herculean", label="Herculean", category="stylized",
        foot_h=0.07, shin_len=0.45, thigh_len=0.46, pelvis_h=0.15, spine_h=0.22, chest_h=0.29, neck_h=0.10, head_h=0.205,
        pelvis_w=0.29, pelvis_d=0.19, spine_w=0.31, spine_d=0.21, chest_w=0.52, chest_d=0.29, neck_w=0.155, neck_d=0.145, head_w=0.175, head_d=0.195,
        upper_arm_len=0.33, forearm_len=0.29, hand_len=0.118, upper_arm_t=0.145, forearm_t=0.115, hand_t=0.068, hand_d=0.10,
        thigh_t=0.175, shin_t=0.135, foot_w=0.125, foot_len=0.245,
    ),
]


def make_female(spec: ArchetypeSpec, new_id: str, new_label: str, bust_z: float = 0.055) -> ArchetypeSpec:
    """Derive a female counterpart with narrower shoulders/waist, wider hips, slimmer limbs, and chest contour."""
    h_s = 0.94
    return ArchetypeSpec(
        id=new_id,
        label=new_label,
        category="female",
        foot_h=spec.foot_h * 0.95,
        shin_len=spec.shin_len * h_s,
        thigh_len=spec.thigh_len * h_s,
        pelvis_h=spec.pelvis_h * 0.98,
        spine_h=spec.spine_h * h_s,
        chest_h=spec.chest_h * h_s,
        neck_h=spec.neck_h * 0.98,
        head_h=spec.head_h * 0.97,
        pelvis_w=spec.pelvis_w * 1.08,
        pelvis_d=spec.pelvis_d * 1.04,
        spine_w=spec.spine_w * 0.84,
        spine_d=spec.spine_d * 0.92,
        chest_w=spec.chest_w * 0.86,
        chest_d=spec.chest_d * 0.92,
        neck_w=spec.neck_w * 0.86,
        neck_d=spec.neck_d * 0.86,
        head_w=spec.head_w * 0.96,
        head_d=spec.head_d * 0.96,
        upper_arm_len=spec.upper_arm_len * h_s,
        forearm_len=spec.forearm_len * h_s,
        hand_len=spec.hand_len * 0.92,
        upper_arm_t=spec.upper_arm_t * 0.88,
        forearm_t=spec.forearm_t * 0.86,
        hand_t=spec.hand_t * 0.88,
        hand_d=spec.hand_d * 0.90,
        thigh_t=spec.thigh_t * 1.02,
        shin_t=spec.shin_t * 0.92,
        foot_w=spec.foot_w * 0.90,
        foot_len=spec.foot_len * 0.90,
        spine_z=spec.spine_z,
        chest_z=spec.chest_z,
        neck_z=spec.neck_z,
        head_z=spec.head_z,
        belly_bulge_z=spec.belly_bulge_z,
        belly_extra_w=spec.belly_extra_w,
        bust_z=bust_z,
        hump_dorsal_z=spec.hump_dorsal_z,
        hump_h_scale=spec.hump_h_scale,
        body_rgba=spec.body_rgba,
    )


_BY_ID = {a.id: a for a in ARCHETYPES}
ARCHETYPES.extend([
    make_female(_BY_ID["adult"], "female", "Female (Adult)", bust_z=0.025),
    make_female(_BY_ID["young"], "female_young", "Female Young", bust_z=0.022),
    make_female(_BY_ID["old"], "female_old", "Female Old", bust_z=0.025),
    make_female(_BY_ID["anime_young"], "female_anime", "Female Anime", bust_z=0.035),
    make_female(_BY_ID["herculean"], "female_herculean", "Female Heroic", bust_z=0.045),
])


def morph_box(center, size, jname, mode, tag=None):
    """Return morphed (center, size) for a single box under `mode`."""
    cx, cy, cz = center
    sx, sy, sz = size
    if mode == "body_slim":
        if jname in ("pelvis", "spine", "chest"):
            return ([cx, cy, cz], [sx * 0.78, sy, sz * 0.78])
        if jname in ("upper_arm.L", "upper_arm.R", "forearm.L", "forearm.R"):
            return ([cx, cy, cz], [sx, sy * 0.76, sz * 0.76])
        if jname in ("thigh.L", "thigh.R", "shin.L", "shin.R", "neck"):
            return ([cx, cy, cz], [sx * 0.76, sy, sz * 0.76])
    elif mode == "body_heavy":
        if jname in ("pelvis", "spine"):
            return ([cx, cy, cz + 0.045], [sx * 1.34, sy, sz * 1.52])
        if jname == "chest":
            return ([cx, cy, cz], [sx * 1.30, sy, sz * 1.38])
        if jname in ("upper_arm.L", "upper_arm.R", "forearm.L", "forearm.R"):
            return ([cx, cy, cz], [sx, sy * 1.36, sz * 1.36])
        if jname in ("thigh.L", "thigh.R", "shin.L", "shin.R", "neck"):
            return ([cx, cy, cz], [sx * 1.36, sy, sz * 1.36])
    elif mode == "muscularity":
        if jname == "chest":
            return ([cx, cy, cz], [sx * 1.34, sy, sz * 1.28])
        if jname in ("pelvis", "spine"):
            return ([cx, cy, cz], [sx * 1.04, sy, sz * 1.12])
        if jname in ("upper_arm.L", "upper_arm.R"):
            return ([cx, cy, cz], [sx, sy * 1.42, sz * 1.42])
        if jname in ("forearm.L", "forearm.R"):
            return ([cx, cy, cz], [sx, sy * 1.28, sz * 1.28])
        if jname in ("thigh.L", "thigh.R"):
            return ([cx, cy, cz], [sx * 1.28, sy, sz * 1.28])
        if jname in ("shin.L", "shin.R"):
            return ([cx, cy, cz], [sx * 1.18, sy, sz * 1.18])
        if jname == "neck":
            return ([cx, cy, cz], [sx * 1.28, sy, sz * 1.28])
    elif mode == "waist_narrow":
        if jname == "spine":
            return ([cx, cy, cz], [sx * 0.76, sy, sz * 0.80])
    elif mode == "hair_length":
        if tag == "hair_back":
            dh = 0.28
            return ([cx, cy - dh * 0.5, cz], [sx, sy + dh, sz])
        if tag == "hair_side":
            dh = 0.22
            return ([cx, cy - dh * 0.5, cz], [sx, sy + dh, sz])
        if tag == "hair_fringe":
            dh = 0.10
            return ([cx, cy - dh * 0.5, cz], [sx, sy + dh, sz])
        if tag == "hair_tail":
            dh = 0.26
            return ([cx, cy - dh * 0.5, cz], [sx, sy + dh, sz])
        if tag == "hair_puff":
            return ([cx, cy + 0.015, cz], [sx * 1.24, sy * 1.24, sz * 1.24])
        if tag == "hair_curl":
            dh = 0.18
            return ([cx, cy - dh * 0.5, cz], [sx * 1.12, sy + dh, sz * 1.12])
    elif mode == "bust":
        if tag == "bust":
            return ([cx, cy - 0.008, cz + 0.030], [sx * 1.04, sy * 1.18, sz + 0.060])
    elif mode == "face_round":
        if tag == "head_mid":
            return ([cx, cy, cz], [sx * 1.20, sy, sz * 1.10])
        if tag == "head_jaw":
            return ([cx, cy + 0.004, cz], [sx * 1.06, sy * 0.90, sz])
    elif mode == "face_pointy_chin":
        if tag == "head_jaw":
            return ([cx, cy - 0.009, cz + 0.012], [sx * 0.52, sy * 1.22, sz * 1.06])
        if tag == "head_mid":
            return ([cx, cy, cz], [sx * 0.94, sy, sz])
    elif mode == "face_double_chin":
        if tag == "head_subchin":
            return ([cx, cy - 0.022, cz + 0.022], [sx * 1.38, sy * 1.95, sz * 1.45])
        if tag == "head_jaw":
            return ([cx, cy, cz], [sx * 1.10, sy, sz * 1.08])
    elif mode == "face_wide":
        if tag == "head_upper":
            return ([cx, cy, cz], [sx * 1.22, sy, sz])
        if tag == "head_mid":
            return ([cx, cy, cz], [sx * 1.26, sy, sz])
        if tag == "head_jaw":
            return ([cx, cy, cz], [sx * 1.22, sy, sz])
    elif mode == "face_square":
        if tag == "head_jaw":
            return ([cx, cy, cz], [sx * 1.22, sy * 1.06, sz * 1.08])
        if tag == "head_mid":
            return ([cx, cy, cz], [sx * 1.06, sy, sz])
    # Eye expression morphs
    elif mode == "eye_closed":
        if tag == "lid_upper":
            return ([cx, cy - sy * 1.4, cz + 0.001], [sx, sy * 3.8, sz])
        if tag == "lash_upper":
            return ([cx, cy - 0.014, cz + 0.001], [sx * 1.04, sy, sz])
        if tag == "iris":
            return ([cx, cy, cz - 0.003], [sx, sy, sz])
    elif mode == "eye_sleepy":
        if tag == "lid_upper":
            return ([cx, cy - sy * 0.75, cz + 0.001], [sx, sy * 2.5, sz])
        if tag == "lash_upper":
            return ([cx, cy - 0.008, cz + 0.001], [sx, sy, sz])
    elif mode == "eye_wide":
        if tag in ("sclera", "iris"):
            return ([cx, cy, cz], [sx, sy * 1.28, sz])
        if tag == "lash_upper":
            return ([cx, cy + 0.006, cz], [sx, sy, sz])
    elif mode == "eye_happy":
        if tag == "lid_lower":
            return ([cx, cy + 0.008, cz + 0.001], [sx, sy * 2.4, sz])
        if tag == "lash_upper":
            return ([cx, cy - 0.003, cz], [sx * 1.04, sy, sz])
    elif mode == "eye_crying":
        if tag == "lid_lower":
            return ([cx, cy + 0.005, cz + 0.001], [sx, sy * 1.8, sz])
        if tag == "lid_upper":
            return ([cx, cy - 0.002, cz + 0.001], [sx, sy * 1.4, sz])
    # Mouth expression morphs
    elif mode == "mouth_smile":
        if tag in ("lip_l", "lip_r"):
            dx = 0.004 if tag == "lip_l" else -0.004
            return ([cx + dx, cy + 0.008, cz], [sx, sy, sz])
    elif mode == "mouth_sad":
        if tag in ("lip_l", "lip_r"):
            return ([cx, cy - 0.008, cz], [sx, sy, sz])
        if tag == "lip_up":
            return ([cx, cy + 0.002, cz], [sx, sy, sz])
    elif mode == "mouth_open":
        if tag == "lip_lo":
            return ([cx, cy - 0.012, cz], [sx, sy, sz])
        if tag == "cavity":
            return ([cx, cy - 0.006, cz + 0.0015], [sx, sy + 0.014, sz])
    elif mode == "mouth_shout":
        if tag == "lip_up":
            return ([cx, cy + 0.006, cz], [sx, sy, sz])
        if tag == "lip_lo":
            return ([cx, cy - 0.020, cz], [sx, sy, sz])
        if tag == "cavity":
            return ([cx, cy - 0.007, cz + 0.002], [sx * 1.08, sy + 0.026, sz])
    elif mode == "mouth_smirk":
        if tag == "lip_r":
            return ([cx - 0.003, cy + 0.009, cz], [sx, sy, sz])
    # Eyebrow expression morphs
    elif mode == "brow_happy":
        if tag in ("brow_in", "brow_out"):
            return ([cx, cy + 0.005, cz], [sx, sy, sz])
    elif mode == "brow_sad":
        if tag == "brow_in":
            return ([cx, cy + 0.007, cz], [sx, sy, sz])
        if tag == "brow_out":
            return ([cx, cy - 0.006, cz], [sx, sy, sz])
    elif mode == "brow_angry":
        if tag == "brow_in":
            return ([cx, cy - 0.008, cz], [sx, sy, sz])
        if tag == "brow_out":
            return ([cx, cy + 0.005, cz], [sx, sy, sz])
    elif mode == "brow_surprised":
        if tag in ("brow_in", "brow_out"):
            return ([cx, cy + 0.011, cz], [sx, sy, sz])
    elif mode == "brow_sleepy":
        if tag in ("brow_in", "brow_out"):
            return ([cx, cy - 0.004, cz], [sx, sy, sz])
    return (center, size)


def morph_deltas_for(boxes, base_verts: np.ndarray, morph_targets: list, tags=None):
    """Compute POSITION delta arrays for each target in `morph_targets`."""
    out = []
    for mode in morph_targets:
        m_boxes = [
            (*morph_box(c, s, j, mode, tags[i] if tags else None), j)
            for i, (c, s, j) in enumerate(boxes)
        ]
        mv, _, _, _, _, _ = merge_boxes(m_boxes)
        out.append((mv - base_verts).astype(np.float32))
    return out


def compute_rig(spec: ArchetypeSpec):
    """Compute bottom-up 17-joint world positions, body boxes, garments, and sockets."""
    # Bottom-up vertical chain from y = 0.0
    foot_y = spec.foot_h
    knee_y = foot_y + spec.shin_len
    hip_y = knee_y + spec.thigh_len
    pelvis_y = hip_y + 0.02 if spec.id == "adult" else hip_y + spec.pelvis_h * 0.14
    spine_y = pelvis_y + spec.pelvis_h * 0.5 + spec.spine_h * 0.4
    chest_y = spine_y + spec.spine_h * 0.5 + spec.chest_h * 0.4
    shoulder_y = chest_y + spec.chest_h * 0.68
    neck_y = chest_y + spec.chest_h * 0.86
    head_y = neck_y + spec.neck_h

    # Enforce clearances so limbs never clip torso/other thigh
    hip_x = max(spec.hip_x_min, spec.thigh_t * 0.58)
    shoulder_x = max(spec.shoulder_x_min, spec.chest_w * 0.5 + spec.upper_arm_t * 0.42)
    elbow_x = shoulder_x + spec.upper_arm_len
    wrist_x = elbow_x + spec.forearm_len

    world_pos = {
        "pelvis": np.array([0.0, pelvis_y, 0.0], dtype=np.float32),
        "spine": np.array([0.0, spine_y, spec.spine_z], dtype=np.float32),
        "chest": np.array([0.0, chest_y, spec.chest_z], dtype=np.float32),
        "neck": np.array([0.0, neck_y, spec.neck_z], dtype=np.float32),
        "head": np.array([0.0, head_y, spec.head_z], dtype=np.float32),
        "upper_arm.L": np.array([shoulder_x, shoulder_y, spec.chest_z], dtype=np.float32),
        "forearm.L": np.array([elbow_x, shoulder_y, spec.chest_z], dtype=np.float32),
        "hand.L": np.array([wrist_x, shoulder_y, spec.chest_z], dtype=np.float32),
        "upper_arm.R": np.array([-shoulder_x, shoulder_y, spec.chest_z], dtype=np.float32),
        "forearm.R": np.array([-elbow_x, shoulder_y, spec.chest_z], dtype=np.float32),
        "hand.R": np.array([-wrist_x, shoulder_y, spec.chest_z], dtype=np.float32),
        "thigh.L": np.array([hip_x, hip_y, 0.0], dtype=np.float32),
        "shin.L": np.array([hip_x, knee_y, 0.0], dtype=np.float32),
        "foot.L": np.array([hip_x, foot_y, 0.0], dtype=np.float32),
        "thigh.R": np.array([-hip_x, hip_y, 0.0], dtype=np.float32),
        "shin.R": np.array([-hip_x, knee_y, 0.0], dtype=np.float32),
        "foot.R": np.array([-hip_x, foot_y, 0.0], dtype=np.float32),
    }

    # Body boxes: (center, size, joint_name)
    pelvis_center_y = pelvis_y + spec.pelvis_h * 0.36
    spine_center_y = spine_y + spec.spine_h * 0.40
    chest_center_y = chest_y + spec.chest_h * 0.45
    neck_center_y = neck_y + spec.neck_h * 0.50
    head_center_y = head_y + spec.head_h * 0.45
    upper_arm_cx = shoulder_x + spec.upper_arm_len * 0.50
    forearm_cx = elbow_x + spec.forearm_len * 0.50
    hand_cx = wrist_x + spec.hand_len * 0.50
    thigh_cy = (hip_y + knee_y) * 0.50
    shin_cy = (knee_y + foot_y) * 0.50
    foot_cz = spec.foot_len * 0.20

    # Multi-zone head (total height = spec.head_h) for face-shape morph targets
    head_bot_y = head_center_y - spec.head_h * 0.50
    jaw_h = spec.head_h * 0.24
    mid_h = spec.head_h * 0.34
    up_h = spec.head_h * 0.42
    jaw_cy = head_bot_y + jaw_h * 0.50
    mid_cy = head_bot_y + jaw_h + mid_h * 0.50
    up_cy = head_bot_y + jaw_h + mid_h + up_h * 0.50
    head_cz = spec.head_z + 0.01

    body_boxes = [
        ([0.0, pelvis_center_y, 0.0], [spec.pelvis_w, spec.pelvis_h, spec.pelvis_d], "pelvis"),
        ([0.0, spine_center_y, spec.spine_z], [spec.spine_w, spec.spine_h, spec.spine_d], "spine"),
        ([0.0, chest_center_y, spec.chest_z], [spec.chest_w, spec.chest_h, spec.chest_d], "chest"),
        ([0.0, neck_center_y, spec.neck_z], [spec.neck_w, spec.neck_h, spec.neck_d], "neck"),
        ([0.0, up_cy, head_cz], [spec.head_w, up_h, spec.head_d], "head"),
        ([0.0, mid_cy, head_cz], [spec.head_w, mid_h, spec.head_d], "head"),
        ([0.0, jaw_cy, head_cz], [spec.head_w * 0.86, jaw_h, spec.head_d * 0.92], "head"),
        ([0.0, jaw_cy - jaw_h * 0.16, head_cz + spec.head_d * 0.14], [spec.head_w * 0.55, spec.head_h * 0.12, spec.head_d * 0.40], "head"),
        ([upper_arm_cx, shoulder_y, spec.chest_z], [spec.upper_arm_len * 0.93, spec.upper_arm_t, spec.upper_arm_t], "upper_arm.L"),
        ([forearm_cx, shoulder_y, spec.chest_z], [spec.forearm_len * 0.92, spec.forearm_t, spec.forearm_t], "forearm.L"),
        ([hand_cx, shoulder_y, spec.chest_z], [spec.hand_len, spec.hand_t, spec.hand_d], "hand.L"),
        ([-upper_arm_cx, shoulder_y, spec.chest_z], [spec.upper_arm_len * 0.93, spec.upper_arm_t, spec.upper_arm_t], "upper_arm.R"),
        ([-forearm_cx, shoulder_y, spec.chest_z], [spec.forearm_len * 0.92, spec.forearm_t, spec.forearm_t], "forearm.R"),
        ([-hand_cx, shoulder_y, spec.chest_z], [spec.hand_len, spec.hand_t, spec.hand_d], "hand.R"),
        ([hip_x, thigh_cy, 0.0], [spec.thigh_t, spec.thigh_len * 0.95, spec.thigh_t], "thigh.L"),
        ([hip_x, shin_cy, 0.0], [spec.shin_t, spec.shin_len * 0.95, spec.shin_t], "shin.L"),
        ([hip_x, spec.foot_h * 0.5, foot_cz], [spec.foot_w, spec.foot_h, spec.foot_len], "foot.L"),
        ([-hip_x, thigh_cy, 0.0], [spec.thigh_t, spec.thigh_len * 0.95, spec.thigh_t], "thigh.R"),
        ([-hip_x, shin_cy, 0.0], [spec.shin_t, spec.shin_len * 0.95, spec.shin_t], "shin.R"),
        ([-hip_x, spec.foot_h * 0.5, foot_cz], [spec.foot_w, spec.foot_h, spec.foot_len], "foot.R"),
    ]

    # Extra anatomical volumes
    if spec.belly_bulge_z > 0.0:
        bw = spec.spine_w + spec.belly_extra_w
        bh = spec.spine_h * 0.95 + spec.pelvis_h * 0.55
        by = (pelvis_center_y + spine_center_y) * 0.5
        bd = spec.spine_d * 0.45 + spec.belly_bulge_z
        bz = spec.spine_z + spec.spine_d * 0.40 + spec.belly_bulge_z * 0.45
        body_boxes.append(([0.0, by, bz], [bw, bh, bd], "spine"))

    bust_tag_idx = None
    if spec.bust_z > 0.0:
        bw = spec.chest_w * 0.86
        bh = spec.chest_h * 0.48
        by = chest_center_y + spec.chest_h * 0.04
        bd = spec.bust_z
        bz = spec.chest_z + spec.chest_d * 0.50 + bd * 0.42
        bust_tag_idx = len(body_boxes)
        body_boxes.append(([0.0, by, bz], [bw, bh, bd], "chest"))

    if spec.hump_dorsal_z > 0.0:
        hw = spec.chest_w * 0.78
        hh = spec.chest_h * spec.hump_h_scale
        hy = chest_center_y + spec.chest_h * 0.10
        hd = spec.hump_dorsal_z
        hz = spec.chest_z - spec.chest_d * 0.50 - hd * 0.42
        body_boxes.append(([0.0, hy, hz], [hw, hh, hd], "chest"))

    # Hair volume bound to `head` (short crop at rest; `hair_length` extends back & sides downward)
    hair_w = spec.head_w + 0.022
    hair_d = spec.head_d + 0.022
    hair_top_y = head_center_y + spec.head_h * 0.50
    hair_boxes = [
        ([0.0, hair_top_y + 0.014, spec.head_z + 0.01], [hair_w, 0.036, hair_d], "head"),
        ([0.0, head_center_y + spec.head_h * 0.06, spec.head_z + 0.01 - hair_d * 0.50 - 0.012], [hair_w, spec.head_h * 0.92, 0.032], "head"),
        ([hair_w * 0.50 + 0.004, head_center_y + spec.head_h * 0.08, spec.head_z - 0.005], [0.024, spec.head_h * 0.80, hair_d * 0.58], "head"),
        ([-(hair_w * 0.50 + 0.004), head_center_y + spec.head_h * 0.08, spec.head_z - 0.005], [0.024, spec.head_h * 0.80, hair_d * 0.58], "head"),
    ]
    hair_tags = ["hair_top", "hair_back", "hair_side", "hair_side"]
    body_tags = []
    for i in range(len(body_boxes)):
        if i == 4:
            body_tags.append("head_upper")
        elif i == 5:
            body_tags.append("head_mid")
        elif i == 6:
            body_tags.append("head_jaw")
        elif i == 7:
            body_tags.append("head_subchin")
        elif i == bust_tag_idx:
            body_tags.append("bust")
        else:
            body_tags.append(None)

    # Refitted garment boxes derived directly from body boxes + clearance margin
    m_xy = 0.03
    m_z = 0.03
    tunic_boxes = []
    tunic_tags = []
    for i, ((cx, cy, cz), (sx, sy, sz), jn) in enumerate(body_boxes):
        if jn in ("pelvis", "spine", "chest"):
            tunic_boxes.append(([cx, cy, cz], [sx + m_xy, sy + 0.02, sz + m_z], jn))
            tunic_tags.append(body_tags[i])

    jacket_boxes = list(tunic_boxes) + [
        ([upper_arm_cx, shoulder_y, spec.chest_z], [spec.upper_arm_len * 0.96, spec.upper_arm_t + 0.03, spec.upper_arm_t + 0.03], "upper_arm.L"),
        ([forearm_cx - spec.forearm_len * 0.08, shoulder_y, spec.chest_z], [spec.forearm_len * 0.84, spec.forearm_t + 0.03, spec.forearm_t + 0.03], "forearm.L"),
        ([-upper_arm_cx, shoulder_y, spec.chest_z], [spec.upper_arm_len * 0.96, spec.upper_arm_t + 0.03, spec.upper_arm_t + 0.03], "upper_arm.R"),
        ([-forearm_cx + spec.forearm_len * 0.08, shoulder_y, spec.chest_z], [spec.forearm_len * 0.84, spec.forearm_t + 0.03, spec.forearm_t + 0.03], "forearm.R"),
    ]
    jacket_tags = list(tunic_tags) + [None, None, None, None]

    shorts_h = spec.thigh_len * 0.52
    shorts_y = hip_y - shorts_h * 0.54
    shorts_boxes = [
        ([0.0, pelvis_center_y - spec.pelvis_h * 0.12, 0.0], [spec.pelvis_w + 0.02, spec.pelvis_h * 0.86, spec.pelvis_d + 0.02], "pelvis"),
        ([hip_x, shorts_y, 0.0], [spec.thigh_t + 0.025, shorts_h, spec.thigh_t + 0.025], "thigh.L"),
        ([-hip_x, shorts_y, 0.0], [spec.thigh_t + 0.025, shorts_h, spec.thigh_t + 0.025], "thigh.R"),
    ]
    trousers_boxes = [
        ([0.0, pelvis_center_y - spec.pelvis_h * 0.12, 0.0], [spec.pelvis_w + 0.02, spec.pelvis_h * 0.86, spec.pelvis_d + 0.02], "pelvis"),
        ([hip_x, thigh_cy, 0.0], [spec.thigh_t + 0.025, spec.thigh_len * 0.98, spec.thigh_t + 0.025], "thigh.L"),
        ([hip_x, shin_cy + 0.01, 0.0], [spec.shin_t + 0.025, spec.shin_len * 0.93, spec.shin_t + 0.025], "shin.L"),
        ([-hip_x, thigh_cy, 0.0], [spec.thigh_t + 0.025, spec.thigh_len * 0.98, spec.thigh_t + 0.025], "thigh.R"),
        ([-hip_x, shin_cy + 0.01, 0.0], [spec.shin_t + 0.025, spec.shin_len * 0.93, spec.shin_t + 0.025], "shin.R"),
    ]

    # Calibrated sockets & prop scale
    prop_scale = float(np.clip(spec.hand_len / 0.10, 0.55, 1.45))
    sockets = {
        "hand_r": {
            "joint": "hand.R",
            "offset_m": [round(-spec.hand_len * 0.45, 4), 0.0, round(spec.hand_d * 0.45, 4)],
            "rot_deg": [0.0, 0.0, 0.0],
            "offset_mode": "boneLength",
        },
        "hand_l": {
            "joint": "hand.L",
            "offset_m": [round(spec.hand_len * 0.45, 4), 0.0, round(spec.hand_d * 0.45, 4)],
            "rot_deg": [0.0, 0.0, 0.0],
            "offset_mode": "boneLength",
        },
        "head_top": {
            "joint": "head",
            "offset_m": [0.0, round(spec.head_h, 4), 0.0],
            "rot_deg": [0.0, 0.0, 0.0],
            "offset_mode": "headSize",
        },
    }

    min_y = min(c[1] - s[1] * 0.5 for c, s, _ in body_boxes)
    max_y = max(c[1] + s[1] * 0.5 for c, s, _ in body_boxes)
    assert abs(min_y) < 1e-5, f"{spec.id}: min_y={min_y} != 0.0"

    return {
        "world_pos": world_pos,
        "body_boxes": body_boxes,
        "body_tags": body_tags,
        "tunic_boxes": tunic_boxes,
        "tunic_tags": tunic_tags,
        "jacket_boxes": jacket_boxes,
        "jacket_tags": jacket_tags,
        "shorts_boxes": shorts_boxes,
        "trousers_boxes": trousers_boxes,
        "sockets": sockets,
        "hip_height_m": round(float(pelvis_y), 4),
        "head_size_m": round(float(spec.head_h), 4),
        "head_scale": [round(spec.head_w / 0.17, 4), round(spec.head_h / 0.21, 4), round(spec.head_d / 0.19, 4)],
        "height_m": round(float(max_y - min_y), 4),
        "min_y": round(float(min_y), 6),
        "prop_scale": round(prop_scale, 3),
        "shoulder_clearance": round(float(shoulder_x - (spec.chest_w * 0.5 + spec.upper_arm_t * 0.4)), 4),
        "hip_clearance": round(float(hip_x - spec.thigh_t * 0.55), 4),
    }


def make_box(center, size, joint_name, uv_rect=(0.0, 0.0, 1.0, 1.0)):
    cx, cy, cz = center
    hx, hy, hz = size[0] * 0.5, size[1] * 0.5, size[2] * 0.5
    u0, v0, u1, v1 = uv_rect
    quad_uvs = [(u0, v1), (u1, v1), (u1, v0), (u0, v0)]
    faces = [
        ([0, 0, 1], [(-hx, -hy, hz), (hx, -hy, hz), (hx, hy, hz), (-hx, hy, hz)]),
        ([0, 0, -1], [(hx, -hy, -hz), (-hx, -hy, -hz), (-hx, hy, -hz), (hx, hy, -hz)]),
        ([1, 0, 0], [(hx, -hy, hz), (hx, -hy, -hz), (hx, hy, -hz), (hx, hy, hz)]),
        ([-1, 0, 0], [(-hx, -hy, -hz), (-hx, -hy, hz), (-hx, hy, hz), (-hx, hy, -hz)]),
        ([0, 1, 0], [(-hx, hy, hz), (hx, hy, hz), (hx, hy, -hz), (-hx, hy, -hz)]),
        ([0, -1, 0], [(-hx, -hy, -hz), (hx, -hy, -hz), (hx, -hy, hz), (-hx, -hy, hz)]),
    ]
    verts, norms, uvs, indices = [], [], [], []
    j_idx = JOINT_INDEX[joint_name] if joint_name else 0
    for n, quad in faces:
        base = len(verts)
        for (vx, vy, vz), uv in zip(quad, quad_uvs):
            verts.append([cx + vx, cy + vy, cz + vz])
            norms.append(n)
            uvs.append(uv)
        indices.extend([base, base + 1, base + 2, base, base + 2, base + 3])
    joints = [[j_idx, 0, 0, 0]] * len(verts)
    weights = [[1.0, 0.0, 0.0, 0.0]] * len(verts)
    return verts, norms, uvs, joints, weights, indices


def merge_boxes(boxes, uv_rect=(0.0, 0.0, 1.0, 1.0)):
    verts, norms, uvs, joints, weights, indices = [], [], [], [], [], []
    for center, size, jname in boxes:
        v, n, uv, j, w, idx = make_box(center, size, jname, uv_rect=uv_rect)
        offset = len(verts)
        verts.extend(v)
        norms.extend(n)
        uvs.extend(uv)
        joints.extend(j)
        weights.extend(w)
        indices.extend([i + offset for i in idx])
    return (
        np.array(verts, dtype=np.float32),
        np.array(norms, dtype=np.float32),
        np.array(uvs, dtype=np.float32),
        np.array(joints, dtype=np.uint16),
        np.array(weights, dtype=np.float32),
        np.array(indices, dtype=np.uint16),
    )


def _axis_frame(axis: str):
    """Return right-handed (T, U, V) with U x V = T."""
    if axis == "+Y":
        return (
            np.array([0.0, 1.0, 0.0], dtype=np.float32),
            np.array([0.0, 0.0, 1.0], dtype=np.float32),
            np.array([1.0, 0.0, 0.0], dtype=np.float32),
        )
    if axis == "+X":
        return (
            np.array([1.0, 0.0, 0.0], dtype=np.float32),
            np.array([0.0, 0.0, 1.0], dtype=np.float32),
            np.array([0.0, -1.0, 0.0], dtype=np.float32),
        )
    if axis == "-X":
        return (
            np.array([-1.0, 0.0, 0.0], dtype=np.float32),
            np.array([0.0, 0.0, 1.0], dtype=np.float32),
            np.array([0.0, 1.0, 0.0], dtype=np.float32),
        )
    if axis == "+Z":
        return (
            np.array([0.0, 0.0, 1.0], dtype=np.float32),
            np.array([0.0, 1.0, 0.0], dtype=np.float32),
            np.array([-1.0, 0.0, 0.0], dtype=np.float32),
        )
    raise ValueError(f"Unsupported loft axis: {axis}")


def _encode_joint_weights(jw):
    items = [(JOINT_INDEX[jn], float(w)) for jn, w in jw if w > 1e-6][:4]
    if not items:
        return [0, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]
    total = sum(w for _, w in items)
    j = [idx for idx, _ in items] + [0] * (4 - len(items))
    wt = [w / total for _, w in items] + [0.0] * (4 - len(items))
    return j, wt


def make_loft(rings, axis="+Y", segs=16, uv_rect=(0.0, 0.0, 1.0, 1.0), cap_bottom=True, cap_top=True):
    """Build a smooth-shaded, seam-welded loft mesh with outward CCW winding.
    Each ring is `(center, ru, rv, v_local, joint_weights, shape_fn)` where `shape_fn`
    is optional `fn(theta, du, dv) -> (du, dv)` modifying local `(V, U)` offsets.
    """
    T, U, V = _axis_frame(axis)
    u0, v0, u1, v1 = uv_rect
    n_rings = len(rings)
    verts, uvs, joints, weights, indices = [], [], [], [], []

    for r_idx, ring in enumerate(rings):
        center, ru, rv, v_loc, jw = ring[:5]
        shape_fn = ring[5] if len(ring) > 5 else None
        c = np.asarray(center, dtype=np.float32)
        j_enc, w_enc = _encode_joint_weights(jw)
        vv = v0 + (1.0 - float(v_loc)) * (v1 - v0)
        for s in range(segs + 1):
            theta = -math.pi + (2.0 * math.pi * s) / segs
            du = math.sin(theta) * float(rv)
            dv = math.cos(theta) * float(ru)
            if shape_fn is not None:
                du, dv = shape_fn(theta, du, dv)
            p = c + du * V + dv * U
            verts.append(p)
            uu = u0 + (s / segs) * (u1 - u0)
            uvs.append([uu, vv])
            joints.append(j_enc)
            weights.append(w_enc)

    stride = segs + 1
    for r in range(n_rings - 1):
        for s in range(segs):
            a = r * stride + s
            b = a + 1
            c_idx = (r + 1) * stride + s
            d = c_idx + 1
            indices.extend([a, b, d, a, d, c_idx])

    bot_pole = None
    top_pole = None
    if cap_bottom:
        c0, _, _, v_loc0, jw0 = rings[0][:5]
        j_enc, w_enc = _encode_joint_weights(jw0)
        bot_pole = len(verts)
        verts.append(np.asarray(c0, dtype=np.float32))
        uvs.append([0.5 * (u0 + u1), v0 + (1.0 - float(v_loc0)) * (v1 - v0)])
        joints.append(j_enc)
        weights.append(w_enc)
        for s in range(segs):
            indices.extend([bot_pole, s + 1, s])
    if cap_top:
        cN, _, _, v_locN, jwN = rings[-1][:5]
        j_enc, w_enc = _encode_joint_weights(jwN)
        top_pole = len(verts)
        base = (n_rings - 1) * stride
        verts.append(np.asarray(cN, dtype=np.float32))
        uvs.append([0.5 * (u0 + u1), v0 + (1.0 - float(v_locN)) * (v1 - v0)])
        joints.append(j_enc)
        weights.append(w_enc)
        for s in range(segs):
            indices.extend([top_pole, base + s, base + s + 1])

    v_arr = np.array(verts, dtype=np.float32)
    idx_arr = np.array(indices, dtype=np.uint16)
    norms = np.zeros_like(v_arr)
    tris = idx_arr.reshape(-1, 3)
    p0 = v_arr[tris[:, 0]]
    p1 = v_arr[tris[:, 1]]
    p2 = v_arr[tris[:, 2]]
    fn = np.cross(p1 - p0, p2 - p0)
    np.add.at(norms, tris[:, 0], fn)
    np.add.at(norms, tris[:, 1], fn)
    np.add.at(norms, tris[:, 2], fn)

    # Weld seam normals along back seam (s=0 and s=segs)
    for r in range(n_rings):
        i0 = r * stride
        i1 = r * stride + segs
        n_avg = norms[i0] + norms[i1]
        ln = np.linalg.norm(n_avg)
        if ln > 1e-8:
            n_avg /= ln
        else:
            n_avg = np.array([0.0, 0.0, -1.0], dtype=np.float32)
        norms[i0] = n_avg
        norms[i1] = n_avg

    lengths = np.linalg.norm(norms, axis=1, keepdims=True)
    safe = lengths[:, 0] > 1e-8
    norms[safe] /= lengths[safe]
    norms[~safe] = np.array([0.0, 1.0, 0.0], dtype=np.float32)
    if bot_pole is not None:
        norms[bot_pole] = -T
    if top_pole is not None:
        norms[top_pole] = T

    return (
        v_arr,
        norms.astype(np.float32),
        np.array(uvs, dtype=np.float32),
        np.array(joints, dtype=np.uint16),
        np.array(weights, dtype=np.float32),
        idx_arr,
    )


def merge_lofts(lofts, uv_rect=(0.0, 0.0, 1.0, 1.0)):
    vs, ns, uvs, js, ws, idxs = [], [], [], [], [], []
    offset = 0
    for loft in lofts:
        rings, axis, segs, cap_b, cap_t = loft
        v, n, uv, j, w, idx = make_loft(rings, axis=axis, segs=segs, uv_rect=uv_rect, cap_bottom=cap_b, cap_top=cap_t)
        vs.append(v)
        ns.append(n)
        uvs.append(uv)
        js.append(j)
        ws.append(w)
        idxs.append(idx + offset)
        offset += len(v)
    return (
        np.concatenate(vs, axis=0),
        np.concatenate(ns, axis=0),
        np.concatenate(uvs, axis=0),
        np.concatenate(js, axis=0),
        np.concatenate(ws, axis=0),
        np.concatenate(idxs, axis=0).astype(np.uint16),
    )


def _morph_scales(mode):
    """Return scale multipliers for smooth LOD0 loft morph targets."""
    s = {
        "torso_w": 1.0, "torso_d": 1.0, "torso_z": 0.0,
        "waist_w": 1.0, "waist_d": 1.0,
        "chest_w": 1.0, "chest_d": 1.0,
        "belly_z": 0.0,
        "uarm": 1.0, "farm": 1.0, "thigh": 1.0, "shin": 1.0, "neck": 1.0,
        "bust_add": 0.0,
        "head_w_up": 1.0, "head_w_mid": 1.0, "head_w_jaw": 1.0,
        "head_d_mid": 1.0, "chin_dz": 0.0, "chin_dy": 0.0, "subchin": 0.0,
    }
    if mode == "body_slim":
        s.update(torso_w=0.82, torso_d=0.82, waist_w=0.80, waist_d=0.80, chest_w=0.84, chest_d=0.84,
                 uarm=0.80, farm=0.80, thigh=0.80, shin=0.80, neck=0.82)
    elif mode == "body_heavy":
        s.update(torso_w=1.28, torso_d=1.34, waist_w=1.32, waist_d=1.42, chest_w=1.24, chest_d=1.28,
                 belly_z=0.045, uarm=1.28, farm=1.24, thigh=1.28, shin=1.22, neck=1.20)
    elif mode == "muscularity":
        s.update(chest_w=1.28, chest_d=1.22, waist_w=1.02, waist_d=1.06, torso_w=1.06, torso_d=1.10,
                 uarm=1.35, farm=1.22, thigh=1.24, shin=1.16, neck=1.24)
    elif mode == "waist_narrow":
        s.update(waist_w=0.78, waist_d=0.82)
    elif mode == "bust":
        s.update(bust_add=0.048)
    elif mode == "face_round":
        s.update(head_w_mid=1.16, head_d_mid=1.08, head_w_jaw=1.04)
    elif mode == "face_pointy_chin":
        s.update(head_w_jaw=0.62, head_w_mid=0.95, chin_dz=0.012, chin_dy=-0.010)
    elif mode == "face_double_chin":
        s.update(subchin=0.024, head_w_jaw=1.10)
    elif mode == "face_wide":
        s.update(head_w_up=1.18, head_w_mid=1.22, head_w_jaw=1.18)
    elif mode == "face_square":
        s.update(head_w_jaw=1.18, head_w_mid=1.05)
    return s


def build_lod0_regions(spec: ArchetypeSpec, rig: dict, morph_mode=None, pad_torso=0.0, pad_limb=0.0):
    """Build smooth sculpted LOD0 loft definitions for all 8 `body_*` regions."""
    wp = rig["world_pos"]
    m = _morph_scales(morph_mode)
    foot_y = spec.foot_h
    knee_y = wp["shin.L"][1]
    hip_y = wp["thigh.L"][1]
    pelvis_y = wp["pelvis"][1]
    spine_y = wp["spine"][1]
    chest_y = wp["chest"][1]
    shoulder_y = wp["upper_arm.L"][1]
    neck_y = wp["neck"][1]
    head_y = wp["head"][1]
    hip_x = wp["thigh.L"][0]
    shoulder_x = wp["upper_arm.L"][0]
    elbow_x = wp["forearm.L"][0]
    wrist_x = wp["hand.L"][0]

    # --- 1. body_head (neck + sculpted cranium, 16 rings, S=20 -> 338 verts) ---
    head_center_y = head_y + spec.head_h * 0.45
    head_bot_y = head_center_y - spec.head_h * 0.50
    head_top_y = head_center_y + spec.head_h * 0.50
    head_cz = spec.head_z + 0.01
    hr_w = spec.head_w * 0.50
    hr_d = spec.head_d * 0.50
    nr_w = spec.neck_w * 0.50 * m["neck"]
    nr_d = spec.neck_d * 0.50 * m["neck"]

    head_profile = [
        # (y, z, rx_factor, rz_factor, w_head)
        (neck_y - 0.015, spec.neck_z, nr_w * 1.18, nr_d * 1.12, 0.0, "neck"),
        (neck_y + spec.neck_h * 0.45, spec.neck_z, nr_w * 0.96, nr_d * 0.96, 0.15, "neck"),
        (neck_y + spec.neck_h * 0.92, (spec.neck_z + head_cz) * 0.5, nr_w * 1.00, nr_d * 1.00, 0.55, "neck"),
        (head_bot_y + m["chin_dy"], head_cz + m["chin_dz"] * 0.8 + m["subchin"] * 0.7, hr_w * 0.46 * m["head_w_jaw"], hr_d * 0.42 + m["subchin"] * 0.5, 1.0, "jaw"),
        (head_bot_y + spec.head_h * 0.08 + m["chin_dy"] * 0.5, head_cz + m["chin_dz"] * 0.5 + m["subchin"] * 0.6, hr_w * 0.72 * m["head_w_jaw"], hr_d * 0.78 + m["subchin"] * 0.5, 1.0, "jaw"),
        (head_bot_y + spec.head_h * 0.20, head_cz + 0.004, hr_w * 0.88 * m["head_w_jaw"], hr_d * 0.92, 1.0, "jaw"),
        (head_bot_y + spec.head_h * 0.34, head_cz + 0.006, hr_w * 0.96 * m["head_w_mid"], hr_d * 0.97 * m["head_d_mid"], 1.0, "mid"),
        (head_bot_y + spec.head_h * 0.48, head_cz + 0.006, hr_w * 1.00 * m["head_w_mid"], hr_d * 0.99 * m["head_d_mid"], 1.0, "mid"),
        (head_bot_y + spec.head_h * 0.60, head_cz + 0.003, hr_w * 1.01 * m["head_w_mid"], hr_d * 1.00 * m["head_d_mid"], 1.0, "mid"),
        (head_bot_y + spec.head_h * 0.72, head_cz, hr_w * 0.98 * m["head_w_up"], hr_d * 0.98, 1.0, "up"),
        (head_bot_y + spec.head_h * 0.82, head_cz - 0.004, hr_w * 0.90 * m["head_w_up"], hr_d * 0.91, 1.0, "up"),
        (head_bot_y + spec.head_h * 0.90, head_cz - 0.008, hr_w * 0.76 * m["head_w_up"], hr_d * 0.78, 1.0, "up"),
        (head_bot_y + spec.head_h * 0.96, head_cz - 0.010, hr_w * 0.52 * m["head_w_up"], hr_d * 0.54, 1.0, "up"),
        (head_top_y, head_cz - 0.010, hr_w * 0.22 * m["head_w_up"], hr_d * 0.24, 1.0, "up"),
        (head_top_y + 0.004, head_cz - 0.010, hr_w * 0.05, hr_d * 0.05, 1.0, "up"),
        (head_top_y + 0.005, head_cz - 0.010, 0.002, 0.002, 1.0, "up"),
    ]
    head_rings = []
    for i, (yy, zz, rx, rz, wh, _zone) in enumerate(head_profile):
        v_loc = i / (len(head_profile) - 1)
        jw = [("head", wh), ("neck", 1.0 - wh)]
        # For a +Y loft, U points along Z and V points along X.
        head_rings.append(([0.0, yy, zz], rz, rx, v_loc, jw))

    ears = []
    ear_y, ear_z = head_bot_y + spec.head_h * 0.55, head_cz - 0.01
    # A shallow half-disc per side. Its straight inner edge seats into the
    # cranium while the outer edge follows a semicircle in the front view.
    for sign in (1.0, -1.0):
        profile = [(-0.5, 0.08), (-0.42, 0.38), (-0.22, 0.72), (0.0, 0.92), (0.22, 1.0), (0.42, 0.88), (0.5, 0.62)]
        rings = []
        for i, (t, width) in enumerate(profile):
            y = ear_y + t * spec.head_h * 0.20
            x = sign * (hr_w * 0.82 + width * spec.head_w * 0.17)
            rings.append(([x, y, ear_z], spec.head_d * 0.045 * width, spec.head_w * 0.085 * width, i / (len(profile) - 1), [("head", 1.0)]))
        ears.append((rings, "+Y", 20, True, True))

    # --- 2. body_torso (pelvis -> waist -> chest -> shoulders, 16 rings, S=20 -> 338 verts) ---
    pelv_rx = spec.pelvis_w * 0.50 * m["torso_w"] + pad_torso
    pelv_rz = spec.pelvis_d * 0.50 * m["torso_d"] + pad_torso
    waist_rx = spec.spine_w * 0.50 * m["waist_w"] + pad_torso
    waist_rz = spec.spine_d * 0.50 * m["waist_d"] + pad_torso
    chest_rx = spec.chest_w * 0.50 * m["chest_w"] + pad_torso
    chest_rz = spec.chest_d * 0.50 * m["chest_d"] + pad_torso
    belly_z = spec.belly_bulge_z + m["belly_z"]
    bust_z = spec.bust_z + (m["bust_add"] if spec.bust_z > 0.0 else 0.0)
    hump_z = spec.hump_dorsal_z

    def torso_shape(front_bust=0.0, back_hump=0.0, front_belly=0.0):
        def fn(theta, du, dv):
            c = math.cos(theta)
            if c > 0.0:
                if front_belly > 0.0:
                    dv += front_belly * (c ** 1.6)
                if front_bust > 0.0:
                    # Bilateral smooth anterior chest lobes
                    lobe = math.sin(theta * 2.0) ** 2
                    dv += front_bust * (c ** 1.4) * (0.45 + 0.55 * lobe)
            elif back_hump > 0.0:
                dv += back_hump * ((-c) ** 1.6) * (-1.0)
            return du, dv
        return fn

    t_bot = hip_y - spec.pelvis_h * 0.14
    t_top = neck_y + 0.015
    torso_rows = [
        (t_bot, 0.0, pelv_rx * (0.78 if pad_torso > 0.0 else 0.55), pelv_rz * (0.78 if pad_torso > 0.0 else 0.55), [("pelvis", 1.0)], 0.0, 0.0, 0.0),
        (t_bot + spec.pelvis_h * 0.25, 0.0, pelv_rx * 0.94, pelv_rz * 0.96, [("pelvis", 1.0)], 0.0, 0.0, belly_z * 0.18),
        (pelvis_y + spec.pelvis_h * 0.28, m["torso_z"] * 0.3, pelv_rx * 1.02, pelv_rz * 1.02, [("pelvis", 0.9), ("spine", 0.1)], 0.0, 0.0, belly_z * 0.45),
        (pelvis_y + spec.pelvis_h * 0.62, spec.spine_z * 0.4 + m["torso_z"] * 0.5, (pelv_rx + waist_rx) * 0.52, (pelv_rz + waist_rz) * 0.52, [("pelvis", 0.55), ("spine", 0.45)], 0.0, 0.0, belly_z * 0.85),
        (spine_y + spec.spine_h * 0.15, spec.spine_z + m["torso_z"], waist_rx * 0.96, waist_rz * 0.98, [("spine", 1.0)], 0.0, 0.0, belly_z * 1.00),
        (spine_y + spec.spine_h * 0.55, spec.spine_z + m["torso_z"], waist_rx * 0.98, waist_rz * 0.98, [("spine", 0.85), ("chest", 0.15)], 0.0, 0.0, belly_z * 0.78),
        (spine_y + spec.spine_h * 0.88, (spec.spine_z + spec.chest_z) * 0.5, (waist_rx + chest_rx) * 0.50, (waist_rz + chest_rz) * 0.50, [("spine", 0.45), ("chest", 0.55)], bust_z * 0.25, hump_z * 0.25, belly_z * 0.35),
        (chest_y + spec.chest_h * 0.18, spec.chest_z, chest_rx * 0.94, chest_rz * 0.96, [("chest", 1.0)], bust_z * 0.75, hump_z * 0.75, 0.0),
        (chest_y + spec.chest_h * 0.45, spec.chest_z, chest_rx * 1.00, chest_rz * 1.02, [("chest", 1.0)], bust_z * 1.00, hump_z * 1.00, 0.0),
        (chest_y + spec.chest_h * 0.65, spec.chest_z, chest_rx * 1.04, chest_rz * 1.00, [("chest", 1.0)], bust_z * 0.80, hump_z * 0.92, 0.0),
        (shoulder_y, spec.chest_z, chest_rx * 0.98, chest_rz * 0.92, [("chest", 1.0)], bust_z * 0.30, hump_z * 0.65, 0.0),
        (chest_y + spec.chest_h * 0.82, spec.chest_z, chest_rx * 0.82, chest_rz * 0.80, [("chest", 0.85), ("neck", 0.15)], 0.0, hump_z * 0.35, 0.0),
        (neck_y - 0.01, (spec.chest_z + spec.neck_z) * 0.5, chest_rx * 0.56, chest_rz * 0.60, [("chest", 0.4), ("neck", 0.6)], 0.0, 0.0, 0.0),
        (neck_y + 0.005, spec.neck_z, nr_w * 1.12 + pad_torso * 0.5, nr_d * 1.12 + pad_torso * 0.5, [("neck", 1.0)], 0.0, 0.0, 0.0),
        (t_top, spec.neck_z, nr_w * 0.95 + pad_torso * 0.3, nr_d * 0.95 + pad_torso * 0.3, [("neck", 1.0)], 0.0, 0.0, 0.0),
        (t_top + 0.002, spec.neck_z, 0.002, 0.002, [("neck", 1.0)], 0.0, 0.0, 0.0),
    ]
    torso_rings = []
    for i, (yy, zz, rx, rz, jw, fb, bh, fbl) in enumerate(torso_rows):
        v_loc = i / (len(torso_rows) - 1)
        sfn = torso_shape(fb, bh, fbl) if (fb > 0.0 or bh > 0.0 or fbl > 0.0) else None
        # For a +Y loft, U points along Z and V points along X.
        torso_rings.append(([0.0, yy, zz], rz, rx, v_loc, jw, sfn))

    # --- 3/4/5. Arms & hands (symmetric L/R) ---
    uarm_r = spec.upper_arm_t * 0.50 * m["uarm"] + pad_limb
    farm_r = spec.forearm_t * 0.50 * m["farm"] + pad_limb
    hand_r = spec.hand_t * 0.50
    hand_d = spec.hand_d * 0.50

    def arm_loft(x0, x1, r0, r1, bulge, sign, jname, segs=14, n=9):
        axis = "+X" if sign > 0 else "-X"
        rings = []
        ov = r0 * 0.16
        for i in range(n):
            t = i / (n - 1)
            xx = sign * ((x0 - ov) + ((x1 + ov) - (x0 - ov)) * t)
            r = r0 + (r1 - r0) * t + bulge * math.sin(math.pi * t)
            if i == 0 or i == n - 1:
                r *= 0.45
            rings.append(([xx, shoulder_y, spec.chest_z], r, r * 0.96, t, [(jname, 1.0)]))
        return (rings, axis, segs, True, True)

    def hand_loft(sign, jname):
        axis = "+X" if sign > 0 else "-X"
        rings = []
        for i, (t, rt, rd) in enumerate([
            (0.00, 0.55, 0.55), (0.14, 0.88, 0.86), (0.35, 1.00, 1.02),
            (0.60, 0.96, 1.00), (0.82, 0.78, 0.86), (0.94, 0.52, 0.60), (1.00, 0.22, 0.26),
        ]):
            xx = sign * (wrist_x + spec.hand_len * t)
            rings.append(([xx, shoulder_y, spec.chest_z], hand_r * rt, hand_d * rd, t, [(jname, 1.0)]))
        return (rings, axis, 12, True, True)

    # --- 6/7. Legs (thigh & shin, symmetric L/R) ---
    thigh_r = spec.thigh_t * 0.50 * m["thigh"] + pad_limb
    shin_r = spec.shin_t * 0.50 * m["shin"] + pad_limb

    def leg_loft(x, y0, y1, r_top, r_bot, bulge_pos, bulge, jname, segs=16, n=11):
        rings = []
        ov = r_top * 0.14
        for i in range(n):
            t = i / (n - 1)
            yy = (y0 - ov) + ((y1 + ov) - (y0 - ov)) * t
            r = r_bot + (r_top - r_bot) * t
            r += bulge * math.exp(-((t - bulge_pos) / 0.28) ** 2)
            if i == 0 or i == n - 1:
                r *= 0.48
            rings.append(([x, yy, 0.0], r, r * 1.04, t, [(jname, 1.0)]))
        return (rings, "+Y", segs, True, True)

    # --- 8. Feet (arched dorsal, flat sole anchored at y=0.0) ---
    def foot_loft(x, jname):
        z_back = -spec.foot_len * 0.30
        z_front = spec.foot_len * 0.70
        rings = []
        profile = [
            (0.00, 0.42, 0.55), (0.12, 0.84, 0.90), (0.30, 0.96, 1.00),
            (0.50, 0.98, 0.88), (0.68, 1.02, 0.74), (0.84, 0.92, 0.58),
            (0.95, 0.68, 0.42), (1.00, 0.30, 0.22),
        ]
        for t, rw, rh in profile:
            zz = z_back + (z_front - z_back) * t
            hy = spec.foot_h * 0.50 * rh
            # Keep bottom flat at y = 0.0 (U is +Y, V is -X, so ru=hy, rv=half_width)
            rings.append(([x, hy, zz], hy, spec.foot_w * 0.50 * rw, t, [(jname, 1.0)]))
        return (rings, "+Z", 14, True, True)

    return {
        "body_head": [(head_rings, "+Y", 20, True, True)] + ears,
        "body_torso": [(torso_rings, "+Y", 20, True, True)],
        "body_upper_arms": [
            arm_loft(shoulder_x, elbow_x, uarm_r * 1.08, uarm_r * 0.90, uarm_r * 0.14, 1.0, "upper_arm.L"),
            arm_loft(shoulder_x, elbow_x, uarm_r * 1.08, uarm_r * 0.90, uarm_r * 0.14, -1.0, "upper_arm.R"),
        ],
        "body_lower_arms": [
            arm_loft(elbow_x, wrist_x, farm_r * 1.06, farm_r * 0.78, farm_r * 0.12, 1.0, "forearm.L"),
            arm_loft(elbow_x, wrist_x, farm_r * 1.06, farm_r * 0.78, farm_r * 0.12, -1.0, "forearm.R"),
        ],
        "body_hands": [hand_loft(1.0, "hand.L"), hand_loft(-1.0, "hand.R")],
        "body_upper_legs": [
            leg_loft(hip_x, knee_y, hip_y, thigh_r * 1.12, thigh_r * 0.80, 0.65, thigh_r * 0.10, "thigh.L"),
            leg_loft(-hip_x, knee_y, hip_y, thigh_r * 1.12, thigh_r * 0.80, 0.65, thigh_r * 0.10, "thigh.R"),
        ],
        "body_lower_legs": [
            leg_loft(hip_x, foot_y, knee_y, shin_r * 1.04, shin_r * 0.68, 0.62, shin_r * 0.22, "shin.L"),
            leg_loft(-hip_x, foot_y, knee_y, shin_r * 1.04, shin_r * 0.68, 0.62, shin_r * 0.22, "shin.R"),
        ],
        "body_feet": [foot_loft(hip_x, "foot.L"), foot_loft(-hip_x, "foot.R")],
    }


def render_billboard_png(spec: ArchetypeSpec, rig: dict) -> bytes:
    """Render a deterministic 128x256 RGBA PNG silhouette billboard card for LOD2."""
    w, h = 128, 256
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    dr = ImageDraw.Draw(img)
    total_h = max(rig["height_m"], 0.1)
    scale = (h - 12) / total_h
    cx = w * 0.5
    base_y = h - 4

    def sx(m_x):
        return cx + m_x * scale

    def sy(m_y):
        return base_y - m_y * scale

    r, g, b = [int(max(0, min(255, c * 255))) for c in spec.body_rgba[:3]]
    fill = (r, g, b, 255)
    shade = (max(0, r - 28), max(0, g - 28), max(0, b - 28), 255)
    outline = (max(0, r - 58), max(0, g - 58), max(0, b - 58), 255)

    wp = rig["world_pos"]
    hip_x = wp["thigh.L"][0]
    sh_x = wp["upper_arm.L"][0]
    sh_y = wp["upper_arm.L"][1]

    # Legs & feet
    for sgn in (-1.0, 1.0):
        x = sx(sgn * hip_x)
        tw = max(4, spec.thigh_t * 0.48 * scale)
        sw = max(3, spec.shin_t * 0.48 * scale)
        dr.polygon([
            (x - tw, sy(wp["thigh.L"][1])), (x + tw, sy(wp["thigh.L"][1])),
            (x + sw, sy(wp["shin.L"][1])), (x - sw, sy(wp["shin.L"][1])),
        ], fill=shade, outline=outline)
        dr.polygon([
            (x - sw, sy(wp["shin.L"][1])), (x + sw, sy(wp["shin.L"][1])),
            (x + sw * 0.78, sy(wp["foot.L"][1])), (x - sw * 0.78, sy(wp["foot.L"][1])),
        ], fill=fill, outline=outline)
        fw = max(4, spec.foot_w * 0.65 * scale)
        dr.rounded_rectangle([x - fw, sy(spec.foot_h), x + fw, base_y], radius=3, fill=outline)

    # Torso
    pw = max(6, spec.pelvis_w * 0.50 * scale)
    ww = max(5, spec.spine_w * 0.50 * scale)
    cw = max(7, spec.chest_w * 0.50 * scale)
    dr.polygon([
        (cx - pw, sy(wp["thigh.L"][1])), (cx + pw, sy(wp["thigh.L"][1])),
        (cx + ww, sy(wp["spine"][1])),
        (cx + cw, sy(sh_y + 0.02)), (cx - cw, sy(sh_y + 0.02)),
        (cx - ww, sy(wp["spine"][1])),
    ], fill=fill, outline=outline)

    # Arms slightly relaxed downward (standing idle silhouette)
    for sgn in (-1.0, 1.0):
        x0, y0 = sx(sgn * sh_x), sy(sh_y)
        arm_len = (spec.upper_arm_len + spec.forearm_len + spec.hand_len * 0.7) * scale
        x1 = sx(sgn * (sh_x + spec.upper_arm_t * 0.9))
        y1 = y0 + arm_len
        aw = max(3, spec.upper_arm_t * 0.44 * scale)
        dr.line([x0, y0, x1, y1], fill=outline, width=int(aw * 2 + 2))
        dr.line([x0, y0, x1, y1], fill=shade, width=int(aw * 2))

    # Neck & head
    nw = max(3, spec.neck_w * 0.48 * scale)
    dr.rectangle([cx - nw, sy(wp["head"][1]), cx + nw, sy(wp["neck"][1] - 0.01)], fill=shade)
    hw = max(5, spec.head_w * 0.52 * scale)
    hh = max(6, spec.head_h * 0.52 * scale)
    hcy = sy(wp["head"][1] + spec.head_h * 0.46)
    dr.ellipse([cx - hw, hcy - hh, cx + hw, hcy + hh], fill=fill, outline=outline, width=2)

    buf = io.BytesIO()
    img.save(buf, format="PNG")
    return buf.getvalue()


def build_lod2_billboard_glb(path: Path, spec: ArchetypeSpec, rig: dict, extras_tag: dict):
    """Write a 4-vertex, 2-triangle alpha-masked 2D billboard card GLB for far-distance LOD2."""
    png_bytes = render_billboard_png(spec, rig)
    height_m = float(rig["height_m"])
    half_w = height_m * 0.25
    verts = np.array([
        [-half_w, 0.0, 0.0],
        [half_w, 0.0, 0.0],
        [half_w, height_m, 0.0],
        [-half_w, height_m, 0.0],
    ], dtype=np.float32)
    norms = np.array([
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
        [0.0, 0.0, 1.0],
    ], dtype=np.float32)
    uvs = np.array([
        [0.0, 1.0],
        [1.0, 1.0],
        [1.0, 0.0],
        [0.0, 0.0],
    ], dtype=np.float32)
    indices = np.array([0, 1, 2, 0, 2, 3], dtype=np.uint16)

    chunks = [verts.tobytes(), norms.tobytes(), uvs.tobytes(), indices.tobytes(), png_bytes]
    views, offset = [], 0
    for c in chunks:
        c_padded = pad4(c)
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(c)})
        offset += len(c_padded)
    bin_blob = b"".join(pad4(c) for c in chunks)

    gltf = {
        "asset": {"version": "2.0", "generator": "il-teatrino gen_canonical_v1.py"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [0], "extras": {"il_teatrino": extras_tag}}],
        "nodes": [{"name": f"billboard_{spec.id}", "mesh": 0, "extras": {"il_teatrino": extras_tag}}],
        "materials": [{
            "name": "billboard",
            "alphaMode": "MASK",
            "alphaCutoff": 0.5,
            "doubleSided": True,
            "pbrMetallicRoughness": {
                "baseColorFactor": [1.0, 1.0, 1.0, 1.0],
                "baseColorTexture": {"index": 0},
                "metallicFactor": 0.0,
                "roughnessFactor": 0.9,
            },
        }],
        "meshes": [{
            "name": f"billboard_{spec.id}",
            "primitives": [{
                "attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2},
                "indices": 3,
                "material": 0,
            }],
        }],
        "images": [{"bufferView": 4, "mimeType": "image/png"}],
        "textures": [{"source": 0, "sampler": 0}],
        "samplers": [{"magFilter": 9729, "minFilter": 9987, "wrapS": 33071, "wrapT": 33071}],
        "buffers": [{"byteLength": len(bin_blob)}],
        "bufferViews": views,
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3", "min": verts.min(axis=0).tolist(), "max": verts.max(axis=0).tolist()},
            {"bufferView": 1, "componentType": 5126, "count": 4, "type": "VEC3"},
            {"bufferView": 2, "componentType": 5126, "count": 4, "type": "VEC2"},
            {"bufferView": 3, "componentType": 5123, "count": 6, "type": "SCALAR"},
        ],
    }
    write_glb(path, gltf, bin_blob)
    return 4


def build_smooth_body_glb(
    path: Path, spec: ArchetypeSpec, rig: dict, extras_tag: dict,
    morph_targets=None, default_skin_png: bytes = None,
):
    """Write a smooth-shaded sculpted LOD0 canonical body GLB with 8 `body_*` nodes, UVs, and 17-joint IBMs."""
    wp = rig["world_pos"]
    base_regions = build_lod0_regions(spec, rig, morph_mode=None)
    morphed_regions = {}
    if morph_targets:
        for mt in morph_targets:
            if mt != "hair_length":
                morphed_regions[mt] = build_lod0_regions(spec, rig, morph_mode=mt)

    ibms = make_ibms(wp)
    chunks = [ibms.tobytes()]
    accessors = [{"bufferView": 0, "componentType": 5126, "count": len(JOINT_ORDER), "type": "MAT4"}]
    meshes = []
    mesh_nodes = []
    base_node_idx = len(JOINT_ORDER) + 1
    total_verts = 0

    for region_name, _ in BODY_REGIONS:
        lofts = base_regions.get(region_name)
        if not lofts:
            continue
        uv_rect = REGION_UV_RECT.get(region_name, (0.0, 0.0, 1.0, 1.0))
        verts, norms, uvs, joints, weights, indices = merge_lofts(lofts, uv_rect=uv_rect)
        total_verts += len(verts)
        attrs = {}
        for attr_name, arr, ct, ty, mm in [
            ("POSITION", verts, 5126, "VEC3", True),
            ("NORMAL", norms, 5126, "VEC3", False),
            ("TEXCOORD_0", uvs, 5126, "VEC2", False),
            ("JOINTS_0", joints, 5123, "VEC4", False),
            ("WEIGHTS_0", weights, 5126, "VEC4", False),
        ]:
            bv_idx = len(chunks)
            chunks.append(arr.tobytes())
            acc = {"bufferView": bv_idx, "componentType": ct, "count": len(arr), "type": ty}
            if mm:
                acc["min"] = arr.min(axis=0).tolist()
                acc["max"] = arr.max(axis=0).tolist()
            attrs[attr_name] = len(accessors)
            accessors.append(acc)
        bv_idx = len(chunks)
        chunks.append(indices.tobytes())
        idx_acc = len(accessors)
        accessors.append({"bufferView": bv_idx, "componentType": 5123, "count": len(indices), "type": "SCALAR"})

        prim = {"attributes": attrs, "indices": idx_acc, "material": 0}
        mesh_def = {"name": region_name, "primitives": [prim]}
        if morph_targets:
            targets = []
            for mt in morph_targets:
                if mt == "hair_length":
                    d_arr = np.zeros_like(verts)
                else:
                    mv, _, _, _, _, _ = merge_lofts(morphed_regions[mt][region_name], uv_rect=uv_rect)
                    d_arr = (mv - verts).astype(np.float32)
                bv_idx = len(chunks)
                chunks.append(d_arr.tobytes())
                t_acc = len(accessors)
                accessors.append({
                    "bufferView": bv_idx, "componentType": 5126, "count": len(d_arr), "type": "VEC3",
                    "min": d_arr.min(axis=0).tolist(), "max": d_arr.max(axis=0).tolist(),
                })
                targets.append({"POSITION": t_acc})
            prim["targets"] = targets
            mesh_def["weights"] = [0.0] * len(morph_targets)
            mesh_def["extras"] = {"targetNames": list(morph_targets)}

        m_idx = len(meshes)
        meshes.append(mesh_def)
        mesh_nodes.append({"name": region_name, "mesh": m_idx, "skin": 0})

    skin_pbr = {
        "baseColorFactor": [1.0, 1.0, 1.0, 1.0] if default_skin_png else list(spec.body_rgba),
        "metallicFactor": 0.04,
        "roughnessFactor": 0.72,
    }
    images_out = None
    if default_skin_png:
        img_bv = len(chunks)
        chunks.append(default_skin_png)
        images_out = [{"bufferView": img_bv, "mimeType": "image/png"}]
        skin_pbr["baseColorTexture"] = {"index": 0}

    views, offset = [], 0
    for c in chunks:
        c_padded = pad4(c)
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(c)})
        offset += len(c_padded)
    bin_blob = b"".join(pad4(c) for c in chunks)

    mesh_node_indices = list(range(base_node_idx, base_node_idx + len(mesh_nodes)))
    nodes = make_joint_nodes(wp, mesh_node_indices, extras_tag) + mesh_nodes
    armature_idx = len(JOINT_ORDER)

    gltf = {
        "asset": {"version": "2.0", "generator": "il-teatrino gen_canonical_v1.py"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [armature_idx], "extras": {"il_teatrino": extras_tag}}],
        "nodes": nodes,
        "skins": [{"name": "il_teatrino_humanoid_v1", "inverseBindMatrices": 0, "skeleton": 0, "joints": list(range(len(JOINT_ORDER)))}],
        "materials": [{"name": "skin", "pbrMetallicRoughness": skin_pbr}],
        "meshes": meshes,
        "buffers": [{"byteLength": len(bin_blob)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    if images_out:
        gltf["images"] = images_out
        gltf["textures"] = [{"source": 0, "sampler": 0}]
        gltf["samplers"] = [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}]
    write_glb(path, gltf, bin_blob)
    return total_verts


def build_smooth_garment_lofts(spec: ArchetypeSpec, rig: dict, variant: str, morph_mode=None):
    """Return smooth sculpted loft list for `tunic`, `jacket`, `shorts`, or `trousers`."""
    regs = build_lod0_regions(spec, rig, morph_mode=morph_mode, pad_torso=0.040, pad_limb=0.032)
    if variant == "tunic":
        torso = list(regs["body_torso"])
        rings, axis, segs, _, cap_top = torso[0]
        torso[0] = (rings, axis, segs, False, cap_top)
        return torso
    if variant == "jacket":
        torso = list(regs["body_torso"])
        rings, axis, segs, _, cap_top = torso[0]
        torso[0] = (rings, axis, segs, False, cap_top)
        return torso + list(regs["body_upper_arms"]) + list(regs["body_lower_arms"])
    if variant == "trousers":
        # Lower pelvis cuff from torso + full thighs + shins
        hip_y = rig["world_pos"]["thigh.L"][1]
        pelv_rx = spec.pelvis_w * 0.50 * _morph_scales(morph_mode)["torso_w"] + 0.040
        pelv_rz = spec.pelvis_d * 0.50 * _morph_scales(morph_mode)["torso_d"] + 0.040
        cuff = [
            # Match the narrow tunic hem at the bottom, then flare smoothly
            # into the pelvis under the shirt instead of leaving a round bib.
            ([0.0, hip_y - spec.pelvis_h * 0.14, 0.0], pelv_rx * 0.78, pelv_rz * 0.78, 0.0, [("pelvis", 1.0)]),
            ([0.0, hip_y + spec.pelvis_h * 0.04, 0.0], pelv_rx * 0.78, pelv_rz * 0.78, 0.5, [("pelvis", 1.0)]),
            ([0.0, hip_y + spec.pelvis_h * 0.30, 0.0], pelv_rx * 0.88, pelv_rz * 0.88, 1.0, [("pelvis", 1.0)]),
        ]
        upper_legs = [(*loft[:4], False) for loft in regs["body_upper_legs"]]
        return [(cuff, "+Y", 16, True, False)] + upper_legs + list(regs["body_lower_legs"])
    if variant == "shorts":
        wp = rig["world_pos"]
        hip_y = wp["thigh.L"][1]
        knee_y = wp["shin.L"][1]
        hip_x = wp["thigh.L"][0]
        m = _morph_scales(morph_mode)
        pelv_rx = spec.pelvis_w * 0.50 * m["torso_w"] + 0.040
        pelv_rz = spec.pelvis_d * 0.50 * m["torso_d"] + 0.040
        cuff = [
            # Keep the waist rise tucked into the tunic and avoid the old
            # oversized pelvis lobe showing through its lower hem.
            ([0.0, hip_y - spec.pelvis_h * 0.14, 0.0], pelv_rx * 0.78, pelv_rz * 0.78, 0.0, [("pelvis", 1.0)]),
            ([0.0, hip_y + spec.pelvis_h * 0.04, 0.0], pelv_rx * 0.78, pelv_rz * 0.78, 0.5, [("pelvis", 1.0)]),
            ([0.0, hip_y + spec.pelvis_h * 0.30, 0.0], pelv_rx * 0.88, pelv_rz * 0.88, 1.0, [("pelvis", 1.0)]),
        ]
        thigh_r = spec.thigh_t * 0.50 * m["thigh"] + 0.024
        y_bot = hip_y - (hip_y - knee_y) * 0.52
        lofts = [(cuff, "+Y", 16, True, False)]
        for sgn, jn in [(1.0, "thigh.L"), (-1.0, "thigh.R")]:
            sr = []
            for i in range(6):
                t = i / 5.0
                yy = y_bot + (hip_y + 0.02 - y_bot) * t
                r = thigh_r * (0.94 + 0.14 * t)
                sr.append(([sgn * hip_x, yy, 0.0], r, r * 1.04, t, [(jn, 1.0)]))
            lofts.append((sr, "+Y", 14, True, False))
        return lofts
    raise ValueError(f"Unknown garment variant: {variant}")


def build_smooth_garment_glb(
    path: Path, mesh_name: str, spec: ArchetypeSpec, rig: dict, variant: str,
    rgba, extras_tag: dict, morph_targets=None, mat_name: str = None,
):
    wp = rig["world_pos"]
    lofts = build_smooth_garment_lofts(spec, rig, variant, morph_mode=None)
    verts, norms, uvs, joints, weights, indices = merge_lofts(lofts)
    ibms = make_ibms(wp)
    chunks = [verts.tobytes(), norms.tobytes(), uvs.tobytes(), joints.tobytes(), weights.tobytes(), indices.tobytes(), ibms.tobytes()]
    accessors = [
        {"bufferView": 0, "componentType": 5126, "count": len(verts), "type": "VEC3", "min": verts.min(axis=0).tolist(), "max": verts.max(axis=0).tolist()},
        {"bufferView": 1, "componentType": 5126, "count": len(norms), "type": "VEC3"},
        {"bufferView": 2, "componentType": 5126, "count": len(uvs), "type": "VEC2"},
        {"bufferView": 3, "componentType": 5123, "count": len(joints), "type": "VEC4"},
        {"bufferView": 4, "componentType": 5126, "count": len(weights), "type": "VEC4"},
        {"bufferView": 5, "componentType": 5123, "count": len(indices), "type": "SCALAR"},
        {"bufferView": 6, "componentType": 5126, "count": len(JOINT_ORDER), "type": "MAT4"},
    ]
    prim = {"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2, "JOINTS_0": 3, "WEIGHTS_0": 4}, "indices": 5, "material": 0}
    mesh_def = {"name": mesh_name, "primitives": [prim]}
    if morph_targets:
        targets = []
        for mt in morph_targets:
            if mt == "hair_length":
                d_arr = np.zeros_like(verts)
            else:
                mv, _, _, _, _, _ = merge_lofts(build_smooth_garment_lofts(spec, rig, variant, morph_mode=mt))
                d_arr = (mv - verts).astype(np.float32)
            bv_idx = len(chunks)
            chunks.append(d_arr.tobytes())
            t_acc = len(accessors)
            accessors.append({
                "bufferView": bv_idx, "componentType": 5126, "count": len(d_arr), "type": "VEC3",
                "min": d_arr.min(axis=0).tolist(), "max": d_arr.max(axis=0).tolist(),
            })
            targets.append({"POSITION": t_acc})
        prim["targets"] = targets
        mesh_def["weights"] = [0.0] * len(morph_targets)
        mesh_def["extras"] = {"targetNames": list(morph_targets)}

    views, offset = [], 0
    for c in chunks:
        c_padded = pad4(c)
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(c)})
        offset += len(c_padded)
    bin_blob = b"".join(pad4(c) for c in chunks)

    armature_idx = len(JOINT_ORDER)
    mesh_node_idx = armature_idx + 1
    nodes = make_joint_nodes(wp, [mesh_node_idx], extras_tag) + [{"name": mesh_name, "mesh": 0, "skin": 0}]

    gltf = {
        "asset": {"version": "2.0", "generator": "il-teatrino gen_canonical_v1.py"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [armature_idx], "extras": {"il_teatrino": extras_tag}}],
        "nodes": nodes,
        "skins": [{"name": "il_teatrino_humanoid_v1", "inverseBindMatrices": 6, "skeleton": 0, "joints": list(range(len(JOINT_ORDER)))}],
        "materials": [{"name": mat_name or f"{mesh_name}_mat", "pbrMetallicRoughness": {"baseColorFactor": rgba, "metallicFactor": 0.05, "roughnessFactor": 0.72}}],
        "meshes": [mesh_def],
        "buffers": [{"byteLength": len(bin_blob)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    write_glb(path, gltf, bin_blob)


def generate_skin_textures():
    """Generate 7 deterministic 512x512 2x2-atlas PNG skin textures under `textures/`."""
    TEX_DIR.mkdir(parents=True, exist_ok=True)
    size = 512

    def make_atlas(base_rgb, shade_delta=14):
        arr = np.zeros((size, size, 3), dtype=np.float32)
        yy = np.linspace(0.0, 1.0, size, dtype=np.float32)[:, None]
        for qy, qx in [(0, 0), (0, 256), (256, 0), (256, 256)]:
            sub_y = np.linspace(-1.0, 1.0, 256, dtype=np.float32)[:, None]
            grad = -sub_y * shade_delta
            arr[qy:qy+256, qx:qx+256, 0] = np.clip(base_rgb[0] + grad, 0, 255)
            arr[qy:qy+256, qx:qx+256, 1] = np.clip(base_rgb[1] + grad, 0, 255)
            arr[qy:qy+256, qx:qx+256, 2] = np.clip(base_rgb[2] + grad, 0, 255)
        return Image.fromarray(arr.astype(np.uint8), mode="RGB")

    # 1. default
    img_default = make_atlas((214, 199, 184))
    img_default.save(TEX_DIR / "skin_default.png")

    # 2. fair (rosy cheeks in head quadrant)
    img_fair = make_atlas((240, 214, 198), 10)
    dr = ImageDraw.Draw(img_fair)
    dr.ellipse([48, 128, 108, 174], fill=(238, 186, 182))
    dr.ellipse([148, 128, 208, 174], fill=(238, 186, 182))
    img_fair.save(TEX_DIR / "skin_fair.png")

    # 3. tan
    make_atlas((196, 152, 114), 16).save(TEX_DIR / "skin_tan.png")

    # 4. dark
    make_atlas((108, 74, 54), 14).save(TEX_DIR / "skin_dark.png")

    # 5. freckles
    img_freck = make_atlas((228, 196, 172), 12)
    df = ImageDraw.Draw(img_freck)
    rng = np.random.default_rng(42)
    for _ in range(95):
        fx = int(rng.integers(38, 218))
        fy = int(rng.integers(108, 178))
        df.ellipse([fx-2, fy-2, fx+2, fy+2], fill=(168, 114, 82))
    img_freck.save(TEX_DIR / "skin_freckles.png")

    # 6. tattoos (bold bands & geometric motifs on torso & arms)
    img_tat = make_atlas((198, 160, 126), 14)
    dt = ImageDraw.Draw(img_tat)
    ink = (36, 48, 62)
    # Torso quadrant (top-right: 256..512, 0..256)
    dt.rectangle([280, 62, 488, 76], fill=ink)
    dt.polygon([(384, 96), (424, 152), (384, 208), (344, 152)], outline=ink, width=8)
    dt.ellipse([366, 134, 402, 170], fill=ink)
    # Arms quadrant (bottom-left: 0..256, 256..512)
    for y_band in (306, 338, 370, 404):
        dt.rectangle([16, y_band, 240, y_band + 14], fill=ink)
    img_tat.save(TEX_DIR / "skin_tattoos.png")

    # 7. cyber (pale skin + cyan circuit/panel lines)
    img_cyb = make_atlas((196, 206, 214), 12)
    dc = ImageDraw.Draw(img_cyb)
    cyan = (48, 212, 232)
    dark_c = (38, 76, 94)
    # Head lines
    dc.line([20, 96, 236, 96], fill=cyan, width=4)
    dc.line([128, 20, 128, 96], fill=cyan, width=4)
    dc.ellipse([112, 80, 144, 112], outline=cyan, width=4)
    # Torso lines
    dc.rectangle([288, 44, 480, 212], outline=dark_c, width=6)
    dc.line([288, 128, 480, 128], fill=cyan, width=5)
    dc.ellipse([356, 100, 412, 156], fill=cyan)
    # Arms & legs lines
    dc.line([24, 384, 232, 384], fill=cyan, width=5)
    dc.line([128, 272, 128, 496], fill=dark_c, width=5)
    dc.line([272, 384, 496, 384], fill=cyan, width=5)
    img_cyb.save(TEX_DIR / "skin_cyber.png")

    return {
        "default": "models/canonical/textures/skin_default.png",
        "fair": "models/canonical/textures/skin_fair.png",
        "tan": "models/canonical/textures/skin_tan.png",
        "dark": "models/canonical/textures/skin_dark.png",
        "freckles": "models/canonical/textures/skin_freckles.png",
        "tattoos": "models/canonical/textures/skin_tattoos.png",
        "cyber": "models/canonical/textures/skin_cyber.png",
    }


def pad4(b: bytes) -> bytes:
    rem = len(b) % 4
    return b + (b"\x00" * (4 - rem) if rem else b"")


def write_glb(path: Path, gltf: dict, bin_blob: bytes):
    json_bytes = json.dumps(gltf, separators=(",", ":")).encode("utf-8")
    while len(json_bytes) % 4 != 0:
        json_bytes += b" "
    bin_blob = pad4(bin_blob)
    total_len = 12 + 8 + len(json_bytes) + 8 + len(bin_blob)
    header = struct.pack("<III", 0x46546C67, 2, total_len)
    json_chunk = struct.pack("<II", len(json_bytes), 0x4E4F534A) + json_bytes
    bin_chunk = struct.pack("<II", len(bin_blob), 0x004E4942) + bin_blob
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(header + json_chunk + bin_chunk)


def make_ibms(world_pos: dict) -> np.ndarray:
    ibms = np.zeros((len(JOINT_ORDER), 4, 4), dtype=np.float32)
    for i, (name, _) in enumerate(JOINT_ORDER):
        m = np.eye(4, dtype=np.float32)
        m[3, :3] = -world_pos[name]
        ibms[i] = m
    return ibms


def make_joint_nodes(world_pos: dict, armature_children: list, extras_tag: dict) -> list:
    children_map = {i: [] for i in range(len(JOINT_ORDER))}
    for i, (_, parent) in enumerate(JOINT_ORDER):
        if parent is not None:
            children_map[JOINT_INDEX[parent]].append(i)
    nodes = []
    for i, (name, parent) in enumerate(JOINT_ORDER):
        p_pos = world_pos[parent] if parent else np.zeros(3, dtype=np.float32)
        rel = (world_pos[name] - p_pos).tolist()
        node = {"name": name, "translation": rel, "rotation": [0.0, 0.0, 0.0, 1.0], "scale": [1.0, 1.0, 1.0]}
        if children_map[i]:
            node["children"] = children_map[i]
        nodes.append(node)
    nodes.append({"name": "Armature", "children": [0] + armature_children, "extras": {"il_teatrino": extras_tag}})
    return nodes


def build_multi_region_body_glb(
    path: Path, world_pos: dict, body_boxes: list, rgba, extras_tag: dict,
    morph_targets=None, body_tags=None, hair_boxes=None, hair_tags=None, default_skin_png: bytes = None,
):
    """Write a canonical body GLB split into 8 named skinned mesh nodes (`body_*`) with UVs and embedded skin PNG."""
    ibms = make_ibms(world_pos)
    chunks = [ibms.tobytes()]
    accessors = [{"bufferView": 0, "componentType": 5126, "count": len(JOINT_ORDER), "type": "MAT4"}]
    meshes = []
    mesh_nodes = []
    base_node_idx = len(JOINT_ORDER) + 1  # after Armature

    sections = []
    for region_name, joint_set in BODY_REGIONS:
        pairs = [(b, body_tags[i] if body_tags else None) for i, b in enumerate(body_boxes) if b[2] in joint_set]
        if pairs:
            sections.append((region_name, [p[0] for p in pairs], [p[1] for p in pairs], 0))
    if hair_boxes:
        sections.append(("body_hair", hair_boxes, hair_tags, 1))

    for region_name, r_boxes, r_tags, mat_idx in sections:
        uv_rect = REGION_UV_RECT.get(region_name, (0.0, 0.0, 1.0, 1.0))
        verts, norms, uvs, joints, weights, indices = merge_boxes(r_boxes, uv_rect=uv_rect)
        attrs = {}
        for attr_name, arr, ct, ty, mm in [
            ("POSITION", verts, 5126, "VEC3", True),
            ("NORMAL", norms, 5126, "VEC3", False),
            ("TEXCOORD_0", uvs, 5126, "VEC2", False),
            ("JOINTS_0", joints, 5123, "VEC4", False),
            ("WEIGHTS_0", weights, 5126, "VEC4", False),
        ]:
            bv_idx = len(chunks)
            chunks.append(arr.tobytes())
            acc = {"bufferView": bv_idx, "componentType": ct, "count": len(arr), "type": ty}
            if mm:
                acc["min"] = arr.min(axis=0).tolist()
                acc["max"] = arr.max(axis=0).tolist()
            attrs[attr_name] = len(accessors)
            accessors.append(acc)
        bv_idx = len(chunks)
        chunks.append(indices.tobytes())
        idx_acc = len(accessors)
        accessors.append({"bufferView": bv_idx, "componentType": 5123, "count": len(indices), "type": "SCALAR"})

        prim = {"attributes": attrs, "indices": idx_acc, "material": mat_idx}
        mesh_def = {"name": region_name, "primitives": [prim]}
        if morph_targets:
            targets = []
            for d_arr in morph_deltas_for(r_boxes, verts, morph_targets, r_tags):
                bv_idx = len(chunks)
                chunks.append(d_arr.tobytes())
                t_acc = len(accessors)
                accessors.append({
                    "bufferView": bv_idx, "componentType": 5126, "count": len(d_arr), "type": "VEC3",
                    "min": d_arr.min(axis=0).tolist(), "max": d_arr.max(axis=0).tolist(),
                })
                targets.append({"POSITION": t_acc})
            prim["targets"] = targets
            mesh_def["weights"] = [0.0] * len(morph_targets)
            mesh_def["extras"] = {"targetNames": list(morph_targets)}

        m_idx = len(meshes)
        meshes.append(mesh_def)
        mesh_nodes.append({"name": region_name, "mesh": m_idx, "skin": 0})

    skin_pbr = {"baseColorFactor": [1.0, 1.0, 1.0, 1.0] if default_skin_png else list(rgba), "metallicFactor": 0.04, "roughnessFactor": 0.78}
    images_out = None
    if default_skin_png:
        img_bv = len(chunks)
        chunks.append(default_skin_png)
        images_out = [{"bufferView": img_bv, "mimeType": "image/png"}]
        skin_pbr["baseColorTexture"] = {"index": 0}

    views, offset = [], 0
    for c in chunks:
        c_padded = pad4(c)
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(c)})
        offset += len(c_padded)
    bin_blob = b"".join(pad4(c) for c in chunks)

    mesh_node_indices = list(range(base_node_idx, base_node_idx + len(mesh_nodes)))
    nodes = make_joint_nodes(world_pos, mesh_node_indices, extras_tag) + mesh_nodes
    armature_idx = len(JOINT_ORDER)

    materials = [{"name": "skin", "pbrMetallicRoughness": skin_pbr}]
    if hair_boxes:
        materials.append({"name": "hair", "pbrMetallicRoughness": {"baseColorFactor": [0.24, 0.18, 0.14, 1.0], "metallicFactor": 0.02, "roughnessFactor": 0.85}})

    gltf = {
        "asset": {"version": "2.0", "generator": "il-teatrino gen_canonical_v1.py"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [armature_idx], "extras": {"il_teatrino": extras_tag}}],
        "nodes": nodes,
        "skins": [{"name": "il_teatrino_humanoid_v1", "inverseBindMatrices": 0, "skeleton": 0, "joints": list(range(len(JOINT_ORDER)))}],
        "materials": materials,
        "meshes": meshes,
        "buffers": [{"byteLength": len(bin_blob)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    if images_out:
        gltf["images"] = images_out
        gltf["textures"] = [{"source": 0, "sampler": 0}]
        gltf["samplers"] = [{"magFilter": 9729, "minFilter": 9987, "wrapS": 10497, "wrapT": 10497}]
    write_glb(path, gltf, bin_blob)


def build_skinned_glb(path: Path, mesh_name: str, world_pos: dict, boxes, rgba, extras_tag: dict, morph_targets=None, box_tags=None, mat_name: str = None):
    verts, norms, uvs, joints, weights, indices = merge_boxes(boxes)
    ibms = make_ibms(world_pos)
    chunks = [verts.tobytes(), norms.tobytes(), uvs.tobytes(), joints.tobytes(), weights.tobytes(), indices.tobytes(), ibms.tobytes()]
    accessors = [
        {"bufferView": 0, "componentType": 5126, "count": len(verts), "type": "VEC3", "min": verts.min(axis=0).tolist(), "max": verts.max(axis=0).tolist()},
        {"bufferView": 1, "componentType": 5126, "count": len(norms), "type": "VEC3"},
        {"bufferView": 2, "componentType": 5126, "count": len(uvs), "type": "VEC2"},
        {"bufferView": 3, "componentType": 5123, "count": len(joints), "type": "VEC4"},
        {"bufferView": 4, "componentType": 5126, "count": len(weights), "type": "VEC4"},
        {"bufferView": 5, "componentType": 5123, "count": len(indices), "type": "SCALAR"},
        {"bufferView": 6, "componentType": 5126, "count": len(JOINT_ORDER), "type": "MAT4"},
    ]
    prim = {"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2, "JOINTS_0": 3, "WEIGHTS_0": 4}, "indices": 5, "material": 0}
    mesh_def = {"name": mesh_name, "primitives": [prim]}
    if morph_targets:
        targets = []
        for d_arr in morph_deltas_for(boxes, verts, morph_targets, box_tags):
            bv_idx = len(chunks)
            chunks.append(d_arr.tobytes())
            t_acc = len(accessors)
            accessors.append({
                "bufferView": bv_idx, "componentType": 5126, "count": len(d_arr), "type": "VEC3",
                "min": d_arr.min(axis=0).tolist(), "max": d_arr.max(axis=0).tolist(),
            })
            targets.append({"POSITION": t_acc})
        prim["targets"] = targets
        mesh_def["weights"] = [0.0] * len(morph_targets)
        mesh_def["extras"] = {"targetNames": list(morph_targets)}

    views, offset = [], 0
    for c in chunks:
        c_padded = pad4(c)
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(c)})
        offset += len(c_padded)
    bin_blob = b"".join(pad4(c) for c in chunks)

    armature_idx = len(JOINT_ORDER)
    mesh_node_idx = armature_idx + 1
    nodes = make_joint_nodes(world_pos, [mesh_node_idx], extras_tag) + [{"name": mesh_name, "mesh": 0, "skin": 0}]

    gltf = {
        "asset": {"version": "2.0", "generator": "il-teatrino gen_canonical_v1.py"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [armature_idx], "extras": {"il_teatrino": extras_tag}}],
        "nodes": nodes,
        "skins": [{"name": "il_teatrino_humanoid_v1", "inverseBindMatrices": 6, "skeleton": 0, "joints": list(range(len(JOINT_ORDER)))}],
        "materials": [{"name": mat_name or f"{mesh_name}_mat", "pbrMetallicRoughness": {"baseColorFactor": rgba, "metallicFactor": 0.05, "roughnessFactor": 0.78}}],
        "meshes": [mesh_def],
        "buffers": [{"byteLength": len(bin_blob)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    write_glb(path, gltf, bin_blob)


def build_rigid_prop_glb(path: Path, prop_name: str, boxes, rgba, extras_tag: dict, morph_targets=None, box_tags=None, mat_name: str = None):
    verts, norms, uvs, _, _, indices = merge_boxes(boxes)
    chunks = [verts.tobytes(), norms.tobytes(), uvs.tobytes(), indices.tobytes()]
    accessors = [
        {"bufferView": 0, "componentType": 5126, "count": len(verts), "type": "VEC3", "min": verts.min(axis=0).tolist(), "max": verts.max(axis=0).tolist()},
        {"bufferView": 1, "componentType": 5126, "count": len(norms), "type": "VEC3"},
        {"bufferView": 2, "componentType": 5126, "count": len(uvs), "type": "VEC2"},
        {"bufferView": 3, "componentType": 5123, "count": len(indices), "type": "SCALAR"},
    ]
    prim = {"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}
    mesh_def = {"name": prop_name, "primitives": [prim]}
    if morph_targets:
        targets = []
        for d_arr in morph_deltas_for(boxes, verts, morph_targets, box_tags):
            bv_idx = len(chunks)
            chunks.append(d_arr.tobytes())
            t_acc = len(accessors)
            accessors.append({
                "bufferView": bv_idx, "componentType": 5126, "count": len(d_arr), "type": "VEC3",
                "min": d_arr.min(axis=0).tolist(), "max": d_arr.max(axis=0).tolist(),
            })
            targets.append({"POSITION": t_acc})
        prim["targets"] = targets
        mesh_def["weights"] = [0.0] * len(morph_targets)
        mesh_def["extras"] = {"targetNames": list(morph_targets)}

    views, offset = [], 0
    for c in chunks:
        c_padded = pad4(c)
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(c)})
        offset += len(c_padded)
    bin_blob = b"".join(pad4(c) for c in chunks)
    gltf = {
        "asset": {"version": "2.0", "generator": "il-teatrino gen_canonical_v1.py"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [0], "extras": {"il_teatrino": extras_tag}}],
        "nodes": [{"name": prop_name, "mesh": 0, "extras": {"il_teatrino": extras_tag}}],
        "materials": [{"name": mat_name or f"{prop_name}_mat", "pbrMetallicRoughness": {"baseColorFactor": rgba, "metallicFactor": 0.05, "roughnessFactor": 0.82}}],
        "meshes": [mesh_def],
        "buffers": [{"byteLength": len(bin_blob)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    write_glb(path, gltf, bin_blob)


def generate_hair_and_facial_hair():
    """Generate shared head-socket hair style & male facial hair GLBs in adult `head` local space."""
    if HAIR_DIR.exists():
        shutil.rmtree(HAIR_DIR)
    HAIR_DIR.mkdir(parents=True, exist_ok=True)
    hw, hh, hd = 0.17, 0.21, 0.19
    cy, cz = 0.0945, 0.01
    top_y = cy + hh * 0.50
    hair_rgba = [0.24, 0.18, 0.14, 1.0]
    stubble_rgba = [0.46, 0.39, 0.34, 1.0]
    w_outer = hw + 0.022
    d_outer = hd + 0.022

    # 6 shared hair styles (with `hair_length` morph target)
    hair_styles = {
        "straight": (
            [
                ([0.0, top_y + 0.014, cz], [w_outer, 0.036, d_outer], None),
                ([0.0, cy + hh * 0.06, cz - d_outer * 0.50 - 0.012], [w_outer, hh * 0.92, 0.032], None),
                ([w_outer * 0.50 + 0.004, cy + hh * 0.08, cz - 0.015], [0.024, hh * 0.80, d_outer * 0.58], None),
                ([-(w_outer * 0.50 + 0.004), cy + hh * 0.08, cz - 0.015], [0.024, hh * 0.80, d_outer * 0.58], None),
            ],
            ["hair_top", "hair_back", "hair_side", "hair_side"],
        ),
        "semibald": (
            [
                # Exposed bald crown: only side temple bands + lower back horseshoe fringe
                ([w_outer * 0.50 + 0.005, cy - hh * 0.04, cz - 0.025], [0.026, hh * 0.42, d_outer * 0.58], None),
                ([-(w_outer * 0.50 + 0.005), cy - hh * 0.04, cz - 0.025], [0.026, hh * 0.42, d_outer * 0.58], None),
                ([0.0, cy - hh * 0.08, cz - d_outer * 0.50 - 0.010], [w_outer + 0.010, hh * 0.44, 0.030], None),
            ],
            ["hair_fringe", "hair_fringe", "hair_fringe"],
        ),
        "ponytail": (
            [
                ([0.0, top_y + 0.012, cz], [w_outer, 0.032, d_outer], None),
                ([0.0, cy + hh * 0.14, cz - d_outer * 0.50 - 0.008], [w_outer * 0.96, hh * 0.72, 0.026], None),
                ([0.0, cy + hh * 0.02, cz - d_outer * 0.50 - 0.038], [0.056, 0.040, 0.040], None),
                ([0.0, cy - hh * 0.36, cz - d_outer * 0.50 - 0.050], [0.052, 0.15, 0.048], None),
            ],
            ["hair_top", "hair_top", "hair_top", "hair_tail"],
        ),
        "twintails": (
            [
                ([0.0, top_y + 0.006, cz - 0.025], [w_outer * 0.98, 0.085, d_outer * 0.88], None),
                ([0.0, cy + hh * 0.28, cz + 0.025], [w_outer * 0.78, 0.05, 0.035], None),
                ([w_outer * 0.46, cy + hh * 0.15, cz - 0.045], [0.055, 0.055, 0.07], None),
                ([-w_outer * 0.46, cy + hh * 0.15, cz - 0.045], [0.055, 0.055, 0.07], None),
                ([w_outer * 0.48, cy - 0.015, cz - 0.075], [0.070, 0.11, 0.078], None),
                ([w_outer * 0.58, cy - 0.105, cz - 0.090], [0.075, 0.12, 0.080], None),
                ([w_outer * 0.43, cy - 0.195, cz - 0.060], [0.062, 0.09, 0.070], None),
                ([-w_outer * 0.48, cy - 0.015, cz - 0.075], [0.070, 0.11, 0.078], None),
                ([-w_outer * 0.58, cy - 0.105, cz - 0.090], [0.075, 0.12, 0.080], None),
                ([-w_outer * 0.43, cy - 0.195, cz - 0.060], [0.062, 0.09, 0.070], None),
            ],
            ["hair_top", "hair_fringe", "hair_tie", "hair_tie", "hair_tail", "hair_tail", "hair_tail", "hair_tail", "hair_tail", "hair_tail"],
        ),
        "afro": (
            [
                ([0.0, top_y + 0.035, cz - 0.055], [hw + 0.10, 0.16, hd + 0.01], None),
                ([0.0, cy + 0.085, cz - 0.072], [hw + 0.12, 0.17, 0.17], None),
                ([0.0, cy + 0.125, cz + 0.025], [hw + 0.06, 0.075, 0.055], None),
                ([hw * 0.50 + 0.035, cy + 0.055, cz - 0.060], [0.07, hh * 0.66, 0.15], None),
                ([-(hw * 0.50 + 0.035), cy + 0.055, cz - 0.060], [0.07, hh * 0.66, 0.15], None),
            ],
            ["hair_puff", "hair_puff", "hair_puff", "hair_puff", "hair_puff"],
        ),
        "curly": (
            [
                ([0.0, top_y + 0.028, cz], [w_outer + 0.036, 0.058, d_outer + 0.028], None),
                ([w_outer * 0.50 + 0.018, cy + 0.035, cz - 0.015], [0.048, hh * 0.72, 0.078], None),
                ([-(w_outer * 0.50 + 0.018), cy + 0.035, cz - 0.015], [0.048, hh * 0.72, 0.078], None),
                ([0.0, cy + 0.015, cz - d_outer * 0.50 - 0.022], [w_outer + 0.042, hh * 0.78, 0.062], None),
            ],
            ["hair_top", "hair_curl", "hair_curl", "hair_curl"],
        ),
    }

    hair_map = {}
    for style_id, (boxes, tags) in hair_styles.items():
        rel = f"hair/hair_{style_id}.glb"
        build_rigid_prop_glb(
            OUT_DIR / rel, f"Hair_{style_id}", boxes, hair_rgba,
            {"schema": 1, "kind": "prop", "socket": "hair", "style": style_id, "offset_m": [0.0, 0.0, 0.0], "rot_deg": [0.0, 0.0, 0.0]},
            morph_targets=["hair_length"], box_tags=tags, mat_name="hair",
        )
        hair_map[style_id] = f"models/canonical/{rel}"

    # 4 male facial hair styles (adult `head` local space, face at +Z = cz + hd*0.50 = 0.105)
    face_z = cz + hd * 0.50
    facial_styles = {
        "light_stubble": (
            [
                ([0.0, 0.022, face_z + 0.002], [hw * 0.88, 0.060, 0.008], None),
                ([0.0, 0.048, face_z + 0.002], [hw * 0.54, 0.016, 0.008], None),
            ],
            stubble_rgba,
        ),
        "mustache": (
            [
                ([0.0, 0.050, face_z + 0.008], [0.096, 0.022, 0.018], None),
                ([0.048, 0.044, face_z + 0.006], [0.018, 0.022, 0.016], None),
                ([-0.048, 0.044, face_z + 0.006], [0.018, 0.022, 0.016], None),
            ],
            hair_rgba,
        ),
        "goatee": (
            [
                ([0.0, 0.050, face_z + 0.008], [0.088, 0.020, 0.016], None),
                ([0.036, 0.028, face_z + 0.007], [0.016, 0.042, 0.015], None),
                ([-0.036, 0.028, face_z + 0.007], [0.016, 0.042, 0.015], None),
                ([0.0, 0.004, face_z + 0.006], [0.084, 0.030, 0.020], None),
            ],
            hair_rgba,
        ),
        "chin": (
            [
                ([0.0, -0.006, face_z + 0.005], [0.072, 0.044, 0.024], None),
                ([0.0, -0.026, face_z + 0.008], [0.052, 0.028, 0.022], None),
            ],
            hair_rgba,
        ),
    }

    facial_map = {}
    for style_id, (boxes, rgba) in facial_styles.items():
        rel = f"hair/facial_{style_id}.glb"
        build_rigid_prop_glb(
            OUT_DIR / rel, f"FacialHair_{style_id}", boxes, rgba,
            {"schema": 1, "kind": "prop", "socket": "facial_hair", "style": style_id, "offset_m": [0.0, 0.0, 0.0], "rot_deg": [0.0, 0.0, 0.0]},
            mat_name="hair_stubble" if style_id == "light_stubble" else "hair",
        )
        facial_map[style_id] = f"models/canonical/{rel}"

    return hair_map, facial_map


def generate_noses():
    """Generate 6 shared nose GLBs in adult `head` local space (face at +Z = 0.105)."""
    if FACE_DIR.exists():
        shutil.rmtree(FACE_DIR)
    FACE_DIR.mkdir(parents=True, exist_ok=True)
    face_z = 0.105
    skin_rgba = [0.80, 0.74, 0.68, 1.0]

    noses = {
        "straight": [
            ([0.0, 0.092, face_z + 0.013], [0.026, 0.048, 0.026], None),
            ([0.0, 0.072, face_z + 0.016], [0.032, 0.016, 0.022], None),
        ],
        "button": [
            ([0.0, 0.085, face_z + 0.011], [0.024, 0.026, 0.022], None),
            ([0.0, 0.079, face_z + 0.016], [0.030, 0.015, 0.018], None),
        ],
        "wide": [
            ([0.0, 0.090, face_z + 0.012], [0.036, 0.042, 0.024], None),
            ([0.0, 0.073, face_z + 0.015], [0.056, 0.018, 0.024], None),
        ],
        "long": [
            ([0.0, 0.092, face_z + 0.019], [0.022, 0.062, 0.038], None),
            ([0.0, 0.063, face_z + 0.025], [0.026, 0.018, 0.028], None),
        ],
        "aquiline": [
            ([0.0, 0.100, face_z + 0.018], [0.024, 0.028, 0.036], None),
            ([0.0, 0.082, face_z + 0.023], [0.024, 0.028, 0.040], None),
            ([0.0, 0.067, face_z + 0.018], [0.028, 0.016, 0.030], None),
        ],
        "flat": [
            ([0.0, 0.088, face_z + 0.006], [0.034, 0.038, 0.012], None),
            ([0.0, 0.074, face_z + 0.008], [0.046, 0.014, 0.014], None),
        ],
    }

    nose_map = {}
    for style_id, boxes in noses.items():
        rel = f"face/nose_{style_id}.glb"
        build_rigid_prop_glb(
            OUT_DIR / rel, f"Nose_{style_id}", boxes, skin_rgba,
            {"schema": 1, "kind": "prop", "socket": "nose", "style": style_id, "offset_m": [0.0, 0.0, 0.0], "rot_deg": [0.0, 0.0, 0.0]},
            mat_name="skin",
        )
        nose_map[style_id] = f"models/canonical/{rel}"
    return nose_map


def build_multi_prim_prop_glb(path: Path, prop_name: str, primitives: list, extras_tag: dict, morph_targets=None, mat_names=None):
    """Write a rigid prop GLB with multiple material primitives and optional shared morph targets.
    Each entry in `primitives` is `(boxes, rgba, box_tags)`.
    """
    chunks = []
    accessors = []
    materials = []
    out_prims = []

    for m_idx, (boxes, rgba, box_tags) in enumerate(primitives):
        verts, norms, uvs, _, _, indices = merge_boxes(boxes)
        attrs = {}
        for attr_name, arr, ct, ty, mm in [
            ("POSITION", verts, 5126, "VEC3", True),
            ("NORMAL", norms, 5126, "VEC3", False),
            ("TEXCOORD_0", uvs, 5126, "VEC2", False),
        ]:
            bv_idx = len(chunks)
            chunks.append(arr.tobytes())
            acc = {"bufferView": bv_idx, "componentType": ct, "count": len(arr), "type": ty}
            if mm:
                acc["min"] = arr.min(axis=0).tolist()
                acc["max"] = arr.max(axis=0).tolist()
            attrs[attr_name] = len(accessors)
            accessors.append(acc)
        bv_idx = len(chunks)
        chunks.append(indices.tobytes())
        idx_acc = len(accessors)
        accessors.append({"bufferView": bv_idx, "componentType": 5123, "count": len(indices), "type": "SCALAR"})

        prim = {"attributes": attrs, "indices": idx_acc, "material": m_idx}
        if morph_targets:
            targets = []
            for d_arr in morph_deltas_for(boxes, verts, morph_targets, box_tags):
                bv_idx = len(chunks)
                chunks.append(d_arr.tobytes())
                t_acc = len(accessors)
                accessors.append({
                    "bufferView": bv_idx, "componentType": 5126, "count": len(d_arr), "type": "VEC3",
                    "min": d_arr.min(axis=0).tolist(), "max": d_arr.max(axis=0).tolist(),
                })
                targets.append({"POSITION": t_acc})
            prim["targets"] = targets
        out_prims.append(prim)
        mname = mat_names[m_idx] if mat_names else f"{prop_name}_mat{m_idx}"
        materials.append({"name": mname, "pbrMetallicRoughness": {"baseColorFactor": rgba, "metallicFactor": 0.02, "roughnessFactor": 0.78}})

    views, offset = [], 0
    for c in chunks:
        c_padded = pad4(c)
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(c)})
        offset += len(c_padded)
    bin_blob = b"".join(pad4(c) for c in chunks)

    mesh_def = {"name": prop_name, "primitives": out_prims}
    if morph_targets:
        mesh_def["weights"] = [0.0] * len(morph_targets)
        mesh_def["extras"] = {"targetNames": list(morph_targets)}

    gltf = {
        "asset": {"version": "2.0", "generator": "il-teatrino gen_canonical_v1.py"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [0], "extras": {"il_teatrino": extras_tag}}],
        "nodes": [{"name": prop_name, "mesh": 0, "extras": {"il_teatrino": extras_tag}}],
        "materials": materials,
        "meshes": [mesh_def],
        "buffers": [{"byteLength": len(bin_blob)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    write_glb(path, gltf, bin_blob)


def generate_eyes_mouth_brows_fx():
    """Generate 6 eye styles, 5 mouth styles, linked eyebrows, and 3 optional facial FX GLBs."""
    FACE_DIR.mkdir(parents=True, exist_ok=True)
    face_z = 0.105
    skin_rgba = [0.84, 0.78, 0.72, 1.0]
    white_rgba = [0.96, 0.96, 0.98, 1.0]
    iris_rgba = [0.16, 0.24, 0.36, 1.0]
    lash_rgba = [0.10, 0.08, 0.07, 1.0]
    lip_rgba = [0.68, 0.34, 0.32, 1.0]
    cavity_rgba = [0.22, 0.06, 0.08, 1.0]
    brow_rgba = [0.22, 0.16, 0.12, 1.0]

    def make_eye_prims(ex, ey, w, h, iw, ih, lash_h, lid_h):
        sclera = [([ex, ey, face_z + 0.002], [w, h, 0.006], None), ([-ex, ey, face_z + 0.002], [w, h, 0.006], None)]
        iris = [([ex, ey, face_z + 0.0045], [iw, ih, 0.005], None), ([-ex, ey, face_z + 0.0045], [iw, ih, 0.005], None)]
        lids = [
            ([ex, ey + h * 0.42, face_z + 0.0065], [w + 0.004, lid_h, 0.005], None),
            ([-ex, ey + h * 0.42, face_z + 0.0065], [w + 0.004, lid_h, 0.005], None),
            ([ex, ey - h * 0.45, face_z + 0.0065], [w + 0.004, lid_h * 0.7, 0.005], None),
            ([-ex, ey - h * 0.45, face_z + 0.0065], [w + 0.004, lid_h * 0.7, 0.005], None),
        ]
        lashes = [
            ([ex, ey + h * 0.50, face_z + 0.0085], [w + 0.005, lash_h, 0.004], None),
            ([-ex, ey + h * 0.50, face_z + 0.0085], [w + 0.005, lash_h, 0.004], None),
        ]
        return [
            (sclera, white_rgba, ["sclera", "sclera"]),
            (iris, iris_rgba, ["iris", "iris"]),
            (lids, skin_rgba, ["lid_upper", "lid_upper", "lid_lower", "lid_lower"]),
            (lashes, lash_rgba, ["lash_upper", "lash_upper"]),
        ]

    eye_specs = {
        "standard": (0.038, 0.118, 0.034, 0.022, 0.015, 0.016, 0.004, 0.007),
        "anime_big": (0.039, 0.118, 0.042, 0.040, 0.026, 0.030, 0.006, 0.012),
        "almond_asian": (0.039, 0.119, 0.038, 0.014, 0.014, 0.011, 0.004, 0.006),
        "comic": (0.037, 0.120, 0.040, 0.034, 0.012, 0.014, 0.005, 0.010),
        "bored": (0.038, 0.118, 0.036, 0.020, 0.015, 0.013, 0.005, 0.012),
        "round": (0.038, 0.118, 0.030, 0.028, 0.016, 0.018, 0.004, 0.009),
    }
    eye_map = {}
    for style_id, args in eye_specs.items():
        rel = f"face/eyes_{style_id}.glb"
        build_multi_prim_prop_glb(
            OUT_DIR / rel, f"Eyes_{style_id}", make_eye_prims(*args),
            {"schema": 1, "kind": "prop", "socket": "eyes", "style": style_id, "offset_m": [0.0, 0.0, 0.0], "rot_deg": [0.0, 0.0, 0.0]},
            morph_targets=EYE_EXPR_MORPHS, mat_names=["eye_sclera", "eye_iris", "skin", "eye_lash"],
        )
        eye_map[style_id] = f"models/canonical/{rel}"

    # 5 mouth / lip styles
    def make_mouth_prims(mw, lh, my=0.036):
        lips = [
            ([0.0, my + lh * 0.55, face_z + 0.004], [mw * 0.72, lh, 0.006], None),
            ([0.0, my - lh * 0.55, face_z + 0.004], [mw * 0.72, lh, 0.006], None),
            ([mw * 0.44, my, face_z + 0.004], [mw * 0.22, lh * 0.9, 0.006], None),
            ([-mw * 0.44, my, face_z + 0.004], [mw * 0.22, lh * 0.9, 0.006], None),
        ]
        cavity = [([0.0, my, face_z + 0.002], [mw * 0.72, lh * 0.6, 0.005], None)]
        return [
            (lips, lip_rgba, ["lip_up", "lip_lo", "lip_l", "lip_r"]),
            (cavity, cavity_rgba, ["cavity"]),
        ]

    mouth_specs = {
        "standard": (0.048, 0.008),
        "full": (0.052, 0.013),
        "thin": (0.050, 0.005),
        "small_anime": (0.028, 0.006),
        "comic": (0.068, 0.009),
    }
    mouth_map = {}
    for style_id, args in mouth_specs.items():
        rel = f"face/mouth_{style_id}.glb"
        build_multi_prim_prop_glb(
            OUT_DIR / rel, f"Mouth_{style_id}", make_mouth_prims(*args),
            {"schema": 1, "kind": "prop", "socket": "mouth", "style": style_id, "offset_m": [0.0, 0.0, 0.0], "rot_deg": [0.0, 0.0, 0.0]},
            morph_targets=MOUTH_EXPR_MORPHS, mat_names=["lips", "mouth_cavity"],
        )
        mouth_map[style_id] = f"models/canonical/{rel}"

    # Shared linked eyebrows
    brow_boxes = [
        ([0.028, 0.145, face_z + 0.006], [0.022, 0.007, 0.006], None),
        ([0.048, 0.145, face_z + 0.006], [0.020, 0.007, 0.006], None),
        ([-0.028, 0.145, face_z + 0.006], [0.022, 0.007, 0.006], None),
        ([-0.048, 0.145, face_z + 0.006], [0.020, 0.007, 0.006], None),
    ]
    brows_rel = "face/eyebrows.glb"
    build_rigid_prop_glb(
        OUT_DIR / brows_rel, "Eyebrows", brow_boxes, brow_rgba,
        {"schema": 1, "kind": "prop", "socket": "eyebrows", "offset_m": [0.0, 0.0, 0.0], "rot_deg": [0.0, 0.0, 0.0]},
        morph_targets=BROW_EXPR_MORPHS, box_tags=["brow_in", "brow_out", "brow_in", "brow_out"], mat_name="hair",
    )

    # Optional facial FX: blush, tears, sweat
    fx_specs = {
        "blush": (
            [([0.050, 0.086, face_z + 0.003], [0.032, 0.016, 0.004], None), ([-0.050, 0.086, face_z + 0.003], [0.032, 0.016, 0.004], None)],
            [0.92, 0.45, 0.48, 1.0],
        ),
        "tears": (
            [
                ([0.038, 0.098, face_z + 0.005], [0.018, 0.008, 0.005], None),
                ([-0.038, 0.098, face_z + 0.005], [0.018, 0.008, 0.005], None),
                ([0.040, 0.072, face_z + 0.005], [0.008, 0.046, 0.005], None),
                ([-0.040, 0.072, face_z + 0.005], [0.008, 0.046, 0.005], None),
            ],
            [0.42, 0.78, 0.96, 1.0],
        ),
        "sweat": (
            [
                ([0.068, 0.148, face_z + 0.002], [0.014, 0.022, 0.010], None),
                ([0.068, 0.132, face_z + 0.003], [0.020, 0.016, 0.012], None),
            ],
            [0.55, 0.86, 0.98, 1.0],
        ),
    }
    fx_map = {}
    for fx_id, (boxes, rgba) in fx_specs.items():
        rel = f"face/fx_{fx_id}.glb"
        build_rigid_prop_glb(
            OUT_DIR / rel, f"FaceFX_{fx_id}", boxes, rgba,
            {"schema": 1, "kind": "prop", "socket": f"fx_{fx_id}", "offset_m": [0.0, 0.0, 0.0], "rot_deg": [0.0, 0.0, 0.0]},
        )
        fx_map[fx_id] = f"models/canonical/{rel}"

    return eye_map, mouth_map, f"models/canonical/{brows_rel}", fx_map


def main():
    if ARCH_DIR.exists():
        shutil.rmtree(ARCH_DIR)
    hp_dir = OUT_DIR / "highpoly"
    if hp_dir.exists():
        shutil.rmtree(hp_dir)
    mg_dir = OUT_DIR / "midground"
    if mg_dir.exists():
        shutil.rmtree(mg_dir)
    from tools.generators import gen_highpoly_v1
    from tools.generators import gen_midground_v1
    skin_tex_map = generate_skin_textures()
    matte_png = gen_highpoly_v1.generate_mannequin_matte_texture(TEX_DIR)
    skin_tex_map["mannequin_matte"] = "models/canonical/textures/skin_mannequin_matte.png"
    mg_skin_png = gen_midground_v1.generate_human_midground_texture(TEX_DIR)
    skin_tex_map["human_midground"] = "models/canonical/textures/skin_human_midground.png"
    default_skin_png = (TEX_DIR / "skin_default.png").read_bytes()
    adult = _BY_ID["adult"]
    hp_helpers = {
        "ADULT": adult,
        "ADULT_RIG": compute_rig(adult),
        "FACE_MORPH_TARGETS": FACE_MORPH_TARGETS,
        "BODY_REGIONS": BODY_REGIONS,
        "REGION_UV_RECT": REGION_UV_RECT,
        "JOINT_ORDER": JOINT_ORDER,
        "JOINT_INDEX": JOINT_INDEX,
        "make_ibms": make_ibms,
        "make_joint_nodes": make_joint_nodes,
        "_morph_scales": _morph_scales,
        "morph_box": morph_box,
        "EYE_EXPR_MORPHS": EYE_EXPR_MORPHS,
        "MOUTH_EXPR_MORPHS": MOUTH_EXPR_MORPHS,
        "BROW_EXPR_MORPHS": BROW_EXPR_MORPHS,
        "pad4": pad4,
        "write_glb": write_glb,
    }
    catalog_entries = []
    for spec in ARCHETYPES:
        rig = compute_rig(spec)
        wp = rig["world_pos"]
        with_morphs = spec.id in MORPH_ENABLED_IDS
        sex = "female" if spec.category == "female" else "male"
        morph_targets = (FEMALE_MORPH_TARGETS if sex == "female" else SHARED_MORPH_TARGETS) if with_morphs else None
        base_tag = {
            "schema": 1,
            "kind": "canonical_humanoid",
            "skeleton": "il_teatrino_humanoid_v1",
            "archetype": spec.id,
            "category": spec.category,
            "sex": sex,
            "rest_pose": "t_pose",
            "units": "meters",
            "facing": "+Z",
            "height_m": rig["height_m"],
            "hip_height_m": rig["hip_height_m"],
            "head_size_m": rig["head_size_m"],
            "head_scale": rig["head_scale"],
            "prop_scale": rig["prop_scale"],
            "supports_height_weight": with_morphs,
            "bone_naming": "crosswalk",
            "slots": ["top", "bottom"],
            "sockets": rig["sockets"],
            "body_mask_groups": ["torso", "upper_arms", "lower_arms", "upper_legs", "lower_legs", "feet"],
        }
        if morph_targets:
            base_tag["morph_targets"] = list(morph_targets)
            base_tag["height_presets"] = dict(HEIGHT_PRESETS)

        if spec.id == "adult":
            body_rel = "il_teatrino_humanoid_v1.glb"
            lod1_rel = "il_teatrino_humanoid_v1_lod1.glb"
            lod2_rel = "il_teatrino_humanoid_v1_lod2.glb"
            g_rel_prefix = ""
            entry_id = "mannequin"
        else:
            body_rel = f"archetypes/body_{spec.id}.glb"
            lod1_rel = f"archetypes/body_{spec.id}_lod1.glb"
            lod2_rel = f"archetypes/body_{spec.id}_lod2.glb"
            g_rel_prefix = f"archetypes/garments/{spec.id}/"
            entry_id = spec.id

        lod0_tag = dict(base_tag, lod=0)
        lod1_tag = dict(base_tag, lod=1)
        lod2_tag = dict(base_tag, lod=2, kind="billboard")

        lod0_verts = build_smooth_body_glb(
            OUT_DIR / body_rel, spec, rig, lod0_tag,
            morph_targets=morph_targets, default_skin_png=default_skin_png,
        )
        build_multi_region_body_glb(
            OUT_DIR / lod1_rel, wp, rig["body_boxes"], spec.body_rgba, lod1_tag,
            morph_targets=morph_targets, body_tags=rig["body_tags"], default_skin_png=default_skin_png,
        )
        lod1_verts = len(rig["body_boxes"]) * 24
        lod2_verts = build_lod2_billboard_glb(OUT_DIR / lod2_rel, spec, rig, lod2_tag)

        garments = {
            "tunic": f"{g_rel_prefix}garment_top_tunic.glb",
            "jacket": f"{g_rel_prefix}garment_top_jacket.glb",
            "shorts": f"{g_rel_prefix}garment_bottom_shorts.glb",
            "trousers": f"{g_rel_prefix}garment_bottom_trousers.glb",
        }
        build_smooth_garment_glb(
            OUT_DIR / garments["tunic"], "GarmentTopTunic", spec, rig, "tunic", [0.17, 0.36, 0.52, 1.0],
            {"schema": 1, "kind": "garment", "skeleton": "il_teatrino_humanoid_v1", "archetype": spec.id, "slot": "top", "variant": "tunic", "hide_body_regions": ["torso"]},
            morph_targets=morph_targets, mat_name="garment_top",
        )
        build_smooth_garment_glb(
            OUT_DIR / garments["jacket"], "GarmentTopJacket", spec, rig, "jacket", [0.62, 0.16, 0.17, 1.0],
            {"schema": 1, "kind": "garment", "skeleton": "il_teatrino_humanoid_v1", "archetype": spec.id, "slot": "top", "variant": "jacket", "hide_body_regions": ["torso", "upper_arms"]},
            morph_targets=morph_targets, mat_name="garment_top",
        )
        build_smooth_garment_glb(
            OUT_DIR / garments["shorts"], "GarmentBottomShorts", spec, rig, "shorts", [0.69, 0.55, 0.34, 1.0],
            {"schema": 1, "kind": "garment", "skeleton": "il_teatrino_humanoid_v1", "archetype": spec.id, "slot": "bottom", "variant": "shorts", "hide_body_regions": ["upper_legs"]},
            morph_targets=morph_targets, mat_name="garment_bottom",
        )
        build_smooth_garment_glb(
            OUT_DIR / garments["trousers"], "GarmentBottomTrousers", spec, rig, "trousers", [0.18, 0.20, 0.23, 1.0],
            {"schema": 1, "kind": "garment", "skeleton": "il_teatrino_humanoid_v1", "archetype": spec.id, "slot": "bottom", "variant": "trousers", "hide_body_regions": ["upper_legs", "lower_legs"]},
            morph_targets=morph_targets, mat_name="garment_bottom",
        )

        hp_pkg = gen_highpoly_v1.generate_archetype_highpoly(
            OUT_DIR, spec, rig, base_tag, morph_targets, matte_png, hp_helpers
        )
        mg_pkg = gen_midground_v1.generate_archetype_midground(
            OUT_DIR, spec, rig, base_tag, morph_targets, mg_skin_png, hp_helpers
        )

        entry = {
            "id": entry_id,
            "label": spec.label,
            "category": spec.category,
            "sex": sex,
            "archetype": spec.id,
            "path": f"models/canonical/{body_rel}",
            "lods": {
                "lod0": f"models/canonical/{body_rel}",
                "lod1": f"models/canonical/{lod1_rel}",
                "lod2": f"models/canonical/{lod2_rel}",
            },
            "lod_vertices": {
                "lod0": lod0_verts,
                "lod1": lod1_verts,
                "lod2": lod2_verts,
            },
            "packages": {
                "lowpoly": {
                    "lods": {
                        "lod0": f"models/canonical/{body_rel}",
                        "lod1": f"models/canonical/{lod1_rel}",
                        "lod2": f"models/canonical/{lod2_rel}",
                    },
                    "lod_vertices": {
                        "lod0": lod0_verts,
                        "lod1": lod1_verts,
                        "lod2": lod2_verts,
                    },
                },
                "highpoly": hp_pkg,
                "midground": mg_pkg,
            },
            "height_m": rig["height_m"],
            "hip_height_m": rig["hip_height_m"],
            "head_size_m": rig["head_size_m"],
            "prop_scale": rig["prop_scale"],
            "supports_height_weight": with_morphs,
            "garments": {k: f"models/canonical/{v}" for k, v in garments.items()},
            "sockets": rig["sockets"],
        }
        if morph_targets:
            entry["morph_targets"] = list(morph_targets)
            entry["height_presets"] = dict(HEIGHT_PRESETS)
        catalog_entries.append(entry)
        hpv = hp_pkg["lod_vertices"]
        mgv = mg_pkg["lod_vertices"]
        print(
            f"  [{spec.category:9s}] {spec.id:16s} h={rig['height_m']:.2f}m "
            f"LP={lod0_verts}/{lod1_verts}/{lod2_verts}v "
            f"HP={hpv['lod0']}/{hpv['lod1']}/{hpv['lod2']}v "
            f"MG={mgv['lod0']}/{mgv['lod1']}/{mgv['lod2']}v "
            f"min_y={rig['min_y']:.4f}"
        )

    # Rigid prop (shared across all archetypes, scaled by prop_scale at socket time)
    baton_boxes = [
        ([0.0, 0.0, 0.16], [0.03, 0.03, 0.36], None),
        ([0.0, 0.0, 0.36], [0.045, 0.045, 0.05], None),
    ]
    build_rigid_prop_glb(
        OUT_DIR / "prop_baton.glb", "PropBaton", baton_boxes, [0.85, 0.68, 0.24, 1.0],
        {"schema": 1, "kind": "prop", "socket": "hand_r", "offset_m": [0.0, 0.0, 0.04], "rot_deg": [0.0, 0.0, 0.0]},
    )

    # Imported canonical meshes use different body proportions and are not
    # fitted to the mannequin garment meshes. Keep them garment-free until
    # dedicated refits exist, rather than exposing visibly colliding clothes.
    adult_sockets = catalog_entries[0]["sockets"]
    for imp_id, imp_label, imp_file in [
        ("animated_human", "Animated Human (CC0)", "canonical_animated_human.glb"),
        ("cesium_man", "CesiumMan (CC-BY)", "canonical_cesium_man.glb"),
        ("rigged_figure", "RiggedFigure (CC-BY)", "canonical_rigged_figure.glb"),
        ("suit_full", "Business Suit Full", "canonical_suit_full.glb"),
        ("suit_body", "Business Suit Body", "canonical_suit_body.glb"),
    ]:
        if (OUT_DIR / imp_file).exists():
            catalog_entries.append({
                "id": imp_id,
                "label": imp_label,
                "category": "imported",
                "archetype": "adult",
                "path": f"models/canonical/{imp_file}",
                "lods": {"lod0": f"models/canonical/{imp_file}"},
                "height_m": 1.72,
                "hip_height_m": 0.92,
                "head_size_m": 0.22,
                "prop_scale": 1.0,
                "sockets": dict(adult_sockets),
            })

    # Shared hair styles, male facial hair, noses, eyes, mouths, eyebrows, and FX (socketed to `head` with `head_scale`)
    hair_map, facial_map = generate_hair_and_facial_hair()
    nose_map = generate_noses()
    eye_map, mouth_map, eyebrows_path, fx_map = generate_eyes_mouth_brows_fx()
    hp_accessories = gen_highpoly_v1.generate_highpoly_accessories(OUT_DIR, hp_helpers)
    mg_accessories = gen_midground_v1.generate_midground_accessories(OUT_DIR, hp_helpers)

    expression_presets = {
        "neutral": {"eye": "open", "mouth": "neutral", "brow": "neutral", "blush": False, "tears": False, "sweat": False},
        "happy": {"eye": "eye_happy", "mouth": "mouth_smile", "brow": "brow_happy", "blush": False, "tears": False, "sweat": False},
        "sad": {"eye": "open", "mouth": "mouth_sad", "brow": "brow_sad", "blush": False, "tears": False, "sweat": False},
        "angry": {"eye": "open", "mouth": "mouth_shout", "brow": "brow_angry", "blush": False, "tears": False, "sweat": False},
        "surprised": {"eye": "eye_wide", "mouth": "mouth_open", "brow": "brow_surprised", "blush": False, "tears": False, "sweat": False},
        "sleepy": {"eye": "eye_sleepy", "mouth": "neutral", "brow": "brow_sleepy", "blush": False, "tears": False, "sweat": False},
        "crying": {"eye": "eye_crying", "mouth": "mouth_sad", "brow": "brow_sad", "blush": False, "tears": True, "sweat": False},
        "embarrassed": {"eye": "eye_closed", "mouth": "mouth_smile", "brow": "brow_sad", "blush": True, "tears": False, "sweat": True},
    }

    color_palettes = {
        "skin": ["#f0d6c6", "#d6c7b8", "#c49872", "#8d5e3c", "#6c4a36"],
        "hair": ["#1b1714", "#4a3222", "#d8b268", "#a63a24", "#2d5da8", "#7b3fa0", "#e6e8ec"],
        "eyes": ["#28446b", "#4a3520", "#3a7d44", "#5c7c99", "#8c3b7a", "#c97a2b"],
        "lips": ["#ad5752", "#c84654", "#9e4b62", "#d47d72", "#7a3b3e"],
        "garments": ["#2b5c85", "#9e292b", "#2e333b", "#486b4a", "#78538a", "#b08c57", "#d9d4cc"],
    }

    catalog = {
        "schema": 1,
        "skeleton": "il_teatrino_humanoid_v1",
        "default": "mannequin",
        "skin_textures": skin_tex_map,
        "color_palettes": color_palettes,
        "hair_styles": hair_map,
        "facial_hair": facial_map,
        "face_shapes": list(FACE_MORPH_TARGETS),
        "nose_styles": nose_map,
        "eye_styles": eye_map,
        "mouth_styles": mouth_map,
        "eyebrows": eyebrows_path,
        "face_fx": fx_map,
        "highpoly_accessories": hp_accessories,
        "midground_accessories": mg_accessories,
        "expression_presets": expression_presets,
        "entries": catalog_entries,
    }
    catalog_path = OUT_DIR / "catalog.json"
    catalog_path.write_text(json.dumps(catalog, indent=2) + "\n")
    print(f"Generated {len(ARCHETYPES)} archetypes, {len(hair_map)} hair, {len(facial_map)} facial, {len(nose_map)} noses, {len(eye_map)} eyes, {len(mouth_map)} mouths, eyebrows, {len(fx_map)} FX, and catalog.json ({len(catalog_entries)} entries)")


if __name__ == "__main__":
    main()
