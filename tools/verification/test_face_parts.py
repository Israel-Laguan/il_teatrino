"""Measure the generated heads: eyes, mouth, nose and hair lie on the skin, in every expression, face shape and detail level.

python3 -m unittest tools.verification.test_face_parts

It runs the generator into a temporary folder, which takes about a minute, and needs NumPy and Pillow.
"""
import contextlib
import io
from pathlib import Path
import tempfile
import unittest
from unittest import mock

import numpy as np

from tools.canonicalize.retarget_to_canonical_v1 import load_asset, read_accessor
from tools.generators import gen_canonical_v1 as generator

PACKAGES = {'highpoly': 'hp', 'midground': 'mg'}
SHAPES = [None, *generator.FACE_MORPH_TARGETS]
SUFFIX = ['', '_lod1']


class Mesh:
    """The primitives of one part by material, with their morph targets."""

    def __init__(self, path, mesh=None, origin=0.):
        doc, blob, *_ = load_asset(path)
        mesh = next(m for m in doc['meshes'] if mesh in (None, m['name']))
        self.targets = mesh.get('extras', {}).get('targetNames', [])
        self.parts = {}
        for p in mesh['primitives']:
            read = lambda i: read_accessor(doc, blob, i)
            moves = {n: read(t['POSITION']).astype(float) for n, t in zip(self.targets, p.get('targets', []))}
            name = doc['materials'][p['material']]['name'] if 'material' in p else ''
            self.parts[name] = (read(p['attributes']['POSITION']).astype(float)-origin, moves, read(p['indices']).reshape(-1, 3).astype(int))

    def corners(self, part, *states):
        """The corners of each triangle. A target that the part does not have moves nothing, as in the editor."""
        points, moves, triangles = self.parts[part]
        return (points+sum(moves[s] for s in states if s in moves))[triangles]


def surface(corners, x, y):
    """The front of a mesh at each place, or NaN beside it."""
    a, b, c = corners[:, 0], corners[:, 1], corners[:, 2]
    area = (b[:, 1]-c[:, 1])*(a[:, 0]-c[:, 0])+(c[:, 0]-b[:, 0])*(a[:, 1]-c[:, 1])
    keep = np.abs(area) > 1e-13
    a, b, c, area = a[keep], b[keep], c[keep], area[keep]
    out = np.full(len(x), np.nan)
    for i, (px, py) in enumerate(zip(x, y)):
        u = ((b[:, 1]-c[:, 1])*(px-c[:, 0])+(c[:, 0]-b[:, 0])*(py-c[:, 1]))/area
        v = ((c[:, 1]-a[:, 1])*(px-c[:, 0])+(a[:, 0]-c[:, 0])*(py-c[:, 1]))/area
        inside = (u > -1e-7) & (v > -1e-7) & (u+v < 1+1e-7)
        if inside.any():
            out[i] = (u*a[:, 2]+v*b[:, 2]+(1-u-v)*c[:, 2])[inside].max()
    return out


class FaceParts(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        folder = tempfile.TemporaryDirectory()
        cls.addClassCleanup(folder.cleanup)
        out = Path(folder.name)
        places = dict(OUT_DIR=out, ARCH_DIR=out/'archetypes', GARMENT_ARCH_DIR=out/'archetypes/garments', HAIR_DIR=out/'hair', FACE_DIR=out/'face', TEX_DIR=out/'textures')
        with mock.patch.multiple(generator, **places), contextlib.redirect_stdout(io.StringIO()):
            generator.main()
        cls.out = out
        cls.heads = {}
        for package, short in PACKAGES.items():
            for lod in (0, 1):
                path = out/package/f'il_teatrino_humanoid_v1_{short}_lod{lod}.glb'
                nodes = {n.get('name'): n for n in load_asset(path)[0]['nodes']}
                joint = np.sum([nodes[n]['translation'] for n in ('pelvis', 'spine', 'chest', 'neck', 'head')], axis=0)
                cls.heads[package, lod] = Mesh(path, 'body_head', joint)

    def skin(self, package, lod, shape):
        head = self.heads[package, lod]
        corners = head.corners(next(iter(head.parts)), shape)
        return corners[corners[..., 2].min(axis=1) > 0]

    def each(self, pattern):
        for package in PACKAGES:
            for lod in (0, 1):
                files = [f for f in sorted((self.out/package).glob(pattern)) if f.stem.endswith('_lod1') == (lod == 1)]
                self.assertTrue(files)
                for file in files:
                    yield package, lod, Mesh(file), dict(package=package, file=file.stem)

    def test_parts_touch_the_skin(self):
        """In every face shape, no nose, eyelid or lip hangs in front of the face."""
        for pattern, part in (('face/nose_*.glb', 'skin'), ('face/eyes_*.glb', 'skin'), ('face/mouth_*.glb', 'lips'), ('face/eyebrows*.glb', 'hair')):
            for package, lod, mesh, name in self.each(pattern):
                with self.subTest(**name):
                    for shape in SHAPES:
                        points = mesh.corners(part, shape).reshape(-1, 3)
                        # The outline of the part: in each direction from its middle, the vertices that are furthest out.
                        for side in ((points[:, 0] > 0), (points[:, 0] < 0)):
                            half = points[side]
                            away = half[:, :2]-half[:, :2].mean(axis=0)
                            way, far = np.round(np.arctan2(*away.T)/(np.pi/6)), np.hypot(*away.T)
                            gap = np.abs(half[:, 2]-surface(self.skin(package, lod, shape), half[:, 0], half[:, 1]))
                            outline = [np.nanmin(gap[(way == w) & (far > .6*far[way == w].max())]) for w in np.unique(way)]
                            self.assertLess(np.median(outline), .003, shape)

    def test_nothing_shows_through(self):
        """The skin does not cover the inside of an open mouth, and closed lids cover the whole eyeball."""
        for package, lod, mesh, name in self.each('face/mouth_*.glb'):
            with self.subTest(**name):
                for shape in SHAPES:
                    skin = self.skin(package, lod, shape)
                    for state in ('mouth_open', 'mouth_shout'):
                        middle = mesh.corners('mouth_cavity', state, shape).mean(axis=1)[::3]
                        self.assertGreater(np.nanmin(middle[:, 2]-surface(skin, middle[:, 0], middle[:, 1])), 0, (shape, state))
        for package, lod, mesh, name in self.each('face/eyes_*.glb'):
            with self.subTest(**name):
                for shape in SHAPES:
                    lids = mesh.corners('skin', 'eye_closed', shape)
                    for part in ('eye_iris', 'eye_pupil'):
                        middle = mesh.corners(part, 'eye_closed', shape).mean(axis=1)[::3]
                        cover = surface(lids, middle[:, 0], middle[:, 1])
                        self.assertFalse(np.isnan(cover).any(), (shape, part))
                        self.assertGreater((cover-middle[:, 2]).min(), 0, (shape, part))
                        # An open eye lies in front of the skin.
                        middle = mesh.corners(part, shape).mean(axis=1)[::3]
                        self.assertGreater(np.nanmin(middle[:, 2]-surface(self.skin(package, lod, shape), middle[:, 0], middle[:, 1])), 0, (shape, part))

    def test_hair_covers_the_skull(self):
        """The top of the head has hair on it, close to the skin, at both lengths and in every face shape."""
        for package, lod, mesh, name in self.each('hair/hair_*.glb'):
            with self.subTest(**name):
                if mesh.parts['hair'][0][:, 1].max() < .19:
                    # The crown of `semibald` is bare.
                    continue
                turned = lambda corners: corners[..., [0, 2, 1]]
                head = self.heads[package, lod]
                x, z = (v.ravel() for v in np.meshgrid(np.linspace(-.045, .045, 7), np.linspace(-.05, .05, 7)))
                for states in [(s,) for s in SHAPES]+[('hair_length',)]:
                    skull = surface(turned(head.corners(next(iter(head.parts)), *states)), x, z)
                    hair = surface(turned(mesh.corners('hair', *states)), x, z)
                    self.assertFalse(np.isnan(hair).any(), states)
                    self.assertGreater((hair-skull).min(), 0, states)
                    self.assertLess((hair-skull).min(), .035 if states != ('hair_length',) else .07, states)

    def test_detail_levels_have_the_same_targets(self):
        for package in PACKAGES:
            for file in sorted((self.out/package).glob('*/*.glb')):
                if file.parent.name in ('hair', 'face') and not file.stem.endswith('_lod1'):
                    fine, coarse = Mesh(file), Mesh(file.with_name(f'{file.stem}_lod1.glb'))
                    self.assertEqual(fine.targets, coarse.targets, file.stem)
                    self.assertEqual(list(fine.parts), list(coarse.parts), file.stem)
                    self.assertGreater(sum(len(p[0]) for p in fine.parts.values()), sum(len(p[0]) for p in coarse.parts.values()))
                    self.assertLessEqual(set(generator.FACE_MORPH_TARGETS), set(fine.targets), file.stem)
                    if file.stem.startswith('hair_'):
                        self.assertEqual(fine.targets[0], 'hair_length')


if __name__ == '__main__':
    unittest.main()
