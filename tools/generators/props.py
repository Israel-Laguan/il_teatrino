"""Make the baton and the phone that the grip checks and the demo scenes hold. They need no other files."""
from tools.generators.gen_canonical_v1 import build_rigid_prop_glb

HELD = dict(schema=1, kind='prop', socket='hand_r')


def build(models):
    """Write both props below the `models` folder of a project."""
    for folder in ('canonical', 'rocketbox'):
        (models/folder).mkdir(parents=True, exist_ok=True)
    build_rigid_prop_glb(models/'canonical/prop_baton.glb', 'PropBaton', [([0., 0., .16], [.03, .03, .36], None), ([0., 0., .36], [.045, .045, .05], None)], [.85, .68, .24, 1.],
                         dict(HELD, offset_m=[0., 0., .04], rot_deg=[0., 0., 0.]))
    build_rigid_prop_glb(models/'rocketbox/acting_phone.glb', 'Phone', [([0, 0, 0], [.072, .012, .146], None), ([0, .007, 0], [.062, .003, .128], None)], [.11, .17, .25, 1.], HELD)
