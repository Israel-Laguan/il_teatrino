"""Measure and validate a native Rocketbox skeleton, and fit shared motion to its proportions."""
import numpy as np

from tools.canonicalize.retarget_to_canonical_v1 import node_mat

FAMILY_LEG_M = dict(female=.8344, male=.8023, female_child=.7001, male_child=.6338)
# Direct native parents. Elbows, knees and toes cannot be solved through extra joints.
CHAINS = [('Thigh', 'Calf'), ('Calf', 'Foot'), ('Foot', 'Toe0'), ('Clavicle', 'UpperArm'),
          ('UpperArm', 'Forearm'), ('Forearm', 'Hand')]
ANCESTORS = [('Pelvis', 'Spine1'), ('Spine1', 'Spine2'), ('Spine2', 'Neck'), ('Neck', 'Head'),
             *((a, f'{side} {b}') for side in 'LR' for a, b in [('Pelvis', 'Thigh'), ('Spine2', 'Clavicle')])]


class UnsupportedAnatomy(ValueError):
    """Lists every reason a skeleton cannot be fitted."""

    def __init__(self, problems):
        super().__init__('Unsupported anatomy: ' + '; '.join(problems))
        self.problems = problems


def hierarchy_problems(doc):
    nodes = doc['nodes']
    names = [n.get('name', '') for n in nodes]
    parent = {names[c]: names[i] for i, n in enumerate(nodes) for c in n.get('children', [])}
    problems = [f'duplicate joint {n}' for n in sorted({n for n in names if n.startswith('Bip01') and names.count(n) > 1})]
    direct = [(f'{side} {a}', f'{side} {b}') for side in 'LR' for a, b in CHAINS]
    required = {f'Bip01 {n}' for pair in direct + ANCESTORS for n in pair}
    missing = sorted(required - set(names))
    problems += [f'missing joint {n}' for n in missing]

    def ancestors(name):
        seen = []
        while name in parent and name not in seen:
            seen.append(name)
            name = parent[name]
        return [*seen[1:], name]

    for a, b in direct:
        a, b = f'Bip01 {a}', f'Bip01 {b}'
        if not {a, b} & set(missing) and parent.get(b) != a:
            problems.append(f'{b} is not a child of {a}')
    for a, b in ANCESTORS:
        a, b = f'Bip01 {a}', f'Bip01 {b}'
        if not {a, b} & set(missing) and a not in ancestors(b):
            problems.append(f'{b} does not descend from {a}')
    return problems


def world_positions(doc):
    out = {}

    def visit(i, parent):
        node = doc['nodes'][i]
        world = parent @ node_mat(node)
        out[node.get('name', '')] = world[:3, 3]
        for child in node.get('children', []):
            visit(child, world)

    for root in doc['scenes'][0]['nodes']:
        visit(root, np.eye(4))
    return out


def measure(doc):
    """Return hip height above the toes and leg length in metres, or raise UnsupportedAnatomy."""
    problems = hierarchy_problems(doc)
    if problems:
        raise UnsupportedAnatomy(problems)
    pos = world_positions(doc)
    p = lambda name: pos['Bip01 ' + name]
    hip = float(p('Pelvis')[1] - p('L Toe0')[1])
    leg = float(np.linalg.norm(p('Pelvis') - p('L Foot')))
    limbs = [float(sum(np.linalg.norm(p(f'{side} {a}') - p(f'{side} {b}')) for a, b in CHAINS[:2])) for side in 'LR']
    if not np.isfinite([hip, leg, *limbs]).all() or min(hip, leg, *limbs) <= .05:
        raise UnsupportedAnatomy([f'invalid proportions: hip height {hip} m, leg length {leg} m'])
    if abs(limbs[0] - limbs[1]) > .02 * max(limbs):
        problems.append(f'leg lengths differ: {limbs[0]:.4f} m and {limbs[1]:.4f} m')
    # Standing rest poses measure 1.10 to 1.12. Outside this range the rig is seated, crouched or not upright.
    if not 1. <= hip / leg <= 1.3:
        problems.append(f'hip height {hip:.4f} m does not match leg length {leg:.4f} m')
    if problems:
        raise UnsupportedAnatomy(problems)
    return dict(hip_m=hip, leg_m=leg)


def detect_family(doc):
    info = measure(doc)
    matches = [k for k, v in FAMILY_LEG_M.items() if abs(info['leg_m'] / v - 1) < .005]
    if len(matches) != 1:
        raise UnsupportedAnatomy([f"unrecognized leg length {info['leg_m']:.4f} m"])
    return dict(family=matches[0], **info)


def fit_motion(source, values, target):
    """Give the source skeleton the target's segment lengths and scale pelvis travel by hip height.

    Rotations, fingers, eyes, clavicles and facial tracks are left alone.
    """
    ratio = measure(target)['hip_m'] / measure(source)['hip_m']
    travel = set()
    for anim in source['animations']:
        for ch in anim['channels']:
            if ch['target']['path'] == 'translation':
                joint = source['nodes'][ch['target']['node']]['name']
                if joint != 'Bip01 Pelvis':
                    raise UnsupportedAnatomy([f"{anim['name']} moves {joint}, only pelvis travel can be scaled"])
                travel.add(anim['samplers'][ch['sampler']]['output'])
    native = {n['name']: n for n in target['nodes'] if 'name' in n}
    for node in source['nodes']:
        if node.get('name') in native:
            node['translation'] = node_mat(native[node['name']])[:3, 3].tolist()
    for i in travel:
        values[i] = values[i] * ratio
    return ratio
