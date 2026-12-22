"""Native skeleton checks and motion fitting. Needs no downloaded assets."""
from copy import deepcopy
import unittest

import numpy as np

from tools.canonicalize.anatomy import UnsupportedAnatomy, detect_family, fit_motion, measure
from tools.canonicalize.import_rocketbox import add_controls, world_matrices
from tools.canonicalize.import_rocketbox_motion import evaluate

# Hip height and pelvis-to-foot length measured on the four supported families.
FAMILIES = dict(female=(.9209, .8344), male=(.8927, .8023), female_child=(.7565, .7001), male_child=(.7053, .6338))


def skeleton(hip=.9209, leg=.8344):
    nodes, ids = [], {}

    def add(name, parent, *pos):
        ids[name] = len(nodes)
        nodes.append(dict(name='Bip01' + (f' {name}' if name else ''), translation=[float(v) for v in pos]))
        if parent is not None:
            nodes[ids[parent]].setdefault('children', []).append(ids[name])

    k = hip / .92
    add('', None, 0, 0, 0)
    add('Pelvis', '', 0, hip, 0)
    for name, parent, y in [('Spine', 'Pelvis', .06), ('Spine1', 'Spine', .1), ('Spine2', 'Spine1', .12), ('Neck', 'Spine2', .2), ('Head', 'Neck', .1)]:
        add(name, parent, 0, y * k, 0)
    for x, side in [(1, 'L'), (-1, 'R')]:
        width = .09 * k
        drop = np.sqrt(leg**2 - width**2)
        add(f'{side} Thigh', 'Pelvis', x * width, 0, 0)
        add(f'{side} Calf', f'{side} Thigh', 0, -drop / 2, 0)
        add(f'{side} Foot', f'{side} Calf', 0, -drop / 2, 0)
        add(f'{side} Toe0', f'{side} Foot', 0, drop - hip, .1 * k)
        add(f'{side} Clavicle', 'Neck', x * .03, -.05 * k, 0)
        add(f'{side} UpperArm', f'{side} Clavicle', x * .12 * k, 0, 0)
        add(f'{side} Forearm', f'{side} UpperArm', x * .2 * k, -.1 * k, 0)
        add(f'{side} Hand', f'{side} Forearm', x * .2 * k, -.1 * k, 0)
        for digit in range(5):
            for segment in ['', '1', '2']:
                parent = f'{side} Hand' if not segment else f"{side} Finger{digit}{'' if segment == '1' else '1'}"
                add(f'{side} Finger{digit}{segment}', parent, x * .03, 0, digit * .01)
        add(f'{side}Eye', 'Head', x * .03, .05, .08)
    return dict(nodes=nodes, scenes=[dict(nodes=[0])], meshes=[], animations=[])


def node(doc, name):
    return next(n for n in doc['nodes'] if n['name'] == 'Bip01 ' + name)


class AnatomyTests(unittest.TestCase):
    def test_supported_families(self):
        for family, (hip, leg) in FAMILIES.items():
            info = detect_family(skeleton(hip, leg))
            self.assertEqual(info['family'], family)
            self.assertAlmostEqual(info['hip_m'], hip, places=6)
            self.assertAlmostEqual(info['leg_m'], leg, places=6)

    def test_unsupported_anatomy_names_every_problem(self):
        doc = skeleton()
        calf = node(doc, 'L Calf')
        index = doc['nodes'].index(calf)
        node(doc, 'L Thigh')['children'].remove(index)
        node(doc, 'Pelvis')['children'].append(index)
        node(doc, 'R Hand')['name'] = 'Bip01 R Mitten'
        with self.assertRaises(UnsupportedAnatomy) as caught:
            measure(doc)
        self.assertEqual(caught.exception.problems,
                         ['missing joint Bip01 R Hand', 'Bip01 L Calf is not a child of Bip01 L Thigh'])

    def test_proportions(self):
        uneven = skeleton()
        node(uneven, 'R Foot')['translation'][1] *= 1.2
        crouched = skeleton()
        for side in 'LR':
            node(crouched, f'{side} Toe0')['translation'][1] = .2
        flat = skeleton()
        node(flat, 'Pelvis')['translation'][1] = float('nan')
        for doc, text in [(uneven, 'leg lengths differ'), (crouched, 'does not match leg length'), (flat, 'invalid proportions'),
                          (skeleton(1.5, 1.36), None)]:
            with self.subTest(text), self.assertRaisesRegex(UnsupportedAnatomy, text or 'unrecognized leg length'):
                detect_family(doc)

    def motion(self, doc):
        ids = {n['name']: i for i, n in enumerate(doc['nodes'])}
        half = np.sqrt(.5)
        values = [np.array([[0.], [1.]]), np.array([[0., .92, 0.], [.1, .88, 1.4]]),
                  np.array([[0, 0, 0, 1.], [half, 0, 0, half]]), np.array([[0, 0, 0, 1.], [0, half, 0, half]])]
        tracks = [('Pelvis', 'translation', 1), ('L Thigh', 'rotation', 2), ('R Finger11', 'rotation', 3)]
        doc['animations'] = [dict(name='step', samplers=[dict(input=0, output=o) for _, _, o in tracks],
                                  channels=[dict(sampler=i, target=dict(node=ids['Bip01 ' + n], path=p)) for i, (n, p, _) in enumerate(tracks)])]
        return values

    def test_fit_scales_travel_and_keeps_native_controls(self):
        for family, (hip, leg) in FAMILIES.items():
            with self.subTest(family):
                source, target = skeleton(), skeleton(hip, leg)
                values = self.motion(source)
                before = deepcopy(values)
                ratio = fit_motion(source, values, target)
                self.assertAlmostEqual(ratio, hip / .9209, places=6)
                np.testing.assert_allclose(values[1], before[1] * ratio)
                np.testing.assert_array_equal(values[2], before[2])
                np.testing.assert_array_equal(values[3], before[3])
                _, world = evaluate(source, values, source['animations'][0])
                for a, b in [('L Thigh', 'L Calf'), ('R Forearm', 'R Hand'), ('R Finger1', 'R Finger11'), ('L Clavicle', 'L UpperArm')]:
                    length = np.linalg.norm(world['Bip01 ' + a][:, :3, 3] - world['Bip01 ' + b][:, :3, 3], axis=1)
                    np.testing.assert_allclose(length, np.linalg.norm(node(target, b)['translation']), atol=1e-9)

    def test_refused_fit_changes_nothing(self):
        source, target = skeleton(), skeleton()
        values = self.motion(source)
        source['animations'][0]['channels'][0]['target']['node'] = source['nodes'].index(node(source, 'Head'))
        kept, tracks = deepcopy(source), deepcopy(values)
        with self.assertRaisesRegex(UnsupportedAnatomy, 'step moves Bip01 Head'):
            fit_motion(source, values, target)
        self.assertEqual(source, kept)
        for a, b in zip(values, tracks, strict=True):
            np.testing.assert_array_equal(a, b)

    def test_controls_keep_native_joints(self):
        doc = skeleton()
        doc['animations'] = []
        names = [n['name'] for n in doc['nodes']]
        add_controls(doc, 'female')
        self.assertEqual([n['name'] for n in doc['nodes']][:len(names)], names)
        self.assertEqual(len(world_matrices(doc)), len(doc['nodes']))
        rig = doc['scenes'][0]['extras']['il_teatrino']['rig']
        self.assertEqual(len(rig['fingers']), 10)
        self.assertEqual(rig['eyes'], ['Bip01 LEye', 'Bip01 REye'])
        broken = skeleton()
        node(broken, 'L Toe0')['name'] = 'Bip01 L Boot'
        with self.assertRaisesRegex(UnsupportedAnatomy, 'missing joint Bip01 L Toe0'):
            add_controls(broken)


if __name__ == '__main__':
    unittest.main()
