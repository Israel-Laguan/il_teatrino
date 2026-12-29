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
from tools.generators import face_parts, gen_highpoly_v1 as hp


def generate_human_midground_texture(tex_dir: Path) -> bytes:
    """Generate a 512x512 2x2-atlas warm natural human skin PNG with soft anatomical shading."""
    tex_dir.mkdir(parents=True, exist_ok=True)
    size = 512
    arr = np.zeros((size, size, 3), dtype=np.float32)
    base_rgb = (228.0, 192.0, 168.0)
    sub_y = np.linspace(-1.0, 1.0, 256, dtype=np.float32)[:, None]
    sub_x = np.linspace(-1.0, 1.0, 256, dtype=np.float32)[None, :]
    # Only on the head, down to the neck, so that no line shows where two parts of the body meet
    grad = (-sub_y * 11.0 - (sub_x ** 2) * 7.0) * np.clip((0.62 - sub_y) / 0.3, 0.0, 1.0)
    for qy, qx in [(0, 0), (0, 256), (256, 0), (256, 256)]:
        arr[qy:qy + 256, qx:qx + 256, 0] = np.clip(base_rgb[0] + grad, 0, 255)
        arr[qy:qy + 256, qx:qx + 256, 1] = np.clip(base_rgb[1] + grad * 0.92, 0, 255)
        arr[qy:qy + 256, qx:qx + 256, 2] = np.clip(base_rgb[2] + grad * 0.85, 0, 255)
        grad = np.zeros_like(grad)
    # Warm cheeks in the head quadrant (top-left), where the cheekbones are
    y, x = np.mgrid[0:256, 0:256]
    flush = sum(np.exp(-(((x - cx) / 13) ** 2) - ((y - 126) / 13) ** 2) for cx in (103, 153))[..., None] * 0.55
    arr[:256, :256] += flush * (np.array([224.0, 168.0, 152.0]) - arr[:256, :256])
    img = Image.fromarray(arr.astype(np.uint8), mode="RGB")
    out = tex_dir / "skin_human_midground.png"
    img.save(out)
    return out.read_bytes()


def _make_five_finger_hand(wrist_x, shoulder_y, chest_z, hand_len, hand_r, hand_d, sign, jname, detail, wrist, segs):
    """Build articulated stylized human hand lofts (5 fingers on LOD0, palm+thumb+clusters on LOD1)."""
    axis = "+X" if sign > 0 else "-X"
    lofts = []

    # 1. Contoured palm
    n_palm = 10 if detail == "lod0" else 6
    p_len = hand_len * 0.58
    palm_ctrl = [
        # The first ring is the last one of the forearm.
        (wrist_x, wrist[0] / hand_r, wrist[1] / hand_d),
        (wrist_x + p_len * 0.25, 0.72, 0.88),
        (wrist_x + p_len * 0.65, 0.66, 1.02),
        (wrist_x + p_len * 0.96, 0.54, 0.96),
        (wrist_x + p_len * 1.06, 0.28, 0.52),
    ]
    ps = hp.sample_cubic_profile(palm_ctrl, n_palm)
    palm_rings = [
        ([sign * xx, shoulder_y - 0.004 * (i / max(n_palm - 1, 1)), chest_z], max(hand_d * rd, 0.002), max(hand_r * rt, 0.002), i / max(n_palm - 1, 1), [(jname, 1.0)])
        for i, (xx, rt, rd) in enumerate(ps)
    ]
    lofts.append((palm_rings, axis, segs, True, True))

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
    regs = hp.build_hp_regions(spec, rig, morph_scales_fn, detail=detail, morph_mode=morph_mode, pad_torso=pad_torso, pad_limb=pad_limb, relief=1.0)

    # Upgrade `body_hands` to articulated 5-finger hands (LOD0) / palm+thumb+clusters (LOD1)
    if pad_limb == 0.0:
        wp = rig["world_pos"]
        wrist_x = float(wp["hand.L"][0])
        shoulder_y = float(wp["upper_arm.L"][1])
        hand_r = spec.hand_t * 0.50
        hand_d = spec.hand_d * 0.50
        regs["body_hands"] = [
            loft for sign, name in ((1.0, "L"), (-1.0, "R")) for loft in
            regs["hand"](_make_five_finger_hand(wrist_x, shoulder_y, spec.chest_z, spec.hand_len, hand_r, hand_d, sign, f"hand.{name}", detail, *regs["wrist"]), sign, name)
        ]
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
                    d_arr = hp.morph_deltas(lofts, morphed_regs[mt][rname], verts, joint_index)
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

    palm = [hp.palm_depth(build_mg_regions(spec, rig, helpers["_morph_scales"], detail)["body_hands"], rig, helpers["JOINT_INDEX"]) for detail in ("lod0", "lod1")]
    v0 = _write_mg_body_glb(out_dir / mg0_rel, spec, rig, dict(base_tag, rig=palm[0], quality="midground", lod=0), "lod0", helpers, morph_targets, skin_png)
    v1 = _write_mg_body_glb(out_dir / mg1_rel, spec, rig, dict(base_tag, rig=palm[1], quality="midground", lod=1), "lod1", helpers, morph_targets, skin_png)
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
    """The same parts as in highpoly, fitted to the midground head, in warmer colours."""
    colors = {
        "hair": [0.22, 0.15, 0.11, 1.0], "stubble": [0.42, 0.34, 0.29, 1.0], "brow": [0.20, 0.14, 0.10, 1.0],
        "skin": face_parts.skin_color((out_dir / "textures/skin_human_midground.png").read_bytes()),
        "eye_sclera": [0.97, 0.96, 0.95, 1.0], "eye_iris": [0.18, 0.28, 0.42, 1.0], "eye_lash": [0.10, 0.07, 0.06, 1.0],
        "eye_pupil": [0.025, 0.025, 0.035, 1.0], "eye_highlight": [1.0, 1.0, 1.0, 1.0], "lips": [0.74, 0.38, 0.36, 1.0], "mouth_cavity": [0.055, 0.012, 0.016, 1.0],
        "blush": [0.92, 0.45, 0.48, 1.0], "tears": [0.42, 0.78, 0.96, 1.0], "sweat": [0.55, 0.86, 0.98, 1.0],
    }
    roughness = {"": 0.45, "skin": 0.56, "hair": 0.68, "hair_stubble": 0.76, "eye_lash": 0.70, "mouth_cavity": 0.85}
    return hp.write_accessories(out_dir, "midground", build_mg_regions, colors, roughness, helpers)
