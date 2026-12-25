"""Solve a palm-first grip on the skin of a model: straighten the hand, lay a prop on the palm, move the thumb over it, then close the fingers.

`palm_grip` shows one hand in the editor and `two_hands` shows both.
"""
import copy
import itertools

import numpy as np

from tools.canonicalize.import_rocketbox import load_asset
from tools.canonicalize.retarget_to_canonical_v1 import read_accessor
from tools.verification.hands import DIGITS, PROPS, depth

FINGERS = DIGITS[1:]
# Largest bends from straight, as in `finger_limits`.
BASE, MIDDLE, TIP = 90., 100., 80.
# Gaps in metres. A digit this close touches, and an open thumb stays this far from the prop.
TOUCH, CLEAR = .0003, .001
# Where a hand holds the baton: near the end of the handle, away from the head.
HANDLE = .075
# A phone is wider than the palm. This far towards the little finger, the thumb gets over its edge.
ASIDE = .005
# Between thumb and index finger, a prop leaves the palm this many degrees closer to the fingertips than straight across.
DIAGONAL = 20.
# How far a prop moves from that gap towards the fingers, in distances from wrist to knuckles. They wrap a handle at their base.
FORWARD = dict(baton=.23, phone=0.)


def turn(axis, degrees):
    """Rotation matrix around an axis."""
    x, y, z = axis/np.linalg.norm(axis)
    k = np.array([[0, -z, y], [z, 0, -x], [-y, x, 0]])
    a = np.radians(degrees)
    return np.eye(3)+np.sin(a)*k+(1-np.cos(a))*k@k


def arc(a, b):
    """The shortest rotation from one direction to another."""
    a, b = a/np.linalg.norm(a), b/np.linalg.norm(b)
    v = np.cross(a, b)
    if 1+a@b < 1e-9:
        # Opposite directions. Any axis at right angles will do.
        side = np.cross(a, np.eye(3)[np.abs(a).argmin()])
        return 2*np.outer(side, side)/(side@side)-np.eye(3)
    k = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]])
    return np.eye(3)+k+k@k/(1+a@b)


def unscaled(m):
    return m[:3, :3]/np.linalg.norm(m[:3, :3], axis=0)


def euler(m):
    """Degrees that glam reads as EulerRot::XYZ."""
    return [float(np.degrees(v)) for v in (np.arctan2(-m[1, 2], m[2, 2]), np.arcsin(np.clip(m[0, 2], -1, 1)), np.arctan2(-m[0, 1], m[0, 0]))]


class Hand:
    """One hand of a body on an arm that the editor posed. All points are in the hand's frame, in metres."""

    def __init__(self, body, profile, worlds, side='L'):
        self.body, self.worlds, self.digits, self.side, self.wrist = body, worlds, profile['digits'], side, f'hand.{side}'
        self.normal, self.along, self.across = (np.array(profile[k])/np.linalg.norm(profile[k]) for k in ('normal', 'along', 'across'))
        self.palm = np.array(profile['palm_mm'])/1000
        # From the wrist to the knuckles. The palm point is at 0.65 of it.
        self.size = self.palm@self.along/.65
        self.chain = {d: body.fingers[f'{d}.{side}'] for d in DIGITS}
        self.parts = body.parts(side)
        # Each digit from one of its joints on. The last phalanx has its own name.
        self.beyond = {d: [(body.weights*np.isin(body.joints, [body.names.index(n) for n in self.chain[d][i:]])).sum(1) > .5 for i in range(3)] for d in DIGITS}
        # The last phalanx of each digit. A finger's base can lie on the prop while the tip is far away.
        self.tips = {d: (body.weights*(body.joints == body.names.index(self.chain[d][2]))).sum(1) > .5 for d in DIGITS}
        arm = {f'forearm.{side}', f'Bip01 {side} Forearm', *(n for names in self.chain.values() for n in names), self.wrist, f'Bip01 {side} Hand'}
        self.arm = (body.weights*np.isin(body.joints, [i for i, n in enumerate(body.names) if n in arm])).sum(1) > .5
        # Points inside each triangle, because the hand's triangles are up to 1 cm wide.
        self.grid = np.array([(i/4, j/4, 1-(i+j)/4) for i in range(5) for j in range(5-i)])
        self.faces = {}

    def straight(self):
        """Offsets from rest that take the bends out. The thumb's base has no bend, only a direction beside the palm."""
        rest = {d: self.digits[d]['rest_bend_deg'] for d in DIGITS}
        return {d: dict(base=0. if d == 'thumb' else -rest[d][0], middle=-rest[d][1], tip=-rest[d][2], spread=0., oppose=0.) for d in DIGITS}

    def pose(self, angles):
        """World matrices with the digits turned as `il_teatrino.hand.finger` does."""
        worlds = dict(self.worlds)
        for digit, a in angles.items():
            above = rest = self.wrist
            for i, name in enumerate(self.chain[digit]):
                m = np.eye(4)
                m[:3, :3] = turn(np.array([0, 0, 1.]), a[('base', 'middle', 'tip')[i]])
                if i == 0:
                    m[:3, :3] = turn(np.array([0, 1., 0]), a['spread'])@m[:3, :3]
                    if a['oppose']:
                        first = unscaled(self.body.rest[self.wrist]).T@unscaled(self.body.rest[name])
                        mirror = 1 if self.side == 'L' else -1
                        m[:3, :3] = turn(first.T@(turn(self.normal, -30*mirror)@self.along), a['oppose']*mirror)@m[:3, :3]
                    if a.get('level'):
                        m[:3, :3] = self.level(digit)@m[:3, :3]
                worlds[name] = worlds[above]@np.linalg.inv(self.body.rest[rest])@self.body.rest[name]@m
                above = rest = name
        return worlds

    def level(self, digit):
        """At rest the curl axes lean, so bent fingers would run into each other. This turns one across the palm, as `HandProfile::close` does."""
        across = (unscaled(self.body.rest[self.wrist]).T@unscaled(self.body.rest[self.chain[digit][0]])).T@self.across
        return arc(np.array([0, 0, 1.]), -across if across[2] < 0 else across)

    def skin(self, worlds, mask):
        """Points on the skin of some vertices."""
        hand = worlds[self.wrist]
        found = np.full((len(mask), 3), np.nan)
        found[mask] = (self.body.skinned(worlds, mask)-hand[:3, 3])@unscaled(hand)
        # The solver asks for the same few parts thousands of times.
        key = mask.tobytes()
        if key not in self.faces:
            self.faces[key] = self.body.faces[mask[self.body.faces].all(1)]
        return np.concatenate([found[mask], np.einsum('ku,fuc->fkc', self.grid, found[self.faces[key]]).reshape(-1, 3)])

    def contact(self, rotation, half):
        """Where `HandProfile::contact` puts the middle of a prop."""
        reach = lambda axis: np.abs(rotation.T@axis)@half
        ahead = np.clip(.5*self.size+reach(self.along), .8*self.size, 1.1*self.size)-.65*self.size
        return self.palm+self.normal*reach(self.normal)+self.along*ahead


class Prop:
    """Boxes of a prop and its place in the hand's frame."""

    def __init__(self, project, name):
        self.path, half, *_ = PROPS[name]
        self.half = np.array(half)
        doc, blob, _ = load_asset(project/'assets/models'/self.path)
        corners = read_accessor(doc, blob, doc['meshes'][0]['primitives'][0]['attributes']['POSITION']).reshape(-1, 24, 3)
        self.boxes = [(b.min(0), b.max(0)) for b in corners]
        self.low, self.high = self.boxes[0]
        # Without the baton's head, which no hand holds.
        self.thickness = max(high[1] for low, high in self.boxes if low[2] < (self.low+self.high)[2]/2)-self.low[1]
        self.rotation, self.origin = np.eye(3), np.zeros(3)

    def place(self, long, up, point, at):
        """Turn Z along `long` and Y as close to `up` as it can be, and put a point of the prop somewhere."""
        z = long/np.linalg.norm(long)
        y = up-z*(up@z)
        y /= np.linalg.norm(y)
        self.rotation = np.stack([np.cross(y, z), y, z], 1)
        self.origin = at-self.rotation@point

    def local(self, points):
        return (points-self.origin)@self.rotation

    def gap(self, points):
        return depth(self.local(points), self.boxes)

    def score(self, hand, weight):
        """A performance that attaches the prop here, whatever `HandProfile::contact` prefers."""
        point = self.rotation.T@(hand.contact(self.rotation, self.half)-self.origin)
        grip = dict(path='models/'+self.path, half=self.half.tolist(), position=[0, 0, 0], rotation=euler(self.rotation), L=point.tolist(), driver='L')
        return dict(version=2, grip=grip, tracks=dict(gripL=[[0, weight]], openL=[[0, 1]]))


def web(hand, worlds):
    """The middle between the thumb's second joint and the index finger's first, along the hand and across it."""
    at = np.mean([worlds[hand.chain[d][i]][:3, 3] for d, i in (('thumb', 1), ('index', 0))], axis=0)-worlds[hand.wrist][:3, 3]
    point = unscaled(worlds[hand.wrist]).T@at
    return point@hand.along, point@hand.across


def heading(hand):
    """From the heel of the hand, below the little finger, to the gap between thumb and index finger."""
    a = np.radians(DIAGONAL)
    return hand.along*np.sin(a)-hand.across*np.cos(a)


def lay(hand, prop, skin, name, direction, joints):
    """Step 2: the lowest plane over the skin at the middle of the prop. Returns its slopes in degrees along the hand and across it."""
    if direction == 'web':
        # Out between the thumb and the index finger. A wide prop has its near edge where a handle's edge would be.
        long = heading(hand)
        aside = long@hand.across*hand.along-long@hand.along*hand.across
        aside *= np.sign(aside@hand.along)
        middle = joints['web'][0]*hand.along+joints['web'][1]*hand.across+aside*(prop.high[0]-.015+FORWARD[name]*hand.size)
        middle -= long*(middle@hand.across)/(long@hand.across)
        ahead, side, point = middle@hand.along, 0., np.array([0, prop.low[1], HANDLE if name == 'baton' else 0])
    elif direction == 'across':
        # The head is on the thumb's side. A phone is wide, so its middle goes to the knuckles.
        long, point = -hand.across, np.array([0, prop.low[1], HANDLE if name == 'baton' else 0])
        ahead, side = hand.size*(.65 if name == 'baton' else 1.), 0.
    elif name == 'phone':
        long, point, ahead, side = hand.along, np.array([0, prop.low[1], 0]), joints['index'][0]-prop.high[2], ASIDE
    else:
        # The end of the handle is at the middle finger's last joint, and the baton runs back over the wrist.
        ahead, side = hand.palm@hand.along, joints['middle'][1]
        long, point = -hand.along, np.array([0, prop.low[1], prop.low[2]+joints['middle'][0]-ahead])
    x, y, z = skin@hand.along-ahead, skin@hand.across-side, skin@hand.normal
    wide = np.abs(x*(hand.across@long)-y*(hand.along@long)) < prop.high[0]
    far = x*(hand.along@long)+y*(hand.across@long)+point[2]
    under = wide & (far > prop.low[2]) & (far < prop.high[2])
    x, y, z = x[under], y[under], z[under]
    height = lambda a, b: (z-a*x-b*y).max()

    def lowest(f):
        low, high = -1., 1.
        for _ in range(40):
            third = (high-low)/3
            low, high = (low, high-third) if f(low+third) < f(high-third) else (low+third, high)
        return (low+high)/2
    best = lambda a: lowest(lambda b: height(a, b))
    a = lowest(lambda a: height(a, best(a)))
    b = best(a)
    up = hand.normal-a*hand.along-b*hand.across
    slope = long+hand.normal*(a*(hand.along@long)+b*(hand.across@long))
    prop.place(slope, up, point, hand.along*ahead+hand.across*side+hand.normal*height(a, b))
    # The footprint of a tilted prop differs a little, so close or open what is left.
    for _ in range(20):
        prop.origin -= prop.rotation[:, 1]*prop.gap(skin).min()
    return [round(float(np.degrees(np.arctan(v))), 1) for v in (a, b)]


def open_thumb(hand, prop, angles):
    """Step 1: the smallest turn of the thumb that leaves the prop free."""
    best = (np.inf, None)
    for base, spread in sorted(itertools.product(range(-20, 51, 5), range(-30, 31, 5)), key=lambda t: np.hypot(*t)):
        turned = np.hypot(base, spread)/1e3
        if turned >= best[0]:
            break
        thumb = dict(angles['thumb'], base=float(base), spread=float(spread))
        gap = prop.gap(hand.skin(hand.pose({'thumb': thumb}), hand.parts['thumb'])).min()
        best = min(best, (max(CLEAR-gap, 0)*1e4+turned, thumb), key=lambda f: f[0])
    return best[1]


def press_thumb(hand, prop, angles):
    """Step 3: the thumb pose whose pad lies on the prop's outer face without sinking in, across from as much of the hand as possible."""
    start, last = angles['thumb'], hand.chain['thumb'][2]
    under = opposite(hand, prop, hand.pose(angles))
    limits = dict(oppose=(0, 45), spread=(-30, 30), base=(-20, 50), middle=(start['middle'], start['middle']+60), tip=(start['tip'], start['tip']+TIP))

    def cost(thumb, bound=np.inf):
        """Every term is positive, so stop once a pose cannot be better than the bound."""
        worlds = hand.pose({'thumb': thumb})
        skin = hand.skin(worlds, hand.tips['thumb'])
        gap = prop.gap(skin)
        near = prop.local(skin[gap.argmin()])
        # How far the touch is from the face, less a margin of 5 mm along its edges.
        aside = max(abs(near[0])-prop.high[0]+.005, 0)+max(prop.high[1]-near[1], 0)
        # The thumb curls around Z, so its pad faces Y.
        pad = -(unscaled(worlds[hand.wrist]).T@unscaled(worlds[last]))[:, 1]@prop.rotation[:, 1]
        total = abs(gap.min())*1000+aside*2000+(1-pad)*8
        if total >= bound:
            return total
        # The ball of the thumb belongs to the palm, and swells when the thumb turns.
        total += sum(max(-prop.gap(hand.skin(worlds, hand.parts[part])).min(), 0) for part in ('thumb', 'palm'))*5000
        if total >= bound:
            return total
        grip = pincer(hand, prop, skin, under)
        hollow = max(grip['apart_mm']-prop.thickness*1000, 0)
        return total+hollow*.3
    steps = dict(oppose=9, spread=15, base=10, middle=15, tip=20)
    grid = [np.arange(low, high+.1, steps[k]) for k, (low, high) in limits.items()]
    best, thumb = np.inf, None
    for v in itertools.product(*grid):
        tried = dict(start, **dict(zip(limits, map(float, v))))
        if (found := cost(tried, best)) < best:
            best, thumb = found, tried
    for step in (4., 1., .25):
        while True:
            tries = [dict(thumb, **{k: float(np.clip(thumb[k]+s*step, *limits[k]))}) for k in limits for s in (-1, 1)]
            costs = [cost(t) for t in tries]
            if min(costs) >= best-1e-6:
                break
            best, thumb = min(costs), tries[int(np.argmin(costs))]
    return thumb


def settle(hand, prop, angles, *where):
    """Step 3 for the whole hand: press the thumb, and let the prop follow the palm that the thumb pushes up."""
    held, tilt = dict(angles), None
    for left in reversed(range(5)):
        held['thumb'] = press_thumb(hand, prop, hand.straight())
        skin = hand.skin(hand.pose(held), hand.arm & ~hand.parts['thumb'])
        if not left or abs(prop.gap(skin).min()) < TOUCH:
            return held, tilt
        tilt = lay(hand, prop, skin, *where)


def bend_tips(hand, prop, angles):
    """Step 4: bend each last joint until its finger touches. A finger that already carries the prop stays straight."""
    out, notes = dict(angles), {}
    for digit in FINGERS:
        gaps = []
        for bend in range(int(TIP)+1):
            tried = dict(angles[digit], tip=angles[digit]['tip']+bend)
            gaps.append(prop.gap(hand.skin(hand.pose({digit: tried}), hand.tips[digit])).min())
            if gaps[-1] < TOUCH:
                break
        # The step that went in too far is taken back.
        bend = len(gaps)-1 if gaps[-1] > -TOUCH else max(len(gaps)-2, 0)
        out[digit] = dict(angles[digit], tip=angles[digit]['tip']+bend)
        state = 'under the prop' if bend == 0 else 'touches' if gaps[bend] < .001 else 'out of reach'
        notes[digit] = dict(tip_bend_deg=bend, state=state, gap_mm=round(float(gaps[bend])*1000, 1))
    return out, notes


def close_fingers(hand, prop, angles):
    """Step 4 for a whole finger: bend the base, the middle and the last joint in turn, each until the finger beyond it touches."""
    out = dict(angles)
    for digit in FINGERS:
        def close(most):
            found, bends = dict(angles[digit], level=1), []
            for i, (joint, limit) in enumerate(dict(base=most, middle=MIDDLE, tip=TIP).items()):
                start, bend = found[joint], 0
                while bend < limit:
                    tried = dict(found, **{joint: start+bend+1})
                    if prop.gap(hand.skin(hand.pose({digit: tried}), hand.beyond[digit][i])).min() < -TOUCH:
                        break
                    found, bend = tried, bend+1
                bends.append(bend)
            return max(prop.gap(hand.skin(hand.pose({digit: found}), hand.tips[digit])).min(), 0), bends[0], found
        best = close(BASE)
        # A base that bends as far as it can may leave the tip no room to reach the prop.
        for most in range(best[1]-5, -1, -5):
            if best[0] < .001:
                break
            best = min(best, close(most), key=lambda f: f[0])
        out[digit] = best[2]
    return out


def crowding(hand, worlds):
    """Smallest distance between the skins of neighbouring fingers and of the thumb and each finger, past their first joints."""
    skins = {d: hand.skin(worlds, hand.beyond[d][1]) for d in DIGITS}
    near = lambda a, b: round(float(np.sqrt(((skins[a][:, None]-skins[b][None])**2).sum(2).min()))*1000, 1)
    return {f'{a}-{b}': near(a, b) for a, b in [*(('thumb', f) for f in FINGERS), *zip(FINGERS, FINGERS[1:])]}


def opposite(hand, prop, worlds):
    """Skin on the palm's side of the prop, by part."""
    points = {part: hand.skin(worlds, hand.parts[part]) for part in ['palm', *FINGERS]}
    return {part: p[prop.local(p)[:, 1] < prop.low[1]+.002] for part, p in points.items()}


def pincer(hand, prop, thumb, under):
    """What the thumb presses against through the prop, and how far apart both skins are."""
    at = thumb[prop.gap(thumb).argmin()]
    up, found = prop.rotation[:, 1], []
    for part, points in under.items():
        if not len(points):
            continue
        below = (at-points)@up
        beside = np.linalg.norm(points-at+below[:, None]*up, axis=1)
        # The closest skin within 4 mm of the line through the prop, or else whatever is nearest to that line.
        cost = np.maximum(beside-.004, 0)*100+below
        i = cost.argmin()
        found.append((cost[i], part, points[i], beside[i]))
    _, part, point, beside = min(found, key=lambda f: f[0])
    mm = lambda v: round(float(v)*1000, 1)
    return dict(against=part, from_wrist_mm=mm(point@hand.along), across_mm=mm(point@hand.across), apart_mm=mm(np.linalg.norm(point-at)),
                off_line_mm=mm(beside), prop_mm=mm(prop.thickness), thumb_from_wrist_mm=mm(at@hand.along), thumb_across_mm=mm(at@hand.across))


def gaps(hand, prop, worlds):
    masks = hand.parts | {f'{d} tip': mask for d, mask in hand.tips.items()} | {'rest of the body': ~hand.arm}
    return {part: round(float(prop.gap(hand.skin(worlds, mask)).min())*1000, 1) for part, mask in masks.items()}


def difference(hand, a, b, names):
    """Largest angle in degrees between two poses of some joints, seen from the hand."""
    seen = lambda w, n: unscaled(w[hand.wrist]).T@unscaled(w[n])
    return max(float(np.degrees(np.arccos(np.clip((np.trace(seen(a, n).T@seen(b, n))-1)/2, -1, 1)))) for n in names)


def grasp(hand, prop, name, direction):
    """Steps 1 to 3: an open hand, the prop on its palm, and the thumb over it. The prop ends where the closed thumb leaves it."""
    worlds = hand.pose(angles := hand.straight())
    seat = unscaled(worlds[hand.wrist]).T
    last = {d: seat@(worlds[hand.chain[d][2]][:3, 3]-worlds[hand.wrist][:3, 3]) for d in FINGERS}
    joints = {d: (p@hand.along, p@hand.across) for d, p in last.items()} | {'web': web(hand, worlds)}
    for _ in range(3):
        # The ball of the thumb moves with it, so the prop settles again.
        tilt = lay(hand, prop, hand.skin(hand.pose(angles), hand.arm & ~hand.parts['thumb']), name, direction, joints)
        angles['thumb'] = open_thumb(hand, prop, angles)
    laid = copy.deepcopy(prop)
    held, settled = settle(hand, prop, angles, name, direction, joints)
    return angles, laid, held, tilt, settled, joints


def bend_digits(editor, hand, wanted):
    """Show solved digits in the editor, or clear them."""
    for digit in DIGITS:
        turns = dict(wanted[digit]) if wanted else {}
        leveled = turns.pop('level', 0)
        if leveled:
            base = turns.pop('base')
        editor.op('hand.finger', history=True, entity='Actor0', side='left' if hand.side == 'L' else 'right', finger=digit, **turns)
        if leveled:
            # That command cannot roll a finger, so its base joint is set by itself once it is back at rest.
            editor.measure(3)
            rx, ry, rz = euler(hand.level(digit)@turn(np.array([0, 0, 1.]), base))
            editor.op('pose.set_bone', history=True, entity='Actor0', bone=hand.chain[digit][0], rx=rx, ry=ry, rz=rz)
