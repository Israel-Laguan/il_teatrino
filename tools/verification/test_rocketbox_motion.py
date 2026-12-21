"""Verify the serialized shared clips, preview scenes and hand skin weights."""
import json
import unittest
import numpy as np

from tools.canonicalize.import_rocketbox_motion import OUT, evaluate, load_asset
from tools.canonicalize.retarget_to_canonical_v1 import read_accessor


class MotionTests(unittest.TestCase):
    def test_release(self):
        index = json.loads((OUT / 'clips.json').read_text())
        for rig in ('female', 'male'):
            avatar, mesh, _ = load_asset(OUT / f'{rig.title()}_Adult_01.mid.canonical.glb')
            self.assertEqual(avatar['animations'][0]['name'], 'bind')
            sampler = avatar['animations'][0]['samplers'][0]
            np.testing.assert_equal(read_accessor(avatar, mesh, sampler['input']), [0., 1.])
            np.testing.assert_equal(read_accessor(avatar, mesh, sampler['output']), [[0., 0., 0., 1.]]*2)
            weighted = set()
            for node in avatar['nodes']:
                if 'skin' not in node:
                    continue
                joints = avatar['skins'][node['skin']]['joints']
                for prim in avatar['meshes'][node['mesh']]['primitives']:
                    ids, weights = (read_accessor(avatar, mesh, prim['attributes'][k])
                                    for k in ['JOINTS_0', 'WEIGHTS_0'])
                    weighted.update(avatar['nodes'][joints[i]]['name']
                                    for i in np.unique(ids[weights > 0]))
            fingers = {f'Bip01 {s} Finger{d}{j}' for s in 'LR'
                       for d in range(5) for j in ('', '1', '2')}
            self.assertTrue(fingers <= weighted)
            doc, blob, _ = load_asset(OUT / f'{rig}.glb')
            arrays = [read_accessor(doc, blob, i) for i in range(len(doc['accessors']))]
            self.assertEqual(len(doc['animations']), 29)
            for src, dst in zip(avatar['nodes'], doc['nodes'], strict=True):
                self.assertEqual(src['name'], dst['name'])
                self.assertEqual(src.get('children'), dst.get('children'))
            for i, anim in enumerate(doc['animations']):
                key = anim['name']
                path = index[rig][key]['clip']
                self.assertEqual(path, f'models/rocketbox/{rig}.glb#Animation{i}')
                scene = OUT.parents[1] / f'scenes/rocketbox/{key}.bsn'
                self.assertIn(f'"{path}"', scene.read_text())
                targets = {doc['nodes'][c['target']['node']]['name'] for c in anim['channels']}
                self.assertTrue(fingers <= targets)
                if key.endswith('_in_place'):
                    _, world = evaluate(doc, arrays, anim)
                    pelvis = world['Bip01 Pelvis']
                    np.testing.assert_allclose(pelvis[0, [0,2], 3], pelvis[-1, [0,2], 3], atol=1e-5)


if __name__ == '__main__':
    unittest.main()
