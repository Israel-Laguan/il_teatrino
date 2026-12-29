"""Join the limbs of a generated body: smooth fillets where they meet the torso, and one field of weights for every mesh.

A body is made of lofts, and each region of the asset contract stays a mesh of its own. An arm and a leg are one tube each that is cut at
the joints, so both sides of a cut have the same ring. Where a limb grows out of the torso or the foot, the vertices of both lofts move
onto the same rounded surface. Weights depend only on the place, so regions and clothes that touch each other bend together.
"""
import math

import numpy as np


def ease(x, a, b):
    """0 at `a`, 1 at `b`, with no corner. `b` can be below `a`."""
    t = np.clip((np.asarray(x, float)-a)/(b-a), 0., 1.)
    return t*t*(3-2*t)


def curve(at, points):
    """A smooth curve through `points`, rows of a place and values, that does not overshoot."""
    points = np.array(sorted(points), float)
    x, y, at = points[:, 0], points[:, 1:], np.clip(np.asarray(at, float), points[0, 0], points[-1, 0])
    h = np.diff(x)[:, None]
    slope = np.diff(y, axis=0)/h
    tangent = np.zeros_like(y)
    tangent[0], tangent[-1] = slope[0], slope[-1]
    same = slope[:-1]*slope[1:] > 0
    w1, w2 = 2*h[1:]+h[:-1], h[1:]+2*h[:-1]
    with np.errstate(divide='ignore', invalid='ignore'):
        tangent[1:-1] = np.where(same, (w1+w2)/(w1/slope[:-1]+w2/slope[1:]), 0.)
    i = np.clip(np.searchsorted(x, at, side='right')-1, 0, len(x)-2)
    w = h[i]
    t = ((at-x[i])[:, None])/w
    return (2*t**3-3*t**2+1)*y[i]+(t**3-2*t**2+t)*w*tangent[i]+(3*t**2-2*t**3)*y[i+1]+(t**3-t**2)*w*tangent[i+1]


def places(start, stop, joints, count):
    """`count` places along a limb, close together around its joints. `joints` are places and radii."""
    near = {start, stop}
    for at, radius in joints:
        near |= {at+radius*k for k in ((-1.1, -.75, -.45, -.2, 0., .2, .45, .75, 1.1) if count > 14 else (-.9, -.45, 0., .45, .9))}
    near = sorted(a for a in near if min(start, stop)-1e-9 <= a <= max(start, stop)+1e-9)
    while len(near) < count:
        i = int(np.argmax(np.diff(near)))
        near.insert(i+1, (near[i]+near[i+1])/2)
    assert len(near) == count, (len(near), count)
    return near if start < stop else near[::-1]


class Solid:
    """The inside of a loft as a signed distance. Rings are (centre, r along U, r along V, ..., shape) as in the generators."""

    def __init__(self, rings, axes, near, mirror=1., dome=0.):
        # `dome` is the height of a round end below the first ring.
        self.axes, self.near, self.mirror, self.dome = axes, near, mirror, dome
        centre = np.array([r[0] for r in rings], float)*[mirror if a == 0 else 1. for a in range(3)]
        order = np.argsort(centre[:, axes[0]], kind='stable')
        order = order[np.concatenate([[True], np.diff(centre[order, axes[0]]) > 1e-6])]
        self.at, self.centre = centre[order, axes[0]], centre[order][:, axes[1:]]
        theta, self.turn = np.linspace(-math.pi, math.pi, 181), np.linspace(-math.pi, math.pi, 121)
        reach = []
        for i in order:
            ring = rings[i]
            du, dv = np.sin(theta)*ring[2], np.cos(theta)*ring[1]
            if len(ring) > 5 and ring[5] is not None:
                du, dv = ring[5](theta, du, dv)
            reach.append(np.interp(self.turn, np.unwrap(np.arctan2(du, dv)), np.hypot(du, dv)))
        self.reach = np.array(reach)

    def find(self, p):
        """Which rings are around each place, and the way to it from the middle of the loft."""
        a = p[:, self.axes[0]]*(self.mirror if self.axes[0] == 0 else 1.)
        at = np.clip(a, self.at[0], self.at[-1])
        i = np.clip(np.searchsorted(self.at, at, side='right')-1, 0, len(self.at)-2)
        t = ((at-self.at[i])/(self.at[i+1]-self.at[i]))[:, None]
        q = np.stack([p[:, k]*(self.mirror if k == 0 else 1.) for k in self.axes[1:]], 1)-(self.centre[i]*(1-t)+self.centre[i+1]*t)
        turn = np.arctan2(q[:, 1], q[:, 0])
        j = (turn+math.pi)/(2*math.pi)*(len(self.turn)-1)
        k = np.clip(j.astype(int), 0, len(self.turn)-2)
        return a, at, i, t, q, k, j-k

    def side(self, i, k, f):
        return self.reach[i, k]*(1-f)+self.reach[i, k+1]*f

    def __call__(self, p):
        a, at, i, t, q, k, f = self.find(p)
        step = self.at[i+1]-self.at[i]
        low, high = self.side(i, k, f), self.side(i+1, k, f)
        reach = low*(1-t[:, 0])+high*t[:, 0]
        # On a slope, the way to the side is longer than the way to the surface.
        lean = np.hypot((high-low)/step, np.einsum('nk,nk->n', (self.centre[i+1]-self.centre[i])/step[:, None], q)/np.maximum(np.hypot(*q.T), 1e-6))
        out = np.hypot(*q.T)-reach
        # That holds close to the surface only.
        out /= np.sqrt(1+(lean*np.exp(-(out/self.near)**2))**2)
        beyond = np.abs(a-at)
        end = np.where(beyond > 0, np.hypot(np.maximum(out, 0), beyond), out)
        if self.dome:
            below = a < self.at[0]
            flat, deep = np.hypot(*q[below].T)/reach[below], beyond[below]/self.dome
            size = np.maximum(np.hypot(flat, deep), 1e-6)
            end[below] = size*(size-1)/np.maximum(np.hypot(flat/reach[below], deep/self.dome), 1e-6)
        return end

    def move(self, p, other):
        """How far each place goes when this loft becomes `other`: with its middle, and away from it as the loft grows."""
        _, _, i, t, q, k, f = self.find(p)
        size = [loft.side(i, k, f)*(1-t[:, 0])+loft.side(i+1, k, f)*t[:, 0] for loft in (self, other)]
        way = (other.centre-self.centre)[i]*(1-t)+(other.centre-self.centre)[i+1]*t+q*(size[1]/size[0]-1)[:, None]
        out = np.zeros_like(p)
        for n, axis in enumerate(self.axes[1:]):
            out[:, axis] = way[:, n]*(self.mirror if axis == 0 else 1.)
        return out


def union(solids, p):
    """The distance to a solid and its neighbours, with a rounded crease as wide as each neighbour says."""
    own = solids[0][0](p)
    for solid, k in solids[1:]:
        other = solid(p)
        h = np.maximum(k-np.abs(own-other), 0)/k
        own = np.minimum(own, other)-h*h*k/4
    return own


def carry(solids, others, p, own=None):
    """How far places go when all solids change at once. Two surfaces at the same place go the same way, also in a mix of morphs."""
    far = np.stack([solid(p) for solid, _ in solids], 1)
    share = np.exp(-(far-far.min(1, keepdims=True))/(solids[0][0].near*.5))
    share /= share.sum(1, keepdims=True)
    ways = [solid.move(p, other) for (solid, _), (other, _) in zip(solids, others, strict=True)]
    if own is not None:
        ways[0] = own
    return sum(w*share[:, n:n+1] for n, w in enumerate(ways))


def slope(solids, p, step=4e-4):
    g = np.stack([(union(solids, p+d)-union(solids, p-d))/(2*step) for d in np.eye(3)*step], 1)
    return g, np.maximum((g**2).sum(1), 1e-3)


def blend(solids, points):
    """Move the vertices of the first solid onto the rounded surface. Those deep inside a neighbour stay where they are."""
    every = np.asarray(points, float).copy()
    free, close = np.ones(len(every)), np.zeros(len(every), bool)
    for solid, k in solids[1:]:
        far = solid(every)
        free *= ease(far, -.45*k, -.02*k)
        close |= far < 1.5*k
    close &= free > 0
    p, free = every[close], free[close]
    if not len(p):
        return every
    start = solids[0][0](p)
    for _ in range(4):
        g, size = slope(solids, p)
        # What is left between the loft and its own distance is not a fillet.
        p -= (np.clip(union(solids, p)-start, -.02, .02)*free/size)[:, None]*g
    # In a narrow gap between two neighbours, the rounded surface can be far away.
    way = p-every[close]
    most, far = .4*max(k for _, k in solids[1:]), np.linalg.norm(way, axis=1)
    every[close] += way*(np.minimum(far, most)/np.maximum(far, 1e-9))[:, None]
    return every


class Body:
    """Where the joints of one body are, and how much each bone moves a place."""

    def __init__(self, spec, rig, torso_weights, pad_limb):
        self.at = {name: np.asarray(p, float) for name, p in rig['world_pos'].items()}
        self.arm, self.fore, self.leg, self.shin = (getattr(spec, f'{n}_t')*.5 for n in ('upper_arm', 'forearm', 'thigh', 'shin'))
        self.pad, self.torso = pad_limb, torso_weights

    def weights(self, p, side=0):
        """Bone names and their weights. `side` is 1 or -1 for a vertex of a limb, and 0 where the place decides."""
        at, x, y, z = self.at, p[:, 0], p[:, 1], p[:, 2]
        out = self.torso(y)
        rest = np.ones(len(p))
        for sign, name in ((1., 'L'), (-1., 'R')):
            out_x = x*sign
            shoulder, elbow, wrist = (at[f'{n}.{name}'] for n in ('upper_arm', 'forearm', 'hand'))
            sx, ex, wx = shoulder[0]*sign, elbow[0]*sign, wrist[0]*sign
            far = np.hypot(y-shoulder[1], z-shoulder[2])/(self.arm+self.pad)
            arm = ease(out_x, sx-1.25*self.arm, sx+.65*self.arm)
            arm *= 1-ease(far, 1.2, 2.3)*(1-ease(out_x, sx+self.pad+.3*self.arm, sx+self.pad+1.6*self.arm))
            arm = arm*(side != -sign)
            fore, hand = ease(out_x, ex-.85*self.arm, ex+.85*self.arm), ease(out_x, wx-.8*self.fore, wx+.45*self.fore)
            hip, knee, ankle = (at[f'{n}.{name}'] for n in ('thigh', 'shin', 'foot'))
            leg = ease(y, hip[1]+.75*self.leg, hip[1]-.75*self.leg)
            # Between the legs, the pelvis follows both, so that it folds away when the body sits.
            half = ease(out_x, -.6*hip[0]*sign, .6*hip[0]*sign)
            if side:
                alone = ease(y, hip[1]-.5*self.leg, hip[1]-1.4*self.leg)
                half = half*(1-alone)+alone*(side == sign)
            leg = leg*half
            shin, foot = ease(y, knee[1]+.8*self.shin, knee[1]-.8*self.shin), ease(y, ankle[1]+.8*self.shin, ankle[1]-.25*self.shin)
            for bone, w in (('upper_arm', arm*(1-fore)), ('forearm', arm*fore*(1-hand)), ('hand', arm*fore*hand),
                            ('thigh', leg*(1-shin)), ('shin', leg*shin*(1-foot)), ('foot', leg*shin*foot)):
                out[f'{bone}.{name}'] = w
            rest = rest-arm-leg
        for bone in ('pelvis', 'spine', 'chest', 'neck'):
            out[bone] = out[bone]*np.clip(rest, 0, 1)
        return out

    def finish(self, side=0, solids=None, shade=None):
        return Finish(self, side, solids or [], shade)

    def neck(self, solids, shade, top):
        return Neck(self, 0, solids, shade, top)


class Finish:
    """What a loft still needs once its vertices exist. `shade` says how much the normals follow the rounded surface."""

    def __init__(self, body, side, solids, shade, top=None):
        self.body, self.side, self.solids, self.shade, self.top = body, side, solids, shade, top

    def __call__(self, points, normals, joints, weights, joint_index):
        p = blend(self.solids, points) if len(self.solids) > 1 else np.array(points, float)
        # A sole stays flat on the floor.
        p[:, 1] = np.maximum(p[:, 1], 0.)
        if self.solids:
            normals = self.light(p, normals)
        every = self.body.weights(p, self.side)
        names = list(every)
        table = np.stack([every[n] for n in names], 1)
        best = np.argsort(-table, axis=1, kind='stable')[:, :4]
        weights = np.take_along_axis(table, best, 1)
        weights = np.where(weights < 1e-3, 0., weights)
        weights /= weights.sum(1, keepdims=True)
        joints = np.where(weights > 0, np.array([joint_index[n] for n in names])[best], 0)
        return p.astype(np.float32), normals.astype(np.float32), joints.astype(np.uint16), weights.astype(np.float32)

    def light(self, p, normals):
        g, _ = slope(self.solids, p)
        g /= np.maximum(np.linalg.norm(g, axis=1, keepdims=True), 1e-9)
        # What is hidden inside, such as the middle of a cap, keeps its own.
        how = (np.ones(len(p)) if self.shade is None else self.shade(p))*(np.abs(union(self.solids, p)) < .006)
        normals = normals*(1-how[:, None])+g*how[:, None]
        return normals/np.maximum(np.linalg.norm(normals, axis=1, keepdims=True), 1e-9)

    def morph(self, points, own, other):
        """The movement of the finished vertices when the body becomes that of `other`. `own` is how the plain loft moves."""
        return carry(self.solids, other.solids, points) if self.solids else own


class Hand(Finish):
    """A hand keeps its size, and its wrist follows the arm."""

    def morph(self, points, own, other):
        return super().morph(points, own, other)*self.shade(points)[:, None]


class Neck(Finish):
    """The base of the neck belongs to the head, and flows into the shoulders. The face above `top` stays exactly as it is."""

    def __call__(self, points, normals, joints, weights, joint_index):
        low = points[:, 1] < self.top
        points, normals, joints, weights = points.astype(float), normals.astype(float), joints.copy(), weights.astype(float)
        points[low] = blend(self.solids, points[low])
        normals[low] = self.light(points[low], normals[low])
        # As far up as the torso reaches, the neck moves with it.
        y, bones = points[:, 1], ['neck', 'head', 'chest']
        of_torso = self.body.torso(y)['neck']
        neck, head = self.body.at['neck'][1], self.body.at['head'][1]
        share = 1-ease(y, min(neck+.58*(head-neck), self.top-.002), self.top)
        table = np.stack([np.where(joints == joint_index[bone], weights, 0).sum(1)*(1-share) for bone in bones], 1)
        table[:, 0] += share*of_torso
        table[:, 2] += share*(1-of_torso)
        table /= table.sum(1, keepdims=True)
        joints[low], weights[low] = 0, 0
        for k, bone in enumerate(bones):
            joints[low, k], weights[low, k] = np.where(table[low, k] > 0, joint_index[bone], 0), table[low, k]
        return points.astype(np.float32), normals.astype(np.float32), joints, weights.astype(np.float32)

    def morph(self, points, own, other):
        low = points[:, 1] < self.top
        out = np.array(own, float)
        out[low] = carry(self.solids, other.solids, points[low], out[low])
        return out
