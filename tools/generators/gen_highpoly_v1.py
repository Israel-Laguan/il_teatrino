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

from tools.generators import body_parts, face_parts, hair_parts


def generate_mannequin_matte_texture(tex_dir: Path) -> bytes:
    """Generate a 512x512 2x2-atlas alabaster/ivory-stone polished matte PNG."""
    tex_dir.mkdir(parents=True, exist_ok=True)
    size = 512
    arr = np.zeros((size, size, 3), dtype=np.float32)
    base_rgb = (236.0, 231.0, 224.0)
    sub_y = np.linspace(-1.0, 1.0, 256, dtype=np.float32)[:, None]
    sub_x = np.linspace(-1.0, 1.0, 256, dtype=np.float32)[None, :]
    # Subtle studio vertical + horizontal highlight
    # Only on the head, down to the neck, so that no line shows where two parts of the body meet
    grad = (-sub_y * 10.0 - (sub_x ** 2) * 5.0) * np.clip((0.62 - sub_y) / 0.3, 0.0, 1.0)
    for qy, qx in [(0, 0), (0, 256), (256, 0), (256, 256)]:
        arr[qy:qy + 256, qx:qx + 256, 0] = np.clip(base_rgb[0] + grad, 0, 255)
        arr[qy:qy + 256, qx:qx + 256, 1] = np.clip(base_rgb[1] + grad, 0, 255)
        arr[qy:qy + 256, qx:qx + 256, 2] = np.clip(base_rgb[2] + grad, 0, 255)
        grad = np.zeros_like(grad)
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
    for rings, axis, segs, cap_b, cap_t, *finish in lofts:
        v, n, uv, j, w, idx = make_loft_np(rings, axis, segs, uv_rect, joint_index, cap_b, cap_t)
        if finish:
            v, n, j, w = finish[0](v, n, j, w, joint_index)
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


def morph_deltas(lofts, morphed, verts, joint_index):
    """How far each vertex of the merged `lofts` goes when they become `morphed`."""
    out, start = [], 0
    for base, other in zip(lofts, morphed, strict=True):
        own = make_loft_np(*other[:3], (0, 0, 1, 1), joint_index, *other[3:5])[0] - make_loft_np(*base[:3], (0, 0, 1, 1), joint_index, *base[3:5])[0]
        points = verts[start:start + len(own)].astype(float)
        out.append(base[5].morph(points, own, other[5]) if len(base) > 5 else own)
        start += len(own)
    return np.concatenate(out).astype(np.float32)


def make_mannequin_finger_hand(wrist_x, shoulder_y, chest_z, hand_len, hand_r, hand_d, sign, jname, detail, wrist, segs):
    """Build sculpted studio-mannequin 5-finger hand with palm tilted ~38 deg so all digits read clearly from front/3-4."""
    axis = "+X" if sign > 0 else "-X"
    lofts = []

    # 1. Contoured palm
    n_palm = 9 if detail == "lod0" else 5
    p_len = hand_len * 0.56
    palm_ctrl = [
        # The first ring is the last one of the forearm.
        (wrist_x, wrist[0] / hand_r, wrist[1] / hand_d),
        (wrist_x + p_len * 0.25, 0.72, 0.88),
        (wrist_x + p_len * 0.65, 0.66, 1.04),
        (wrist_x + p_len * 0.96, 0.54, 0.98),
        (wrist_x + p_len * 1.06, 0.28, 0.52),
    ]
    ps = sample_cubic_profile(palm_ctrl, n_palm)
    palm_rings = [
        ([sign * xx, shoulder_y - 0.004 * (i / max(n_palm - 1, 1)), chest_z], max(hand_d * rd, 0.002), max(hand_r * rt, 0.002), i / max(n_palm - 1, 1), [(jname, 1.0)])
        for i, (xx, rt, rd) in enumerate(ps)
    ]
    lofts.append((palm_rings, axis, segs, True, True))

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


def face_relief(height, strength, half_width=1.0, neck=0.0, nape_least=0.0):
    """Brows, eye sockets, cheekbones and chin on the front of a head ring. `height` goes from 0 at the chin to 1 at the crown.

    Behind the chin, a ring is at least as wide and as deep as the neck that goes into it.
    """
    wider = max(neck / half_width - 1.0, 0.0)
    bump = lambda at, width: math.exp(-(((height - at) / width) ** 2))

    def fn(theta, du, dv):
        front = np.maximum(np.cos(theta), 0.0)
        pair = lambda at, width: np.exp(-(((theta - at) / width) ** 2)) + np.exp(-(((theta + at) / width) ** 2))
        brow = bump(0.745, 0.055) * front**2.2 * 0.0040
        socket = bump(0.61, 0.075) * pair(0.42, 0.26) * 0.0056
        cheek = bump(0.43, 0.090) * pair(0.68, 0.30) * 0.0050
        chin = bump(0.07, 0.070) * front**2.8 * 0.0045
        # The back of the head draws in towards the neck.
        nape = 1.0 - 0.30 * float(np.clip((0.42 - height) / 0.42, 0.0, 1.0)) ** 1.3 * float(np.clip(1.0 + height / 0.25, 0.0, 1.0))
        nape = max(nape, nape_least)
        du = du * (1.0 + wider * body_parts.ease(np.cos(theta), 0.45, -0.25))
        return du, np.where(dv < 0.0, dv * nape, dv) + strength * (brow - socket + cheek + chin)

    return fn


def build_hp_regions(spec, rig, morph_scales_fn, detail="lod0", morph_mode=None, pad_torso=0.0, pad_limb=0.0, relief=0.8, hem=False):
    """Build seamless anatomical high-poly loft definitions for all 8 `body_*` regions."""
    wp = rig["world_pos"]
    m = morph_scales_fn(morph_mode)

    if detail == "lod0":
        s_core, s_limb, s_foot = 44, 32, 24
        n_head, n_torso, n_uarm, n_farm, n_hand, n_thigh, n_shin, n_foot = 32, 40, 22, 20, 14, 24, 24, 18
    else:  # lod1 (smooth mid)
        s_core, s_limb, s_foot = 24, 18, 14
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
    # Every offset grows with the head, so parts scaled by `head_scale` fit all bodies.
    deep = spec.head_d / 0.19
    head_cz = spec.head_z + 0.01 * deep
    hr_w = spec.head_w * 0.50
    hr_d = spec.head_d * 0.50
    nr_w = spec.neck_w * 0.50 * m["neck"]
    nr_d = spec.neck_d * 0.50 * m["neck"]

    # The neck leans from the chest to the head. On a body with hardly any neck, it ends where the jaw begins.
    high = shoulder_y + (neck_y - shoulder_y) * 0.45
    lean = lambda y: spec.chest_z + (spec.neck_z - spec.chest_z) * min(max((y - high) / (neck_y + spec.neck_h * 0.5 - high), 0.0), 1.0)
    neck_end = min(neck_y + spec.neck_h * 0.68, head_bot_y - 0.012 * deep)
    neck_base = min(neck_y - min(0.025, spec.neck_h * 0.25), neck_end - spec.neck_h * 0.4)

    # Control points: (y, z, rx, rz, w_head)
    head_ctrl = [
        (neck_base, lean(neck_base), nr_w * 1.08, nr_d * 1.04, 0.0),
        ((neck_base + neck_end) * 0.5, lean((neck_base + neck_end) * 0.5), nr_w * 0.96, nr_d * 0.96, 0.1),
        (neck_end, spec.neck_z * 0.6 + head_cz * 0.4, nr_w * 0.96, nr_d * 0.98, 0.5),
        (max(head_bot_y + m["chin_dy"], neck_end + 0.002), head_cz + m["chin_dz"] + m["subchin"] * 0.7, hr_w * 0.48 * m["head_w_jaw"], hr_d * 0.46 + m["subchin"] * 0.5, 1.0),
        (head_bot_y + spec.head_h * 0.10 + m["chin_dy"] * 0.4, head_cz + m["chin_dz"] * 0.4 + m["subchin"] * 0.12, hr_w * 0.76 * m["head_w_jaw"], hr_d * 0.80 + m["subchin"] * 0.12, 1.0),
        (head_bot_y + spec.head_h * 0.28, head_cz + 0.005 * deep, hr_w * 0.92 * m["head_w_mid"], hr_d * 0.95 * m["head_d_mid"], 1.0),
        (head_bot_y + spec.head_h * 0.48, head_cz + 0.006 * deep, hr_w * 1.00 * m["head_w_mid"], hr_d * 0.99 * m["head_d_mid"], 1.0),
        (head_bot_y + spec.head_h * 0.66, head_cz + 0.002 * deep, hr_w * 1.01 * m["head_w_up"], hr_d * 1.00, 1.0),
        (head_bot_y + spec.head_h * 0.84, head_cz - 0.006 * deep, hr_w * 0.86 * m["head_w_up"], hr_d * 0.88, 1.0),
        (head_bot_y + spec.head_h * 0.95, head_cz - 0.010 * deep, hr_w * 0.55 * m["head_w_up"], hr_d * 0.57, 1.0),
        (head_bot_y + spec.head_h * 0.988, head_cz - 0.010 * deep, hr_w * 0.27, hr_d * 0.28, 1.0),
        (head_top_y, head_cz - 0.010 * deep, hr_w * 0.06, hr_d * 0.06, 1.0),
    ]
    head_samples = sample_cubic_profile(head_ctrl, n_head)
    head_rings = []
    for i, (yy, zz, rx, rz, wh) in enumerate(head_samples):
        v_loc = i / (n_head - 1)
        wh = float(np.clip(wh, 0.0, 1.0))
        # For a +Y loft, U points along Z and V points along X.
        head_rings.append(([0.0, yy, zz], max(rz, 0.002), max(rx, 0.002), v_loc, [("head", wh), ("neck", 1.0 - wh)], face_relief((yy - head_bot_y) / spec.head_h, relief * deep, max(rx, 0.002), nr_w * 0.98 if yy < head_bot_y + spec.head_h * 0.3 else 0.0, (zz - spec.neck_z * 0.6 - head_cz * 0.4 + nr_d) / max(rz, 0.002) if yy < head_bot_y + spec.head_h * 0.12 else 0.0)))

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

    up = neck_y - shoulder_y
    # The body ends in a broad dome between the legs, and a top in an open hem that hangs around them.
    around = max(pelv_rx, hip_x + (spec.thigh_t * 0.56) * m["thigh"] + pad_limb), max(pelv_rz, (spec.thigh_t * 0.60) * m["thigh"] + pad_limb)
    dome = spec.thigh_t * 0.44
    # (y, z, rx, rz, w_spine, w_chest, bust_f, hump_f, belly_f, glute_f)
    torso_ctrl = [(hip_y - spec.thigh_t * 0.55, 0.0, around[0] * 1.02, around[1] * 1.04, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0)] if hem else []
    torso_ctrl += [
        (hip_y, 0.0, *(around if hem else (pelv_rx * 0.96, pelv_rz * 0.98)), 0.0, 0.0, 0.0, 0.0, belly_z * 0.2, 0.024),
        (pelvis_y + spec.pelvis_h * 0.35, m["torso_z"] * 0.3, pelv_rx * 1.04, pelv_rz * 1.02, 0.2, 0.0, 0.0, 0.0, belly_z * 0.5, 0.018),
        (spine_y + spec.spine_h * 0.22, spec.spine_z + m["torso_z"], waist_rx * 0.95, waist_rz * 0.96, 1.0, 0.0, 0.0, 0.0, belly_z * 1.0, 0.0),
        (spine_y + spec.spine_h * 0.72, spec.spine_z + m["torso_z"] * 0.6, (waist_rx + chest_rx) * 0.48, (waist_rz + chest_rz) * 0.49, 0.7, 0.3, bust_z * 0.15, hump_z * 0.2, belly_z * 0.5, 0.0),
        (chest_y + spec.chest_h * 0.26, spec.chest_z, chest_rx * 0.96, chest_rz * 0.99, 0.1, 0.9, bust_z * 0.85, hump_z * 0.8, 0.0, 0.0),
        (chest_y + spec.chest_h * 0.54, spec.chest_z, chest_rx * 1.06, chest_rz * 1.02, 0.0, 1.0, bust_z * 1.00, hump_z * 1.0, 0.0, 0.0),
        (shoulder_y, spec.chest_z, chest_rx * 1.08, chest_rz * 0.92, 0.0, 1.0, bust_z * 0.25, hump_z * 0.6, 0.0, 0.0),
        (shoulder_y + up * 0.55, lean(shoulder_y + up * 0.55), chest_rx * 1.00, chest_rz * 0.86, 0.0, 1.0, 0.0, hump_z * 0.4, 0.0, 0.0),
        # The shoulders slope up to the neck.
        (neck_y, lean(neck_y), chest_rx * 0.70, max(chest_rz * 0.72, nr_d * 1.1 + pad_torso * 0.5), 0.0, 0.7, 0.0, 0.0, 0.0, 0.0),
        (neck_y + spec.neck_h * 0.20, lean(neck_y + spec.neck_h * 0.20), nr_w * 1.38 + pad_torso * 0.5, nr_d * 1.20 + pad_torso * 0.4, 0.0, 0.35, 0.0, 0.0, 0.0, 0.0),
        (neck_y + spec.neck_h * 0.38, lean(neck_y + spec.neck_h * 0.38), nr_w * 0.98 + pad_torso * 0.2, nr_d * 0.94 + pad_torso * 0.2, 0.0, 0.1, 0.0, 0.0, 0.0, 0.0),
        (neck_y + spec.neck_h * 0.54, spec.neck_z, nr_w * 0.62 + pad_torso * 0.2, nr_d * 0.62 + pad_torso * 0.2, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
    ]
    torso_samples = sample_cubic_profile(torso_ctrl, n_torso)
    if not hem:
        # Rings of the dome, closer together towards its middle.
        first, turns = torso_ctrl[0], np.linspace(math.pi * 0.5, 0.0, n_torso // 5 + 1)[:-1]
        lowest = [(hip_y - dome * math.sin(a), first[1], first[2] * max(math.cos(a), 0.02), first[3] * max(math.cos(a), 0.02), *first[4:-1], first[-1] * math.cos(a)) for a in turns]
        torso_samples = np.concatenate([lowest, sample_cubic_profile(torso_ctrl, n_torso - len(lowest))])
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

    # --- 3/4/5. Arms: one tube from the shoulder to the wrist, cut at the elbow ---
    uarm_r = spec.upper_arm_t * 0.50 * m["uarm"] + pad_limb
    farm_r = spec.forearm_t * 0.50 * m["farm"] + pad_limb
    hand_r = spec.hand_t * 0.50
    hand_d = spec.hand_d * 0.50
    # The same places in every morph, so that each vertex keeps its meaning.
    uarm_0, farm_0 = spec.upper_arm_t * 0.50, spec.forearm_t * 0.50
    arm_in = shoulder_x - max(uarm_0 * 1.3, shoulder_x - spec.chest_w * 0.35)
    arm_ctrl = [
        # (x, thickness along Z, along Y)
        (arm_in, uarm_r * 0.55, uarm_r * 0.58),
        (shoulder_x - uarm_0 * 0.20, uarm_r * 1.10, uarm_r * 1.12),
        (shoulder_x + uarm_0 * 0.90, uarm_r * 1.16, uarm_r * 1.12),
        (shoulder_x + (elbow_x - shoulder_x) * 0.52, uarm_r * 1.05, uarm_r * 1.04),
        (elbow_x - uarm_0 * 0.90, uarm_r * 0.90, uarm_r * 0.88),
        (elbow_x, (uarm_r * 0.88 + farm_r) * 0.50, (uarm_r * 0.86 + farm_r * 0.98) * 0.50),
        (elbow_x + (wrist_x - elbow_x) * 0.26, farm_r * 1.13, farm_r * 1.08),
        (elbow_x + (wrist_x - elbow_x) * 0.70, farm_r * 0.90, farm_r * 0.82),
        (wrist_x, farm_r * 0.76, farm_r * 0.60),
    ]

    def hand_loft(sign, jname):
        axis = "+X" if sign > 0 else "-X"
        h_ctrl = [
            (wrist_x, farm_r * 0.60 / hand_r, farm_r * 0.76 / hand_d),
            (wrist_x + spec.hand_len * 0.18, 0.92, 0.92),
            (wrist_x + spec.hand_len * 0.45, 1.02, 1.04),
            (wrist_x + spec.hand_len * 0.72, 0.92, 0.96),
            (wrist_x + spec.hand_len * 0.92, 0.62, 0.70),
            (wrist_x + spec.hand_len * 1.02, 0.18, 0.22),
        ]
        hs = sample_cubic_profile(h_ctrl, n_hand)
        rings = [
            ([sign * xx, shoulder_y, spec.chest_z], max(hand_d * rd, 0.002), max(hand_r * rt, 0.002), i / (n_hand - 1), [(jname, 1.0)])
            for i, (xx, rt, rd) in enumerate(hs)
        ]
        return (rings, axis, s_limb, True, True)

    def tube(ctrl, at, centre):
        """Rings at the places `at` of a limb. `centre` gives the middle of the ring from its values."""
        return [(centre(a, *row), max(row[0], 0.002), max(row[1], 0.002), 0.0, []) for a, row in zip(at, body_parts.curve(at, ctrl))]

    def limb(rings, axis, side, solids, shade=None):
        n = len(rings)
        return ([(*ring[:3], i / (n - 1), *ring[4:]) for i, ring in enumerate(rings)], axis, s_limb, True, True, body.finish(side, solids, shade))

    # --- 6/7. Legs: one tube from inside the pelvis into the foot, cut at the knee ---
    thigh_r = spec.thigh_t * 0.50 * m["thigh"] + pad_limb
    shin_r = spec.shin_t * 0.50 * m["shin"] + pad_limb
    thigh_0, shin_0 = spec.thigh_t * 0.50, spec.shin_t * 0.50
    leg_top, leg_end = hip_y + thigh_0 * 1.35, foot_y * 0.42
    leg_ctrl = [
        # (y, depth, half width, x, z)
        (leg_top, thigh_r * 0.55, thigh_r * 0.52, hip_x * 0.64, 0.0),
        (hip_y + thigh_0 * 0.85, thigh_r * 0.88, thigh_r * 0.80, hip_x * 0.78, 0.0),
        (hip_y + thigh_0 * 0.35, thigh_r * 1.04, thigh_r * 1.00, hip_x * 0.90, 0.0),
        (hip_y - thigh_0 * 0.60, thigh_r * 1.12, thigh_r * 1.12, hip_x, 0.0),
        (hip_y - (hip_y - knee_y) * 0.52, thigh_r * 1.00, thigh_r * 0.99, hip_x, 0.0),
        (knee_y + thigh_0 * 0.75, thigh_r * 0.82, thigh_r * 0.82, hip_x, 0.0),
        (knee_y, (thigh_r * 0.78 + shin_r * 0.98) * 0.50, (thigh_r * 0.80 + shin_r * 1.00) * 0.50, hip_x, 0.0),
        (knee_y - (knee_y - foot_y) * 0.28, shin_r * 1.16, shin_r * 1.10, hip_x, -shin_0 * 0.14),
        (knee_y - (knee_y - foot_y) * 0.68, shin_r * 0.86, shin_r * 0.84, hip_x, -shin_0 * 0.08),
        (foot_y + shin_0 * 0.20, shin_r * 0.68, shin_r * 0.64, hip_x, 0.0),
        (leg_end, shin_r * 0.62, shin_r * 0.58, hip_x, 0.0),
    ]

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
        return rings

    def torso_weights(y):
        at = np.array([ring[0][1] for ring in torso_rings])
        return {bone: np.interp(y, at, [dict(ring[4])[bone] for ring in torso_rings]) for bone in ("pelvis", "spine", "chest", "neck")}

    body = body_parts.Body(spec, rig, torso_weights, pad_limb)
    # The solids are finer than the meshes, so that the shading does not show the rings.
    fine_torso = [([0.0, row[0], row[1]], max(row[3], 0.002), max(row[2], 0.002), 0.0, [], torso_shape(*(max(v, 0.0) for v in (row[6], row[7], row[8], row[9]))))
                  for row in sample_cubic_profile(torso_ctrl, 140)]
    near = spec.upper_arm_t * 0.35
    torso_solid = body_parts.Solid(fine_torso, (1, 2, 0), near, dome=0.0 if hem else dome)
    # The neck goes on upwards as it is, without the jaw.
    only_neck = [ring for ring in head_rings if ring[0][1] <= neck_end + 0.001]
    neck_solid = body_parts.Solid([*only_neck, ([0.0, head_top_y, only_neck[-1][0][2]], *only_neck[-1][1:])], (1, 2, 0), near)
    shoulder_k, hip_k, neck_k, ankle_k = spec.upper_arm_t * 0.55, spec.thigh_t * 0.42, spec.neck_w * 0.26, spec.shin_t * 0.40
    arms, legs, feet, sides = {}, {}, {}, ((1.0, "L"), (-1.0, "R"))
    upper_at = body_parts.places(arm_in, elbow_x, [(shoulder_x, uarm_0), (elbow_x, uarm_0)], n_uarm)
    lower_at = body_parts.places(elbow_x, wrist_x, [(elbow_x, uarm_0), (wrist_x, farm_0)], n_farm)
    thigh_at = body_parts.places(knee_y, leg_top, [(knee_y, shin_0), (hip_y, thigh_0)], n_thigh)
    shin_at = body_parts.places(leg_end, knee_y, [(knee_y, shin_0), (foot_y, shin_0)], n_shin)
    for sign, name in sides:
        middle = lambda x, *_, sign=sign: [sign * x, shoulder_y, spec.chest_z]
        on_leg = lambda y, _d, _w, x, z, sign=sign: [sign * x, y, z]
        arms[name] = body_parts.Solid(tube(arm_ctrl, np.linspace(arm_in, wrist_x, 120), middle), (0, 2, 1), near, sign)
        legs[name] = body_parts.Solid(tube(leg_ctrl, np.linspace(leg_end, leg_top, 160), on_leg), (1, 2, 0), near)
        feet[name] = body_parts.Solid(foot_loft(sign * hip_x, f"foot.{name}"), (2, 1, 0), near)

    def arm(at, sign, name):
        return limb(tube(arm_ctrl, at, lambda x, *_: [sign * x, shoulder_y, spec.chest_z]), "+X" if sign > 0 else "-X", sign, [(arms[name], 0), (torso_solid, shoulder_k)])

    def leg(at, sign, name):
        return limb(tube(leg_ctrl, at, lambda y, _d, _w, x, z: [sign * x, y, z]), "+Y", sign, [(legs[name], 0), (torso_solid, hip_k), (feet[name], ankle_k)])

    def hand(lofts, sign, name):
        # Only the wrist takes its shading from the arm.
        shade = lambda p: 1 - body_parts.ease(np.abs(p[:, 0]), wrist_x, wrist_x + spec.hand_len * 0.34)
        return [(*loft, body_parts.Hand(body, sign, [(arms[name], 0)], shade)) for loft in lofts]

    wrist = arm_ctrl[-1][2], arm_ctrl[-1][1]
    torso_all = [(torso_solid, 0), (neck_solid, neck_k)] + [(arms[n], shoulder_k) for n in "LR"] + ([] if hem else [(legs[n], hip_k) for n in "LR"])
    at_neck = lambda p: 1 - body_parts.ease(p[:, 1], neck_base + (neck_end - neck_base) * 0.75, neck_end)
    at_ankle = lambda p: body_parts.ease(p[:, 1], foot_y * 0.45, foot_y * 0.75) * (1 - body_parts.ease(p[:, 2], shin_r * 1.2, shin_r * 2.4))
    return {
        "body_head": [(head_rings, "+Y", s_core, True, True, body.neck([(neck_solid, 0), (torso_solid, neck_k)], at_neck, neck_end))] + ears,
        "body_torso": [(torso_rings, "+Y", s_core, True, True, body.finish(0, torso_all))],
        "body_upper_arms": [arm(upper_at, *side) for side in sides],
        "body_lower_arms": [arm(lower_at, *side) for side in sides],
        "body_hands": hand([hand_loft(1.0, "hand.L")], 1.0, "L") + hand([hand_loft(-1.0, "hand.R")], -1.0, "R"),
        "body_hands_fingers": [
            loft for sign, name in sides for loft in
            hand(make_mannequin_finger_hand(wrist_x, shoulder_y, spec.chest_z, spec.hand_len, hand_r, hand_d, sign, f"hand.{name}", detail, wrist, s_limb), sign, name)
        ],
        "body_upper_legs": [leg(thigh_at, *side) for side in sides],
        "body_lower_legs": [leg(shin_at, *side) for side in sides],
        "body_feet": [
            (foot_loft(sign * hip_x, f"foot.{name}"), "+Z", s_foot, True, True, body.finish(sign, [(feet[name], 0), (legs[name], ankle_k)], at_ankle)) for sign, name in sides
        ],
        # For hands that another package makes.
        "hand": hand,
        "wrist": (wrist, s_limb),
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
                    d_arr = morph_deltas(lofts, morphed_regs[mt][rname], verts, joint_index)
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
    """Clothes are the same tubes as the body, a little wider, so they bend as it does. A top hangs over what is worn below."""
    top = variant in ("tunic", "jacket")
    pads = dict(pad_torso=0.040, pad_limb=0.032) if top else dict(pad_torso=0.026, pad_limb=0.020)
    regs = build_hp_regions(spec, rig, morph_scales_fn, detail="lod1", morph_mode=morph_mode, hem=top, **pads)
    rings, axis, segs, closed, _, finish = regs["body_torso"][0]
    if top:
        torso = [(rings, axis, segs, False, True, finish)]
        return torso if variant == "tunic" else torso + regs["body_upper_arms"] + regs["body_lower_arms"]
    waist = float(rig["world_pos"]["spine"][1]) + spec.spine_h * 0.10
    hips = [([ring for ring in rings if ring[0][1] <= waist], axis, segs, closed, False, finish)]
    # Shorts cover the whole thigh, because the part of the body below them is hidden.
    return hips + regs["body_upper_legs"] + (regs["body_lower_legs"] if variant == "trousers" else [])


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
                d_arr = morph_deltas(lofts, _hp_garment_lofts(spec, rig, variant, helpers["_morph_scales"], mt), verts, helpers["JOINT_INDEX"])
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


def palm_depth(hands, rig, joint_index):
    """How far the lowest skin of a hand is below its joint, where the extension lets a prop rest (`HandProfile` in `crates/core/src/hand.rs`)."""
    grip, half_width = 0.05, 0.018
    points, *_, triangles = merge_lofts_np(hands, (0.0, 0.0, 1.0, 1.0), joint_index)
    steps = np.array([(a, b, 16 - a - b) for a in range(17) for b in range(17 - a)]) / 16.0
    skin = np.einsum("sc,tcv->tsv", steps, points[triangles.reshape(-1, 3)]).reshape(-1, 3) - rig["world_pos"]["hand.L"]
    below = skin[(np.abs(skin[:, 0] - grip) < 0.002) & (np.abs(skin[:, 2]) <= half_width)]
    return {"palm_depth_m": round(float(-below[:, 1].min()), 4)} if len(below) else {}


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

    # Where a held prop touches the simple hand.
    palm = [palm_depth(build_hp_regions(spec, rig, helpers["_morph_scales"], detail)["body_hands"], rig, helpers["JOINT_INDEX"]) for detail in ("lod0", "lod1")]
    v0 = _write_body_glb(out_dir / hp0_rel, spec, rig, dict(base_tag, rig=palm[0], quality="highpoly", lod=0, supports_finger_hands=True), "lod0", helpers, morph_targets, matte_png)
    v1 = _write_body_glb(out_dir / hp1_rel, spec, rig, dict(base_tag, rig=palm[1], quality="highpoly", lod=1, supports_finger_hands=True), "lod1", helpers, morph_targets, matte_png)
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


def write_accessories(out_dir: Path, quality, build_regions, colors, roughness, helpers):
    """Hair, facial hair, noses, eyes, mouths, brows and effects in LOD0 and LOD1, fitted to the head of one package."""
    joint, shapes = helpers["ADULT_RIG"]["world_pos"]["head"], helpers["FACE_MORPH_TARGETS"]
    result = {}
    for lod, suffix in [(0, ""), (1, "_lod1")]:
        head = lambda mode: build_regions(helpers["ADULT"], helpers["ADULT_RIG"], helpers["_morph_scales"], f"lod{lod}", morph_mode=mode)["body_head"][0][0]
        rest = head(None)
        face, skull = face_parts.Face(rest, joint), hair_parts.Skull(rest, joint)
        bent = {mode: hair_parts.Skull(head(mode), joint) for mode in shapes}
        warps = {mode: face_parts.warp(skull, to) for mode, to in bent.items()}

        def save(folder, stem, name, socket, parts, targets=(), warps=warps, **style):
            rel = f"{quality}/{folder}/{stem}{suffix}.glb"
            tag = {"schema": 1, "kind": "prop", "quality": quality, "lod": lod, "socket": socket, **style, "offset_m": [0, 0, 0], "rot_deg": [0, 0, 0]}
            face_parts.write(out_dir / rel, name, parts, tag, helpers, targets, roughness, warps)
            return f"models/canonical/{rel}"

        eyes, mouths, brows = (helpers[f"{part}_EXPR_MORPHS"] for part in ("EYE", "MOUTH", "BROW"))
        result[f"lod{lod}"] = {
            "hair_styles": {
                # Hair hangs from the head, so it is made again for each shape.
                sid: save("hair", f"hair_{sid}", f"Hair_{sid}", "hair", hair_parts.build({"rest": skull, **bent}, sid, colors["hair"], lod), ["hair_length", *shapes], {}, style=sid)
                for sid in hair_parts.GROWTH
            },
            "facial_hair": {
                sid: save("hair", f"facial_{sid}", f"FacialHair_{sid}", "facial_hair", face_parts.beard(face, sid, colors["stubble" if sid == "light_stubble" else "hair"], lod), style=sid)
                for sid in ("light_stubble", "mustache", "goatee", "chin")
            },
            "nose_styles": {sid: save("face", f"nose_{sid}", f"Nose_{sid}", "nose", face_parts.nose(face, sid, colors["skin"], lod), style=sid) for sid in face_parts.NOSES},
            "eye_styles": {sid: save("face", f"eyes_{sid}", f"Eyes_{sid}", "eyes", face_parts.eyes(face, sid, eyes, colors, lod), eyes, style=sid) for sid in face_parts.EYES},
            "mouth_styles": {sid: save("face", f"mouth_{sid}", f"Mouth_{sid}", "mouth", face_parts.mouth(face, sid, mouths, colors, lod), mouths, style=sid) for sid in face_parts.MOUTHS},
            "eyebrows": save("face", "eyebrows", "Eyebrows", "eyebrows", face_parts.brows(face, brows, colors["brow"], lod), brows),
            "face_fx": {fid: save("face", f"fx_{fid}", f"FaceFX_{fid}", f"fx_{fid}", face_parts.effect(face, fid, colors[fid], lod)) for fid in ("blush", "tears", "sweat")},
        }
    return result


def generate_highpoly_accessories(out_dir: Path, helpers):
    colors = {
        "hair": [0.24, 0.18, 0.14, 1.0], "stubble": [0.46, 0.39, 0.34, 1.0], "brow": [0.22, 0.16, 0.12, 1.0],
        "skin": face_parts.skin_color((out_dir / "textures/skin_mannequin_matte.png").read_bytes()),
        "eye_sclera": [0.96, 0.96, 0.98, 1.0], "eye_iris": [0.16, 0.24, 0.36, 1.0], "eye_lash": [0.10, 0.08, 0.07, 1.0],
        "eye_pupil": [0.025, 0.025, 0.035, 1.0], "eye_highlight": [1.0, 1.0, 1.0, 1.0], "lips": [0.68, 0.34, 0.32, 1.0], "mouth_cavity": [0.055, 0.012, 0.016, 1.0],
        "blush": [0.92, 0.45, 0.48, 1.0], "tears": [0.42, 0.78, 0.96, 1.0], "sweat": [0.55, 0.86, 0.98, 1.0],
    }
    return write_accessories(out_dir, "highpoly", build_hp_regions, colors, {"": 0.45, "skin": 0.44, "hair": 0.72, "hair_stubble": 0.78, "eye_lash": 0.70, "mouth_cavity": 0.85}, helpers)
