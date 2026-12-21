#!/usr/bin/env python3
"""High-poly polished matte studio mannequin generator for `il_teatrino_humanoid_v1`.

Emits a dedicated `highpoly` package alongside the `lowpoly` package:
- `LOD0`: ~15k-20k verts, cubic-interpolated seamless anatomical sculpting,
  satin-matte PBR (`roughnessFactor=0.44`, `metallicFactor=0.02`),
  embedded `textures/skin_mannequin_matte.png` (2x2 atlas UVs).
- `LOD1`: ~4.5k-6k verts, same seamless anatomy at lower tessellation.
- `LOD2`: 4-vert alpha-masked 2D billboard card (`256x512` studio matte silhouette PNG).
- Smooth refitted garments (`tunic`, `jacket`, `shorts`, `trousers`) with exact 17-joint IBMs.
"""
import io
import math
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw


def generate_mannequin_matte_texture(tex_dir: Path) -> bytes:
    """Generate a 512x512 2x2-atlas alabaster/ivory-stone polished matte PNG."""
    tex_dir.mkdir(parents=True, exist_ok=True)
    size = 512
    arr = np.zeros((size, size, 3), dtype=np.float32)
    base_rgb = (236.0, 231.0, 224.0)
    sub_y = np.linspace(-1.0, 1.0, 256, dtype=np.float32)[:, None]
    sub_x = np.linspace(-1.0, 1.0, 256, dtype=np.float32)[None, :]
    # Subtle studio vertical + horizontal highlight
    grad = -sub_y * 10.0 - (sub_x ** 2) * 5.0
    for qy, qx in [(0, 0), (0, 256), (256, 0), (256, 256)]:
        arr[qy:qy + 256, qx:qx + 256, 0] = np.clip(base_rgb[0] + grad, 0, 255)
        arr[qy:qy + 256, qx:qx + 256, 1] = np.clip(base_rgb[1] + grad, 0, 255)
        arr[qy:qy + 256, qx:qx + 256, 2] = np.clip(base_rgb[2] + grad, 0, 255)
    out = tex_dir / "skin_mannequin_matte.png"
    Image.fromarray(arr.astype(np.uint8), mode="RGB").save(out)
    return out.read_bytes()


def sample_cubic_profile(ctrl_pts, n_samples):
    """Catmull-Rom cubic interpolation of a list of numeric tuples across `n_samples` rings."""
    pts = np.asarray(ctrl_pts, dtype=np.float64)
    m = len(pts)
    if m < 2 or n_samples <= m:
        return pts
    ts = np.linspace(0.0, m - 1, n_samples)
    out = np.zeros((n_samples, pts.shape[1]), dtype=np.float64)
    for k, u in enumerate(ts):
        i = min(int(math.floor(u)), m - 2)
        t = u - i
        p0 = pts[max(i - 1, 0)]
        p1 = pts[i]
        p2 = pts[i + 1]
        p3 = pts[min(i + 2, m - 1)]
        t2 = t * t
        t3 = t2 * t
        val = 0.5 * (
            (2.0 * p1)
            + (-p0 + p2) * t
            + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
            + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3
        )
        out[k] = val
    return out


def _axis_frame(axis: str):
    """Return right-handed (T, U, V) with U x V = T."""
    if axis == "+Y":
        return np.array([0, 1, 0], np.float32), np.array([0, 0, 1], np.float32), np.array([1, 0, 0], np.float32)
    if axis == "+X":
        return np.array([1, 0, 0], np.float32), np.array([0, 0, 1], np.float32), np.array([0, -1, 0], np.float32)
    if axis == "-X":
        return np.array([-1, 0, 0], np.float32), np.array([0, 0, 1], np.float32), np.array([0, 1, 0], np.float32)
    if axis == "+Z":
        return np.array([0, 0, 1], np.float32), np.array([0, 1, 0], np.float32), np.array([-1, 0, 0], np.float32)
    raise ValueError(f"Unsupported loft axis: {axis}")


def _encode_jw(jw, joint_index):
    items = [(joint_index[jn], float(w)) for jn, w in jw if w > 1e-6][:4]
    if not items:
        return [0, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]
    total = sum(w for _, w in items)
    return (
        [idx for idx, _ in items] + [0] * (4 - len(items)),
        [w / total for _, w in items] + [0.0] * (4 - len(items)),
    )


def make_loft_np(rings, axis, segs, uv_rect, joint_index, cap_bottom=True, cap_top=True):
    """Vectorized NumPy smooth-shaded, seam-welded loft builder."""
    T, U, V = _axis_frame(axis)
    u0, v0, u1, v1 = uv_rect
    n_rings = len(rings)
    stride = segs + 1

    theta = np.linspace(-math.pi, math.pi, stride, dtype=np.float32)
    sin_t = np.sin(theta)
    cos_t = np.cos(theta)
    uu = u0 + np.linspace(0.0, 1.0, stride, dtype=np.float32) * (u1 - u0)

    centers = np.array([r[0] for r in rings], dtype=np.float32)  # (R, 3)
    ru = np.array([max(float(r[1]), 1e-4) for r in rings], dtype=np.float32)[:, None]  # (R, 1)
    rv = np.array([max(float(r[2]), 1e-4) for r in rings], dtype=np.float32)[:, None]  # (R, 1)
    v_locs = np.array([float(r[3]) for r in rings], dtype=np.float32)

    du = sin_t[None, :] * rv  # (R, S+1) along V
    dv = cos_t[None, :] * ru  # (R, S+1) along U

    for r_idx, ring in enumerate(rings):
        if len(ring) > 5 and ring[5] is not None:
            du[r_idx], dv[r_idx] = ring[5](theta, du[r_idx], dv[r_idx])

    pts = (
        centers[:, None, :]
        + du[:, :, None] * V[None, None, :]
        + dv[:, :, None] * U[None, None, :]
    ).reshape(-1, 3)

    vv = v0 + (1.0 - v_locs) * (v1 - v0)
    uvs = np.empty((n_rings, stride, 2), dtype=np.float32)
    uvs[:, :, 0] = uu[None, :]
    uvs[:, :, 1] = vv[:, None]
    uvs = uvs.reshape(-1, 2)

    j_arr = np.empty((n_rings, stride, 4), dtype=np.uint16)
    w_arr = np.empty((n_rings, stride, 4), dtype=np.float32)
    for r_idx, ring in enumerate(rings):
        je, we = _encode_jw(ring[4], joint_index)
        j_arr[r_idx, :] = je
        w_arr[r_idx, :] = we
    j_arr = j_arr.reshape(-1, 4)
    w_arr = w_arr.reshape(-1, 4)

    rr = np.arange(n_rings - 1, dtype=np.uint32)[:, None]
    ss = np.arange(segs, dtype=np.uint32)[None, :]
    a = rr * stride + ss
    b = a + 1
    c = (rr + 1) * stride + ss
    d = c + 1
    t1 = np.stack([a, b, d], axis=-1)
    t2 = np.stack([a, d, c], axis=-1)
    idx_list = [t1.reshape(-1, 3), t2.reshape(-1, 3)]

    extra_pts, extra_uvs, extra_j, extra_w = [], [], [], []
    bot_pole = None
    top_pole = None
    if cap_bottom:
        bot_pole = len(pts)
        je, we = _encode_jw(rings[0][4], joint_index)
        extra_pts.append(centers[0])
        extra_uvs.append([0.5 * (u0 + u1), float(vv[0])])
        extra_j.append(je)
        extra_w.append(we)
        s_idx = np.arange(segs, dtype=np.uint32)
        idx_list.append(np.stack([np.full(segs, bot_pole, np.uint32), s_idx + 1, s_idx], axis=-1))
    if cap_top:
        top_pole = len(pts) + len(extra_pts)
        je, we = _encode_jw(rings[-1][4], joint_index)
        extra_pts.append(centers[-1])
        extra_uvs.append([0.5 * (u0 + u1), float(vv[-1])])
        extra_j.append(je)
        extra_w.append(we)
        base = (n_rings - 1) * stride
        s_idx = np.arange(segs, dtype=np.uint32)
        idx_list.append(np.stack([np.full(segs, top_pole, np.uint32), base + s_idx, base + s_idx + 1], axis=-1))

    if extra_pts:
        pts = np.concatenate([pts, np.array(extra_pts, np.float32)], axis=0)
        uvs = np.concatenate([uvs, np.array(extra_uvs, np.float32)], axis=0)
        j_arr = np.concatenate([j_arr, np.array(extra_j, np.uint16)], axis=0)
        w_arr = np.concatenate([w_arr, np.array(extra_w, np.float32)], axis=0)

    tris = np.concatenate(idx_list, axis=0)
    norms = np.zeros_like(pts)
    p0 = pts[tris[:, 0]]
    p1 = pts[tris[:, 1]]
    p2 = pts[tris[:, 2]]
    fn = np.cross(p1 - p0, p2 - p0)
    np.add.at(norms, tris[:, 0], fn)
    np.add.at(norms, tris[:, 1], fn)
    np.add.at(norms, tris[:, 2], fn)

    # Weld seam normals along back seam (s=0 and s=segs)
    i0 = np.arange(n_rings) * stride
    i1 = i0 + segs
    n_avg = norms[i0] + norms[i1]
    ln = np.linalg.norm(n_avg, axis=1, keepdims=True)
    ok = ln[:, 0] > 1e-8
    n_avg[ok] /= ln[ok]
    n_avg[~ok] = np.array([0.0, 0.0, -1.0], np.float32)
    norms[i0] = n_avg
    norms[i1] = n_avg

    lengths = np.linalg.norm(norms, axis=1, keepdims=True)
    safe = lengths[:, 0] > 1e-8
    norms[safe] /= lengths[safe]
    norms[~safe] = np.array([0.0, 1.0, 0.0], np.float32)
    if bot_pole is not None:
        norms[bot_pole] = -T
    if top_pole is not None:
        norms[top_pole] = T

    return pts, norms.astype(np.float32), uvs, j_arr, w_arr, tris.reshape(-1)


def merge_lofts_np(lofts, uv_rect, joint_index):
    vs, ns, uvs, js, ws, idxs = [], [], [], [], [], []
    offset = 0
    for rings, axis, segs, cap_b, cap_t in lofts:
        v, n, uv, j, w, idx = make_loft_np(rings, axis, segs, uv_rect, joint_index, cap_b, cap_t)
        vs.append(v)
        ns.append(n)
        uvs.append(uv)
        js.append(j)
        ws.append(w)
        idxs.append(idx + offset)
        offset += len(v)
    idx_all = np.concatenate(idxs, axis=0)
    idx_dtype = np.uint16 if offset < 65535 else np.uint32
    return (
        np.concatenate(vs, axis=0),
        np.concatenate(ns, axis=0),
        np.concatenate(uvs, axis=0),
        np.concatenate(js, axis=0),
        np.concatenate(ws, axis=0),
        idx_all.astype(idx_dtype),
    )


def make_mannequin_finger_hand(wrist_x, shoulder_y, chest_z, hand_len, hand_r, hand_d, sign, jname, detail):
    """Build sculpted studio-mannequin 5-finger hand with palm tilted ~38 deg so all digits read clearly from front/3-4."""
    axis = "+X" if sign > 0 else "-X"
    lofts = []

    # 1. Contoured palm
    n_palm = 9 if detail == "lod0" else 5
    s_palm = 14 if detail == "lod0" else 10
    p_len = hand_len * 0.56
    palm_ctrl = [
        (wrist_x - hand_r * 0.28, 0.56, 0.62),
        (wrist_x + p_len * 0.25, 0.72, 0.88),
        (wrist_x + p_len * 0.65, 0.66, 1.04),
        (wrist_x + p_len * 0.96, 0.54, 0.98),
        (wrist_x + p_len * 1.06, 0.28, 0.52),
    ]
    ps = sample_cubic_profile(palm_ctrl, n_palm)
    palm_rings = [
        ([sign * xx, shoulder_y - 0.004 * (i / max(n_palm - 1, 1)), chest_z], max(hand_r * rt, 0.002), max(hand_d * rd, 0.002), i / max(n_palm - 1, 1), [(jname, 1.0)])
        for i, (xx, rt, rd) in enumerate(ps)
    ]
    lofts.append((palm_rings, axis, s_palm, True, True))

    # 2. Opposing thumb (angled forward +Z and downward -Y for clear silhouette)
    n_th = 6 if detail == "lod0" else 4
    s_th = 10 if detail == "lod0" else 8
    th_r = max(hand_r * 0.24, 0.004)
    th_len = hand_len * 0.44
    th_rings = []
    for i in range(n_th):
        t = i / (n_th - 1)
        xx = sign * (wrist_x + p_len * 0.26 + th_len * 0.76 * t)
        yy = shoulder_y - th_len * 0.46 * t
        zz = chest_z + hand_d * 0.82 + th_len * 0.48 * t
        rr = th_r * (1.12 - 0.28 * t) * (0.45 if i == n_th - 1 else 1.0)
        th_rings.append(([xx, yy, zz], max(rr, 0.002), max(rr * 0.92, 0.002), t, [(jname, 1.0)]))
    lofts.append((th_rings, axis, s_th, True, True))

    # 3. Four fanned fingers tilted across Y and Z so every digit separates cleanly from front (+Z) and 3/4 views
    if detail == "lod0":
        tilt = math.radians(38.0)
        cos_t, sin_t = math.cos(tilt), math.sin(tilt)
        specs = [
            (0.68, 0.90, 0.19, 0.006),   # index
            (0.24, 1.00, 0.20, 0.008),   # middle
            (-0.20, 0.93, 0.19, 0.009),  # ring
            (-0.66, 0.76, 0.16, 0.010),  # pinky
        ]
        n_f, s_f = 6, 10
        f_base_x = wrist_x + p_len * 0.88
        for s_frac, len_s, r_s, curl in specs:
            fr = max(hand_d * r_s, 0.0035)
            fl = hand_len * 0.52 * len_s
            fan_off = s_frac * hand_d * 0.92
            dy_base = fan_off * sin_t
            dz_base = fan_off * cos_t
            rings = []
            for i in range(n_f):
                t = i / (n_f - 1)
                xx = sign * (f_base_x + fl * t)
                yy = shoulder_y + dy_base * (1.0 + 0.22 * t) - curl * (t ** 1.7)
                zz = chest_z + dz_base * (1.0 + 0.18 * t)
                rr = fr * (1.06 - 0.34 * t) * (0.42 if i == n_f - 1 else 1.0)
                rings.append(([xx, yy, zz], max(rr, 0.0018), max(rr * 0.94, 0.0018), t, [(jname, 1.0)]))
            lofts.append((rings, axis, s_f, True, True))
    else:
        f_base_x = wrist_x + p_len * 0.86
        for dy_f, dz_f, len_s in [(0.010, 0.018, 0.96), (-0.010, -0.016, 0.88)]:
            fl = hand_len * 0.46 * len_s
            rings = []
            for i in range(4):
                t = i / 3.0
                xx = sign * (f_base_x + fl * t)
                yy = shoulder_y + dy_f - 0.008 * (t ** 1.6)
                zz = chest_z + dz_f
                ry = max(hand_r * 0.28 * (1.0 - 0.28 * t), 0.002)
                rz = max(hand_d * 0.36 * (1.0 - 0.24 * t), 0.002)
                rings.append(([xx, yy, zz], ry, rz, t, [(jname, 1.0)]))
            lofts.append((rings, axis, 8, True, True))

    return lofts


def build_hp_regions(spec, rig, morph_scales_fn, detail="lod0", morph_mode=None, pad_torso=0.0, pad_limb=0.0):
    """Build seamless anatomical high-poly loft definitions for all 8 `body_*` regions."""
    wp = rig["world_pos"]
    m = morph_scales_fn(morph_mode)

    if detail == "lod0":
        s_core, s_limb, s_hand, s_foot = 40, 32, 24, 24
        n_head, n_torso, n_uarm, n_farm, n_hand, n_thigh, n_shin, n_foot = 32, 34, 22, 20, 14, 24, 24, 16
    else:  # lod1 (smooth mid)
        s_core, s_limb, s_hand, s_foot = 22, 18, 14, 14
        n_head, n_torso, n_uarm, n_farm, n_hand, n_thigh, n_shin, n_foot = 16, 18, 12, 11, 9, 13, 13, 10

    foot_y = spec.foot_h
    knee_y = float(wp["shin.L"][1])
    hip_y = float(wp["thigh.L"][1])
    pelvis_y = float(wp["pelvis"][1])
    spine_y = float(wp["spine"][1])
    chest_y = float(wp["chest"][1])
    shoulder_y = float(wp["upper_arm.L"][1])
    neck_y = float(wp["neck"][1])
    head_y = float(wp["head"][1])
    hip_x = float(wp["thigh.L"][0])
    shoulder_x = float(wp["upper_arm.L"][0])
    elbow_x = float(wp["forearm.L"][0])
    wrist_x = float(wp["hand.L"][0])

    # --- 1. body_head: seamless neck -> jaw -> cheek/face -> egg cranium ---
    head_center_y = head_y + spec.head_h * 0.45
    head_bot_y = head_center_y - spec.head_h * 0.50
    head_top_y = head_center_y + spec.head_h * 0.50
    head_cz = spec.head_z + 0.01
    hr_w = spec.head_w * 0.50
    hr_d = spec.head_d * 0.50
    nr_w = spec.neck_w * 0.50 * m["neck"]
    nr_d = spec.neck_d * 0.50 * m["neck"]

    # Control points: (y, z, rx, rz, w_head)
    head_ctrl = [
        (neck_y - 0.025, spec.neck_z, nr_w * 1.24, nr_d * 1.18, 0.0),
        (neck_y + spec.neck_h * 0.35, spec.neck_z, nr_w * 0.96, nr_d * 0.96, 0.1),
        (neck_y + spec.neck_h * 0.85, (spec.neck_z + head_cz) * 0.5, nr_w * 0.98, nr_d * 1.00, 0.5),
        (head_bot_y + m["chin_dy"], head_cz + m["chin_dz"] + m["subchin"] * 0.7, hr_w * 0.48 * m["head_w_jaw"], hr_d * 0.46 + m["subchin"] * 0.5, 1.0),
        (head_bot_y + spec.head_h * 0.10 + m["chin_dy"] * 0.4, head_cz + m["chin_dz"] * 0.4 + m["subchin"] * 0.4, hr_w * 0.76 * m["head_w_jaw"], hr_d * 0.80 + m["subchin"] * 0.4, 1.0),
        (head_bot_y + spec.head_h * 0.28, head_cz + 0.005, hr_w * 0.92 * m["head_w_mid"], hr_d * 0.95 * m["head_d_mid"], 1.0),
        (head_bot_y + spec.head_h * 0.48, head_cz + 0.006, hr_w * 1.00 * m["head_w_mid"], hr_d * 0.99 * m["head_d_mid"], 1.0),
        (head_bot_y + spec.head_h * 0.66, head_cz + 0.002, hr_w * 1.01 * m["head_w_up"], hr_d * 1.00, 1.0),
        (head_bot_y + spec.head_h * 0.84, head_cz - 0.006, hr_w * 0.86 * m["head_w_up"], hr_d * 0.88, 1.0),
        (head_bot_y + spec.head_h * 0.95, head_cz - 0.010, hr_w * 0.56 * m["head_w_up"], hr_d * 0.58, 1.0),
        (head_top_y + 0.004, head_cz - 0.010, hr_w * 0.12, hr_d * 0.12, 1.0),
    ]
    head_samples = sample_cubic_profile(head_ctrl, n_head)
    head_rings = []
    for i, (yy, zz, rx, rz, wh) in enumerate(head_samples):
        v_loc = i / (n_head - 1)
        wh = float(np.clip(wh, 0.0, 1.0))
        head_rings.append(([0.0, yy, zz], max(rx, 0.002), max(rz, 0.002), v_loc, [("head", wh), ("neck", 1.0 - wh)]))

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
        ears.append((rings, "+Y", s_core, True, True))

    # --- 2. body_torso: sculpted pelvis/glutes -> waist -> ribcage/bust -> shoulders ---
    pelv_rx = spec.pelvis_w * 0.50 * m["torso_w"] + pad_torso
    pelv_rz = spec.pelvis_d * 0.50 * m["torso_d"] + pad_torso
    waist_rx = spec.spine_w * 0.50 * m["waist_w"] + pad_torso
    waist_rz = spec.spine_d * 0.50 * m["waist_d"] + pad_torso
    chest_rx = spec.chest_w * 0.50 * m["chest_w"] + pad_torso
    chest_rz = spec.chest_d * 0.50 * m["chest_d"] + pad_torso
    belly_z = spec.belly_bulge_z + m["belly_z"]
    bust_z = spec.bust_z + (m["bust_add"] if spec.bust_z > 0.0 else 0.0)
    hump_z = spec.hump_dorsal_z

    def torso_shape(front_bust, back_hump, front_belly, glute):
        def fn(theta, du, dv):
            c = np.cos(theta)
            pos_c = np.maximum(c, 0.0)
            neg_c = np.maximum(-c, 0.0)
            if front_belly > 0.0:
                dv = dv + front_belly * (pos_c ** 1.5)
            if front_bust > 0.0:
                lobe = 0.40 + 0.60 * (np.sin(theta * 2.0) ** 2)
                dv = dv + front_bust * (pos_c ** 1.4) * lobe
            if back_hump > 0.0:
                dv = dv - back_hump * (neg_c ** 1.6)
            if glute > 0.0:
                globe = 0.35 + 0.65 * (np.sin(theta * 2.0) ** 2)
                dv = dv - glute * (neg_c ** 1.4) * globe
            return du, dv
        return fn

    t_bot = hip_y - spec.pelvis_h * 0.22
    t_top = neck_y + 0.018
    # (y, z, rx, rz, w_spine, w_chest, bust_f, hump_f, belly_f, glute_f)
    torso_ctrl = [
        (t_bot, 0.0, pelv_rx * (0.72 if pad_torso > 0.0 else 0.48), pelv_rz * (0.72 if pad_torso > 0.0 else 0.48), 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
        (hip_y, 0.0, pelv_rx * 0.96, pelv_rz * 0.98, 0.0, 0.0, 0.0, 0.0, belly_z * 0.2, 0.024),
        (pelvis_y + spec.pelvis_h * 0.35, m["torso_z"] * 0.3, pelv_rx * 1.04, pelv_rz * 1.02, 0.2, 0.0, 0.0, 0.0, belly_z * 0.5, 0.018),
        (spine_y + spec.spine_h * 0.22, spec.spine_z + m["torso_z"], waist_rx * 0.95, waist_rz * 0.96, 1.0, 0.0, 0.0, 0.0, belly_z * 1.0, 0.0),
        (spine_y + spec.spine_h * 0.72, spec.spine_z + m["torso_z"] * 0.6, (waist_rx + chest_rx) * 0.48, (waist_rz + chest_rz) * 0.49, 0.7, 0.3, bust_z * 0.15, hump_z * 0.2, belly_z * 0.5, 0.0),
        (chest_y + spec.chest_h * 0.26, spec.chest_z, chest_rx * 0.96, chest_rz * 0.99, 0.1, 0.9, bust_z * 0.85, hump_z * 0.8, 0.0, 0.0),
        (chest_y + spec.chest_h * 0.54, spec.chest_z, chest_rx * 1.06, chest_rz * 1.02, 0.0, 1.0, bust_z * 1.00, hump_z * 1.0, 0.0, 0.0),
        (shoulder_y, spec.chest_z, chest_rx * 1.08, chest_rz * 0.92, 0.0, 1.0, bust_z * 0.25, hump_z * 0.6, 0.0, 0.0),
        (chest_y + spec.chest_h * 0.84, spec.chest_z, chest_rx * 0.80, chest_rz * 0.76, 0.0, 0.85, 0.0, hump_z * 0.3, 0.0, 0.0),
        (neck_y - 0.005, spec.neck_z, nr_w * 1.18 + pad_torso * 0.4, nr_d * 1.14 + pad_torso * 0.4, 0.0, 0.2, 0.0, 0.0, 0.0, 0.0),
        (t_top, spec.neck_z, nr_w * 0.92 + pad_torso * 0.2, nr_d * 0.92 + pad_torso * 0.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    ]
    torso_samples = sample_cubic_profile(torso_ctrl, n_torso)
    torso_rings = []
    for i, row in enumerate(torso_samples):
        yy, zz, rx, rz, ws, wc, fb, bh, fbl, gl = row
        v_loc = i / (n_torso - 1)
        ws = float(np.clip(ws, 0.0, 1.0))
        wc = float(np.clip(wc, 0.0, 1.0))
        wpel = max(0.0, 1.0 - ws - wc) if yy < spine_y + spec.spine_h * 0.5 else 0.0
        wneck = max(0.0, 1.0 - ws - wc - wpel)
        jw = [("pelvis", wpel), ("spine", ws), ("chest", wc), ("neck", wneck)]
        sfn = torso_shape(max(fb, 0.0), max(bh, 0.0), max(fbl, 0.0), max(gl, 0.0)) if max(fb, bh, fbl, gl) > 1e-4 else None
        # For a +Y loft, U points along Z and V points along X.
        torso_rings.append(([0.0, yy, zz], max(rz, 0.002), max(rx, 0.002), v_loc, jw, sfn))

    # --- 3/4/5. Seamless Arms & Hands (full overlapping rounded caps, zero air gap) ---
    uarm_r = spec.upper_arm_t * 0.50 * m["uarm"] + pad_limb
    farm_r = spec.forearm_t * 0.50 * m["farm"] + pad_limb
    hand_r = spec.hand_t * 0.50
    hand_d = spec.hand_d * 0.50

    def arm_loft(x0, x1, r0, r1, bulge, sign, jname, parent_jname, ov0, ov1, n_rings, blend_p=0.0):
        axis = "+X" if sign > 0 else "-X"
        rings = []
        xs = x0 - ov0
        xe = x1 + ov1
        for i in range(n_rings):
            t = i / (n_rings - 1)
            xx = sign * (xs + (xe - xs) * t)
            # Rounded spherical end caps (no sausage pinch)
            cap = math.sqrt(max(0.05, 1.0 - ((t - 0.5) * 1.92) ** 8))
            r = (r0 + (r1 - r0) * t + bulge * math.sin(math.pi * t)) * cap
            wp_w = blend_p * max(0.0, 1.0 - t * 3.5) if parent_jname else 0.0
            jw = [(jname, 1.0 - wp_w)] + ([(parent_jname, wp_w)] if wp_w > 1e-4 else [])
            rings.append(([xx, shoulder_y, spec.chest_z], max(r, 0.002), max(r * 0.96, 0.002), t, jw))
        return (rings, axis, s_limb, True, True)

    def hand_loft(sign, jname):
        axis = "+X" if sign > 0 else "-X"
        h_ctrl = [
            (wrist_x - hand_r * 0.30, 0.55, 0.62),
            (wrist_x + spec.hand_len * 0.18, 0.92, 0.92),
            (wrist_x + spec.hand_len * 0.45, 1.02, 1.04),
            (wrist_x + spec.hand_len * 0.72, 0.92, 0.96),
            (wrist_x + spec.hand_len * 0.92, 0.62, 0.70),
            (wrist_x + spec.hand_len * 1.02, 0.18, 0.22),
        ]
        hs = sample_cubic_profile(h_ctrl, n_hand)
        rings = []
        for i, (xx, rt, rd) in enumerate(hs):
            t = i / (n_hand - 1)
            rings.append(([sign * xx, shoulder_y, spec.chest_z], max(hand_r * rt, 0.002), max(hand_d * rd, 0.002), t, [(jname, 1.0)]))
        return (rings, axis, s_hand, True, True)

    # --- 6/7. Seamless Thighs & Shins (full overlapping hip/knee/ankle caps) ---
    thigh_r = spec.thigh_t * 0.50 * m["thigh"] + pad_limb
    shin_r = spec.shin_t * 0.50 * m["shin"] + pad_limb

    def leg_loft(x, y0, y1, r_top, r_bot, bulge_pos, bulge, jname, ov_bot, ov_top, n_rings):
        rings = []
        yb = y0 - ov_bot
        yt = y1 + ov_top
        for i in range(n_rings):
            t = i / (n_rings - 1)
            yy = yb + (yt - yb) * t
            cap = math.sqrt(max(0.05, 1.0 - ((t - 0.5) * 1.92) ** 8))
            r = (r_bot + (r_top - r_bot) * t + bulge * math.exp(-((t - bulge_pos) / 0.28) ** 2)) * cap
            rings.append(([x, yy, 0.0], max(r, 0.002), max(r * 1.04, 0.002), t, [(jname, 1.0)]))
        return (rings, "+Y", s_limb, True, True)

    # --- 8. Sculpted Feet (flat sole anchored at y=0.0) ---
    def foot_loft(x, jname):
        zb = -spec.foot_len * 0.30
        zf = spec.foot_len * 0.70
        f_ctrl = [
            (0.00, 0.45, 0.55), (0.14, 0.88, 0.96), (0.34, 0.96, 1.02),
            (0.56, 1.00, 0.86), (0.76, 1.04, 0.66), (0.92, 0.78, 0.44), (1.00, 0.26, 0.20),
        ]
        fs = sample_cubic_profile(f_ctrl, n_foot)
        rings = []
        for i, (t, rw, rh) in enumerate(fs):
            zz = zb + (zf - zb) * float(np.clip(t, 0.0, 1.0))
            hy = max(spec.foot_h * 0.50 * rh, 0.002)
            # U is +Y (height), V is -X (width) -> ru = hy, rv = half_w keeps min_y = 0.0
            rings.append(([x, hy, zz], hy, max(spec.foot_w * 0.50 * rw, 0.002), i / (n_foot - 1), [(jname, 1.0)]))
        return (rings, "+Z", s_foot, True, True)

    # Ensure upper arms seat seamlessly inside the torso shoulder socket on every archetype (including Herculean)
    uarm_ov0 = max(uarm_r * 1.65, shoulder_x - chest_rx * 0.68)
    return {
        "body_head": [(head_rings, "+Y", s_core, True, True)] + ears,
        "body_torso": [(torso_rings, "+Y", s_core, True, True)],
        "body_upper_arms": [
            arm_loft(shoulder_x, elbow_x, uarm_r * 1.12, uarm_r * 0.88, uarm_r * 0.14, 1.0, "upper_arm.L", "chest", uarm_ov0, uarm_r * 0.35, n_uarm, blend_p=0.35),
            arm_loft(shoulder_x, elbow_x, uarm_r * 1.12, uarm_r * 0.88, uarm_r * 0.14, -1.0, "upper_arm.R", "chest", uarm_ov0, uarm_r * 0.35, n_uarm, blend_p=0.35),
        ],
        "body_lower_arms": [
            arm_loft(elbow_x, wrist_x, farm_r * 1.08, farm_r * 0.78, farm_r * 0.12, 1.0, "forearm.L", None, farm_r * 0.35, farm_r * 0.25, n_farm),
            arm_loft(elbow_x, wrist_x, farm_r * 1.08, farm_r * 0.78, farm_r * 0.12, -1.0, "forearm.R", None, farm_r * 0.35, farm_r * 0.25, n_farm),
        ],
        "body_hands": [hand_loft(1.0, "hand.L"), hand_loft(-1.0, "hand.R")],
        "body_hands_fingers": (
            make_mannequin_finger_hand(wrist_x, shoulder_y, spec.chest_z, spec.hand_len, hand_r, hand_d, 1.0, "hand.L", detail)
            + make_mannequin_finger_hand(wrist_x, shoulder_y, spec.chest_z, spec.hand_len, hand_r, hand_d, -1.0, "hand.R", detail)
        ),
        "body_upper_legs": [
            leg_loft(hip_x, knee_y, hip_y, thigh_r * 1.12, thigh_r * 0.80, 0.65, thigh_r * 0.10, "thigh.L", thigh_r * 0.35, thigh_r * 0.70, n_thigh),
            leg_loft(-hip_x, knee_y, hip_y, thigh_r * 1.12, thigh_r * 0.80, 0.65, thigh_r * 0.10, "thigh.R", thigh_r * 0.35, thigh_r * 0.70, n_thigh),
        ],
        "body_lower_legs": [
            leg_loft(hip_x, foot_y, knee_y, shin_r * 1.06, shin_r * 0.68, 0.62, shin_r * 0.22, "shin.L", shin_r * 0.20, shin_r * 0.35, n_shin),
            leg_loft(-hip_x, foot_y, knee_y, shin_r * 1.06, shin_r * 0.68, 0.62, shin_r * 0.22, "shin.R", shin_r * 0.20, shin_r * 0.35, n_shin),
        ],
        "body_feet": [foot_loft(hip_x, "foot.L"), foot_loft(-hip_x, "foot.R")],
    }


def render_hp_billboard_png(spec, rig) -> bytes:
    """Render a 256x512 smooth studio matte mannequin silhouette PNG for highpoly LOD2."""
    w, h = 256, 512
    img = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    dr = ImageDraw.Draw(img)
    total_h = max(rig["height_m"], 0.1)
    scale = (h - 24) / total_h
    cx = w * 0.5
    base_y = h - 8

    def sx(mx): return cx + mx * scale
    def sy(my): return base_y - my * scale

    fill = (232, 227, 220, 255)
    shade = (212, 206, 198, 255)
    wp = rig["world_pos"]
    hip_x = float(wp["thigh.L"][0])
    sh_x = float(wp["upper_arm.L"][0])
    sh_y = float(wp["upper_arm.L"][1])

    for sgn in (-1.0, 1.0):
        x = sx(sgn * hip_x)
        tw = max(7, spec.thigh_t * 0.48 * scale)
        sw = max(5, spec.shin_t * 0.48 * scale)
        dr.polygon([(x - tw, sy(wp["thigh.L"][1])), (x + tw, sy(wp["thigh.L"][1])),
                    (x + sw, sy(wp["shin.L"][1])), (x - sw, sy(wp["shin.L"][1]))], fill=shade)
        dr.polygon([(x - sw, sy(wp["shin.L"][1])), (x + sw, sy(wp["shin.L"][1])),
                    (x + sw * 0.78, sy(wp["foot.L"][1])), (x - sw * 0.78, sy(wp["foot.L"][1]))], fill=fill)
        fw = max(7, spec.foot_w * 0.62 * scale)
        dr.rounded_rectangle([x - fw, sy(spec.foot_h), x + fw, base_y], radius=6, fill=shade)

    pw = max(12, spec.pelvis_w * 0.50 * scale)
    ww = max(10, spec.spine_w * 0.50 * scale)
    cw = max(14, spec.chest_w * 0.50 * scale)
    dr.polygon([
        (cx - pw, sy(wp["thigh.L"][1])), (cx + pw, sy(wp["thigh.L"][1])),
        (cx + ww, sy(wp["spine"][1])),
        (cx + cw, sy(sh_y + 0.02)), (cx - cw, sy(sh_y + 0.02)),
        (cx - ww, sy(wp["spine"][1])),
    ], fill=fill)
    for sgn in (-1.0, 1.0):
        x0, y0 = sx(sgn * sh_x), sy(sh_y)
        arm_len = (spec.upper_arm_len + spec.forearm_len + spec.hand_len * 0.7) * scale
        x1 = sx(sgn * (sh_x + spec.upper_arm_t * 0.85))
        y1 = y0 + arm_len
        aw = max(6, spec.upper_arm_t * 0.44 * scale)
        dr.line([x0, y0, x1, y1], fill=shade, width=int(aw * 2))
        dr.ellipse([x0 - aw, y0 - aw, x0 + aw, y0 + aw], fill=fill)
        dr.ellipse([x1 - aw * 0.7, y1 - aw * 0.7, x1 + aw * 0.7, y1 + aw * 0.7], fill=shade)

    nw = max(6, spec.neck_w * 0.48 * scale)
    dr.rectangle([cx - nw, sy(wp["head"][1]), cx + nw, sy(wp["neck"][1] - 0.015)], fill=shade)
    hw = max(10, spec.head_w * 0.52 * scale)
    hh = max(12, spec.head_h * 0.52 * scale)
    hcy = sy(wp["head"][1] + spec.head_h * 0.46)
    dr.ellipse([cx - hw, hcy - hh, cx + hw, hcy + hh], fill=fill)

    # Subtle horizontal spherical studio highlight across opaque pixels
    arr = np.array(img, dtype=np.float32)
    alpha = arr[:, :, 3] > 0
    xx = np.linspace(-1.0, 1.0, w, dtype=np.float32)[None, :]
    hl = np.broadcast_to(1.0 - (xx ** 2) * 0.14, (h, w))
    arr[alpha, 0] = np.clip(arr[alpha, 0] * hl[alpha], 0, 255)
    arr[alpha, 1] = np.clip(arr[alpha, 1] * hl[alpha], 0, 255)
    arr[alpha, 2] = np.clip(arr[alpha, 2] * hl[alpha], 0, 255)
    buf = io.BytesIO()
    Image.fromarray(arr.astype(np.uint8), mode="RGBA").save(buf, format="PNG")
    return buf.getvalue()


def _write_body_glb(path, spec, rig, extras_tag, detail, helpers, morph_targets=None, matte_png=None):
    wp = rig["world_pos"]
    body_regions = helpers["BODY_REGIONS"]
    region_uv_rect = helpers["REGION_UV_RECT"]
    joint_order = helpers["JOINT_ORDER"]
    joint_index = helpers["JOINT_INDEX"]
    make_ibms = helpers["make_ibms"]
    make_joint_nodes = helpers["make_joint_nodes"]
    morph_scales_fn = helpers["_morph_scales"]
    pad4 = helpers["pad4"]
    write_glb = helpers["write_glb"]

    base_regs = build_hp_regions(spec, rig, morph_scales_fn, detail=detail)
    morphed_regs = {}
    if morph_targets:
        for mt in morph_targets:
            if mt != "hair_length":
                morphed_regs[mt] = build_hp_regions(spec, rig, morph_scales_fn, detail=detail, morph_mode=mt)

    ibms = make_ibms(wp)
    chunks = [ibms.tobytes()]
    accessors = [{"bufferView": 0, "componentType": 5126, "count": len(joint_order), "type": "MAT4"}]
    meshes, mesh_nodes = [], []
    base_node_idx = len(joint_order) + 1
    total_verts = 0

    for rname, _ in list(body_regions) + [("body_hands_fingers", {"hand.L", "hand.R"})]:
        lofts = base_regs.get(rname)
        if not lofts:
            continue
        uv_key = "body_hands" if rname == "body_hands_fingers" else rname
        uv_rect = region_uv_rect.get(uv_key, (0.0, 0.0, 1.0, 1.0))
        verts, norms, uvs, joints, weights, indices = merge_lofts_np(lofts, uv_rect, joint_index)
        total_verts += len(verts)
        idx_ct = 5123 if indices.dtype == np.uint16 else 5125
        attrs = {}
        for aname, arr, ct, ty, mm in [
            ("POSITION", verts, 5126, "VEC3", True),
            ("NORMAL", norms, 5126, "VEC3", False),
            ("TEXCOORD_0", uvs, 5126, "VEC2", False),
            ("JOINTS_0", joints, 5123, "VEC4", False),
            ("WEIGHTS_0", weights, 5126, "VEC4", False),
        ]:
            bv = len(chunks)
            chunks.append(arr.tobytes())
            acc = {"bufferView": bv, "componentType": ct, "count": len(arr), "type": ty}
            if mm:
                acc["min"] = arr.min(axis=0).tolist()
                acc["max"] = arr.max(axis=0).tolist()
            attrs[aname] = len(accessors)
            accessors.append(acc)
        bv = len(chunks)
        chunks.append(indices.tobytes())
        idx_acc = len(accessors)
        accessors.append({"bufferView": bv, "componentType": idx_ct, "count": len(indices), "type": "SCALAR"})

        prim = {"attributes": attrs, "indices": idx_acc, "material": 0}
        mesh_def = {"name": rname, "primitives": [prim]}
        if morph_targets:
            targets = []
            for mt in morph_targets:
                if mt == "hair_length":
                    d_arr = np.zeros_like(verts)
                else:
                    mv, _, _, _, _, _ = merge_lofts_np(morphed_regs[mt][rname], uv_rect, joint_index)
                    d_arr = (mv - verts).astype(np.float32)
                bv = len(chunks)
                chunks.append(d_arr.tobytes())
                t_acc = len(accessors)
                accessors.append({
                    "bufferView": bv, "componentType": 5126, "count": len(d_arr), "type": "VEC3",
                    "min": d_arr.min(axis=0).tolist(), "max": d_arr.max(axis=0).tolist(),
                })
                targets.append({"POSITION": t_acc})
            prim["targets"] = targets
            mesh_def["weights"] = [0.0] * len(morph_targets)
            mesh_def["extras"] = {"targetNames": list(morph_targets)}

        m_idx = len(meshes)
        meshes.append(mesh_def)
        mesh_nodes.append({"name": rname, "mesh": m_idx, "skin": 0})

    skin_pbr = {"baseColorFactor": [1.0, 1.0, 1.0, 1.0], "metallicFactor": 0.02, "roughnessFactor": 0.44}
    images_out = None
    if matte_png:
        img_bv = len(chunks)
        chunks.append(matte_png)
        images_out = [{"bufferView": img_bv, "mimeType": "image/png"}]
        skin_pbr["baseColorTexture"] = {"index": 0}

    views, offset = [], 0
    for c in chunks:
        cp = pad4(c)
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(c)})
        offset += len(cp)
    bin_blob = b"".join(pad4(c) for c in chunks)

    mesh_node_indices = list(range(base_node_idx, base_node_idx + len(mesh_nodes)))
    nodes = make_joint_nodes(wp, mesh_node_indices, extras_tag) + mesh_nodes
    armature_idx = len(joint_order)

    gltf = {
        "asset": {"version": "2.0", "generator": "il-teatrino gen_highpoly_v1.py"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [armature_idx], "extras": {"il_teatrino": extras_tag}}],
        "nodes": nodes,
        "skins": [{"name": "il_teatrino_humanoid_v1", "inverseBindMatrices": 0, "skeleton": 0, "joints": list(range(len(joint_order)))}],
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


def _write_hp_billboard(path, spec, rig, extras_tag, helpers):
    png_bytes = render_hp_billboard_png(spec, rig)
    hm = float(rig["height_m"])
    hw = hm * 0.25
    verts = np.array([[-hw, 0, 0], [hw, 0, 0], [hw, hm, 0], [-hw, hm, 0]], np.float32)
    norms = np.array([[0, 0, 1]] * 4, np.float32)
    uvs = np.array([[0, 1], [1, 1], [1, 0], [0, 0]], np.float32)
    indices = np.array([0, 1, 2, 0, 2, 3], np.uint16)
    chunks = [verts.tobytes(), norms.tobytes(), uvs.tobytes(), indices.tobytes(), png_bytes]
    pad4 = helpers["pad4"]
    views, offset = [], 0
    for c in chunks:
        cp = pad4(c)
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(c)})
        offset += len(cp)
    bin_blob = b"".join(pad4(c) for c in chunks)
    gltf = {
        "asset": {"version": "2.0", "generator": "il-teatrino gen_highpoly_v1.py"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [0], "extras": {"il_teatrino": extras_tag}}],
        "nodes": [{"name": f"billboard_hp_{spec.id}", "mesh": 0, "extras": {"il_teatrino": extras_tag}}],
        "materials": [{
            "name": "billboard", "alphaMode": "MASK", "alphaCutoff": 0.5, "doubleSided": True,
            "pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 1], "baseColorTexture": {"index": 0}, "metallicFactor": 0.0, "roughnessFactor": 0.55},
        }],
        "meshes": [{"name": f"billboard_hp_{spec.id}", "primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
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
    helpers["write_glb"](path, gltf, bin_blob)
    return 4


def _hp_garment_lofts(spec, rig, variant, morph_scales_fn, morph_mode=None):
    regs = build_hp_regions(spec, rig, morph_scales_fn, detail="lod1", morph_mode=morph_mode, pad_torso=0.040, pad_limb=0.032)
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
    wp = rig["world_pos"]
    hip_y = float(wp["thigh.L"][1])
    knee_y = float(wp["shin.L"][1])
    hip_x = float(wp["thigh.L"][0])
    m = morph_scales_fn(morph_mode)
    pelv_rx = spec.pelvis_w * 0.50 * m["torso_w"] + 0.040
    pelv_rz = spec.pelvis_d * 0.50 * m["torso_d"] + 0.040
    cuff = [
        # Match the lower garment to the narrow tunic hem, then flare into
        # the pelvis while it remains tucked beneath the shirt.
        ([0.0, hip_y - spec.pelvis_h * 0.22, 0.0], pelv_rx * 0.72, pelv_rz * 0.72, 0.0, [("pelvis", 1.0)]),
        ([0.0, hip_y + spec.pelvis_h * 0.04, 0.0], pelv_rx * 0.78, pelv_rz * 0.78, 0.5, [("pelvis", 1.0)]),
        ([0.0, hip_y + spec.pelvis_h * 0.30, 0.0], pelv_rx * 0.88, pelv_rz * 0.88, 1.0, [("pelvis", 1.0)]),
    ]
    if variant == "trousers":
        upper_legs = [(*loft[:4], False) for loft in regs["body_upper_legs"]]
        return [(cuff, "+Y", 20, True, False)] + upper_legs + list(regs["body_lower_legs"])
    thigh_r = spec.thigh_t * 0.50 * m["thigh"] + 0.020
    y_bot = hip_y - (hip_y - knee_y) * 0.52
    lofts = [(cuff, "+Y", 20, True, False)]
    for sgn, jn in [(1.0, "thigh.L"), (-1.0, "thigh.R")]:
        sr = []
        for i in range(8):
            t = i / 7.0
            yy = y_bot + (hip_y + 0.03 - y_bot) * t
            r = thigh_r * (0.94 + 0.14 * t)
            sr.append(([sgn * hip_x, yy, 0.0], r, r * 1.04, t, [(jn, 1.0)]))
        lofts.append((sr, "+Y", 18, True, False))
    return lofts


def _write_hp_garment(path, mesh_name, spec, rig, variant, rgba, extras_tag, helpers, morph_targets=None, mat_name=None):
    wp = rig["world_pos"]
    lofts = _hp_garment_lofts(spec, rig, variant, helpers["_morph_scales"])
    verts, norms, uvs, joints, weights, indices = merge_lofts_np(lofts, (0.0, 0.0, 1.0, 1.0), helpers["JOINT_INDEX"])
    ibms = helpers["make_ibms"](wp)
    chunks = [verts.tobytes(), norms.tobytes(), uvs.tobytes(), joints.tobytes(), weights.tobytes(), indices.tobytes(), ibms.tobytes()]
    idx_ct = 5123 if indices.dtype == np.uint16 else 5125
    accessors = [
        {"bufferView": 0, "componentType": 5126, "count": len(verts), "type": "VEC3", "min": verts.min(axis=0).tolist(), "max": verts.max(axis=0).tolist()},
        {"bufferView": 1, "componentType": 5126, "count": len(norms), "type": "VEC3"},
        {"bufferView": 2, "componentType": 5126, "count": len(uvs), "type": "VEC2"},
        {"bufferView": 3, "componentType": 5123, "count": len(joints), "type": "VEC4"},
        {"bufferView": 4, "componentType": 5126, "count": len(weights), "type": "VEC4"},
        {"bufferView": 5, "componentType": idx_ct, "count": len(indices), "type": "SCALAR"},
        {"bufferView": 6, "componentType": 5126, "count": len(helpers["JOINT_ORDER"]), "type": "MAT4"},
    ]
    prim = {"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2, "JOINTS_0": 3, "WEIGHTS_0": 4}, "indices": 5, "material": 0}
    mesh_def = {"name": mesh_name, "primitives": [prim]}
    if morph_targets:
        targets = []
        for mt in morph_targets:
            if mt == "hair_length":
                d_arr = np.zeros_like(verts)
            else:
                mv, _, _, _, _, _ = merge_lofts_np(_hp_garment_lofts(spec, rig, variant, helpers["_morph_scales"], mt), (0.0, 0.0, 1.0, 1.0), helpers["JOINT_INDEX"])
                d_arr = (mv - verts).astype(np.float32)
            bv = len(chunks)
            chunks.append(d_arr.tobytes())
            t_acc = len(accessors)
            accessors.append({
                "bufferView": bv, "componentType": 5126, "count": len(d_arr), "type": "VEC3",
                "min": d_arr.min(axis=0).tolist(), "max": d_arr.max(axis=0).tolist(),
            })
            targets.append({"POSITION": t_acc})
        prim["targets"] = targets
        mesh_def["weights"] = [0.0] * len(morph_targets)
        mesh_def["extras"] = {"targetNames": list(morph_targets)}

    pad4 = helpers["pad4"]
    views, offset = [], 0
    for c in chunks:
        cp = pad4(c)
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(c)})
        offset += len(cp)
    bin_blob = b"".join(pad4(c) for c in chunks)
    arm_idx = len(helpers["JOINT_ORDER"])
    nodes = helpers["make_joint_nodes"](wp, [arm_idx + 1], extras_tag) + [{"name": mesh_name, "mesh": 0, "skin": 0}]
    gltf = {
        "asset": {"version": "2.0", "generator": "il-teatrino gen_highpoly_v1.py"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [arm_idx], "extras": {"il_teatrino": extras_tag}}],
        "nodes": nodes,
        "skins": [{"name": "il_teatrino_humanoid_v1", "inverseBindMatrices": 6, "skeleton": 0, "joints": list(range(len(helpers["JOINT_ORDER"])))}],
        "materials": [{"name": mat_name or f"{mesh_name}_mat", "pbrMetallicRoughness": {"baseColorFactor": rgba, "metallicFactor": 0.04, "roughnessFactor": 0.65}}],
        "meshes": [mesh_def],
        "buffers": [{"byteLength": len(bin_blob)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    helpers["write_glb"](path, gltf, bin_blob)


def generate_archetype_highpoly(out_dir: Path, spec, rig, base_tag, morph_targets, matte_png: bytes, helpers):
    """Generate highpoly LOD0/LOD1/LOD2 + garments for one archetype, returning catalog metadata."""
    if spec.id == "adult":
        hp0_rel = "highpoly/il_teatrino_humanoid_v1_hp_lod0.glb"
        hp1_rel = "highpoly/il_teatrino_humanoid_v1_hp_lod1.glb"
        hp2_rel = "highpoly/il_teatrino_humanoid_v1_hp_lod2.glb"
        g_prefix = "highpoly/garments/"
    else:
        hp0_rel = f"highpoly/archetypes/body_{spec.id}_hp_lod0.glb"
        hp1_rel = f"highpoly/archetypes/body_{spec.id}_hp_lod1.glb"
        hp2_rel = f"highpoly/archetypes/body_{spec.id}_hp_lod2.glb"
        g_prefix = f"highpoly/archetypes/garments/{spec.id}/"

    v0 = _write_body_glb(out_dir / hp0_rel, spec, rig, dict(base_tag, quality="highpoly", lod=0, supports_finger_hands=True), "lod0", helpers, morph_targets, matte_png)
    v1 = _write_body_glb(out_dir / hp1_rel, spec, rig, dict(base_tag, quality="highpoly", lod=1, supports_finger_hands=True), "lod1", helpers, morph_targets, matte_png)
    v2 = _write_hp_billboard(out_dir / hp2_rel, spec, rig, dict(base_tag, quality="highpoly", lod=2, kind="billboard"), helpers)

    garments = {
        "tunic": f"{g_prefix}garment_top_tunic.glb",
        "jacket": f"{g_prefix}garment_top_jacket.glb",
        "shorts": f"{g_prefix}garment_bottom_shorts.glb",
        "trousers": f"{g_prefix}garment_bottom_trousers.glb",
    }
    _write_hp_garment(out_dir / garments["tunic"], "GarmentTopTunic", spec, rig, "tunic", [0.17, 0.36, 0.52, 1.0],
                      {"schema": 1, "kind": "garment", "quality": "highpoly", "skeleton": "il_teatrino_humanoid_v1", "archetype": spec.id, "slot": "top", "variant": "tunic", "hide_body_regions": ["torso"]},
                      helpers, morph_targets, "garment_top")
    _write_hp_garment(out_dir / garments["jacket"], "GarmentTopJacket", spec, rig, "jacket", [0.62, 0.16, 0.17, 1.0],
                      {"schema": 1, "kind": "garment", "quality": "highpoly", "skeleton": "il_teatrino_humanoid_v1", "archetype": spec.id, "slot": "top", "variant": "jacket", "hide_body_regions": ["torso", "upper_arms"]},
                      helpers, morph_targets, "garment_top")
    _write_hp_garment(out_dir / garments["shorts"], "GarmentBottomShorts", spec, rig, "shorts", [0.69, 0.55, 0.34, 1.0],
                      {"schema": 1, "kind": "garment", "quality": "highpoly", "skeleton": "il_teatrino_humanoid_v1", "archetype": spec.id, "slot": "bottom", "variant": "shorts", "hide_body_regions": ["upper_legs"]},
                      helpers, morph_targets, "garment_bottom")
    _write_hp_garment(out_dir / garments["trousers"], "GarmentBottomTrousers", spec, rig, "trousers", [0.18, 0.20, 0.23, 1.0],
                      {"schema": 1, "kind": "garment", "quality": "highpoly", "skeleton": "il_teatrino_humanoid_v1", "archetype": spec.id, "slot": "bottom", "variant": "trousers", "hide_body_regions": ["upper_legs", "lower_legs"]},
                      helpers, morph_targets, "garment_bottom")

    return {
        "lods": {
            "lod0": f"models/canonical/{hp0_rel}",
            "lod1": f"models/canonical/{hp1_rel}",
            "lod2": f"models/canonical/{hp2_rel}",
        },
        "lod_vertices": {"lod0": v0, "lod1": v1, "lod2": v2},
        "supports_finger_hands": True,
        "garments": {k: f"models/canonical/{v}" for k, v in garments.items()},
    }


def make_rounded_box_np(center, size, u_segs=18, v_segs=10, exp=0.55, shape=None):
    """Build a smooth superellipsoid rounded form with UVs and unit outward normals."""
    cx, cy, cz = [float(x) for x in center]
    hx, hy, hz = [max(float(s) * 0.5, 1e-4) for s in size]
    u = np.linspace(0.0, 1.0, u_segs + 1, dtype=np.float32)
    v = np.linspace(0.0, 1.0, v_segs + 1, dtype=np.float32)
    theta = (u * 2.0 * math.pi) - math.pi  # (U+1,)
    phi = (v - 0.5) * math.pi              # (V+1,)

    ct = np.cos(theta)[None, :]
    st = np.sin(theta)[None, :]
    cp = np.cos(phi)[:, None]
    sp = np.sin(phi)[:, None]

    def spow(a, e):
        return np.sign(a) * (np.abs(a) ** e)

    x = cx + hx * spow(cp, exp) * spow(st, exp)
    y = np.broadcast_to(cy + hy * spow(sp, exp), x.shape)
    z = cz + hz * spow(cp, exp) * spow(ct, exp)
    # Shape the eyelids and lips in the plane of the face.  The same
    # deformation is used for each morph so vertex correspondence is stable.
    if shape in ("sclera", "lid_upper", "lid_lower", "lash_upper", "lip_up", "lip_lo", "cavity"):
        t = np.clip((x - cx) / hx, -1.0, 1.0)
        if shape == "sclera":
            y = cy + (y - cy) * (1.0 - 0.55 * np.abs(t))
        elif shape in ("lid_upper", "lash_upper"):
            y = y + hy * 0.55 * (1.0 - t * t)
        elif shape == "lid_lower":
            y = y - hy * 0.4 * (1.0 - t * t)
        elif shape == "lip_up":
            y = y + hy * (0.25 * (1.0 - t * t) - 0.22 * np.exp(-(t / 0.22) ** 2))
        elif shape == "lip_lo":
            y = y - hy * 0.35 * (1.0 - t * t)
        z = z - hz * 0.25 * t * t
    pts = np.stack([x, y, z], axis=-1).reshape(-1, 3).astype(np.float32)

    uvs = np.empty((v_segs + 1, u_segs + 1, 2), dtype=np.float32)
    uvs[:, :, 0] = u[None, :]
    uvs[:, :, 1] = 1.0 - v[:, None]
    uvs = uvs.reshape(-1, 2)

    stride = u_segs + 1
    vv = np.arange(v_segs, dtype=np.uint32)[:, None]
    uu = np.arange(u_segs, dtype=np.uint32)[None, :]
    a = vv * stride + uu
    b = a + 1
    c = (vv + 1) * stride + uu
    d = c + 1
    tris = np.concatenate([
        np.stack([a, b, d], axis=-1).reshape(-1, 3),
        np.stack([a, d, c], axis=-1).reshape(-1, 3),
    ], axis=0)

    norms = np.zeros_like(pts)
    p0, p1, p2 = pts[tris[:, 0]], pts[tris[:, 1]], pts[tris[:, 2]]
    fn = np.cross(p1 - p0, p2 - p0)
    np.add.at(norms, tris[:, 0], fn)
    np.add.at(norms, tris[:, 1], fn)
    np.add.at(norms, tris[:, 2], fn)

    # Weld seam normals (u=0 and u=u_segs)
    i0 = np.arange(v_segs + 1) * stride
    i1 = i0 + u_segs
    n_avg = norms[i0] + norms[i1]
    ln = np.linalg.norm(n_avg, axis=1, keepdims=True)
    ok = ln[:, 0] > 1e-8
    n_avg[ok] /= ln[ok]
    n_avg[~ok] = np.array([0.0, 0.0, -1.0], np.float32)
    norms[i0] = n_avg
    norms[i1] = n_avg

    lengths = np.linalg.norm(norms, axis=1, keepdims=True)
    safe = lengths[:, 0] > 1e-8
    norms[safe] /= lengths[safe]
    norms[~safe] = np.array([0.0, 1.0, 0.0], np.float32)
    # Explicit pole normals
    norms[:stride] = np.array([0.0, -1.0, 0.0], np.float32)
    norms[-stride:] = np.array([0.0, 1.0, 0.0], np.float32)
    return pts, norms.astype(np.float32), uvs, tris.reshape(-1)


def merge_rounded_boxes_np(boxes, u_segs=18, v_segs=10, exp=0.55, shape_tags=None):
    vs, ns, uvs, idxs = [], [], [], []
    offset = 0
    for i, (center, size, _) in enumerate(boxes):
        shape = shape_tags[i] if shape_tags else None
        v, n, uv, idx = make_rounded_box_np(center, size, u_segs=u_segs, v_segs=v_segs, exp=exp, shape=shape)
        vs.append(v)
        ns.append(n)
        uvs.append(uv)
        idxs.append(idx + offset)
        offset += len(v)
    idx_all = np.concatenate(idxs, axis=0)
    idx_dtype = np.uint16 if offset < 65535 else np.uint32
    return (
        np.concatenate(vs, axis=0),
        np.concatenate(ns, axis=0),
        np.concatenate(uvs, axis=0),
        idx_all.astype(idx_dtype),
    )


def _write_smooth_prop_glb(path, prop_name, primitives, extras_tag, helpers, u_segs, v_segs, morph_targets=None, mat_names=None, roughness=0.72, exp=0.55):
    """Write a smooth superellipsoid rigid prop GLB (1 or more material primitives) with optional morph targets."""
    chunks, accessors, materials, out_prims = [], [], [], []
    morph_box = helpers["morph_box"]
    pad4 = helpers["pad4"]

    for m_idx, (boxes, rgba, box_tags) in enumerate(primitives):
        shapes = box_tags if extras_tag.get("lod") == 0 and extras_tag.get("socket") in ("eyes", "mouth") else None
        verts, norms, uvs, indices = merge_rounded_boxes_np(boxes, u_segs=u_segs, v_segs=v_segs, exp=exp, shape_tags=shapes)
        idx_ct = 5123 if indices.dtype == np.uint16 else 5125
        attrs = {}
        for aname, arr, ct, ty, mm in [
            ("POSITION", verts, 5126, "VEC3", True),
            ("NORMAL", norms, 5126, "VEC3", False),
            ("TEXCOORD_0", uvs, 5126, "VEC2", False),
        ]:
            bv = len(chunks)
            chunks.append(arr.tobytes())
            acc = {"bufferView": bv, "componentType": ct, "count": len(arr), "type": ty}
            if mm:
                acc["min"] = arr.min(axis=0).tolist()
                acc["max"] = arr.max(axis=0).tolist()
            attrs[aname] = len(accessors)
            accessors.append(acc)
        bv = len(chunks)
        chunks.append(indices.tobytes())
        idx_acc = len(accessors)
        accessors.append({"bufferView": bv, "componentType": idx_ct, "count": len(indices), "type": "SCALAR"})

        prim = {"attributes": attrs, "indices": idx_acc, "material": m_idx}
        if morph_targets:
            targets = []
            for mode in morph_targets:
                m_boxes = [(*morph_box(c, s, j, mode, box_tags[i] if box_tags else None), j) for i, (c, s, j) in enumerate(boxes)]
                mv, _, _, _ = merge_rounded_boxes_np(m_boxes, u_segs=u_segs, v_segs=v_segs, exp=exp, shape_tags=shapes)
                if extras_tag.get("socket") == "mouth" and mode in ("mouth_smile", "mouth_sad", "mouth_smirk"):
                    # Move the ends of the complete lips and cavity together.
                    # This preserves the connection between corners and lip edges.
                    stride = (u_segs + 1) * (v_segs + 1)
                    for i, (center, size, _) in enumerate(boxes):
                        part = mv[i * stride:(i + 1) * stride]
                        t = np.clip((part[:, 0] - center[0]) / (size[0] * 0.5), -1.0, 1.0)
                        if mode == "mouth_smile":
                            part[:, 1] += 0.006 * t * t
                        elif mode == "mouth_sad":
                            part[:, 1] -= 0.004 * t * t
                        else:
                            part[:, 1] += 0.006 * np.maximum(-t, 0.0) ** 2
                d_arr = (mv - verts).astype(np.float32)
                bv = len(chunks)
                chunks.append(d_arr.tobytes())
                t_acc = len(accessors)
                accessors.append({
                    "bufferView": bv, "componentType": 5126, "count": len(d_arr), "type": "VEC3",
                    "min": d_arr.min(axis=0).tolist(), "max": d_arr.max(axis=0).tolist(),
                })
                targets.append({"POSITION": t_acc})
            prim["targets"] = targets
        out_prims.append(prim)
        mname = mat_names[m_idx] if mat_names else f"{prop_name}_mat{m_idx}"
        rgh = 0.44 if mname == "skin" else roughness
        materials.append({"name": mname, "pbrMetallicRoughness": {"baseColorFactor": rgba, "metallicFactor": 0.02, "roughnessFactor": rgh}})

    views, offset = [], 0
    for c in chunks:
        cp = pad4(c)
        views.append({"buffer": 0, "byteOffset": offset, "byteLength": len(c)})
        offset += len(cp)
    bin_blob = b"".join(pad4(c) for c in chunks)

    mesh_def = {"name": prop_name, "primitives": out_prims}
    if morph_targets:
        mesh_def["weights"] = [0.0] * len(morph_targets)
        mesh_def["extras"] = {"targetNames": list(morph_targets)}

    gltf = {
        "asset": {"version": "2.0", "generator": "il-teatrino gen_highpoly_v1.py"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [0], "extras": {"il_teatrino": extras_tag}}],
        "nodes": [{"name": prop_name, "mesh": 0, "extras": {"il_teatrino": extras_tag}}],
        "materials": materials,
        "meshes": [mesh_def],
        "buffers": [{"byteLength": len(bin_blob)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    helpers["write_glb"](path, gltf, bin_blob)


def generate_highpoly_accessories(out_dir: Path, helpers):
    """Generate smooth highpoly LOD0 & LOD1 hair, facial hair, noses, eyes, mouths, eyebrows, and FX."""
    hw, hh, hd = 0.17, 0.21, 0.19
    cy, cz = 0.0945, 0.01
    top_y = cy + hh * 0.50
    w_outer, d_outer = hw + 0.022, hd + 0.022
    face_z = cz + hd * 0.50
    hair_rgba = [0.24, 0.18, 0.14, 1.0]
    stubble_rgba = [0.46, 0.39, 0.34, 1.0]
    skin_rgba = [0.91, 0.89, 0.86, 1.0]
    white_rgba = [0.96, 0.96, 0.98, 1.0]
    iris_rgba = [0.16, 0.24, 0.36, 1.0]
    lash_rgba = [0.10, 0.08, 0.07, 1.0]
    lip_rgba = [0.68, 0.34, 0.32, 1.0]
    cavity_rgba = [0.22, 0.06, 0.08, 1.0]
    brow_rgba = [0.22, 0.16, 0.12, 1.0]

    hair_styles = {
        "straight": ([([0.0, top_y + 0.014, cz], [w_outer, 0.036, d_outer], None), ([0.0, cy + hh * 0.06, cz - d_outer * 0.50 - 0.012], [w_outer, hh * 0.92, 0.032], None), ([w_outer * 0.50 + 0.004, cy + hh * 0.08, cz - 0.015], [0.024, hh * 0.80, d_outer * 0.58], None), ([-(w_outer * 0.50 + 0.004), cy + hh * 0.08, cz - 0.015], [0.024, hh * 0.80, d_outer * 0.58], None)], ["hair_top", "hair_back", "hair_side", "hair_side"]),
        "semibald": ([([w_outer * 0.50 + 0.005, cy - hh * 0.04, cz - 0.025], [0.026, hh * 0.42, d_outer * 0.58], None), ([-(w_outer * 0.50 + 0.005), cy - hh * 0.04, cz - 0.025], [0.026, hh * 0.42, d_outer * 0.58], None), ([0.0, cy - hh * 0.08, cz - d_outer * 0.50 - 0.010], [w_outer + 0.010, hh * 0.44, 0.030], None)], ["hair_fringe", "hair_fringe", "hair_fringe"]),
        "ponytail": ([([0.0, top_y + 0.012, cz], [w_outer, 0.032, d_outer], None), ([0.0, cy + hh * 0.14, cz - d_outer * 0.50 - 0.008], [w_outer * 0.96, hh * 0.72, 0.026], None), ([0.0, cy + hh * 0.02, cz - d_outer * 0.50 - 0.038], [0.056, 0.040, 0.040], None), ([0.0, cy - hh * 0.36, cz - d_outer * 0.50 - 0.050], [0.052, 0.15, 0.048], None)], ["hair_top", "hair_top", "hair_top", "hair_tail"]),
        "twintails": ([([0.0, top_y + 0.006, cz - 0.025], [w_outer * 0.98, 0.085, d_outer * 0.88], None), ([0.0, cy + hh * 0.28, cz + 0.025], [w_outer * 0.78, 0.05, 0.035], None), ([w_outer * 0.46, cy + hh * 0.15, cz - 0.045], [0.055, 0.055, 0.07], None), ([-w_outer * 0.46, cy + hh * 0.15, cz - 0.045], [0.055, 0.055, 0.07], None), ([w_outer * 0.48, cy - 0.015, cz - 0.075], [0.070, 0.11, 0.078], None), ([w_outer * 0.58, cy - 0.105, cz - 0.090], [0.075, 0.12, 0.080], None), ([w_outer * 0.43, cy - 0.195, cz - 0.060], [0.062, 0.09, 0.070], None), ([-w_outer * 0.48, cy - 0.015, cz - 0.075], [0.070, 0.11, 0.078], None), ([-w_outer * 0.58, cy - 0.105, cz - 0.090], [0.075, 0.12, 0.080], None), ([-w_outer * 0.43, cy - 0.195, cz - 0.060], [0.062, 0.09, 0.070], None)], ["hair_top", "hair_fringe", "hair_tie", "hair_tie", "hair_tail", "hair_tail", "hair_tail", "hair_tail", "hair_tail", "hair_tail"]),
        # Rounded crown and temple puffs sit behind the forehead plane.
        "afro": ([([0.0, top_y + 0.035, cz - 0.055], [hw + 0.10, 0.16, hd + 0.01], None), ([0.0, cy + 0.085, cz - 0.072], [hw + 0.12, 0.17, 0.17], None), ([0.0, cy + 0.125, cz + 0.025], [hw + 0.06, 0.075, 0.055], None), ([hw * 0.50 + 0.035, cy + 0.055, cz - 0.060], [0.07, hh * 0.66, 0.15], None), ([-(hw * 0.50 + 0.035), cy + 0.055, cz - 0.060], [0.07, hh * 0.66, 0.15], None)], ["hair_puff", "hair_puff", "hair_puff", "hair_puff", "hair_puff"]),
        "curly": ([([0.0, top_y + 0.028, cz], [w_outer + 0.036, 0.058, d_outer + 0.028], None), ([w_outer * 0.50 + 0.018, cy + 0.035, cz - 0.015], [0.048, hh * 0.72, 0.078], None), ([-(w_outer * 0.50 + 0.018), cy + 0.035, cz - 0.015], [0.048, hh * 0.72, 0.078], None), ([0.0, cy + 0.015, cz - d_outer * 0.50 - 0.022], [w_outer + 0.042, hh * 0.78, 0.062], None)], ["hair_top", "hair_curl", "hair_curl", "hair_curl"]),
    }
    facial_styles = {
        "light_stubble": ([([0.0, 0.022, face_z + 0.002], [hw * 0.88, 0.060, 0.008], None), ([0.0, 0.048, face_z + 0.002], [hw * 0.54, 0.016, 0.008], None)], stubble_rgba),
        "mustache": ([([0.0, 0.050, face_z + 0.008], [0.096, 0.022, 0.018], None), ([0.048, 0.044, face_z + 0.006], [0.018, 0.022, 0.016], None), ([-0.048, 0.044, face_z + 0.006], [0.018, 0.022, 0.016], None)], hair_rgba),
        "goatee": ([([0.0, 0.050, face_z + 0.008], [0.088, 0.020, 0.016], None), ([0.036, 0.028, face_z + 0.007], [0.016, 0.042, 0.015], None), ([-0.036, 0.028, face_z + 0.007], [0.016, 0.042, 0.015], None), ([0.0, 0.004, face_z + 0.006], [0.084, 0.030, 0.020], None)], hair_rgba),
        "chin": ([([0.0, -0.006, face_z + 0.005], [0.072, 0.044, 0.024], None), ([0.0, -0.026, face_z + 0.008], [0.052, 0.028, 0.022], None)], hair_rgba),
    }
    noses = {
        "straight": [([0.0, 0.092, face_z + 0.013], [0.026, 0.048, 0.026], None), ([0.0, 0.072, face_z + 0.016], [0.032, 0.016, 0.022], None)],
        "button": [([0.0, 0.085, face_z + 0.011], [0.024, 0.026, 0.022], None), ([0.0, 0.079, face_z + 0.016], [0.030, 0.015, 0.018], None)],
        "wide": [([0.0, 0.090, face_z + 0.012], [0.036, 0.042, 0.024], None), ([0.0, 0.073, face_z + 0.015], [0.056, 0.018, 0.024], None)],
        "long": [([0.0, 0.092, face_z + 0.019], [0.022, 0.062, 0.038], None), ([0.0, 0.063, face_z + 0.025], [0.026, 0.018, 0.028], None)],
        "aquiline": [([0.0, 0.100, face_z + 0.018], [0.024, 0.028, 0.036], None), ([0.0, 0.082, face_z + 0.023], [0.024, 0.028, 0.040], None), ([0.0, 0.067, face_z + 0.018], [0.028, 0.016, 0.030], None)],
        "flat": [([0.0, 0.088, face_z + 0.006], [0.034, 0.038, 0.012], None), ([0.0, 0.074, face_z + 0.008], [0.046, 0.014, 0.014], None)],
    }
    eye_specs = {
        "standard": (0.038, 0.118, 0.034, 0.022, 0.015, 0.016, 0.004, 0.007),
        "anime_big": (0.039, 0.118, 0.042, 0.040, 0.026, 0.030, 0.006, 0.012),
        "almond_asian": (0.039, 0.119, 0.038, 0.014, 0.014, 0.011, 0.004, 0.006),
        "comic": (0.037, 0.120, 0.040, 0.034, 0.012, 0.014, 0.005, 0.010),
        "bored": (0.038, 0.118, 0.036, 0.020, 0.015, 0.013, 0.005, 0.012),
        "round": (0.038, 0.118, 0.030, 0.028, 0.016, 0.018, 0.004, 0.009),
    }
    mouth_specs = {"standard": (0.048, 0.008), "full": (0.052, 0.013), "thin": (0.050, 0.005), "small_anime": (0.028, 0.006), "comic": (0.068, 0.009)}
    brow_boxes = [([0.028, 0.145, face_z + 0.006], [0.022, 0.007, 0.006], None), ([0.048, 0.145, face_z + 0.006], [0.020, 0.007, 0.006], None), ([-0.028, 0.145, face_z + 0.006], [0.022, 0.007, 0.006], None), ([-0.048, 0.145, face_z + 0.006], [0.020, 0.007, 0.006], None)]
    fx_specs = {
        "blush": ([([0.050, 0.086, face_z + 0.003], [0.032, 0.016, 0.004], None), ([-0.050, 0.086, face_z + 0.003], [0.032, 0.016, 0.004], None)], [0.92, 0.45, 0.48, 1.0]),
        "tears": ([([0.038, 0.098, face_z + 0.005], [0.018, 0.008, 0.005], None), ([-0.038, 0.098, face_z + 0.005], [0.018, 0.008, 0.005], None), ([0.040, 0.072, face_z + 0.005], [0.008, 0.046, 0.005], None), ([-0.040, 0.072, face_z + 0.005], [0.008, 0.046, 0.005], None)], [0.42, 0.78, 0.96, 1.0]),
        "sweat": ([([0.068, 0.148, face_z + 0.002], [0.014, 0.022, 0.010], None), ([0.068, 0.132, face_z + 0.003], [0.020, 0.016, 0.012], None)], [0.55, 0.86, 0.98, 1.0]),
    }

    result = {}
    for lod_idx, (u_segs, v_segs, suffix) in [(0, (18, 10, "")), (1, (10, 6, "_lod1"))]:
        hm, fm, nm, em, mm, fxm = {}, {}, {}, {}, {}, {}
        for sid, (boxes, tags) in hair_styles.items():
            rel = f"highpoly/hair/hair_{sid}{suffix}.glb"
            _write_smooth_prop_glb(out_dir / rel, f"Hair_{sid}", [(boxes, hair_rgba, tags)],
                                   {"schema": 1, "kind": "prop", "quality": "highpoly", "lod": lod_idx, "socket": "hair", "style": sid, "offset_m": [0, 0, 0], "rot_deg": [0, 0, 0]},
                                   helpers, u_segs, v_segs, morph_targets=["hair_length"], mat_names=["hair"], roughness=0.72, exp=0.72 if sid == "afro" else 0.50)
            hm[sid] = f"models/canonical/{rel}"
        for sid, (boxes, rgba) in facial_styles.items():
            rel = f"highpoly/hair/facial_{sid}{suffix}.glb"
            _write_smooth_prop_glb(out_dir / rel, f"FacialHair_{sid}", [(boxes, rgba, None)],
                                   {"schema": 1, "kind": "prop", "quality": "highpoly", "lod": lod_idx, "socket": "facial_hair", "style": sid, "offset_m": [0, 0, 0], "rot_deg": [0, 0, 0]},
                                   helpers, u_segs, v_segs, mat_names=["hair_stubble" if sid == "light_stubble" else "hair"], roughness=0.78)
            fm[sid] = f"models/canonical/{rel}"
        for sid, boxes in noses.items():
            rel = f"highpoly/face/nose_{sid}{suffix}.glb"
            _write_smooth_prop_glb(out_dir / rel, f"Nose_{sid}", [(boxes, skin_rgba, None)],
                                   {"schema": 1, "kind": "prop", "quality": "highpoly", "lod": lod_idx, "socket": "nose", "style": sid, "offset_m": [0, 0, 0], "rot_deg": [0, 0, 0]},
                                   helpers, u_segs, v_segs, mat_names=["skin"], roughness=0.44, exp=0.65)
            nm[sid] = f"models/canonical/{rel}"
        for sid, (ex, ey, w, h, iw, ih, lash_h, lid_h) in eye_specs.items():
            sclera = [([ex, ey, face_z + 0.002], [w, h, 0.006], None), ([-ex, ey, face_z + 0.002], [w, h, 0.006], None)]
            iris = [([ex, ey, face_z + 0.0045], [iw, ih, 0.005], None), ([-ex, ey, face_z + 0.0045], [iw, ih, 0.005], None)]
            lids = [([ex, ey + h * 0.42, face_z + 0.0065], [w + 0.004, lid_h, 0.005], None), ([-ex, ey + h * 0.42, face_z + 0.0065], [w + 0.004, lid_h, 0.005], None), ([ex, ey - h * 0.45, face_z + 0.0065], [w + 0.004, lid_h * 0.7, 0.005], None), ([-ex, ey - h * 0.45, face_z + 0.0065], [w + 0.004, lid_h * 0.7, 0.005], None)]
            lashes = [([ex, ey + h * 0.50, face_z + 0.0085], [w + 0.005, lash_h, 0.004], None), ([-ex, ey + h * 0.50, face_z + 0.0085], [w + 0.005, lash_h, 0.004], None)]
            prims = [(sclera, white_rgba, ["sclera", "sclera"]), (iris, iris_rgba, ["iris", "iris"]), (lids, skin_rgba, ["lid_upper", "lid_upper", "lid_lower", "lid_lower"]), (lashes, lash_rgba, ["lash_upper", "lash_upper"])]
            if lod_idx == 0:
                pupils = [([side * ex, ey, face_z + 0.0075], [iw * 0.45, ih * 0.55, 0.002], None) for side in (1, -1)]
                highlights = [([side * ex - iw * 0.15, ey + ih * 0.17, face_z + 0.009], [iw * 0.18, ih * 0.18, 0.001], None) for side in (1, -1)]
                prims += [(pupils, [0.025, 0.025, 0.035, 1.0], ["iris", "iris"]), (highlights, white_rgba, ["iris", "iris"])]
            rel = f"highpoly/face/eyes_{sid}{suffix}.glb"
            _write_smooth_prop_glb(out_dir / rel, f"Eyes_{sid}", prims,
                                   {"schema": 1, "kind": "prop", "quality": "highpoly", "lod": lod_idx, "socket": "eyes", "style": sid, "offset_m": [0, 0, 0], "rot_deg": [0, 0, 0]},
                                   helpers, u_segs, v_segs, morph_targets=helpers["EYE_EXPR_MORPHS"], mat_names=["eye_sclera", "eye_iris", "skin", "eye_lash"] + (["eye_pupil", "eye_highlight"] if lod_idx == 0 else []), roughness=0.40, exp=0.70)
            em[sid] = f"models/canonical/{rel}"
        for sid, (mw, lh) in mouth_specs.items():
            my = 0.036
            lips = [([0.0, my + lh * 0.45, face_z + 0.004], [mw, lh, 0.006], None), ([0.0, my - lh * 0.45, face_z + 0.004], [mw, lh, 0.006], None)]
            cavity = [([0.0, my, face_z + 0.002], [mw * 0.96, lh * 0.6, 0.005], None)]
            rel = f"highpoly/face/mouth_{sid}{suffix}.glb"
            _write_smooth_prop_glb(out_dir / rel, f"Mouth_{sid}", [(lips, lip_rgba, ["lip_up", "lip_lo"]), (cavity, cavity_rgba, ["cavity"])],
                                   {"schema": 1, "kind": "prop", "quality": "highpoly", "lod": lod_idx, "socket": "mouth", "style": sid, "offset_m": [0, 0, 0], "rot_deg": [0, 0, 0]},
                                   helpers, u_segs, v_segs, morph_targets=helpers["MOUTH_EXPR_MORPHS"], mat_names=["lips", "mouth_cavity"], roughness=0.50, exp=0.70)
            mm[sid] = f"models/canonical/{rel}"
        brows_rel = f"highpoly/face/eyebrows{suffix}.glb"
        _write_smooth_prop_glb(out_dir / brows_rel, "Eyebrows", [(brow_boxes, brow_rgba, ["brow_in", "brow_out", "brow_in", "brow_out"])],
                               {"schema": 1, "kind": "prop", "quality": "highpoly", "lod": lod_idx, "socket": "eyebrows", "offset_m": [0, 0, 0], "rot_deg": [0, 0, 0]},
                               helpers, u_segs, v_segs, morph_targets=helpers["BROW_EXPR_MORPHS"], mat_names=["hair"], roughness=0.72)
        for fid, (boxes, rgba) in fx_specs.items():
            rel = f"highpoly/face/fx_{fid}{suffix}.glb"
            _write_smooth_prop_glb(out_dir / rel, f"FaceFX_{fid}", [(boxes, rgba, None)],
                                   {"schema": 1, "kind": "prop", "quality": "highpoly", "lod": lod_idx, "socket": f"fx_{fid}", "offset_m": [0, 0, 0], "rot_deg": [0, 0, 0]},
                                   helpers, u_segs, v_segs, roughness=0.35, exp=0.75)
            fxm[fid] = f"models/canonical/{rel}"
        result[f"lod{lod_idx}"] = {
            "hair_styles": hm, "facial_hair": fm, "nose_styles": nm,
            "eye_styles": em, "mouth_styles": mm, "eyebrows": f"models/canonical/{brows_rel}", "face_fx": fxm,
        }
    return result
