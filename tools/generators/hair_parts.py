"""Hair for the generated heads: a cap that lies on the skull, and locks that hang from it.

Everything is measured from the surface of the head. So the same code gives the hair for each length and each shape of the face.
"""
import numpy as np

from tools.generators.face_parts import Part, grid

# How far each style grows with the `hair_length` morph, in metres.
GROWTH = dict(straight=.27, semibald=.09, ponytail=.26, twintails=.26, afro=.045, curly=.18)


class Skull:
    """The whole surface of a head, by the angle around it (0 is the face, positive towards the actor's left) and the way down from the crown."""

    def __init__(self, rings, joint):
        self.theta = np.linspace(-np.pi, np.pi, 181)
        rows = []
        for ring in reversed(rings):
            side, front = np.sin(self.theta)*ring[2], np.cos(self.theta)*ring[1]
            if len(ring) > 5 and ring[5] is not None:
                side, front = ring[5](self.theta, side, front)
            rows.append(np.stack([side, np.full_like(side, ring[0][1]-joint[1]), front+ring[0][2]-joint[2]], -1))
        crown = np.broadcast_to(rows[0].mean(axis=0)+[0, .0015, 0], rows[0].shape)
        self.points = np.array([crown, *rows])
        around = np.roll(self.points, -1, 1)-np.roll(self.points, 1, 1)
        around[:, [0, -1]] = self.points[:, [1]]-self.points[:, [-2]]
        out = np.cross(np.gradient(self.points, axis=0), around)
        out[0] = [0, 1, 0]
        self.out = out/np.maximum(np.linalg.norm(out, axis=-1, keepdims=True), 1e-12)
        self.heights = self.points[:, 0, 1]

    def row(self, y):
        """The way down to a height."""
        return np.interp(-np.asarray(y, float), -self.heights, np.arange(len(self.heights)))

    def at(self, theta, row, away=0.):
        theta = (np.asarray(theta, float)+np.pi) % (2*np.pi)
        theta, row = np.broadcast_arrays(theta/(2*np.pi)*(len(self.theta)-1), np.asarray(row, float))
        i, j = np.clip(row.astype(int), 0, len(self.points)-2), np.clip(theta.astype(int), 0, len(self.theta)-2)
        a, b = (row-i)[..., None], (theta-j)[..., None]
        mix = lambda g: (1-a)*((1-b)*g[i, j]+b*g[i, j+1])+a*((1-b)*g[i+1, j]+b*g[i+1, j+1])
        out = mix(self.out)
        out = out/np.linalg.norm(out, axis=-1, keepdims=True)
        return mix(self.points)+out*np.asarray(away)[..., None], out

    def hang(self, theta, start, y, away):
        """Points of a lock that follows the head from `start` and falls straight from where the head gets narrower."""
        y = np.asarray(y, float)
        points = np.empty((len(y), 3))
        reach = 0.
        for k, height in enumerate(y):
            # Below the jaw the sides fall behind the shoulders.
            back = np.clip((-.015-height)/.13, 0, 1)
            angle = theta+np.sign(theta)*(np.pi-abs(theta))*.80*back*back*(3-2*back)
            p, _ = self.at(angle, self.row(max(height, .012)))
            centre = [0., 0., .004]
            radius = np.hypot(p[0]-centre[0], p[2]-centre[2])
            # Hair gives in a little below the widest place, and does not stick to the neck.
            reach = max(radius, reach-.010*(1 if k else 0))
            points[k] = [centre[0]+p[0]/radius*(reach+away[k]), height, centre[2]+(p[2]-centre[2])/radius*(reach+away[k])]
            # Long hair lies on the back, not in it.
            points[k, 2] -= .026*smooth(-height, .06, .17)
        return points


def smooth(x, a, b):
    t = np.clip((x-a)/(b-a), 0, 1)
    return t*t*(3-2*t)


def hairline(theta, nape=.012, forehead=.170, sides=.118, ear=.139, behind=.085):
    """The height at which the hair starts, around the head, without corners."""
    at = [0, .55, .95, 1.12, 1.28, 1.50, 1.75, 1.95, 2.25, np.pi]
    heights = [forehead, forehead-.003, forehead-.022, sides+.010, sides, ear, ear, behind, nape+.012, nape]
    around = np.linspace(0, np.pi, 257)
    line = np.interp(around, at, heights)
    near = np.arange(-24, 25)
    weights = np.exp(-(near/11)**2)
    line = np.convolve(np.pad(line, 24, 'reflect'), weights/weights.sum(), 'valid')
    return np.interp(np.abs(theta), around, line)


def cap(part, states, columns, rows):
    """`states` gives for each state a function of angle and way down (0 to 1) that returns points and outward directions."""
    theta = np.linspace(-np.pi, np.pi, columns)[None]
    # Closer rows at the edge, where the hair gets thinner.
    t = np.linspace(0, 1, rows)[:, None]**.85
    shape = {k: f(theta, t).reshape(-1, 3) for k, f in states.items()}
    part.add(shape, grid(rows, columns))


def tube(part, states, sides):
    """A lock. Each state is a path with its width, its thickness and the direction away from the head."""
    shape = {}
    angle = np.linspace(0, 2*np.pi, sides+1)
    for state, (path, width, thick, out) in states.items():
        along = np.gradient(path, axis=0)
        along /= np.maximum(np.linalg.norm(along, axis=1, keepdims=True), 1e-9)
        across = np.cross(along, out)
        across /= np.maximum(np.linalg.norm(across, axis=1, keepdims=True), 1e-9)
        up = np.cross(across, along)
        ring = path[:, None]+across[:, None]*(np.cos(angle)[None, :, None]*width[:, None, None])+up[:, None]*(np.sin(angle)[None, :, None]*thick[:, None, None])
        shape[state] = ring.reshape(-1, 3)
    part.add(shape, grid(len(path), sides+1))


def strands(theta, t, seed, depth):
    """Grooves that run from the crown to the edge."""
    wave = np.sin(theta*23+seed+1.3*np.sin(t*4+seed))+.6*np.sin(theta*41+2.1*seed+2*t)+.35*np.sin(theta*67+seed*3.7)
    return depth*wave*smooth(t, .05, .35)


def bumps(points, count, seed, size, depth):
    """Small round tufts, spread evenly over a round shape."""
    n = np.arange(count)+.5
    random = np.random.default_rng(int(seed*10)+count)
    tilt, turn = np.arccos(1-2*n/count)+random.normal(0, .7/count**.5, count), np.pi*(1+5**.5)*n+seed+random.normal(0, .9/count**.5, count)
    spots = np.stack([np.cos(turn)*np.sin(tilt), np.cos(tilt), np.sin(turn)*np.sin(tilt)], -1)
    direction = points-np.array([0, .09, 0])
    direction = direction/np.linalg.norm(direction, axis=-1, keepdims=True)
    near = (direction[..., None, :]*spots).sum(-1)
    return depth*(np.exp((near.max(-1)-1)/size)-.55)


def build(skulls, style, color, lod):
    """`skulls` has the head for each state. `hair_length` uses the plain head with the full growth."""
    fine = lod == 0
    part = Part('hair', color)
    states = {k: (s, 0.) for k, s in skulls.items()} | {'hair_length': (skulls['rest'], 1.)}
    states = {k: states[k] for k in ['rest', 'hair_length', *[k for k in skulls if k != 'rest']]}
    grow = GROWTH[style]
    random = np.random.default_rng(sum(map(ord, style)))

    def shell(line, thick, edge=.0010, groove=.0011, tufts=None, seed=0., rim=.16):
        def make(skull, length):
            def f(theta, t):
                row = skull.row(line(theta))*t
                rise = thick(theta, t, length)*np.sqrt(np.clip((1-t)/rim, 0, 1))
                away = rise-edge*smooth(t, .9, 1)
                if groove:
                    away = away+strands(theta, t, seed, groove)*np.clip((1-t)/.12, 0, 1)
                points, out = skull.at(theta, row, away)
                if tufts:
                    points = points+out*(bumps(points, *tufts)*np.clip((1-t)/.14, 0, 1)*(1+.5*length))[..., None]
                points[..., -1, :] = points[..., 0, :]
                return points
            return f
        cap(part, {k: make(*v) for k, v in states.items()}, *((121, 38) if fine and tufts else (81, 18) if fine else (49, 17) if tufts else (37, 10)))

    def lock(path, width, thick, steps=None, sides=None, taper=.62, root=.25):
        """`path` is a function of the skull, the growth and the steps from 0 to 1. It returns points and outward directions."""
        steps, sides = steps or (13 if fine else 7), sides or (7 if fine else 4)
        k = np.linspace(0, 1, steps)
        body = np.sqrt(np.clip(k/.10*(1-root)+root, 0, 1) if root > .1 else np.clip(k/.30+root, 0, 1))*(1-smooth(k, taper, 1.02))**.75+.035
        tube(part, {name: (lambda p, o: (p, width*body, thick*body, o))(*path(skull, length, k)) for name, (skull, length) in states.items()}, sides)

    def falling(theta, top, bottom, away, wave=0., phase=0., early=0.):
        def path(skull, length, k):
            end = bottom-grow*length
            # The first part keeps its steps at every length, because there the lock comes out from under the cap.
            y = top-early*np.minimum(k/.35, 1)+(end-top+early)*np.where(k > .35, (k-.35)/.65, 0) if early else top+(end-top)*k
            points = skull.hang(theta, top, y, .0015+(away*(1-.25*k)-.0015)*smooth(top-y, 0, .034))
            out = points-np.array([0, 0, .004])
            out[:, 1] = 0
            out /= np.linalg.norm(out, axis=1, keepdims=True)
            side = np.cross(out, [0, 1, 0])
            return points+side*(wave*np.sin(k*(5+4*length)+phase)*k)[:, None], out
        return path

    def curtain(first, count, top, bottom, width, thick, away, wave=.0025):
        """Two layers of locks around the sides and the back."""
        for layer in range(2):
            n = count-layer
            for i in range(n):
                theta = first+(2*np.pi-2*first)*(i+.5*layer)/(count-1)
                theta = theta if theta <= np.pi else theta-2*np.pi
                a = abs(theta)
                start, end = top(a), bottom(a)
                lock(falling(theta, start+.004*layer, end-random.uniform(0, .014), away+.0032*layer, wave, random.uniform(0, 6), .042 if start > .16 else 0.), width*random.uniform(.88, 1.12), thick)

    def swept(points, width, thick, away, root=.25):
        """A lock across the head, through places given as angle and height."""
        points = np.array(points, float)

        def path(skull, length, k):
            at = np.linspace(0, 1, len(points))
            theta, y = np.interp(k, at, points[:, 0]), np.interp(k, at, points[:, 1])
            # Round the corners between the places.
            for _ in range(3):
                theta[1:-1], y[1:-1] = (theta[:-2]+2*theta[1:-1]+theta[2:])/4, (y[:-2]+2*y[1:-1]+y[2:])/4
            return skull.at(theta, skull.row(y), away*(1-.45*k))
        return lock(path, width, thick, root=root)

    def tail(theta, y, spread, count, width, reach, drop):
        """A bundle that comes out of a tie, bends over and hangs."""
        for i in range(count):
            turn = 2*np.pi*i/max(count-1, 1)
            offset = np.zeros(2) if i == count-1 else np.array([np.cos(turn), np.sin(turn)])*spread
            size, phase = random.uniform(.9, 1.1), random.uniform(0, 6)

            def path(skull, length, k):
                root, out = skull.at(theta, skull.row(y), .008)
                flat = np.array([out[0], 0, out[2]])
                flat /= np.linalg.norm(flat)
                side = np.cross([0, 1, 0], flat)
                fall = (drop*size+grow*length)*np.clip(k-.12, 0, 1)**1.15/.88**1.15
                # Out of the tie, over the top, and down.
                bend = reach*(1-np.exp(-k*(5+4*length)))
                fan = smooth(k, 0, .35)*(1-.35*k)
                points = root+flat*(bend+offset[0]*fan*.8)[:, None]+side*(offset[1]*fan+.004*np.sin(k*5+phase)*k)[:, None]
                points[:, 1] += .016*np.sin(np.clip(k/.30, 0, 1)*np.pi)-fall
                return points, np.broadcast_to(flat+np.array([0, .35, 0]), points.shape).copy()
            lock(path, width, width*.72, steps=15 if fine else 8, taper=.55)
        # The tie.
        def band(skull, length, k):
            root, out = skull.at(theta, skull.row(y), .012)
            side = np.cross([0, 1, 0], out)
            side /= np.linalg.norm(side)
            up = np.cross(out, side)
            a = k*2*np.pi
            around = np.cos(a)[:, None]*side+np.sin(a)[:, None]*up
            return root+around*(width*1.25), np.broadcast_to(out, around.shape).copy()
        k = np.linspace(0, 1, 13 if fine else 8)
        tube(part, {n: (lambda p, o: (p, np.full(len(k), .0055), np.full(len(k), .0055), o))(*band(s, length, k)) for n, (s, length) in states.items()}, 6 if fine else 4)

    many = lambda a, b: a if fine else b
    if style == 'straight':
        shell(hairline, lambda a, t, l: .0095+.0025*smooth(np.abs(a), 1.2, 2.6))
        curtain(1.22, many(19, 10), lambda a: .186, lambda a: .030-.020*smooth(a, 1.4, 2.4), many(.0150, .0260), .0052, .0085)
        for side in (1, -1):
            # Parted on the left, so one side has more hair to sweep.
            for i in range(many(5, 3)):
                f = i/many(4, 2)
                start = .16+.05*f*side
                swept([(start+side*.05*i, .196-.004*i), (start+side*(.30+.10*f), .184-.006*f), (side*(.78+.12*f), .158-.004*f), (side*(1.10+.10*f), .118-.022*f)], many(.0105, .0170), .0040, .0085+.0012*i)
    elif style == 'semibald':
        # The crown is bare. A wreath of short hair goes from temple to temple.
        curtain(1.24, many(23, 12), lambda a: .128+.010*smooth(a, 1.6, 2.6), lambda a: .092-.062*smooth(a, 1.35, 2.2), many(.0125, .0215), .0042, .0030, .0010)
    elif style == 'ponytail':
        shell(lambda a: hairline(a, nape=.016), lambda a, t, l: .0070+.0030*smooth(np.abs(a), 1.6, 3.), groove=.0009, seed=1.7)
        for side in (1, -1):
            # Too thin for the lower detail level.
            for i in range(many(6, 0)):
                f = i/5
                # From the hairline back to the tie.
                start = .16+1.02*f
                height = float(hairline(start, nape=.016))+.005
                along = [(start+(2.9-start)*g, height+(.134-height)*g+.020*(1-f)*np.sin(np.pi*g)) for g in (0, .33, .67, 1)]
                swept([(side*a, y) for a, y in along], .0092, .0022, .0058, root=.02)
        tail(np.pi, .132, .013, many(8, 5), many(.0145, .0190), .040, .150)
    elif style == 'twintails':
        shell(lambda a: hairline(a, nape=.020), lambda a, t, l: .0075+.0020*smooth(np.abs(a), 1.6, 3.), groove=.0009, seed=4.1)
        for i in range(many(9, 5)):
            f = i/many(8, 4)*2-1
            swept([(f*.25, .194), (f*.50, .182), (f*.74, .164), (f*.88, .146+.003*(i % 2))], many(.0100, .0170), .0040, .0085+.0010*(i % 2))
        for side in (1, -1):
            swept([(side*.75, .176), (side*1.02, .150), (side*1.12, .115), (side*1.10, .066)], many(.0090, .0120), .0040, .0065)
            tail(side*1.98, .142, .012, many(6, 4), many(.0135, .0175), .036, .185)
    elif style == 'afro':
        shell(lambda a: hairline(a, nape=.022, forehead=.176, sides=.128, ear=.137, behind=.100), lambda a, t, l: (.040+.014*smooth(np.abs(a), .6, 2.))*(1+l*grow/.05),
              groove=0, tufts=(many(190, 80), 0., many(.0040, .0085), many(.0090, .0100)), rim=.62)
    elif style == 'curly':
        shell(lambda a: hairline(a, nape=.020), lambda a, t, l: .0150+.0040*smooth(np.abs(a), .9, 2.4), groove=0, tufts=(many(200, 90), 1., many(.0036, .0070), many(.0070, .0080)))
        count = many(19, 11)
        for layer in range(2):
            for i in range(count-layer):
                theta = 1.08+(2*np.pi-2.16)*(i+.5*layer)/(count-1)
                theta = theta if theta <= np.pi else theta-2*np.pi
                a, phase, turns = abs(theta), random.uniform(0, 6), random.uniform(2.6, 3.4)
                bottom, start = .035-.030*smooth(a, 1.4, 2.4)-random.uniform(0, .016), .172+.010*layer

                def coil(skull, length, k):
                    points, out = falling(theta, start, bottom, .0125+.0050*layer)(skull, length, k)
                    side = np.cross(out, [0, 1, 0])
                    round_ = (turns+3.2*length)*2*np.pi*k+phase
                    wide = .0068*smooth(k, 0, .15)
                    return points+(out*np.cos(round_)[:, None]+side*np.sin(round_)[:, None])*wide[:, None], out
                lock(coil, many(.0068, .0095), many(.0060, .0085), steps=many(40, 17), sides=many(5, 4), taper=.86)
        for i in range(many(7, 4)):
            f = i/many(6, 3)*2-1
            phase = random.uniform(0, 6)

            def curl(skull, length, k):
                points, out = skull.at(f*(.45+.42*k), skull.row(.186-.036*k-.006*abs(f)*k), .0150*(1-.2*k))
                side = np.cross(out, [0, 1, 0])
                a = 2*np.pi*2.1*k+phase
                return points+(out*np.cos(a)[:, None]+side*np.sin(a)[:, None])*.0048, out
            lock(curl, many(.0066, .0100), many(.0058, .0085), steps=many(24, 11), sides=many(5, 4), taper=.85)
    return [part.finish('rest')]
