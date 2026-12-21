#!/usr/bin/env python3
"""Retarget and bake skinned glTF/GLB humanoids (including multi-mesh PBR `.gltf`
models with external buffers/textures) onto the exact 17-joint `il_teatrino_humanoid_v1`
canonical skeleton (identity rest rotations, exact IBMs, `extras.il_teatrino` v1 tags).
"""
import json
import math
import struct
from pathlib import Path
import numpy as np

ROOT = (Path(__file__).resolve().parent / "../../../..").resolve()
OUT_DIR = Path(__file__).resolve().parents[2] / "demo-project/assets/models/canonical"

CANON_JOINTS = [
    ("pelvis", None, [0.0, 0.92, 0.0]),
    ("spine", "pelvis", [0.0, 1.07, 0.0]),
    ("chest", "spine", [0.0, 1.25, 0.0]),
    ("neck", "chest", [0.0, 1.44, 0.0]),
    ("head", "neck", [0.0, 1.54, 0.0]),
    ("upper_arm.L", "chest", [0.18, 1.40, 0.0]),
    ("forearm.L", "upper_arm.L", [0.46, 1.40, 0.0]),
    ("hand.L", "forearm.L", [0.71, 1.40, 0.0]),
    ("upper_arm.R", "chest", [-0.18, 1.40, 0.0]),
    ("forearm.R", "upper_arm.R", [-0.46, 1.40, 0.0]),
    ("hand.R", "forearm.R", [-0.71, 1.40, 0.0]),
    ("thigh.L", "pelvis", [0.10, 0.90, 0.0]),
    ("shin.L", "thigh.L", [0.10, 0.48, 0.0]),
    ("foot.L", "shin.L", [0.10, 0.06, 0.0]),
    ("thigh.R", "pelvis", [-0.10, 0.90, 0.0]),
    ("shin.R", "thigh.R", [-0.10, 0.48, 0.0]),
    ("foot.R", "shin.R", [-0.10, 0.06, 0.0]),
]
CANON_INDEX = {n: i for i, (n, _, _) in enumerate(CANON_JOINTS)}
CANON_POS = {n: np.array(p, dtype=np.float64) for n, _, p in CANON_JOINTS}

ALIGN_TARGETS = {
    "upper_arm.L": ("forearm.L", np.array([1.0, 0.0, 0.0])),
    "forearm.L": ("hand.L", np.array([1.0, 0.0, 0.0])),
    "upper_arm.R": ("forearm.R", np.array([-1.0, 0.0, 0.0])),
    "forearm.R": ("hand.R", np.array([-1.0, 0.0, 0.0])),
    "thigh.L": ("shin.L", np.array([0.0, -1.0, 0.0])),
    "shin.L": ("foot.L", np.array([0.0, -1.0, 0.0])),
    "thigh.R": ("shin.R", np.array([0.0, -1.0, 0.0])),
    "shin.R": ("foot.R", np.array([0.0, -1.0, 0.0])),
}

SUIT_MAP = {
    "Hips_01": "pelvis",
    "Spine_02": "spine",
    "Spine 1_03": "chest",
    "Chest_04": "chest",
    "Clavicle_L_026": "chest",
    "Clavicle_R_045": "chest",
    "Neck_05": "neck",
    "Head_06": "head",
    "Upper_Arm_L_027": "upper_arm.L",
    "Lower_Arm_L_028": "forearm.L",
    "Hand_L_029": "hand.L",
    "Upper_Arm_R_046": "upper_arm.R",
    "Lower_Arm_R_047": "forearm.R",
    "Hand_R_048": "hand.R",
    "Upper_Leg_L_063": "thigh.L",
    "Lower_Leg_L_064": "shin.L",
    "Foot_L_065": "foot.L",
    "Toes_L_066": "foot.L",
    "Upper_Leg_R_067": "thigh.R",
    "Lower_Leg_R_068": "shin.R",
    "Foot_R_069": "foot.R",
    "Toes_R_070": "foot.R",
}

COMP_DTYPE = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
TYPE_COUNT = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def load_asset(path: Path):
    if path.suffix.lower() == ".glb":
        data = path.read_bytes()
        magic, version, _ = struct.unpack_from("<III", data, 0)
        assert magic == 0x46546C67 and version == 2
        offset, gltf, bin_blob = 12, None, b""
        while offset < len(data):
            clen, ctype = struct.unpack_from("<II", data, offset)
            chunk = data[offset + 8 : offset + 8 + clen]
            if ctype == 0x4E4F534A:
                gltf = json.loads(chunk.decode("utf-8"))
            elif ctype == 0x004E4942:
                bin_blob = chunk
            offset += 8 + clen
        return gltf, bin_blob, path.parent
    gltf = json.loads(path.read_text())
    buf_uri = gltf["buffers"][0]["uri"]
    bin_blob = (path.parent / buf_uri).read_bytes()
    return gltf, bin_blob, path.parent


def read_accessor(gltf, bin_blob, idx):
    acc = gltf["accessors"][idx]
    bv = gltf["bufferViews"][acc["bufferView"]]
    dt = COMP_DTYPE[acc["componentType"]]
    ncomp = TYPE_COUNT[acc["type"]]
    count = acc["count"]
    byte_off = bv.get("byteOffset", 0) + acc.get("byteOffset", 0)
    item_size = np.dtype(dt).itemsize * ncomp
    stride = bv.get("byteStride", item_size)
    if stride == item_size:
        arr = np.frombuffer(bin_blob, dtype=dt, count=count * ncomp, offset=byte_off).copy()
        return arr.reshape((count, ncomp)) if ncomp > 1 else arr
    out = np.empty((count, ncomp), dtype=dt)
    for i in range(count):
        out[i] = np.frombuffer(bin_blob, dtype=dt, count=ncomp, offset=byte_off + i * stride)
    return out if ncomp > 1 else out[:, 0]


def node_mat(node):
    if "matrix" in node:
        return np.array(node["matrix"], dtype=np.float64).reshape(4, 4).T
    t = np.array(node.get("translation", [0.0, 0.0, 0.0]), dtype=np.float64)
    q = np.array(node.get("rotation", [0.0, 0.0, 0.0, 1.0]), dtype=np.float64)
    s = np.array(node.get("scale", [1.0, 1.0, 1.0]), dtype=np.float64)
    x, y, z, w = q
    R = np.array([
        [1 - 2*(y*y + z*z), 2*(x*y - z*w),     2*(x*z + y*w)],
        [2*(x*y + z*w),     1 - 2*(x*x + z*z), 2*(y*z - x*w)],
        [2*(x*z - y*w),     2*(y*z + x*w),     1 - 2*(x*x + y*y)],
    ])
    M = np.eye(4, dtype=np.float64)
    M[:3, :3] = R * s[None, :]
    M[:3, 3] = t
    return M


def rot_arc(a, b):
    a = a / (np.linalg.norm(a) + 1e-12)
    b = b / (np.linalg.norm(b) + 1e-12)
    d = float(np.clip(np.dot(a, b), -1.0, 1.0))
    if d > 1.0 - 1e-6:
        return np.eye(3, dtype=np.float64)
    if d < -1.0 + 1e-6:
        ortho = np.array([0.0, 0.0, 1.0]) if abs(a[2]) < 0.9 else np.array([1.0, 0.0, 0.0])
        v = np.cross(a, ortho)
        v /= np.linalg.norm(v)
        return -np.eye(3) + 2.0 * np.outer(v, v)
    v = np.cross(a, b)
    vx = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]], dtype=np.float64)
    return np.eye(3) + vx + (vx @ vx) / (1.0 + d)


def pad4(b: bytes) -> bytes:
    rem = len(b) % 4
    return b + (b"\x00" * (4 - rem) if rem else b"")


def write_glb(path: Path, gltf: dict, bin_blob: bytes):
    jb = json.dumps(gltf, separators=(",", ":")).encode("utf-8")
    while len(jb) % 4 != 0:
        jb += b" "
    bb = pad4(bin_blob)
    total = 12 + 8 + len(jb) + 8 + len(bb)
    out = (
        struct.pack("<III", 0x46546C67, 2, total)
        + struct.pack("<II", len(jb), 0x4E4F534A)
        + jb
        + struct.pack("<II", len(bb), 0x004E4942)
        + bb
    )
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(out)


def retarget_multi(src_path: Path, out_path: Path, mesh_name: str, bone_map: dict, mesh_indices=None, extras_tag=None):
    gltf, bin_blob, base_dir = load_asset(src_path)
    nodes = gltf["nodes"]
    skin = gltf["skins"][0]
    if mesh_indices is None:
        mesh_indices = list(range(len(gltf["meshes"])))

    parent = {}
    for i, n in enumerate(nodes):
        for c in n.get("children", []):
            parent[c] = i
    world = {}

    def walk(i, pm):
        wm = pm @ node_mat(nodes[i])
        world[i] = wm
        for c in nodes[i].get("children", []):
            walk(c, wm)

    for r in gltf["scenes"][0]["nodes"]:
        walk(r, np.eye(4, dtype=np.float64))

    joint_nodes = skin["joints"]
    j_to_canon = {}
    src_canon_pos = {}
    for j_idx, n_idx in enumerate(joint_nodes):
        cur = n_idx
        mapped = None
        while cur is not None:
            name = nodes[cur].get("name", "")
            if name in bone_map:
                mapped = bone_map[name]
                break
            cur = parent.get(cur)
        j_to_canon[j_idx] = mapped or "pelvis"
        raw_name = nodes[n_idx].get("name", "")
        if raw_name in bone_map:
            cname = bone_map[raw_name]
            if cname not in src_canon_pos:
                src_canon_pos[cname] = world[n_idx][:3, 3].copy()

    ibms_src = read_accessor(gltf, bin_blob, skin["inverseBindMatrices"]).reshape(-1, 4, 4)
    skin_mats = np.array([world[n_idx] @ ibms_src[j].T for j, n_idx in enumerate(joint_nodes)], dtype=np.float64)

    # First pass: compute global bounding box across all meshes for consistent scale/origin
    all_v_min_y, all_v_max_y = float("inf"), float("-inf")
    left_vec = src_canon_pos["upper_arm.L"] - src_canon_pos["upper_arm.R"]
    yaw = -math.atan2(left_vec[2], left_vec[0])
    cy, sy = math.cos(yaw), math.sin(yaw)
    R_y = np.array([[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]], dtype=np.float64)
    p_rot = {k: R_y @ v for k, v in src_canon_pos.items()}

    raw_prims = []
    for mi in range(len(gltf["meshes"])):
        prim = gltf["meshes"][mi]["primitives"][0]
        pos_src = read_accessor(gltf, bin_blob, prim["attributes"]["POSITION"]).astype(np.float64)
        norm_src = read_accessor(gltf, bin_blob, prim["attributes"]["NORMAL"]).astype(np.float64)
        j0 = read_accessor(gltf, bin_blob, prim["attributes"]["JOINTS_0"]).astype(np.int32)
        w0 = read_accessor(gltf, bin_blob, prim["attributes"]["WEIGHTS_0"]).astype(np.float64)
        w0 = w0 / np.maximum(w0.sum(axis=1, keepdims=True), 1e-8)
        pos_h = np.hstack([pos_src, np.ones((len(pos_src), 1), dtype=np.float64)])
        V_w = np.zeros_like(pos_src)
        N_w = np.zeros_like(norm_src)
        for k in range(4):
            wk = w0[:, k : k + 1]
            mk = skin_mats[j0[:, k]]
            V_w += wk * np.einsum("nij,nj->ni", mk[:, :3, :], pos_h)
            N_w += wk * np.einsum("nij,nj->ni", mk[:, :3, :3], norm_src)
        V_r = (R_y @ V_w.T).T
        N_r = (R_y @ N_w.T).T
        N_r /= np.maximum(np.linalg.norm(N_r, axis=1, keepdims=True), 1e-8)
        all_v_min_y = min(all_v_min_y, float(V_r[:, 1].min()))
        all_v_max_y = max(all_v_max_y, float(V_r[:, 1].max()))
        if mi in mesh_indices:
            uv = read_accessor(gltf, bin_blob, prim["attributes"]["TEXCOORD_0"]).astype(np.float32) if "TEXCOORD_0" in prim["attributes"] else None
            tan = read_accessor(gltf, bin_blob, prim["attributes"]["TANGENT"]).astype(np.float64) if "TANGENT" in prim["attributes"] else None
            idx = read_accessor(gltf, bin_blob, prim["indices"]).astype(np.uint32)
            raw_prims.append((V_r, N_r, j0, w0, uv, tan, idx, prim.get("material", 0)))

    scale = 1.72 / max(all_v_max_y - all_v_min_y, 1e-5)
    pelvis_xz = np.array([p_rot["pelvis"][0], all_v_min_y, p_rot["pelvis"][2]], dtype=np.float64)
    p_norm = {k: (v - pelvis_xz) * scale for k, v in p_rot.items()}

    # Per-bone T-pose & origin alignment (hands inherit forearm rotation to avoid wrist kink)
    M_bake, R_align = {}, {}
    for cname, _, _ in CANON_JOINTS:
        if cname in ALIGN_TARGETS:
            child_name, target_dir = ALIGN_TARGETS[cname]
            R_b = rot_arc(p_norm[child_name] - p_norm[cname], target_dir) if child_name in p_norm else np.eye(3)
        elif cname == "hand.L":
            R_b = R_align["forearm.L"]
        elif cname == "hand.R":
            R_b = R_align["forearm.R"]
        else:
            R_b = np.eye(3)
        R_align[cname] = R_b
        M = np.eye(4, dtype=np.float64)
        M[:3, :3] = R_b
        M[:3, 3] = CANON_POS[cname] - R_b @ p_norm.get(cname, CANON_POS[cname])
        M_bake[cname] = M

    # Build canonical IBMs (chunk 0)
    ibms = np.zeros((len(CANON_JOINTS), 4, 4), dtype=np.float32)
    for i, (name, _, _) in enumerate(CANON_JOINTS):
        m = np.eye(4, dtype=np.float32)
        m[3, :3] = -CANON_POS[name].astype(np.float32)
        ibms[i] = m
    chunks = [ibms.tobytes()]
    accessors = [{"bufferView": 0, "componentType": 5126, "count": len(CANON_JOINTS), "type": "MAT4"}]

    out_prims = []
    total_verts = 0
    for V_r, N_r, j0, w0, uv, tan, idx, mat_idx in raw_prims:
        V_n = (V_r - pelvis_xz) * scale
        nv = len(V_n)
        total_verts += nv
        V_f = np.zeros((nv, 3), dtype=np.float64)
        N_f = np.zeros((nv, 3), dtype=np.float64)
        T_f = np.zeros((nv, 3), dtype=np.float64) if tan is not None else None
        new_j = np.zeros((nv, 4), dtype=np.uint16)
        new_w = np.zeros((nv, 4), dtype=np.float32)
        vn_h = np.hstack([V_n, np.ones((nv, 1), dtype=np.float64)])
        T_r = (R_y @ tan[:, :3].T).T if tan is not None else None

        for i in range(nv):
            acc_w = {}
            for k in range(4):
                wk = float(w0[i, k])
                if wk <= 1e-6:
                    continue
                cn = j_to_canon[int(j0[i, k])]
                acc_w[cn] = acc_w.get(cn, 0.0) + wk
            top4 = sorted(acc_w.items(), key=lambda kv: -kv[1])[:4]
            tot = sum(v for _, v in top4) or 1.0
            for slot, (cn, wk) in enumerate(top4):
                wn = wk / tot
                new_j[i, slot] = CANON_INDEX[cn]
                new_w[i, slot] = wn
                V_f[i] += wn * (M_bake[cn][:3, :] @ vn_h[i])
                N_f[i] += wn * (R_align[cn] @ N_r[i])
                if T_f is not None:
                    T_f[i] += wn * (R_align[cn] @ T_r[i])
        N_f /= np.maximum(np.linalg.norm(N_f, axis=1, keepdims=True), 1e-8)

        vf32, nf32 = V_f.astype(np.float32), N_f.astype(np.float32)
        attrs = {}
        for attr_name, arr, ct, ty, mm in [
            ("POSITION", vf32, 5126, "VEC3", True),
            ("NORMAL", nf32, 5126, "VEC3", False),
            ("JOINTS_0", new_j, 5123, "VEC4", False),
            ("WEIGHTS_0", new_w, 5126, "VEC4", False),
        ]:
            bv_idx = len(chunks)
            chunks.append(arr.tobytes())
            acc = {"bufferView": bv_idx, "componentType": ct, "count": nv, "type": ty}
            if mm:
                acc["min"] = arr.min(axis=0).tolist()
                acc["max"] = arr.max(axis=0).tolist()
            attrs[attr_name] = len(accessors)
            accessors.append(acc)

        if uv is not None:
            bv_idx = len(chunks)
            chunks.append(uv.tobytes())
            attrs["TEXCOORD_0"] = len(accessors)
            accessors.append({"bufferView": bv_idx, "componentType": 5126, "count": nv, "type": "VEC2"})
        if T_f is not None:
            T_f /= np.maximum(np.linalg.norm(T_f, axis=1, keepdims=True), 1e-8)
            tf32 = np.hstack([T_f, tan[:, 3:4]]).astype(np.float32)
            bv_idx = len(chunks)
            chunks.append(tf32.tobytes())
            attrs["TANGENT"] = len(accessors)
            accessors.append({"bufferView": bv_idx, "componentType": 5126, "count": nv, "type": "VEC4"})

        bv_idx = len(chunks)
        chunks.append(idx.astype(np.uint32).tobytes())
        idx_acc = len(accessors)
        accessors.append({"bufferView": bv_idx, "componentType": 5125, "count": len(idx), "type": "SCALAR"})
        out_prims.append({"attributes": attrs, "indices": idx_acc, "material": mat_idx})

    # Embed images
    images_out = []
    for img in gltf.get("images", []):
        if "bufferView" in img:
            bv = gltf["bufferViews"][img["bufferView"]]
            raw = bin_blob[bv.get("byteOffset", 0) : bv.get("byteOffset", 0) + bv["byteLength"]]
            mime = img["mimeType"]
        else:
            raw = (base_dir / img["uri"]).read_bytes()
            mime = "image/jpeg" if img["uri"].lower().endswith((".jpg", ".jpeg")) else "image/png"
        bv_idx = len(chunks)
        chunks.append(raw)
        images_out.append({"bufferView": bv_idx, "mimeType": mime})

    views, off = [], 0
    for c in chunks:
        views.append({"buffer": 0, "byteOffset": off, "byteLength": len(c)})
        off += len(pad4(c))
    out_blob = b"".join(pad4(c) for c in chunks)

    children_map = {i: [] for i in range(len(CANON_JOINTS))}
    for i, (_, pname, _) in enumerate(CANON_JOINTS):
        if pname is not None:
            children_map[CANON_INDEX[pname]].append(i)
    out_nodes = []
    for i, (name, pname, pos) in enumerate(CANON_JOINTS):
        p_pos = CANON_POS[pname] if pname else np.zeros(3)
        node = {"name": name, "translation": (np.array(pos) - p_pos).tolist(), "rotation": [0, 0, 0, 1], "scale": [1, 1, 1]}
        if children_map[i]:
            node["children"] = children_map[i]
        out_nodes.append(node)

    if extras_tag is None:
        extras_tag = {
            "schema": 1, "kind": "canonical_humanoid", "skeleton": "il_teatrino_humanoid_v1",
            "rest_pose": "t_pose", "units": "meters", "facing": "+Z",
            "hip_height_m": 0.92, "head_size_m": 0.22, "bone_naming": "crosswalk",
            "slots": ["top", "bottom"],
            "sockets": {"hand_r": {"joint": "hand.R", "offset_m": [0.0, 0.0, 0.04], "rot_deg": [0.0, 0.0, 0.0], "offset_mode": "boneLength"}},
            "body_mask_groups": ["torso", "upper_arms", "lower_arms", "upper_legs", "lower_legs", "feet"],
        }
    arm_idx, mesh_idx = len(CANON_JOINTS), len(CANON_JOINTS) + 1
    out_nodes.append({"name": "Armature", "children": [0, mesh_idx], "extras": {"il_teatrino": extras_tag}})
    out_nodes.append({"name": mesh_name, "mesh": 0, "skin": 0})

    out_gltf = {
        "asset": {"version": "2.0", "generator": "il-teatrino retarget_to_canonical_v1.py"},
        "scene": 0,
        "scenes": [{"name": "Scene", "nodes": [arm_idx], "extras": {"il_teatrino": extras_tag}}],
        "nodes": out_nodes,
        "skins": [{"name": "il_teatrino_humanoid_v1", "inverseBindMatrices": 0, "skeleton": 0, "joints": list(range(len(CANON_JOINTS)))}],
        "materials": gltf.get("materials", []),
        "meshes": [{"name": mesh_name, "primitives": out_prims}],
        "buffers": [{"byteLength": len(out_blob)}],
        "bufferViews": views,
        "accessors": accessors,
    }
    if images_out:
        out_gltf["images"] = images_out
        out_gltf["textures"] = gltf.get("textures", [])
        if gltf.get("samplers"):
            out_gltf["samplers"] = gltf["samplers"]

    write_glb(out_path, out_gltf, out_blob)
    print(f"Wrote {out_path.name}: prims={len(out_prims)}, verts={total_verts}, textures={len(images_out)}")


def main():
    suit_src = ROOT / "input/sketchfab/Business-Man---Low-Polygon-game-character-b6f6740f/scene.gltf"
    retarget_multi(suit_src, OUT_DIR / "canonical_suit_full.glb", "SuitFull", SUIT_MAP, mesh_indices=[0, 1, 2])
    retarget_multi(suit_src, OUT_DIR / "canonical_suit_body.glb", "SuitBody", SUIT_MAP, mesh_indices=[1, 2])
    retarget_multi(
        suit_src, OUT_DIR / "garment_suit_outfit.glb", "SuitOutfit", SUIT_MAP, mesh_indices=[0],
        extras_tag={"schema": 1, "kind": "garment", "skeleton": "il_teatrino_humanoid_v1", "slot": "top", "variant": "suit", "hide_body_regions": ["torso", "upper_arms", "upper_legs", "lower_legs"]},
    )


if __name__ == "__main__":
    main()
