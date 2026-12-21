"""Checks that work from a clean checkout without the editor or demo assets."""
import struct
import tomllib
import unittest
from pathlib import Path
from tempfile import TemporaryDirectory

import numpy as np

from tools.paths import REPO_ROOT as ROOT
from tools.verification import test_rocketbox
from tools.canonicalize.import_rocketbox import world_matrices
from tools.rendering.render_rocketbox import editor_pose
from tools.canonicalize.retarget_to_canonical_v1 import CANON_JOINTS, load_asset, read_accessor, write_glb
from tools.canonicalize.rocketbox_profile import rig_profile, upgrade

MODELS = ROOT / 'tests/assets/models'
ROCKETBOX = MODELS / 'rocketbox/v2/Female_Adult_01.low.glb'
MANNEQUIN = MODELS / 'canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb'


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
        doc, blob, _ = load_asset(MANNEQUIN)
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

    def test_rocketbox_profile(self):
        doc, _, _ = load_asset(ROCKETBOX)
        tag = doc['scenes'][0]['extras']['il_teatrino']
        profile = tag['rig']
        self.assertEqual(profile, rig_profile(doc, tag['family']))
        self.assertEqual(len(profile['fingers']), 10)
        self.assertEqual(profile['fingers']['index.R'], ['Bip01 R Finger1', 'Bip01 R Finger11', 'Bip01 R Finger12'])
        self.assertEqual(profile['eyes'], ['Bip01 LEye', 'Bip01 REye'])
        self.assertEqual(len(profile['aliases']), 67)
        self.assertTrue({'JawOpen', 'PP'} <= set(profile['aliases'].values()))
        self.assertIn('walk', profile['in_place_clips'])
        self.assertEqual(rig_profile(doc)['in_place_clips'], [])
        self.assertEqual(rig_profile(doc, 'example_child')['height_m'], 1.4)

    def test_upgrade_only_adds_rig_to_a_copy(self):
        doc, blob, _ = load_asset(ROCKETBOX)
        rig = doc['scenes'][0]['extras']['il_teatrino'].pop('rig')
        with TemporaryDirectory() as tmp:
            source = Path(tmp) / ROCKETBOX.name
            out = Path(tmp) / 'updated'
            write_glb(source, doc, blob)
            original = source.read_bytes()
            target = upgrade(source, out)
            self.assertEqual(target, out / source.name)
            self.assertEqual(source.read_bytes(), original)
            updated, data, _ = load_asset(target)
            self.assertEqual(data, blob)
            doc['scenes'][0]['extras']['il_teatrino']['rig'] = rig
            self.assertEqual(updated, doc)
            with self.assertRaises(FileExistsError):
                upgrade(source, out)
            with self.assertRaises(ValueError):
                upgrade(MANNEQUIN, out)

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
