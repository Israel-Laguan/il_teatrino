#!/usr/bin/env python3
"""Midground (5-20m background & medium close-up) stylized human generator for `il_teatrino_humanoid_v1`.

Emits a dedicated `midground` package alongside `lowpoly` and `highpoly`:
- `LOD0`: sculpted human with facial relief (brow ridge, orbital sockets, cheekbones, ears),
  articulated 5-finger hands (palm + opposing thumb + 4 curled fingers), warm human 2x2 skin atlas
  (`textures/skin_human_midground.png`, `roughnessFactor=0.56`, `metallicFactor=0.01`).
- `LOD1`: 10-20m crowd human with sculpted face & thumb + finger-cluster hands.
- `LOD2`: 4-vert alpha-masked 2D billboard card (`256x512` warm human silhouette PNG).
- Smooth refitted garments (`tunic`, `jacket`, `shorts`, `trousers`) with exact 17-joint IBMs.
- Layered contoured hair & detailed facial features (nostril wings, curved lashes, cupid's-bow lips).
"""
import io
import math
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw
from tools.generators import gen_highpoly_v1 as hp


def generate_human_midground_texture(tex_dir: Path) -> bytes:
    """Generate a 512x512 2x2-atlas warm natural human skin PNG with soft anatomical shading."""
    tex_dir.mkdir(parents=True, exist_ok=True)
    size = 512
    arr = np.zeros((size, size, 3), dtype=np.float32)
    base_rgb = (228.0, 192.0, 168.0)
    sub_y = np.linspace(-1.0, 1.0, 256, dtype=np.float32)[:, None]
    sub_x = np.linspace(-1.0, 1.0, 256, dtype=np.float32)[None, :]
    grad = -sub_y * 11.0 - (sub_x ** 2) * 7.0
    for qy, qx in [(0, 0), (0, 256), (256, 0), (256, 256)]:
        arr[qy:qy + 256, qx:qx + 256, 0] = np.clip(base_rgb[0] + grad, 0, 255)
        arr[qy:qy + 256, qx:qx + 256, 1] = np.clip(base_rgb[1] + grad * 0.92, 0, 255)
        arr[qy:qy + 256, qx:qx + 256, 2] = np.clip(base_rgb[2] + grad * 0.85, 0, 255)
    img = Image.fromarray(arr.astype(np.uint8), mode="RGB")
    dr = ImageDraw.Draw(img)
    # Subtle warm cheek flush in the head quadrant (top-left)
    dr.ellipse([52, 134, 108, 174], fill=(224, 168, 152))
    dr.ellipse([148, 134, 204, 174], fill=(224, 168, 152))
    out = tex_dir / "skin_human_midground.png"
    img.save(out)
    return out.read_bytes()


def _face_relief_fn(y_norm, strength=1.0):
    """Subtle anatomical facial relief on the head loft front (+Z, theta near 0)."""
    def fn(theta, du, dv):
        front = np.maximum(np.cos(theta), 0.0)
        # Brow ridge
        brow = math.exp(-((y_norm - 0.66) / 0.065) ** 2) * (front ** 2.2) * 0.0055
        # Soft orbital eye socket depression
        eye_y = math.exp(-((y_norm - 0.56) / 0.060) ** 2)
        eye_l = np.exp(-((theta - 0.34) / 0.22) ** 2)
        eye_r = np.exp(-((theta + 0.34) / 0.22) ** 2)
        orbit = -eye_y * (eye_l + eye_r) * 0.0050
        # Cheekbone fullness
        cheek_y = math.exp(-((y_norm - 0.44) / 0.075) ** 2)
        cheek_l = np.exp(-((theta - 0.62) / 0.30) ** 2)
        cheek_r = np.exp(-((theta + 0.62) / 0.30) ** 2)
        cheek = cheek_y * (cheek_l + cheek_r) * 0.0065
        # Subtle chin button forward
        chin = math.exp(-((y_norm - 0.11) / 0.060) ** 2) * (front ** 2.8) * 0.0045
        dv = dv + strength * (brow + orbit + cheek + chin)
        return du, dv
    return fn


def _make_five_finger_hand(wrist_x, shoulder_y, chest_z, hand_len, hand_r, hand_d, sign, jname, detail):
    """Build articulated stylized human hand lofts (5 fingers on LOD0, palm+thumb+clusters on LOD1)."""
    axis = "+X" if sign > 0 else "-X"
    lofts = []

    # 1. Contoured palm
    n_palm = 10 if detail == "lod0" else 6
    s_palm = 16 if detail == "lod0" else 10
    p_len = hand_len * 0.58
    palm_ctrl = [
        (wrist_x - hand_r * 0.28, 0.56, 0.62),
        (wrist_x + p_len * 0.25, 0.72, 0.88),
        (wrist_x + p_len * 0.65, 0.66, 1.02),
        (wrist_x + p_len * 0.96, 0.54, 0.96),
        (wrist_x + p_len * 1.06, 0.28, 0.52),
    ]
    ps = hp.sample_cubic_profile(palm_ctrl, n_palm)
    palm_rings = [
        ([sign * xx, shoulder_y - 0.004 * (i / max(n_palm - 1, 1)), chest_z], max(hand_r * rt, 0.002), max(hand_d * rd, 0.002), i / max(n_palm - 1, 1), [(jname, 1.0)])
        for i, (xx, rt, rd) in enumerate(ps)
    ]
    lofts.append((palm_rings, axis, s_palm, True, True))

    # 2. Opposing thumb (forward +Z side, gently angled out and slightly down)
    n_th = 7 if detail == "lod0" else 5
    s_th = 10 if detail == "lod0" else 8
    th_r = max(hand_r * 0.24, 0.004)
    th_len = hand_len * 0.42
    th_rings = []
    for i in range(n_th):
        t = i / (n_th - 1)
        xx = sign * (wrist_x + p_len * 0.24 + th_len * 0.78 * t)
        yy = shoulder_y - th_len * 0.34 * t
        zz = chest_z + hand_d * 0.76 + th_len * 0.42 * t
        rr = th_r * (1.12 - 0.28 * t) * (0.45 if i == n_th - 1 else 1.0)
        th_rings.append(([xx, yy, zz], max(rr, 0.002), max(rr * 0.92, 0.002), t, [(jname, 1.0)]))
    lofts.append((th_rings, axis, s_th, True, True))

    if detail == "lod0":
        # 3. Four distinct staggered naturally-curled fingers: index, middle, ring, pinky
        specs = [
            (0.60, 0.90, 0.20, 0.006),
            (0.20, 1.00, 0.21, 0.008),
            (-0.20, 0.93, 0.20, 0.009),
            (-0.58, 0.76, 0.17, 0.010),
        ]
        n_f, s_f = 7, 10
        f_base_x = wrist_x + p_len * 0.88
        for z_frac, len_s, r_s, curl in specs:
            fr = max(hand_d * r_s, 0.0035)
            fl = hand_len * 0.50 * len_s
            rings = []
            for i in range(n_f):
                t = i / (n_f - 1)
                xx = sign * (f_base_x + fl * t)
                yy = shoulder_y - 0.004 - curl * (t ** 1.7)
                zz = chest_z + z_frac * hand_d * 0.82
                rr = fr * (1.06 - 0.34 * t) * (0.42 if i == n_f - 1 else 1.0)
                rings.append(([xx, yy, zz], max(rr, 0.0018), max(rr * 0.94, 0.0018), t, [(jname, 1.0)]))
            lofts.append((rings, axis, s_f, True, True))
    else:
        # LOD1: 2 lightweight gently curved finger clusters preserving human silhouette
        f_base_x = wrist_x + p_len * 0.86
        for z_frac, len_s, r_z in [(0.36, 0.96, 0.42), (-0.34, 0.88, 0.40)]:
            fl = hand_len * 0.46 * len_s
            rings = []
            for i in range(5):
                t = i / 4.0
                xx = sign * (f_base_x + fl * t)
                yy = shoulder_y - 0.004 - 0.008 * (t ** 1.6)
                zz = chest_z + z_frac * hand_d * 0.78
                ry = max(hand_r * 0.30 * (1.0 - 0.30 * t), 0.002)
                rz = max(hand_d * r_z * (1.0 - 0.25 * t), 0.002)
                rings.append(([xx, yy, zz], ry, rz, t, [(jname, 1.0)]))
            lofts.append((rings, axis, 8, True, True))

    return lofts


def build_mg_regions(spec, rig, morph_scales_fn, detail="lod0", morph_mode=None, pad_torso=0.0, pad_limb=0.0):
    """Build midground stylized human regions (facial relief + 5-finger hands + tucked ears)."""
    regs = hp.build_hp_regions(spec, rig, morph_scales_fn, detail=detail, morph_mode=morph_mode, pad_torso=pad_torso, pad_limb=pad_limb)

    # Enhance `body_head` with integrated facial relief
    head_lofts = regs["body_head"]
    head_rings = head_lofts[0][0]
    head_axis, head_segs, cb, ct = head_lofts[0][1:]
    enhanced_head_rings = []
    for ring in head_rings:
        c, rx, rz, v_loc, jw = ring[:5]
        sfn = _face_relief_fn(v_loc, strength=1.0) if 0.08 <= v_loc <= 0.78 else None
        enhanced_head_rings.append((c, rx, rz, v_loc, jw, sfn))
    regs["body_head"] = [(enhanced_head_rings, head_axis, head_segs, cb, ct)] + list(head_lofts[1:])

    # Upgrade `body_hands` to articulated 5-finger hands (LOD0) / palm+thumb+clusters (LOD1)
    if pad_limb == 0.0:
        wp = rig["world_pos"]
        wrist_x = float(wp["hand.L"][0])
        shoulder_y = float(wp["upper_arm.L"][1])
        hand_r = spec.hand_t * 0.50
        hand_d = spec.hand_d * 0.50
        regs["body_hands"] = (
            _make_five_finger_hand(wrist_x, shoulder_y, spec.chest_z, spec.hand_len, hand_r, hand_d, 1.0, "hand.L", detail)
            + _make_five_finger_hand(wrist_x, shoulder_y, spec.chest_z, spec.hand_len, hand_r, hand_d, -1.0, "hand.R", detail)
        )
    return regs


def render_mg_billboard_png(spec, rig) -> bytes:
    """Render a 256x512 warm human silhouette PNG for midground LOD2."""
    raw = hp.render_hp_billboard_png(spec, rig)
    img = Image.open(io.BytesIO(raw)).convert("RGBA")
    arr = np.array(img, dtype=np.float32)
    alpha = arr[:, :, 3] > 0
    # Warm human tint shift over studio matte silhouette
    arr[alpha, 0] = np.clip(arr[alpha, 0] * 0.98, 0, 255)
    arr[alpha, 1] = np.clip(arr[alpha, 1] * 0.85, 0, 255)
    arr[alpha, 2] = np.clip(arr[alpha, 2] * 0.75, 0, 255)
    buf = io.BytesIO()
    Image.fromarray(arr.astype(np.uint8), mode="RGBA").save(buf, format="PNG")
    return buf.getvalue()


def _write_mg_body_glb(path, spec, rig, extras_tag, detail, helpers, morph_targets=None, skin_png=None):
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

    base_regs = build_mg_regions(spec, rig, morph_scales_fn, detail=detail)
    morphed_regs = {}
    if morph_targets:
        for mt in morph_targets:
            if mt != "hair_length":
                morphed_regs[mt] = build_mg_regions(spec, rig, morph_scales_fn, detail=detail, morph_mode=mt)

    ibms = make_ibms(wp)
    chunks = [ibms.tobytes()]
    accessors = [{"bufferView": 0, "componentType": 5126, "count": len(joint_order), "type": "MAT4"}]
    meshes, mesh_nodes = [], []
    base_node_idx = len(joint_order) + 1
    total_verts = 0

    for rname, _ in body_regions:
        lofts = base_regs.get(rname)
        if not lofts:
            continue
        uv_rect = region_uv_rect.get(rname, (0.0, 0.0, 1.0, 1.0))
        verts, norms, uvs, joints, weights, indices = hp.merge_lofts_np(lofts, uv_rect, joint_index)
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
                    mv, _, _, _, _, _ = hp.merge_lofts_np(morphed_regs[mt][rname], uv_rect, joint_index)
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

    skin_pbr = {"baseColorFactor": [1.0, 1.0, 1.0, 1.0], "metallicFactor": 0.01, "roughnessFactor": 0.56}
    images_out = None
    if skin_png:
        img_bv = len(chunks)
        chunks.append(skin_png)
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
        "asset": {"version": "2.0", "generator": "il-teatrino gen_midground_v1.py"},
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


def _write_mg_billboard(path, spec, rig, extras_tag, helpers):
    png_bytes = render_mg_billboard_png(spec, rig)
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
        "asset": {"version": "2.0", "generator": "il-teatrino gen_midground_v1.py"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [0], "extras": {"il_teatrino": extras_tag}}],
        "nodes": [{"name": f"billboard_mg_{spec.id}", "mesh": 0, "extras": {"il_teatrino": extras_tag}}],
        "materials": [{
            "name": "billboard", "alphaMode": "MASK", "alphaCutoff": 0.5, "doubleSided": True,
            "pbrMetallicRoughness": {"baseColorFactor": [1, 1, 1, 1], "baseColorTexture": {"index": 0}, "metallicFactor": 0.0, "roughnessFactor": 0.6},
        }],
        "meshes": [{"name": f"billboard_mg_{spec.id}", "primitives": [{"attributes": {"POSITION": 0, "NORMAL": 1, "TEXCOORD_0": 2}, "indices": 3, "material": 0}]}],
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


def generate_archetype_midground(out_dir: Path, spec, rig, base_tag, morph_targets, skin_png: bytes, helpers):
    """Generate midground LOD0/LOD1/LOD2 + garments for one archetype."""
    if spec.id == "adult":
        mg0_rel = "midground/il_teatrino_humanoid_v1_mg_lod0.glb"
        mg1_rel = "midground/il_teatrino_humanoid_v1_mg_lod1.glb"
        mg2_rel = "midground/il_teatrino_humanoid_v1_mg_lod2.glb"
        g_prefix = "midground/garments/"
    else:
        mg0_rel = f"midground/archetypes/body_{spec.id}_mg_lod0.glb"
        mg1_rel = f"midground/archetypes/body_{spec.id}_mg_lod1.glb"
        mg2_rel = f"midground/archetypes/body_{spec.id}_mg_lod2.glb"
        g_prefix = f"midground/archetypes/garments/{spec.id}/"

    v0 = _write_mg_body_glb(out_dir / mg0_rel, spec, rig, dict(base_tag, quality="midground", lod=0), "lod0", helpers, morph_targets, skin_png)
    v1 = _write_mg_body_glb(out_dir / mg1_rel, spec, rig, dict(base_tag, quality="midground", lod=1), "lod1", helpers, morph_targets, skin_png)
    v2 = _write_mg_billboard(out_dir / mg2_rel, spec, rig, dict(base_tag, quality="midground", lod=2, kind="billboard"), helpers)

    garments = {
        "tunic": f"{g_prefix}garment_top_tunic.glb",
        "jacket": f"{g_prefix}garment_top_jacket.glb",
        "shorts": f"{g_prefix}garment_bottom_shorts.glb",
        "trousers": f"{g_prefix}garment_bottom_trousers.glb",
    }
    for vname, color, hide_r, mat_n in [
        ("tunic", [0.17, 0.36, 0.52, 1.0], ["torso"], "garment_top"),
        ("jacket", [0.62, 0.16, 0.17, 1.0], ["torso", "upper_arms"], "garment_top"),
        ("shorts", [0.69, 0.55, 0.34, 1.0], ["upper_legs"], "garment_bottom"),
        ("trousers", [0.18, 0.20, 0.23, 1.0], ["upper_legs", "lower_legs"], "garment_bottom"),
    ]:
        slot = "top" if vname in ("tunic", "jacket") else "bottom"
        hp._write_hp_garment(
            out_dir / garments[vname], f"Garment{slot.title()}{vname.title()}", spec, rig, vname, color,
            {"schema": 1, "kind": "garment", "quality": "midground", "skeleton": "il_teatrino_humanoid_v1", "archetype": spec.id, "slot": slot, "variant": vname, "hide_body_regions": hide_r},
            helpers, morph_targets, mat_n,
        )

    return {
        "lods": {
            "lod0": f"models/canonical/{mg0_rel}",
            "lod1": f"models/canonical/{mg1_rel}",
            "lod2": f"models/canonical/{mg2_rel}",
        },
        "lod_vertices": {"lod0": v0, "lod1": v1, "lod2": v2},
        "garments": {k: f"models/canonical/{v}" for k, v in garments.items()},
    }


def generate_midground_accessories(out_dir: Path, helpers):
    """Generate warm human-tinted, layered contoured hair & detailed facial features (LOD0 & LOD1)."""
    hw, hh, hd = 0.17, 0.21, 0.19
    cy, cz = 0.0945, 0.01
    top_y = cy + hh * 0.50
    w_outer, d_outer = hw + 0.022, hd + 0.022
    face_z = cz + hd * 0.50
    hair_rgba = [0.22, 0.15, 0.11, 1.0]
    stubble_rgba = [0.42, 0.34, 0.29, 1.0]
    skin_rgba = [0.89, 0.75, 0.66, 1.0]  # matches skin_human_midground.png
    white_rgba = [0.97, 0.96, 0.95, 1.0]
    iris_rgba = [0.18, 0.28, 0.42, 1.0]
    lash_rgba = [0.10, 0.07, 0.06, 1.0]
    lip_rgba = [0.74, 0.38, 0.36, 1.0]
    cavity_rgba = [0.24, 0.06, 0.08, 1.0]
    brow_rgba = [0.20, 0.14, 0.10, 1.0]

    hair_styles = {
        "straight": (
            [
                ([0.0, top_y + 0.014, cz], [w_outer + 0.008, 0.044, d_outer + 0.008], None),
                ([0.0, top_y - 0.010, face_z - 0.010], [w_outer * 0.88, 0.036, 0.040], None),
                ([0.0, cy + hh * 0.06, cz - d_outer * 0.50 - 0.010], [w_outer + 0.006, hh * 0.94, 0.038], None),
                ([w_outer * 0.50 + 0.004, cy + hh * 0.08, cz - 0.012], [0.028, hh * 0.82, d_outer * 0.62], None),
                ([-(w_outer * 0.50 + 0.004), cy + hh * 0.08, cz - 0.012], [0.028, hh * 0.82, d_outer * 0.62], None),
            ],
            ["hair_top", "hair_top", "hair_back", "hair_side", "hair_side"],
        ),
        "semibald": ([([w_outer * 0.50 + 0.005, cy - hh * 0.04, cz - 0.025], [0.026, hh * 0.42, d_outer * 0.58], None), ([-(w_outer * 0.50 + 0.005), cy - hh * 0.04, cz - 0.025], [0.026, hh * 0.42, d_outer * 0.58], None), ([0.0, cy - hh * 0.08, cz - d_outer * 0.50 - 0.010], [w_outer + 0.010, hh * 0.44, 0.030], None)], ["hair_fringe", "hair_fringe", "hair_fringe"]),
        "ponytail": ([([0.0, top_y + 0.012, cz], [w_outer + 0.006, 0.040, d_outer + 0.006], None), ([0.0, cy + hh * 0.14, cz - d_outer * 0.50 - 0.008], [w_outer * 0.96, hh * 0.72, 0.030], None), ([0.0, cy + hh * 0.02, cz - d_outer * 0.50 - 0.038], [0.056, 0.042, 0.042], None), ([0.0, cy - hh * 0.36, cz - d_outer * 0.50 - 0.050], [0.056, 0.16, 0.050], None)], ["hair_top", "hair_top", "hair_top", "hair_tail"]),
        "twintails": ([([0.0, top_y + 0.012, cz], [w_outer + 0.006, 0.038, d_outer + 0.006], None), ([w_outer * 0.50 + 0.024, cy + hh * 0.16, cz - 0.02], [0.044, 0.044, 0.044], None), ([-(w_outer * 0.50 + 0.024), cy + hh * 0.16, cz - 0.02], [0.044, 0.044, 0.044], None), ([w_outer * 0.50 + 0.040, cy - hh * 0.24, cz - 0.025], [0.048, 0.18, 0.048], None), ([-(w_outer * 0.50 + 0.040), cy - hh * 0.24, cz - 0.025], [0.048, 0.18, 0.048], None)], ["hair_top", "hair_top", "hair_top", "hair_tail", "hair_tail"]),
        "afro": ([([0.0, top_y + 0.055, cz - 0.020], [hw + 0.14, 0.13, hd + 0.11], None), ([0.0, cy + 0.035, cz - 0.055], [hw + 0.16, hh + 0.06, hd + 0.07], None), ([hw * 0.50 + 0.045, cy + 0.055, cz - 0.030], [0.09, hh * 0.88, hd * 0.86], None), ([-(hw * 0.50 + 0.045), cy + 0.055, cz - 0.030], [0.09, hh * 0.88, hd * 0.86], None)], ["hair_puff", "hair_puff", "hair_puff", "hair_puff"]),
        "curly": ([([0.0, top_y + 0.028, cz], [w_outer + 0.038, 0.060, d_outer + 0.030], None), ([w_outer * 0.50 + 0.018, cy + 0.035, cz - 0.015], [0.050, hh * 0.74, 0.080], None), ([-(w_outer * 0.50 + 0.018), cy + 0.035, cz - 0.015], [0.050, hh * 0.74, 0.080], None), ([0.0, cy + 0.015, cz - d_outer * 0.50 - 0.022], [w_outer + 0.044, hh * 0.80, 0.064], None)], ["hair_top", "hair_curl", "hair_curl", "hair_curl"]),
    }
    facial_styles = {
        "light_stubble": ([([0.0, 0.022, face_z + 0.003], [hw * 0.88, 0.060, 0.008], None), ([0.0, 0.048, face_z + 0.003], [hw * 0.54, 0.016, 0.008], None)], stubble_rgba),
        "mustache": ([([0.0, 0.050, face_z + 0.009], [0.096, 0.022, 0.018], None), ([0.048, 0.044, face_z + 0.007], [0.018, 0.022, 0.016], None), ([-0.048, 0.044, face_z + 0.007], [0.018, 0.022, 0.016], None)], hair_rgba),
        "goatee": ([([0.0, 0.050, face_z + 0.009], [0.088, 0.020, 0.016], None), ([0.036, 0.028, face_z + 0.008], [0.016, 0.042, 0.015], None), ([-0.036, 0.028, face_z + 0.008], [0.016, 0.042, 0.015], None), ([0.0, 0.004, face_z + 0.007], [0.084, 0.030, 0.020], None)], hair_rgba),
        "chin": ([([0.0, -0.006, face_z + 0.006], [0.072, 0.044, 0.024], None), ([0.0, -0.026, face_z + 0.009], [0.052, 0.028, 0.022], None)], hair_rgba),
    }
    # Noses with bridge, rounded tip, and subtle bilateral nostril wings
    def nose_with_wings(bridge_y, bridge_w, bridge_h, bridge_d, tip_y, tip_w, tip_h, tip_d, wing_x):
        return [
            ([0.0, bridge_y, face_z + bridge_d * 0.50], [bridge_w, bridge_h, bridge_d], None),
            ([0.0, tip_y, face_z + tip_d * 0.62], [tip_w, tip_h, tip_d], None),
            ([wing_x, tip_y - 0.002, face_z + tip_d * 0.40], [tip_w * 0.52, tip_h * 0.85, tip_d * 0.72], None),
            ([-wing_x, tip_y - 0.002, face_z + tip_d * 0.40], [tip_w * 0.52, tip_h * 0.85, tip_d * 0.72], None),
        ]
    noses = {
        "straight": nose_with_wings(0.094, 0.024, 0.050, 0.026, 0.072, 0.028, 0.016, 0.024, 0.015),
        "button": nose_with_wings(0.087, 0.022, 0.028, 0.022, 0.078, 0.026, 0.016, 0.020, 0.014),
        "wide": nose_with_wings(0.092, 0.032, 0.044, 0.024, 0.073, 0.038, 0.018, 0.026, 0.022),
        "long": nose_with_wings(0.094, 0.022, 0.062, 0.036, 0.064, 0.024, 0.018, 0.030, 0.014),
        "aquiline": nose_with_wings(0.098, 0.024, 0.042, 0.036, 0.068, 0.026, 0.018, 0.032, 0.015),
        "flat": nose_with_wings(0.089, 0.032, 0.038, 0.014, 0.074, 0.034, 0.014, 0.016, 0.019),
    }
    eye_specs = {
        "standard": (0.038, 0.118, 0.034, 0.022, 0.015, 0.016, 0.004, 0.007),
        "anime_big": (0.039, 0.118, 0.042, 0.040, 0.026, 0.030, 0.006, 0.012),
        "almond_asian": (0.039, 0.119, 0.038, 0.014, 0.014, 0.011, 0.004, 0.006),
        "comic": (0.037, 0.120, 0.040, 0.034, 0.012, 0.014, 0.005, 0.010),
        "bored": (0.038, 0.118, 0.036, 0.020, 0.015, 0.013, 0.005, 0.012),
        "round": (0.038, 0.118, 0.030, 0.028, 0.016, 0.018, 0.004, 0.009),
    }
    mouth_specs = {"standard": (0.048, 0.009), "full": (0.052, 0.014), "thin": (0.050, 0.006), "small_anime": (0.028, 0.007), "comic": (0.068, 0.010)}
    brow_boxes = [([0.028, 0.146, face_z + 0.007], [0.022, 0.007, 0.006], None), ([0.048, 0.145, face_z + 0.006], [0.020, 0.006, 0.006], None), ([-0.028, 0.146, face_z + 0.007], [0.022, 0.007, 0.006], None), ([-0.048, 0.145, face_z + 0.006], [0.020, 0.006, 0.006], None)]
    fx_specs = {
        "blush": ([([0.050, 0.086, face_z + 0.004], [0.032, 0.016, 0.004], None), ([-0.050, 0.086, face_z + 0.004], [0.032, 0.016, 0.004], None)], [0.92, 0.45, 0.48, 1.0]),
        "tears": ([([0.038, 0.098, face_z + 0.006], [0.018, 0.008, 0.005], None), ([-0.038, 0.098, face_z + 0.006], [0.018, 0.008, 0.005], None), ([0.040, 0.072, face_z + 0.006], [0.008, 0.046, 0.005], None), ([-0.040, 0.072, face_z + 0.006], [0.008, 0.046, 0.005], None)], [0.42, 0.78, 0.96, 1.0]),
        "sweat": ([([0.068, 0.148, face_z + 0.003], [0.014, 0.022, 0.010], None), ([0.068, 0.132, face_z + 0.004], [0.020, 0.016, 0.012], None)], [0.55, 0.86, 0.98, 1.0]),
    }

    result = {}
    for lod_idx, (u_segs, v_segs, suffix) in [(0, (20, 11, "")), (1, (10, 6, "_lod1"))]:
        hm, fm, nm, em, mm, fxm = {}, {}, {}, {}, {}, {}
        for sid, (boxes, tags) in hair_styles.items():
            rel = f"midground/hair/hair_{sid}{suffix}.glb"
            hp._write_smooth_prop_glb(out_dir / rel, f"Hair_{sid}", [(boxes, hair_rgba, tags)],
                                      {"schema": 1, "kind": "prop", "quality": "midground", "lod": lod_idx, "socket": "hair", "style": sid, "offset_m": [0, 0, 0], "rot_deg": [0, 0, 0]},
                                      helpers, u_segs, v_segs, morph_targets=["hair_length"], mat_names=["hair"], roughness=0.68, exp=0.72 if sid == "afro" else 0.54)
            hm[sid] = f"models/canonical/{rel}"
        for sid, (boxes, rgba) in facial_styles.items():
            rel = f"midground/hair/facial_{sid}{suffix}.glb"
            hp._write_smooth_prop_glb(out_dir / rel, f"FacialHair_{sid}", [(boxes, rgba, None)],
                                      {"schema": 1, "kind": "prop", "quality": "midground", "lod": lod_idx, "socket": "facial_hair", "style": sid, "offset_m": [0, 0, 0], "rot_deg": [0, 0, 0]},
                                      helpers, u_segs, v_segs, mat_names=["hair_stubble" if sid == "light_stubble" else "hair"], roughness=0.76)
            fm[sid] = f"models/canonical/{rel}"
        for sid, boxes in noses.items():
            rel = f"midground/face/nose_{sid}{suffix}.glb"
            hp._write_smooth_prop_glb(out_dir / rel, f"Nose_{sid}", [(boxes, skin_rgba, None)],
                                      {"schema": 1, "kind": "prop", "quality": "midground", "lod": lod_idx, "socket": "nose", "style": sid, "offset_m": [0, 0, 0], "rot_deg": [0, 0, 0]},
                                      helpers, u_segs, v_segs, mat_names=["skin"], roughness=0.56, exp=0.72)
            nm[sid] = f"models/canonical/{rel}"
        for sid, (ex, ey, w, h, iw, ih, lash_h, lid_h) in eye_specs.items():
            sclera = [([ex, ey, face_z + 0.003], [w, h, 0.007], None), ([-ex, ey, face_z + 0.003], [w, h, 0.007], None)]
            iris = [([ex, ey, face_z + 0.0055], [iw, ih, 0.006], None), ([-ex, ey, face_z + 0.0055], [iw, ih, 0.006], None)]
            lids = [([ex, ey + h * 0.42, face_z + 0.0075], [w + 0.004, lid_h, 0.005], None), ([-ex, ey + h * 0.42, face_z + 0.0075], [w + 0.004, lid_h, 0.005], None), ([ex, ey - h * 0.45, face_z + 0.0075], [w + 0.004, lid_h * 0.7, 0.005], None), ([-ex, ey - h * 0.45, face_z + 0.0075], [w + 0.004, lid_h * 0.7, 0.005], None)]
            lashes = [([ex, ey + h * 0.50, face_z + 0.0095], [w + 0.005, lash_h, 0.004], None), ([-ex, ey + h * 0.50, face_z + 0.0095], [w + 0.005, lash_h, 0.004], None)]
            prims = [(sclera, white_rgba, ["sclera", "sclera"]), (iris, iris_rgba, ["iris", "iris"]), (lids, skin_rgba, ["lid_upper", "lid_upper", "lid_lower", "lid_lower"]), (lashes, lash_rgba, ["lash_upper", "lash_upper"])]
            rel = f"midground/face/eyes_{sid}{suffix}.glb"
            hp._write_smooth_prop_glb(out_dir / rel, f"Eyes_{sid}", prims,
                                      {"schema": 1, "kind": "prop", "quality": "midground", "lod": lod_idx, "socket": "eyes", "style": sid, "offset_m": [0, 0, 0], "rot_deg": [0, 0, 0]},
                                      helpers, u_segs, v_segs, morph_targets=helpers["EYE_EXPR_MORPHS"], mat_names=["eye_sclera", "eye_iris", "skin", "eye_lash"], roughness=0.38, exp=0.72)
            em[sid] = f"models/canonical/{rel}"
        for sid, (mw, lh) in mouth_specs.items():
            my = 0.036
            lips = [([0.0, my + lh * 0.55, face_z + 0.005], [mw * 0.72, lh, 0.007], None), ([0.0, my - lh * 0.55, face_z + 0.005], [mw * 0.74, lh * 1.15, 0.007], None), ([mw * 0.44, my, face_z + 0.005], [mw * 0.22, lh * 0.9, 0.006], None), ([-mw * 0.44, my, face_z + 0.005], [mw * 0.22, lh * 0.9, 0.006], None)]
            cavity = [([0.0, my, face_z + 0.003], [mw * 0.72, lh * 0.6, 0.005], None)]
            rel = f"midground/face/mouth_{sid}{suffix}.glb"
            hp._write_smooth_prop_glb(out_dir / rel, f"Mouth_{sid}", [(lips, lip_rgba, ["lip_up", "lip_lo", "lip_l", "lip_r"]), (cavity, cavity_rgba, ["cavity"])],
                                      {"schema": 1, "kind": "prop", "quality": "midground", "lod": lod_idx, "socket": "mouth", "style": sid, "offset_m": [0, 0, 0], "rot_deg": [0, 0, 0]},
                                      helpers, u_segs, v_segs, morph_targets=helpers["MOUTH_EXPR_MORPHS"], mat_names=["lips", "mouth_cavity"], roughness=0.48, exp=0.72)
            mm[sid] = f"models/canonical/{rel}"
        brows_rel = f"midground/face/eyebrows{suffix}.glb"
        hp._write_smooth_prop_glb(out_dir / brows_rel, "Eyebrows", [(brow_boxes, brow_rgba, ["brow_in", "brow_out", "brow_in", "brow_out"])],
                                  {"schema": 1, "kind": "prop", "quality": "midground", "lod": lod_idx, "socket": "eyebrows", "offset_m": [0, 0, 0], "rot_deg": [0, 0, 0]},
                                  helpers, u_segs, v_segs, morph_targets=helpers["BROW_EXPR_MORPHS"], mat_names=["hair"], roughness=0.68)
        for fid, (boxes, rgba) in fx_specs.items():
            rel = f"midground/face/fx_{fid}{suffix}.glb"
            hp._write_smooth_prop_glb(out_dir / rel, f"FaceFX_{fid}", [(boxes, rgba, None)],
                                      {"schema": 1, "kind": "prop", "quality": "midground", "lod": lod_idx, "socket": f"fx_{fid}", "offset_m": [0, 0, 0], "rot_deg": [0, 0, 0]},
                                      helpers, u_segs, v_segs, roughness=0.35, exp=0.75)
            fxm[fid] = f"models/canonical/{rel}"
        result[f"lod{lod_idx}"] = {
            "hair_styles": hm, "facial_hair": fm, "nose_styles": nm,
            "eye_styles": em, "mouth_styles": mm, "eyebrows": f"models/canonical/{brows_rel}", "face_fx": fxm,
        }
    return result
