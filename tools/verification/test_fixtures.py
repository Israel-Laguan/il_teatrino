"""Checks that work from a clean checkout without the editor or demo assets."""
import struct
import tomllib
import unittest

import numpy as np

from tools.paths import REPO_ROOT as ROOT
from tools.verification import test_rocketbox
from tools.canonicalize.import_rocketbox import world_matrices
from tools.rendering.render_rocketbox import editor_pose
from tools.canonicalize.retarget_to_canonical_v1 import CANON_JOINTS, load_asset, read_accessor

MODELS = ROOT / 'tests/assets/models'
ROCKETBOX = MODELS / 'rocketbox/v2/Female_Adult_01.low.glb'


class EditorPoseTests(test_rocketbox.RocketboxTests):
    models = [ROCKETBOX]
    presets = (editor_pose,)


class FixtureTests(unittest.TestCase):
    def test_jackdaw_versions(self):
        editor = tomllib.loads((ROOT / 'jackdaw.toml').read_text())['jackdaw']
        packages = tomllib.loads((ROOT / 'Cargo.lock').read_text())['package']
        sdk = [p['version'] for p in packages if p['name'] == 'jackdaw_extension']
        bevy = [p['version'].rsplit('.', 1)[0] for p in packages if p['name'] == 'bevy']
        self.assertEqual(sdk, [editor['version']])
        self.assertEqual(bevy, [editor['bevy']])

    def test_mannequin_bind_pose(self):
        doc, blob, _ = load_asset(MODELS / 'canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb')
        skin, = doc['skins']
        world = world_matrices(doc)
        matrices = read_accessor(doc, blob, skin['inverseBindMatrices'])
        # Generated bodies vary in proportion but share the canonical hierarchy.
        parents = {child: node['name'] for node in doc['nodes'] for child in node.get('children', [])}
        for joint, inverse, (name, parent, _) in zip(skin['joints'], matrices, CANON_JOINTS, strict=True):
            with self.subTest(joint=name):
                self.assertEqual(doc['nodes'][joint]['name'], name)
                if parent:
                    self.assertEqual(parents[joint], parent)
                # glTF stores matrix columns consecutively.
                np.testing.assert_allclose(world[joint] @ inverse.reshape(4, 4).T, np.eye(4), atol=1e-5)

    def test_rocketbox_textures_and_credits(self):
        folder = ROCKETBOX.parent
        for name in ('CREDITS.md', 'LICENSE-ROCKETBOX.md'):
            self.assertTrue((folder / name).read_text().strip(), name)
        doc, _, _ = load_asset(ROCKETBOX)
        textures = {image['uri'] for image in doc['images']}
        self.assertEqual(len(textures), 7)
        self.assertEqual(textures, {path.name for path in folder.glob('*.ktx2')})
        for name in textures:
            with self.subTest(texture=name):
                data = (folder / name).read_bytes()
                self.assertEqual(data[:12], b'\xabKTX 20\xbb\r\n\x1a\n')
                levels, = struct.unpack_from('<I', data, 40)
                self.assertGreater(levels, 1)
                # Each KTX2 level index entry gives offset, size and uncompressed size.
                for level in range(levels):
                    offset, size, _ = struct.unpack_from('<QQQ', data, 80 + 24 * level)
                    self.assertGreater(size, 0)
                    self.assertLessEqual(offset + size, len(data))
