"""Regression checks on the two converted release models."""
import unittest
import numpy as np
from import_rocketbox import load_asset, world_matrices, ALIGN_TARGETS
from render_rocketbox import MODELS, ACTORS, POSES, load_pose, editor_pose


def rotate(doc, values):
    for node in doc['nodes']:
        if node['name'] not in values:
            continue
        matrix = np.eye(4)
        matrix[:3, 3] = node.pop('translation')
        for axis, angle in enumerate(np.radians(values[node['name']])):
            a, b = (axis+1) % 3, (axis+2) % 3
            rot = np.eye(4)
            rot[a, a] = rot[b, b] = np.cos(angle)
            rot[b, a], rot[a, b] = np.sin(angle), -np.sin(angle)
            matrix = matrix @ rot
        node['matrix'] = matrix.T.flatten().tolist()
    return {doc['nodes'][i]['name']: m for i, m in world_matrices(doc).items()}


class RocketboxTests(unittest.TestCase):
    def test_isolation(self):
        for actor in ACTORS:
            for bone, parts in [('neck', ['Hand', 'Clavicle']), ('spine', ['Thigh', 'Foot'])]:
                doc, _, _ = load_asset(MODELS / f'{actor}_Adult_01.mid.canonical.glb')
                rest = rotate(doc, {})
                moved = rotate(doc, {bone: [10, 30, -15]})
                self.assertFalse(np.allclose(moved['Bip01 Head'], rest['Bip01 Head']))
                for part in parts:
                    for side in 'LR':
                        name = f'Bip01 {side} {part}'
                        np.testing.assert_allclose(moved[name], rest[name], atol=1e-6)

    def test_limb_directions(self):
        for actor in ACTORS:
            for preset in (editor_pose, load_pose):
                for pose in POSES:
                    with self.subTest(actor=actor, preset=preset.__name__, pose=pose):
                        doc, _, _ = load_asset(MODELS / f'{actor}_Adult_01.mid.canonical.glb')
                        world = rotate(doc, preset(pose)['legacyEuler'])
                        names = dict(upper_arm='UpperArm', forearm='Forearm', hand='Hand',
                                     thigh='Thigh', shin='Calf', foot='Foot')
                        def pivot(key):
                            part, side = key.split('.')
                            return world[f'Bip01 {side} {names[part]}'][:3, 3]
                        for bone, (child, axis) in ALIGN_TARGETS.items():
                            delta = pivot(child) - pivot(bone)
                            target = world[bone][:3, :3] @ axis
                            np.testing.assert_allclose(delta, target*np.linalg.norm(delta), atol=1e-5)


if __name__ == '__main__':
    unittest.main()
