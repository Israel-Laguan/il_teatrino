"""Measure the generated bodies: where two regions meet, they share the same places, weights and morphs, so no pose and no build opens a gap.

python3 -m unittest tools.verification.test_body_parts

It runs the generator into a temporary folder, which takes about a minute, and needs NumPy and Pillow.
"""
import contextlib
import copy
import io
from pathlib import Path
import tempfile
import unittest
from unittest import mock

import numpy as np

from tools.canonicalize.retarget_to_canonical_v1 import load_asset, read_accessor
from tools.generators import gen_canonical_v1 as generator

BUILDS = {'body_slim', 'body_heavy', 'muscularity', 'waist_narrow', 'bust'}
# A thin, a wide, a small and a bent body beside the plain one.
BODIES = ['adult', 'chibi', 'pot_belly', 'hunchback', 'female_herculean']


class Region:
    """One mesh of a body: places, normals, a column of weights for each bone, and the movement of each morph."""

    def __init__(self, doc, blob, name):
        self.name, mesh = name, next(m for m in doc['meshes'] if m['name'] == name)
        read = lambda i: read_accessor(doc, blob, i)
        part = mesh['primitives'][0]
        at = {k: read(v) for k, v in part['attributes'].items()}
        self.points, self.normals = at['POSITION'].astype(float), at['NORMAL'].astype(float)
        self.weights = np.zeros((len(self.points), 17))
        for k in range(4):
            np.add.at(self.weights, (np.arange(len(self.points)), at['JOINTS_0'][:, k].astype(int)), at['WEIGHTS_0'][:, k])
        self.triangles = read(part['indices']).reshape(-1, 3).astype(int)
        self.moves = {n: read(t['POSITION']).astype(float) for n, t in zip(mesh.get('extras', {}).get('targetNames', []), part.get('targets', []))}

    def dense(self):
        """The same region with places all over its triangles, not only at their corners."""
        steps = np.array([(a, b, 4-a-b) for a in range(5) for b in range(5-a)])/4
        spread = lambda values: np.einsum('sc,tcv->tsv', steps, values[self.triangles]).reshape(-1, values.shape[1])
        out = copy.copy(self)
        out.points, out.weights, out.moves = spread(self.points), spread(self.weights), {k: spread(v) for k, v in self.moves.items()}
        return out

    def near(self, other, most):
        """Pairs of vertices of two regions that are at most this far from each other."""
        inside = lambda a, b: np.flatnonzero(((a > b.min(0)-most) & (a < b.max(0)+most)).all(1))
        one = inside(self.points, other.points)
        if not len(one):
            return one, one
        two = inside(other.points, self.points[one])
        pairs = []
        for some in np.array_split(one, len(one)//400+1):
            far = ((self.points[some][:, None].astype(np.float32)-other.points[two][None].astype(np.float32))**2).sum(2)
            pairs.append((some, two[far.argmin(1)], far.min(1)))
        one, two, far = (np.concatenate(x) for x in zip(*pairs))
        return one[far <= most**2], two[far <= most**2]


class BodyParts(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        folder = tempfile.TemporaryDirectory()
        cls.addClassCleanup(folder.cleanup)
        out = Path(folder.name)
        places = dict(OUT_DIR=out, ARCH_DIR=out/'archetypes', GARMENT_ARCH_DIR=out/'archetypes/garments', HAIR_DIR=out/'hair', FACE_DIR=out/'face', TEX_DIR=out/'textures',
                      ARCHETYPES=[a for a in generator.ARCHETYPES if a.id in BODIES])
        with mock.patch.multiple(generator, **places), contextlib.redirect_stdout(io.StringIO()):
            generator.main()
        cls.out = out

    def each(self):
        for package, short in (('highpoly', 'hp'), ('midground', 'mg')):
            for body in BODIES:
                for lod in (0, 1):
                    stem = 'il_teatrino_humanoid_v1' if body == 'adult' else f'archetypes/body_{body}'
                    doc, blob, *_ = load_asset(self.out/package/f'{stem}_{short}_lod{lod}.glb')
                    hands = ['body_hands', 'body_hands_fingers'] if short == 'hp' else ['body_hands']
                    yield lambda name, doc=doc, blob=blob: Region(doc, blob, name), hands, dict(package=package, body=body, lod=lod)

    def test_a_cut_limb_has_the_same_ring_on_both_sides(self):
        """At elbows, wrists and knees. A ring has at least 18 vertices, and there are two of each joint."""
        for region, hands, which in self.each():
            with self.subTest(**which):
                for a, b in [('body_upper_arms', 'body_lower_arms'), *[('body_lower_arms', h) for h in hands], ('body_upper_legs', 'body_lower_legs')]:
                    a, b, name = region(a), region(b), f'{a} and {b}'
                    one, two = a.near(b, 1e-5)
                    self.assertGreaterEqual(len(one), 36, name)
                    self.assertLess(np.abs(a.weights[one]-b.weights[two]).max(), 1e-4, name)
                    # Two bones share the ring, so that a bend is round.
                    self.assertLess(a.weights[one].max(), .8, name)
                    # The two middles of a cap look in opposite directions.
                    self.assertLess(np.median(np.linalg.norm(a.normals[one]-b.normals[two], axis=1)), .02, name)
                    for build in a.moves.keys() & b.moves.keys() & BUILDS:
                        self.assertLess(np.abs(a.moves[build][one]-b.moves[build][two]).max(), 1e-4, (name, build))

    def test_limbs_grow_out_of_the_body(self):
        """At shoulders, hips, ankles and the neck, a limb lies on the surface that it grows out of, and both bend and grow in the same way."""
        for region, _, which in self.each():
            with self.subTest(**which):
                for a, b in [('body_upper_arms', 'body_torso'), ('body_upper_legs', 'body_torso'), ('body_lower_legs', 'body_feet'), ('body_head', 'body_torso')]:
                    a, b, name = region(a).dense(), region(b).dense(), f'{a} and {b}'
                    one, two = a.near(b, .0025)
                    # Between the legs, the pelvis follows both of them.
                    outside = np.abs(a.points[one, 0]) > (.8*np.median(np.abs(a.points[:, 0])) if 'legs' in name else -1)
                    # The jaw can touch the chest without being a part of it.
                    outside &= a.weights[one, generator.JOINT_INDEX['head']] < .3
                    one, two = one[outside], two[outside]
                    if (which['body'], b.name, a.name) == ('chibi', 'body_torso', 'body_head'):
                        # Its head sits right on the shoulders.
                        continue
                    self.assertGreater(len(one), 10, name)
                    # Hidden edges inside a limb can differ, so not every place counts.
                    most = lambda values: np.quantile(values, .9)
                    self.assertLess(most(np.abs(a.weights[one]-b.weights[two]).sum(1)), .35, name)
                    for build in a.moves.keys() & b.moves.keys() & BUILDS:
                        self.assertLess(most(np.linalg.norm(a.moves[build][one]-b.moves[build][two], axis=1)), .006, (name, build))

    def test_the_feet_stand_on_the_floor(self):
        for region, _, which in self.each():
            with self.subTest(**which):
                self.assertAlmostEqual(region('body_feet').points[:, 1].min(), 0, 5)
                self.assertGreater(region('body_lower_legs').points[:, 1].min(), 0)

    def test_the_tag_says_where_the_palm_is(self):
        """A prop rests 5 cm from the wrist, on the lowest skin of the first hand of the file."""
        for package, short in (('highpoly', 'hp'), ('midground', 'mg')):
            for body in BODIES:
                for lod in (0, 1):
                    with self.subTest(package=package, body=body, lod=lod):
                        stem = 'il_teatrino_humanoid_v1' if body == 'adult' else f'archetypes/body_{body}'
                        doc, blob, *_ = load_asset(self.out/package/f'{stem}_{short}_lod{lod}.glb')
                        nodes = {n.get('name'): n for n in doc['nodes']}
                        hand = Region(doc, blob, 'body_hands')
                        for side, sign in (('L', 1), ('R', -1)):
                            joint = np.sum([nodes[n]['translation'] for n in ('pelvis', 'spine', 'chest', f'upper_arm.{side}', f'forearm.{side}', f'hand.{side}')], axis=0)
                            corners = (hand.points[hand.triangles]-joint)*[sign, 1, 1]
                            # Rays straight up through the hand, across the width of a palm.
                            depth = []
                            for z in np.linspace(-.018, .018, 11):
                                u, v, w = (corners[:, k][:, [0, 2]]-[.05, z] for k in range(3))
                                cross = lambda a, b: a[:, 0]*b[:, 1]-a[:, 1]*b[:, 0]
                                parts = np.stack([cross(v, w), cross(w, u), cross(u, v)], 1)
                                total = parts.sum(1)
                                hit = (np.abs(total) > 1e-12) & ((parts*np.sign(total)[:, None]) >= 0).all(1)
                                depth += list(-(parts[hit]*corners[hit][:, :, 1]).sum(1)/total[hit])
                            self.assertAlmostEqual(max(depth), doc['scenes'][0]['extras']['il_teatrino'].get('rig', {}).get('palm_depth_m', .043), delta=.002)


if __name__ == '__main__':
    unittest.main()
