"""Validate generated v2 files independently of the editor."""
import unittest
import json
from tools.optimize.rocketbox_pack import OUT, ACTORS, LEVELS, digest, load_asset, read_accessor
import numpy as np

@unittest.skipUnless((OUT/'catalog.json').exists(),'Generate v2 with rocketbox_pack.py first')
class PackTests(unittest.TestCase):
    def setUp(self):
        self.catalog=json.loads((OUT/'catalog.json').read_text())

    def test_tiers(self):
        for name in ACTORS:
            actor=self.catalog['avatars'][name]
            for path,sha in actor['files'].items():
                self.assertEqual(digest((OUT/path).read_bytes()),sha)
            for tier in LEVELS:
                info=actor['levels'][tier]
                self.assertEqual(info['layout'],actor['levels']['mid']['layout'])
                self.assertEqual(info['morphs'],175 if tier=='full' else 67)
                doc,blob,_=load_asset(OUT/info['file'])
                sampler=doc['animations'][0]['samplers'][0]
                np.testing.assert_equal(read_accessor(doc,blob,sampler['input']),[0.,1.])
                self.assertTrue(any('sparse' in a for a in doc['accessors']))
                for path in info['textures']:
                    if path.endswith('.ktx2'):
                        self.assertGreater(int.from_bytes((OUT/path).read_bytes()[40:44],'little'),1)

    def test_motion(self):
        for family,clips in self.catalog['clips'].items():
            self.assertEqual(len(clips),29)
            for key,meta in clips.items():
                path,label=meta['file'].split('#Animation')
                doc,blob,_=load_asset(OUT/family/path)
                clip=doc['animations'][int(label)]
                self.assertEqual(clip['name'],key)
                self.assertLessEqual(meta['max_fk_m'],.0005)
                for sampler in clip['samplers']:
                    t=read_accessor(doc,blob,sampler['input'])
                    self.assertTrue(np.all(np.diff(t)>0))
                    self.assertEqual(len(t),doc['accessors'][sampler['output']]['count'])
