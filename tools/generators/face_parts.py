"""Face parts that lie on the generated head: eyes with lids that close over one eyeball surface, and mouths with one opening.

Positions are metres in the space of the `head` joint of the adult. The extension scales the parts with `head_scale`, and the heads of
the other bodies are the same shape at that scale.
"""
import io

import numpy as np
from PIL import Image

# How far the opening edge of the lids stands off the eyeball, and how far their outer edge sinks into the skin.
LID, SUNK = 0.0011, 0.0007


class Face:
    """The front of a head, from the rings of its loft."""

    def __init__(self, rings, joint):
        theta = np.linspace(-np.pi/2, np.pi/2, 181)
        self.y = np.array([r[0][1]-joint[1] for r in rings])
        xs, zs = [], []
        for ring in rings:
            side, front = np.sin(theta)*ring[2], np.cos(theta)*ring[1]
            if len(ring) > 5 and ring[5] is not None:
                side, front = ring[5](theta, side, front)
            xs.append(side)
            zs.append(front+ring[0][2]-joint[2])
        self.xs, self.zs = np.array(xs), np.array(zs)

    def z(self, x, y):
        x, y = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float))
        flat = np.clip(x.ravel(), self.xs.min(), self.xs.max())
        depth = np.array([np.interp(flat, a, b) for a, b in zip(self.xs, self.zs)])
        row = np.clip(np.searchsorted(self.y, y.ravel())-1, 0, len(self.y)-2)
        t = np.clip((y.ravel()-self.y[row])/(self.y[row+1]-self.y[row]), 0, 1)
        i = np.arange(len(flat))
        return ((1-t)*depth[row, i]+t*depth[row+1, i]).reshape(x.shape)

    def normal(self, x, y, step=1e-3):
        n = np.stack([(self.z(x-step, y)-self.z(x+step, y))/(2*step), (self.z(x, y-step)-self.z(x, y+step))/(2*step), np.ones(np.shape(x))], -1)
        return n/np.linalg.norm(n, axis=-1, keepdims=True)


def grid(rows, columns):
    """Two triangles for each cell of a grid of vertices. Rows go outwards and columns counter-clockwise, seen from the front."""
    a = (np.arange(rows-1)[:, None]*columns+np.arange(columns-1)[None]).ravel()
    return np.stack([a, a+columns, a+columns+1, a, a+columns+1, a+1], -1).reshape(-1, 3)


def normals(points, triangles):
    out = np.zeros_like(points)
    corners = points[triangles]
    face = np.cross(corners[:, 1]-corners[:, 0], corners[:, 2]-corners[:, 0])
    # Vertices that share a place share a normal, so seams between grids do not show.
    _, same = np.unique(np.round(points, 6), axis=0, return_inverse=True)
    same = same.ravel()
    for c in range(3):
        np.add.at(out, same[triangles[:, c]], face)
    out = out[same]
    size = np.linalg.norm(out, axis=1, keepdims=True)
    return np.where(size > 1e-12, out/np.maximum(size, 1e-12), [0., 0., 1.])


class Part:
    """One material: grids with the same vertices in every state."""

    def __init__(self, name, color):
        self.name, self.color, self.points, self.triangles, self.fixed, self.count = name, color, {}, [], [], 0

    def add(self, states, triangles, fixed=None):
        """`fixed` gives normals by vertex, and NaN where the mesh decides."""
        n = len(next(iter(states.values())))
        for state, points in states.items():
            self.points.setdefault(state, []).append(points)
        self.triangles.append(triangles+self.count)
        self.fixed.append(np.full((n, 3), np.nan) if fixed is None else fixed)
        self.count += n

    def finish(self, rest):
        points = {k: np.concatenate(v).astype(np.float32) for k, v in self.points.items()}
        base = points.pop(rest)
        triangles, fixed = np.concatenate(self.triangles), np.concatenate(self.fixed)
        shade = normals(base.astype(float), triangles)
        shade = np.where(np.isnan(fixed), shade, fixed)
        uv = np.stack([np.interp(base[:, i], [base[:, i].min(), base[:, i].max()], [0., 1.]) for i in (0, 1)], -1)
        return dict(name=self.name, color=self.color, points=base, normals=shade.astype(np.float32), uv=uv.astype(np.float32),
                    triangles=triangles.astype(np.uint16), targets={k: v-base for k, v in points.items()})


# Centre, opening, iris, lash height, how far the upper lid hangs, and how round the opening is (2 is an ellipse, less is an almond).
EYES = {
    'standard': dict(at=(.034, .118), size=(.032, .0150), iris=(.0138, .0138), lash=.0022, droop=.10, round=1.7),
    'anime_big': dict(at=(.036, .115), size=(.038, .0330), iris=(.0230, .0275), lash=.0045, droop=.04, round=2.2),
    'almond_asian': dict(at=(.034, .118), size=(.034, .0112), iris=(.0128, .0128), lash=.0020, droop=.12, round=1.5, tilt=.0024),
    'comic': dict(at=(.034, .119), size=(.036, .0300), iris=(.0120, .0140), lash=.0030, droop=.0, round=2.3),
    'bored': dict(at=(.034, .117), size=(.034, .0160), iris=(.0142, .0142), lash=.0026, droop=.42, round=1.8),
    'round': dict(at=(.034, .118), size=(.029, .0215), iris=(.0145, .0145), lash=.0024, droop=.03, round=2.2),
}


def eye_states(style, targets):
    """Heights of the upper and the lower lid edge above the corners, for each state, over -1 to 1 from corner to corner."""
    e = EYES[style]
    up, low, power = e['size'][1]*.56, e['size'][1]*.44, e['round']
    arch = lambda s: np.maximum(1-np.abs(s)**power, 0)**(1/power if power > 2 else 1)
    upper = lambda s: up*arch(s)*(1-e['droop'])
    lower = lambda s: -low*arch(s)
    # The lids meet below the middle, on one line.
    meet = lambda s: -low*.62*arch(s)
    # Raised cheeks push the lower lid up into an arch.
    states = {
        'open': (upper, lower),
        'eye_closed': (meet, meet),
        'eye_sleepy': (lambda s: .42*upper(s)+.58*meet(s), lower),
        'eye_wide': (lambda s: up*arch(s)*1.32, lambda s: 1.22*lower(s)),
        'eye_happy': (lambda s: .88*upper(s), lambda s: up*.24*arch(s)),
        'eye_crying': (lambda s: .70*upper(s)+.30*meet(s), lambda s: .45*lower(s)),
    }
    return {k: states[k] for k in ['open', *targets]}


def eyes(face, style, targets, colors, lod):
    """Sclera, iris, lids, lashes, pupil and highlight of both eyes."""
    e = EYES[style]
    (cx, cy), (w, h), tilt = e['at'], e['size'], e.get('tilt', 0.)
    columns, rows = (29, 11) if lod == 0 else (15, 6)
    around, rings = (49, 7) if lod == 0 else (21, 3)
    half = w/2
    # Eyeball: a flat dome on the face. It is above the skin inside the opening and below it further out.
    reach_x, reach_y = half*1.16, max(h*.80, half*.62)
    dome = .0052 if lod == 0 else .0060
    parts = {k: Part(k, colors[k]) for k in ('eye_sclera', 'eye_iris', 'skin', 'eye_lash', 'eye_pupil', 'eye_highlight')}
    for side in (1., -1.):
        def ball(x, y):
            r2 = ((x-side*cx)/reach_x)**2+((y-cy)/reach_y)**2
            return face.z(x, y)+dome*(1-r2)

        def on(x, y, z):
            return np.stack([x, y, z], -1).reshape(-1, 3)

        # The eyeball, from the pupil outwards. Neighbouring rings share their edge, so nothing lies on top of it.
        angle = np.linspace(0, 2*np.pi, around)
        circle = np.stack([np.cos(angle), np.sin(angle)])
        ix, iy = cx-.0008, cy+(e['size'][1]*.03)
        look = np.array([side*ix, iy])[:, None]
        iris = np.array(e['iris'])[:, None]/2
        rim = np.array([side*cx, cy])[:, None]+np.array([half*1.05, h*.72])[:, None]*circle
        sweep = lambda a, b, n: np.linspace(0, 1, n)[:, None, None]*(b-a)[None]+a[None]
        for name, inner, outer, n in [('eye_pupil', look+0*circle, look+iris*.46*circle, 3), ('eye_iris', look+iris*.46*circle, look+iris*circle, 3),
                                      ('eye_sclera', look+iris*circle, rim, rings)]:
            xy = sweep(inner, outer, n)
            x, y = xy[:, 0], xy[:, 1]
            z = ball(x, y)
            # The iris is a shallow bowl in the eyeball.
            if name != 'eye_sclera':
                r = np.hypot((x-look[0])/iris[0], (y-look[1])/iris[1])
                z = z-.0005*(1-r**2)
            points = on(x, y, z)
            parts[name].add({k: points for k in ['open', *targets]}, grid(n, around))
        spot = look+np.array([-.24, .26])[:, None]*iris*2*.62
        xy = sweep(spot+0*circle, spot+.15*iris*2*circle, 2)
        points = on(xy[:, 0], xy[:, 1], ball(xy[:, 0], xy[:, 1])+.00035)
        parts['eye_highlight'].add({k: points for k in ['open', *targets]}, grid(2, around))

        phi = np.linspace(0, np.pi, columns)
        s = np.cos(phi)
        t = np.linspace(0, 1, rows)[:, None]
        for upper in (True, False):
            # The first corner is on the left for the upper lid and on the right for the lower one, so both wind the same way.
            u = s if upper else -s
            sign = 1. if upper else -1.
            wide = eye_states(style, targets)
            most = max(np.max(sign*f[0 if upper else 1](u)) for f in wide.values())
            out_x = side*cx+u*half*1.42
            out_y = cy+sign*np.sin(phi)*(most+.0062)+side*u*tilt
            lids, lash = {}, {}
            for state, edges in wide.items():
                edge = edges[0 if upper else 1](u)
                x0, y0 = side*cx+u*half, cy+edge+side*u*tilt

                def lid(k):
                    x, y = x0+(out_x-x0)*k, y0+(out_y-y0)*k
                    a, b = ball(x, y), face.z(x, y)
                    a, b = a+LID, b+LID*(1-k)-SUNK*k**2
                    z = .5*(a+b+np.sqrt((a-b)**2+.0006**2))-.0003*k**4
                    return x, y, z

                x, y, z = lid(t**1.25)
                # The rim turns back to the eyeball, which gives the lid its thickness.
                edge_x, edge_y = x[:1], y[:1]
                back = ball(edge_x, edge_y)-.0004
                lids[state] = on(np.concatenate([edge_x, x]), np.concatenate([edge_y, y]), np.concatenate([back, z]))
                if upper:
                    taper = np.sqrt(np.maximum(1-u**2, 0))*.75+.25*(1-u**8)
                    tall, deep = e['lash']*taper, .0026*taper
                    lx, ly, lz = lid(np.zeros((1, 1)))
                    bx, by, bz = lid(np.full((1, 1), .30))
                    keep = np.minimum(tall/np.maximum(np.abs(by-ly), 1e-6), 1.)
                    root = lambda a, b: a+(b-a)*keep
                    lash[state] = np.concatenate([on(lx, ly-.0004*taper, lz-.0003), on(lx, ly+tall*.25, lz+deep), on(root(lx, bx), ly+tall, root(lz, bz)+.0002)])
            edge_normals = np.full((columns*(rows+1), 3), np.nan)
            edge_normals[-columns:] = face.normal(out_x, out_y)
            parts['skin'].add(lids, grid(rows+1, columns), edge_normals)
            if upper:
                parts['eye_lash'].add(lash, grid(3, columns))
    return [parts[k].finish('open') for k in ('eye_sclera', 'eye_iris', 'skin', 'eye_lash', 'eye_pupil', 'eye_highlight')]


# Width, heights of the upper and the lower lip, how far they stand out, and how deep the bow in the upper lip is.
MOUTHS = {
    'standard': dict(width=.049, upper=.0062, lower=.0078, out=.0044, bow=.24),
    'full': dict(width=.050, upper=.0092, lower=.0112, out=.0062, bow=.22),
    'thin': dict(width=.050, upper=.0034, lower=.0044, out=.0026, bow=.16),
    'small_anime': dict(width=.026, upper=.0036, lower=.0044, out=.0028, bow=.10),
    'comic': dict(width=.066, upper=.0060, lower=.0082, out=.0046, bow=.12),
}
MOUTH_Y = .036
# Each state moves the corners outwards and up, by side, and the middle of both lips. In metres, on a mouth 5 cm wide.
MOUTH_STATES = {
    'neutral': dict(),
    'mouth_smile': dict(corners=[(.0060, .0068)]*2, middle=(-.0012, -.0014)),
    'mouth_sad': dict(corners=[(-.0010, -.0062)]*2, middle=(.0020, .0016)),
    'mouth_open': dict(corners=[(-.0040, -.0010)]*2, middle=(.0030, -.0135)),
    'mouth_shout': dict(corners=[(-.0005, .0006)]*2, middle=(.0056, -.0210)),
    # One side only, as before: the right one of the actor.
    'mouth_smirk': dict(corners=[(0., -.0004), (.0062, .0082)], middle=(.0002, .0002)),
}


def mouth(face, style, targets, colors, lod):
    """Lips that share their corners, and the inside of the mouth between them. The same few controls move all three."""
    m = MOUTHS[style]
    columns, rows = (41, 9) if lod == 0 else (17, 5)
    phi = np.linspace(0, np.pi, columns)
    half, scale = m['width']/2, m['width']/.05
    lips, inside = Part('lips', colors['lips']), Part('mouth_cavity', colors['mouth_cavity'])

    def place(state, s, upper):
        """The edge of one lip along the opening, and the border of the lip on the skin."""
        move = MOUTH_STATES[state]
        left, right = move.get('corners', [(0., 0.)]*2)
        up, down = move.get('middle', (0., 0.))
        out = np.where(s > 0, left[0], right[0])*np.abs(s)*np.sign(s)*scale
        lift = np.where(s > 0, left[1], right[1])*np.abs(s)**2.2*scale
        # Lips part in an arch that ends in the corners.
        arch = np.sqrt(np.maximum(1-s**2, 0))
        middle = (up if upper else down)*scale
        opened = middle*arch if (up-down)*scale > .006 else middle*(1-s**2)
        x = s*half+out
        inner = MOUTH_Y+lift+opened+.0010*scale*(1-np.abs(s)**1.5)*np.cos(s*np.pi*1.5)*.5
        taper = np.maximum(1-np.abs(s)**2.4, 0)**.75
        if upper:
            tall = m['upper']*taper*(1-m['bow']*np.exp(-(s/.17)**2)+.10*np.exp(-((np.abs(s)-.30)/.16)**2))
        else:
            tall = -m['lower']*taper
        # An open mouth stretches the lips a little.
        return x, inner, inner+tall*(1-.12*min((up-down)/.02, 1.)), taper

    states = ['neutral', *targets]
    for upper in (True, False):
        s = np.cos(phi) if upper else -np.cos(phi)
        shape = {}
        for state in states:
            x, inner, outer, taper = place(state, s, upper)
            border_x = x+np.sign(s)*np.abs(s)**8*.0016*scale
            # From the inside of the lip over its edge to the skin.
            k = np.concatenate([[-.10, 0.], np.linspace(0, 1, rows)[1:]])[:, None]
            f = np.clip(k, 0, 1)
            px, py = x+(border_x-x)*f, inner+(outer-inner)*k
            swell = m['out']*(.18+.82*taper)
            rise = np.where(f < .45, .62+.38*np.sin(np.pi/2*np.minimum(f/.45, 1)), np.cos(np.pi/2*np.clip((f-.45)/.55, 0, 1))**.85)
            z = face.z(px, py)+swell*rise-SUNK*f**3
            z[0] = face.z(px[0], py[0])+(.0012 if lod == 0 else .0017)
            shape[state] = np.stack([px, py, z], -1).reshape(-1, 3)
        lips.add(shape, grid(rows+1, columns))
    s = np.cos(phi)
    dark = {}
    for state in states:
        (x, top, rim, _), (_, bottom, low, _) = place(state, s, True), place(state, s, False)
        k = np.linspace(0, 1, 9 if lod == 0 else 7)[:, None]
        # The edges hide behind the lips.
        a, b = bottom+(low-bottom)*.25, top+(rim-top)*.25
        px, py = np.broadcast_to(x*.985, (len(k), columns)), a+(b-a)*k
        dark[state] = np.stack([px, py, face.z(px, py)+(.0010 if lod == 0 else .0015)], -1).reshape(-1, 3)
    inside.add(dark, grid(len(k), columns))
    return [lips.finish('neutral'), inside.finish('neutral')]


def skin_color(png):
    """The colour around the eyes in a skin atlas, as a material factor. Textures store sRGB, factors are linear."""
    face = np.asarray(Image.open(io.BytesIO(png)).convert('RGB'), float)/255
    rgb = np.median(face[80:96, 104:152].reshape(-1, 3), axis=0)
    return [*np.where(rgb <= .04045, rgb/12.92, ((rgb+.055)/1.055)**2.4).round(4).tolist(), 1.]


def write(path, name, parts, tag, helpers, targets, roughness):
    """A rigid prop with one primitive for each part."""
    chunks, accessors, primitives, materials = [], [], [], []

    def push(array, kind, bounds=False):
        view = dict(bufferView=len(chunks), componentType=5126 if array.dtype == np.float32 else 5123, count=len(array), type=kind)
        if bounds:
            view |= dict(min=array.min(axis=0).tolist(), max=array.max(axis=0).tolist())
        chunks.append(array.tobytes())
        accessors.append(view)
        return len(accessors)-1

    for part in parts:
        attributes = dict(POSITION=push(part['points'], 'VEC3', True), NORMAL=push(part['normals'], 'VEC3'), TEXCOORD_0=push(part['uv'], 'VEC2'))
        indices = push(part['triangles'].reshape(-1), 'SCALAR')
        moves = [dict(POSITION=push(part['targets'][t].astype(np.float32), 'VEC3', True)) for t in targets]
        primitives.append(dict(attributes=attributes, indices=indices, material=len(materials), targets=moves))
        materials.append(dict(name=part['name'], pbrMetallicRoughness=dict(baseColorFactor=part['color'], metallicFactor=.02, roughnessFactor=roughness.get(part['name'], roughness['']))))
    views, offset = [], 0
    for chunk in chunks:
        views.append(dict(buffer=0, byteOffset=offset, byteLength=len(chunk)))
        offset += len(helpers['pad4'](chunk))
    blob = b''.join(map(helpers['pad4'], chunks))
    helpers['write_glb'](path, dict(
        asset=dict(version='2.0', generator='il-teatrino face_parts.py'), scene=0, scenes=[dict(name='Scene', nodes=[0], extras=dict(il_teatrino=tag))],
        nodes=[dict(name=name, mesh=0, extras=dict(il_teatrino=tag))], materials=materials,
        meshes=[dict(name=name, primitives=primitives, weights=[0.]*len(targets), extras=dict(targetNames=list(targets)))],
        buffers=[dict(byteLength=len(blob))], bufferViews=views, accessors=accessors), blob)
