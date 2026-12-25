"""Prototype for PR-009: lay a long baton across both palms, out between thumb and index finger, and close both hands. Run after `session OUT` or `matrix OUT prepare`.

python3 -m tools.verification.two_hands OUT --actor Female_Adult_01 --hold 'palms up'

It fails if an arm is inside the body, or if the editor shows another pose than the one that was solved. A person has to judge the sheet.
"""
import argparse
import copy
import itertools
import json
from pathlib import Path

import numpy as np

from tools.canonicalize.import_rocketbox import load_asset
from tools.canonicalize.retarget_to_canonical_v1 import read_accessor, write_glb
from tools.generators.props import build as build_props
from tools.verification.crowd import AVATARS, copy_rocketbox
from tools.verification.grip_solver import HANDLE, Hand, Prop, arc, bend_digits, close_fingers, crowding, difference, euler, gaps, grasp, opposite, pincer, unscaled
from tools.verification.hands import PROPS, REFERENCE_ARM, SIZE, Body, matrices, model_path, scene, sheet
from tools.verification.session import SMALL as WINDOW, Session

NAME = 'long baton'
# Half extents of the handle. Only this script knows this prop.
PROPS[NAME] = ('canonical/prop_baton_long.glb', [.02, .02, .45])
HEAD = [.03, .03, .04]
STEPS = ['1 open hands', '2 baton on palms', '3 thumbs', '4 whole fingers']
CURRENT = 'current grip'
VIEWS = ['both hands', 'left, above', 'left, thumb side', 'left, below']
# As in the core crate: flexion, deviation and twist in degrees.
WRIST_LIMITS = np.array([[-70., 80.], [-30., 20.], [-80., 80.]])
# The palms are on the baton's underside, and its head is on the actor's left. Each hold has the baton's roll in degrees, the hand whose thumb
# points to the head, and for an adult in metres how far each hand is from the middle, how far the elbows point aside, and how the baton moves from the
# place that `hands` uses. With the palms up, only elbows that point inwards keep the twist of the wrists below 80 degrees, and only hands
# far apart and forward keep those arms out of the body. The lower the baton, the more the palms have to face forward.
HOLDS = {'palms down': (180., 'R', .17, .15, (0., 0., 0.)), 'palms up': (58.1, 'L', .306, -.103, (0., -.072, .143))}
# With the palms up there is so little room that bodies with other proportions need their own values.
OWN = {('Male_Adult_01', 'palms up'): (58., 'L', .318, -.181, (0., -.058, .139)),
       ('Female_Child_01', 'palms up'): (54.3, 'L', .292, -.154, (0., -.189, .032)),
       ('Male_Child_01', 'palms up'): (55., 'L', .278, -.467, (0., -.079, .152))}


def long_baton(project):
    """The shipped baton with a longer and thicker handle."""
    build_props(project/'assets/models')
    doc, blob, _ = load_asset(project/'assets/models/canonical/prop_baton.glb')
    index = doc['meshes'][0]['primitives'][0]['attributes']['POSITION']
    points = read_accessor(doc, blob, index).reshape(-1, 24, 3).astype(float)
    half = np.array(PROPS[NAME][1])
    for box, (middle, size) in zip(points, [(np.zeros(3), half), (np.array([0, 0, half[2]+HEAD[2]]), np.array(HEAD))], strict=True):
        low, high = box.min(0), box.max(0)
        box[:] = middle+(box-(low+high)/2)/((high-low)/2)*size
    accessor = doc['accessors'][index]
    start = doc['bufferViews'][accessor['bufferView']].get('byteOffset', 0)+accessor.get('byteOffset', 0)
    data = points.reshape(-1, 3).astype('<f4')
    accessor['min'], accessor['max'] = data.min(0).tolist(), data.max(0).tolist()
    path = project/'assets/models'/PROPS[NAME][0]
    path.parent.mkdir(parents=True, exist_ok=True)
    write_glb(path, doc, blob[:start]+data.tobytes()+blob[start+data.nbytes:])


def rotvec(m):
    v = np.array([m[2, 1]-m[1, 2], m[0, 2]-m[2, 0], m[1, 0]-m[0, 1]])/2
    s = np.linalg.norm(v)
    if s < 1e-6 and np.trace(m) < 0:
        # Half a turn has no sine to read the axis from.
        axis = (m+np.eye(3))[:, np.diag(m).argmax()]
        return axis/np.linalg.norm(axis)*np.pi
    return v/max(s, 1e-12)*np.arctan2(s, (np.trace(m)-1)/2)


def rotation(v):
    angle = np.linalg.norm(v)
    if angle < 1e-9:
        return np.eye(3)
    x, y, z = v/angle
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    return np.eye(3)+np.sin(angle)*k+(1-np.cos(angle))*k@k


class Arms:
    """Both arms of a body, bent as `src/constraints.rs` does for a grip."""

    def __init__(self, body, worlds):
        self.body, self.worlds, self.below = body, worlds, {}
        nodes = body.doc['nodes']
        for side, part in itertools.product('LR', ('upper_arm', 'forearm', 'hand')):
            found = todo = [i for i, n in enumerate(nodes) if n.get('name') == f'{part}.{side}']
            while todo:
                todo = [c for i in todo for c in nodes[i].get('children', [])]
                found = found+todo
            self.below[f'{part}.{side}'] = [nodes[i]['name'] for i in found if nodes[i].get('name') in worlds]

    def angles(self, hand, worlds, turn=None):
        """Flexion, deviation and twist in degrees between a forearm and its hand, as `HandProfile::wrist_angles`. Only reads the forearm's own turn."""
        fore, end = f'forearm.{hand.side}', hand.wrist
        frame = unscaled(worlds[fore])
        axis = frame.T@(worlds[end][:3, 3]-worlds[fore][:3, 3])
        axis /= np.linalg.norm(axis)
        rest = unscaled(self.body.rest[fore]).T@unscaled(self.body.rest[end])
        bend = frame.T@(unscaled(worlds[end]) if turn is None else turn)@rest.T
        full = rotvec(bend)
        half = np.linalg.norm(full)/2
        twist = 2*np.arctan2(np.sin(half)*(full@axis)/max(2*half, 1e-12), np.cos(half))
        mirror = 1 if hand.side == 'L' else -1
        swing = rotvec(rotation(axis*-twist)@bend)
        normal = hand.normal-axis*(hand.normal@axis)
        normal /= np.linalg.norm(normal)
        return np.degrees([swing@np.cross(axis, normal), swing@normal*mirror, -twist*mirror])

    def reach(self, hand, turn, wrist, aside=.15):
        """Pose one arm so that the hand has this rotation and its wrist is here. The elbow points down and this far aside. Returns the poses, the turns to set, wrist angles and a miss in metres."""
        side, worlds = hand.side, dict(self.worlds)
        upper, fore, end = (f'{n}.{side}' for n in ('upper_arm', 'forearm', 'hand'))
        at = lambda n: worlds[n][:3, 3]

        def spin(bone, m):
            whole = np.eye(4)
            whole[:3, :3], whole[:3, 3] = m, at(bone)-m@at(bone)
            for n in self.below[bone]:
                worlds[n] = whole@worlds[n]
        a, b, c = at(upper), at(fore), at(end)
        u, v = np.linalg.norm(b-a), np.linalg.norm(c-b)
        far = np.linalg.norm(wrist-a)
        ahead, d = (wrist-a)/far, np.clip(far, abs(u-v)+1e-6, u+v-1e-6)
        chest = unscaled(self.worlds['chest'])@unscaled(self.body.rest['chest']).T
        out = chest@[aside if side == 'L' else -aside, -.3, 0.]
        out -= ahead*(out@ahead)
        x = (u*u+d*d-v*v)/(2*d)
        elbow = a+ahead*x+out/np.linalg.norm(out)*np.sqrt(max(u*u-x*x, 0))
        spin(upper, arc(b-a, elbow-a))
        spin(fore, arc(at(end)-at(fore), a+ahead*d-elbow))
        frame = unscaled(worlds[fore])
        axis = frame.T@(at(end)-at(fore))
        axis /= np.linalg.norm(axis)
        angles = self.angles(hand, worlds, turn)
        twist = -np.radians(angles[2])*(1 if side == 'L' else -1)
        spin(fore, frame@rotation(axis*twist/2)@frame.T)
        spin(end, turn@unscaled(worlds[end]).T)
        local = lambda w, above, n: unscaled(w[above]).T@unscaled(w[n])
        turns = {n: euler(local(self.worlds, above, n).T@local(worlds, above, n)) for above, n in (('chest', upper), (upper, fore), (fore, end))}
        return worlds, turns, angles, abs(far-d)

    def clearance(self, worlds, side):
        """Distance in mm from an arm, from halfway down its upper part, to the skin and clothes of the body. Negative is inside."""
        body = self.body
        left, right = ((body.weights*np.isin(body.joints, [body.names.index(n) for n in self.below[f'upper_arm.{s}'] if n in body.names])).sum(1) > .5 for s in 'LR')
        arms = left | right
        rest = body.skinned(body.rest, np.ones(len(arms), bool))
        shoulder, elbow = (body.rest[f'{n}.{side}'][:3, 3] for n in ('upper_arm', 'forearm'))
        down = (rest-shoulder)@(elbow-shoulder)/((elbow-shoulder)@(elbow-shoulder))
        points = body.skinned(worlds, (left if side == 'L' else right) & (down > .5))
        faces = body.skinned(worlds, np.ones(len(arms), bool))[body.faces[~arms[body.faces].any(1)]]
        a, b, c = faces.transpose(1, 0, 2)
        n = np.cross(b-a, c-a)
        size = np.maximum((n*n).sum(1), 1e-18)
        nearest = np.inf
        deepest = 0.
        for p in np.unique(points, axis=0)[:, None]:
            # Some models have triangles without an area. Only their edges count.
            edges, over = [], size > 1e-18
            off = ((p-a)*n).sum(1)
            foot = p-(off/size)[:, None]*n
            for u, v in ((a, b), (b, c), (c, a)):
                e = v-u
                k = np.clip(((p-u)*e).sum(1)/np.maximum((e*e).sum(1), 1e-18), 0, 1)
                edges.append(((p-u-k[:, None]*e)**2).sum(1))
                over &= (np.cross(e, foot-u)*n).sum(1) >= 0
            far = np.sqrt(np.where(over, off*off/size, np.min(edges, axis=0)).min())
            # The solid angle of the whole surface tells inside from outside.
            x, y, z = a-p, b-p, c-p
            i, j, l = (np.linalg.norm(q, axis=1) for q in (x, y, z))
            angle = 2*np.arctan2((x*np.cross(y, z)).sum(1), i*j*l+(x*y).sum(1)*l+(y*z).sum(1)*i+(z*x).sum(1)*j).sum()
            if abs(angle) > 2*np.pi:
                deepest = max(deepest, far)
            nearest = min(nearest, far)
        return round(float(-deepest if deepest else nearest)*1000, 1)


def baton(roll):
    """The baton in front of the actor with its head on the left."""
    return np.array([[0, 0, 1.], [0, 1, 0], [-1, 0, 0]])@rotation(np.array([0, 0, np.radians(roll)]))


class Grasp:
    """The solved digits of one hand, and where that hand is on the baton."""

    def __init__(self, project, hand, hold, scale):
        self.hand, self.prop = hand, Prop(project, NAME)
        self.open, laid, self.held, self.tilt, self.settled, _ = grasp(hand, self.prop, 'baton', 'web')
        self.closed = close_fingers(hand, self.prop, self.held)
        self.moved = np.linalg.norm(self.prop.origin-laid.origin)
        _, head, span, *_ = hold
        self.flip = np.eye(3) if hand.side == head else np.diag([-1., 1., -1.])
        # The solver holds the baton at HANDLE, whichever way it points.
        self.shift = np.array([0, 0, span*scale*(1 if hand.side == 'L' else -1)])-self.flip@[0, 0, HANDLE]
        self.place = copy.deepcopy(self.prop)
        self.place.rotation = self.prop.rotation@self.flip
        self.place.origin = self.prop.origin-self.place.rotation@self.shift

    def wrist(self, turn, middle):
        """Rotation and position of the hand for a baton somewhere."""
        return turn@self.place.rotation.T, middle-turn@self.place.rotation.T@self.place.origin


def cameras(hold):
    """From the middle of the baton to each camera and to what it looks at, for an adult. The right hand mirrors the left one."""
    _, head, span, *_ = hold
    look = (span-.01, 0., -.02)
    back = max(span/.2, 1.)
    beside = span+(.36 if head == 'L' else -.36)
    return dict(zip(VIEWS, [((0., .3*back, .95*back), (0., 0., 0.)), ((span-.05, .42, .22), look), ((beside, .1, .22), look), ((span-.05, -.42, .2), look)], strict=True))


def run(editor, out, project, actor, hold):
    case = f"{actor}-{hold.replace(' ', '-')}"
    hold = OWN.get((actor, hold), HOLDS[hold])
    folder = out/'hands/two'/case
    folder.mkdir(parents=True, exist_ok=True)
    body = Body(model_path(project, actor))

    def look(label):
        editor.op('cut.apply', name=label, t=0.)
        editor.measure(20)
        return matrices(editor, folder, label, label)
    load = lambda score: editor.op('performance.load', history=True, entity='Actor0', json=json.dumps(score))

    # The first scene tells where the arms are.
    probe = f'two-probe-{case}'
    scene(project, actor, probe, (0., 1., 2.), (0., 1., 2.), (0., 1., 0.))
    editor.open(f'{probe}.bsn', probe, 1)
    still = dict(openL=[[0, 1]], openR=[[0, 1]])
    load(dict(version=2, tracks=still))
    editor.op('model.inspect', entity='Actor0', path=str(folder/'inspect.json'))
    profiles = json.loads((folder/'inspect.json').read_text())['loaded']['hands']
    arms = Arms(body, look(probe)[0])

    # The same place as in `hands`, so that both grips can be compared.
    at = lambda n: body.rest[n][:3, 3]
    scale = (np.linalg.norm(at('forearm.L')-at('upper_arm.L'))+np.linalg.norm(at('hand.L')-at('forearm.L')))/REFERENCE_ARM
    roll, _, span, aside, move = hold
    middle, turn = np.array([0., at('upper_arm.L')[1]-.17*scale, .32*scale])+np.array(move)*scale, baton(roll)
    grasps, turns, angles, posed = {}, {}, {}, arms.worlds
    for _ in range(2):
        # The palm's skin moves a little when the wrist bends, so solve again on the bent arms.
        grasps = {s: Grasp(project, Hand(body, profiles[s], posed, s), hold, scale) for s in 'LR'}
        reached = {s: arms.reach(g.hand, *g.wrist(turn, middle), aside) for s, g in grasps.items()}
        posed = dict(arms.worlds)
        for side, (worlds, turns[side], angles[side], miss) in reached.items():
            assert miss < .001, f'{actor}: the {side} hand is {miss*1000:.0f} mm short of the baton'
            posed |= {n: worlds[n] for n in arms.below[f'upper_arm.{side}']}
    path, half = PROPS[NAME]
    grip = lambda turn: dict(path='models/'+path, half=half, position=middle.tolist(), rotation=euler(turn), L=[0, 0, span*scale], R=[0, 0, -span*scale])
    # Without weight, the baton stays where it is and no hand moves.
    shown = lambda weight: dict(version=2, grip=grip(turn), tracks=still | dict(gripL=[[0, weight]], gripR=[[0, weight]]))
    # The current grip only knows palms on top of an unrolled baton.
    states = {CURRENT: (None, dict(version=2, grip=grip(baton(180)), tracks=dict(gripL=[[0, 1]], gripR=[[0, 1]]))), STEPS[0]: ('open', dict(version=2, tracks=still)),
              STEPS[1]: ('open', shown(0)), STEPS[2]: ('held', shown(0)), STEPS[3]: ('closed', shown(0))}

    report = dict(baton_mm=[round(v*2000) for v in half], between_hands_mm=round(span*scale*2000), steps={},
                  tilt_deg={s: g.tilt for s, g in grasps.items()}, settled_mm={s: round(float(g.moved)*1000, 1) for s, g in grasps.items()})
    wrong = [f'{side}: the wrist needs {a.round(1).tolist()} degrees, beyond its limits' for side, a in angles.items() if (a < WRIST_LIMITS[:, 0]).any() or (a > WRIST_LIMITS[:, 1]).any()]
    for i, (view, camera) in enumerate(cameras(hold).items()):
        label = f'two-{case}-{i}'
        eye, target = (tuple(middle+np.array(v)*scale) for v in camera)
        scene(project, actor, label, eye, eye, target)
        editor.open(f'{label}.bsn', label, 1)
        for state, (wanted, score) in states.items():
            load(score)
            if state == STEPS[0]:
                # The current grip bends the arms by itself, so these turns come after it.
                editor.measure(20)
                for bone, (rx, ry, rz) in (t for side in turns.values() for t in side.items()):
                    editor.op('pose.set_bone', history=True, entity='Actor0', bone=bone, rx=rx, ry=ry, rz=rz)
            for grasp_ in grasps.values() if wanted else ():
                bend_digits(editor, grasp_.hand, getattr(grasp_, wanted))
            # A new prop loads in the background.
            editor.measure(40)
            now, provenance = look(label)
            editor.capture(folder/f'{state}-{view}.png', SIZE, SIZE)
            if i:
                continue
            row = {}
            for side, g in grasps.items():
                hand, place = g.hand, copy.deepcopy(g.place)
                # Where the baton really is in this hand.
                seat = unscaled(now[hand.wrist])
                place.rotation, place.origin = seat.T@(turn if wanted else baton(180)), seat.T@(middle-now[hand.wrist][:3, 3])
                angles_ = arms.angles(hand, now)
                row[side] = dict(wrist_deg=dict(zip(('flexion', 'deviation', 'twist'), angles_.round(1).tolist())))
                if state != STEPS[0]:
                    row[side] |= dict(gap_mm=gaps(hand, place, now), between_digits_mm=crowding(hand, now))
                    # The other hand is on the baton too.
                    body_only = ~np.any([g.hand.arm for g in grasps.values()], axis=0)
                    row[side]['gap_mm']['rest of the body'] = round(float(place.gap(hand.skin(now, body_only)).min())*1000, 1)
                    row[side]['pincer'] = pincer(hand, place, hand.skin(now, hand.tips['thumb']), opposite(hand, place, now))
                # The arms stay where they are from step 1 on.
                if state == STEPS[3]:
                    row[side]['palm_from_up_deg'] = round(float(np.degrees(np.arccos((unscaled(now[hand.wrist])@hand.normal)[1]))), 1)
                    row[side]['arm_to_body_mm'] = arms.clearance(now, side)
                    if row[side]['arm_to_body_mm'] < 0:
                        wrong.append(f"{side}: the arm is {-row[side]['arm_to_body_mm']} mm inside the body")
                if wanted:
                    digits = [n for c in hand.chain.values() for n in c]
                    off = difference(hand, now, hand.pose(getattr(g, wanted)), digits)
                    far = np.linalg.norm(now[hand.wrist][:3, 3]-posed[hand.wrist][:3, 3])*1000
                    aside = np.degrees(np.linalg.norm(rotvec(seat.T@unscaled(posed[hand.wrist]))))
                    row[side]['offsets_deg'] = {d: {k: round(v, 1) for k, v in a.items() if v} for d, a in getattr(g, wanted).items()}
                    if off > .5 or far > 1 or aside > .5:
                        wrong.append(f'{state}, {side}: digits {off:.2f} and hand {aside:.2f} degrees, wrist {far:.1f} mm from the solved pose')
            row['problems'] = provenance['poses'][0]['constraints']['contact_problems'] if state == CURRENT else []
            report['steps'][state] = row
    report['arm_turns_deg'] = {b: np.round(v, 1).tolist() for side in turns.values() for b, v in side.items()}
    (folder/'report.json').write_text(json.dumps(report, indent=1)+'\n')
    order = [*STEPS, CURRENT]
    sheet(folder, [f'{s}-{v}' for v in VIEWS for s in order], len(order))
    print(case, json.dumps(report, indent=1), flush=True)
    return [f'{case} {w}' for w in wrong]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('out', type=Path)
    parser.add_argument('--port', type=int, default=15740)
    parser.add_argument('--actor', nargs='+', choices=AVATARS, default=['Female_Adult_01'])
    parser.add_argument('--hold', nargs='+', choices=HOLDS, default=list(HOLDS))
    args = parser.parse_args()
    out = args.out.resolve()
    project = out/'profile/project'
    copy_rocketbox(project)
    long_baton(project)
    with Session(out/'profile', 'empty.bsn', log='two_hands.log', port=args.port, size=WINDOW) as editor:
        wrong = [w for case in itertools.product(args.actor, args.hold) for w in run(editor, out, project, *case)]
    if wrong:
        raise SystemExit(f'wrong pose: {wrong}')


if __name__ == '__main__':
    main()
