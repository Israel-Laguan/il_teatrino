"""Hold a baton and a phone in both hands, measure the skin against the prop, and move the arms in the live editor. Run after `session OUT` or `matrix OUT prepare`.

python3 -m tools.verification.hands OUT --label before

The report gives distances. A person has to judge the sheet.
"""
import argparse
import json
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from tools.canonicalize.import_rocketbox import load_asset, world_matrices
from tools.canonicalize.retarget_to_canonical_v1 import read_accessor, write_glb
from tools.generators.props import build as build_props
from tools.paths import REPO_ROOT
from tools.verification.crowd import AVATARS, copy_rocketbox, rocketbox_scene
from tools.verification.session import SMALL as WINDOW, Session

SIZE = 512
MANNEQUIN = 'models/canonical/hands/mannequin.glb'
DIGITS = ['thumb', 'index', 'middle', 'ring', 'little']
# Half extents, grip points left and right along the prop, and the prop's offset that centres them. As in silent_lab.
PROPS = {'baton': ('canonical/prop_baton.glb', [.015, .015, .18], .16, .085), 'phone': ('rocketbox/acting_phone.glb', [.036, .006, .073], 0., .038)}
# The arm length of Female_Adult_01, for whom the reference poses were made.
REFERENCE_ARM = .4929
VIEWS = {'front': 0., 'below': 1.}
SIDES = {'front': 0., 'side': 1.}
# An adult, a child and a body without finger joints.
ARMS = ['Female_Adult_01', 'Male_Child_01', 'mannequin']


def model_path(project, actor):
    return project/'assets'/(MANNEQUIN if actor == 'mannequin' else f'models/rocketbox/v2/{actor}.mid.glb')


def copy_mannequin(project):
    """Grips need an animation player, which a model gets only from a clip. The shipped mannequin has none."""
    doc, blob, _ = load_asset(REPO_ROOT/'tests/assets/models/canonical/midground/il_teatrino_humanoid_v1_mg_lod0.glb')
    data = np.array([0, 1, 0, 0, 0, 1, 0, 0, 0, 1], '<f4').tobytes()
    blob += b'\0'*(-len(blob) % 4)
    view = len(doc['bufferViews'])
    doc['bufferViews'] += [dict(buffer=0, byteOffset=len(blob), byteLength=8), dict(buffer=0, byteOffset=len(blob)+8, byteLength=32)]
    accessor = len(doc['accessors'])
    doc['accessors'] += [dict(bufferView=view, componentType=5126, count=2, type='SCALAR', min=[0.], max=[1.]),
                         dict(bufferView=view+1, componentType=5126, count=2, type='VEC4')]
    doc['animations'] = [dict(name='bind', samplers=[dict(input=accessor, output=accessor+1)],
                              channels=[dict(sampler=0, target=dict(node=doc['scenes'][0]['nodes'][0], path='rotation'))])]
    doc['buffers'][0]['byteLength'] = len(blob)+len(data)
    write_glb(project/'assets'/MANNEQUIN, doc, blob+data)


class Body:
    """The mesh of a model, posed with the joint matrices that the editor reports."""

    def __init__(self, path):
        self.doc, blob, _ = load_asset(path)
        nodes = self.doc['nodes']
        self.rest = {nodes[i].get('name'): m for i, m in world_matrices(self.doc).items()}
        skin = self.doc['skins'][0]
        self.names = [nodes[j]['name'] for j in skin['joints']]
        self.inverse = read_accessor(self.doc, blob, skin['inverseBindMatrices']).reshape(-1, 4, 4).transpose(0, 2, 1)
        parts, faces, count = [], [], 0
        for node in nodes:
            # The sculpted fingers of a mannequin are an alternative to its plain hands.
            if 'skin' not in node or node.get('name') == 'body_hands_fingers':
                continue
            for p in self.doc['meshes'][node['mesh']]['primitives']:
                point, joint, weight = (read_accessor(self.doc, blob, p['attributes'][k]) for k in ('POSITION', 'JOINTS_0', 'WEIGHTS_0'))
                parts.append((point, joint.astype(int), weight/weight.sum(1, keepdims=True, dtype=float)))
                faces.append(read_accessor(self.doc, blob, p['indices']).reshape(-1, 3).astype(int)+count)
                count += len(point)
        self.faces = np.concatenate(faces)
        self.points, self.joints, self.weights = (np.concatenate(a) for a in zip(*parts, strict=True))
        self.fingers = self.doc['scenes'][0]['extras']['il_teatrino'].get('rig', {}).get('fingers', {})

    def parts(self, side):
        """Vertices that mostly follow each finger, and those of the rest of the hand."""
        chains = {d: set(self.fingers.get(f'{d}.{side}', [])) for d in DIGITS}
        chains['palm'] = {f'hand.{side}', f'Bip01 {side} Hand'}
        used = lambda names: (self.weights*np.isin(self.joints, [i for i, n in enumerate(self.names) if n in names])).sum(1) > .5
        return {k: used(names) for k, names in chains.items() if names}

    def skinned(self, worlds, mask):
        m = np.einsum('jab,jbc->jac', np.stack([worlds[n] for n in self.names]), self.inverse)
        h = np.c_[self.points[mask], np.ones(mask.sum())]
        return np.einsum('vk,vkab,vb->va', self.weights[mask], m[self.joints[mask]], h)[:, :3]


def skin(body, side, start, direction):
    """How far the palm's skin is from a point inside the hand, along a direction. Both are in the hand's frame, at rest."""
    hand = body.rest[f'hand.{side}']
    points = body.skinned(body.rest, np.ones(len(body.points), bool))
    a, b, c = (points[body.faces[body.parts(side)['palm'][body.faces].any(1)]].transpose(1, 0, 2)-hand[:3, 3])@hand[:3, :3]
    # Moller-Trumbore.
    n = np.cross(direction, c-a)
    det = np.einsum('ij,ij->i', b-a, n)
    with np.errstate(divide='ignore', invalid='ignore'):
        u = np.einsum('ij,ij->i', start-a, n)/det
        q = np.cross(start-a, b-a)
        v, t = q@direction/det, np.einsum('ij,ij->i', c-a, q)/det
        hits = t[(u >= 0) & (v >= 0) & (u+v <= 1) & (t > 0) & (t < .1)]
    return float(hits.max()) if len(hits) else float('nan')


def check_profile(body, side, profile):
    """Compare what the editor measured on the posed actor with the file: palm and fingertips to the skin, and every joint."""
    palm, normal, across = (np.array(profile[k]) for k in ('palm_mm', 'normal', 'across'))
    depth = palm@normal
    ridge = np.nanmax([skin(body, side, (palm-normal*depth+across*profile['width_mm']*k)/1000, normal) for k in np.linspace(-.5, .5, 11)])*1000
    hand = np.linalg.inv(body.rest[f'hand.{side}'])
    worst = tips = 0.
    for digit, found in profile['digits'].items():
        a, b, c = ((hand@body.rest[n])[:3, 3]*1000 for n in body.fingers[f'{digit}.{side}'])
        steps = [np.linalg.norm(b-a), np.linalg.norm(c-b)]
        end = body.rest[body.fingers[f'{digit}.{side}'][2]]
        last = body.weights*(body.joints == body.names.index(body.fingers[f'{digit}.{side}'][2]))
        reach = ((body.skinned(body.rest, last.sum(1) > .5)-end[:3, 3])@end[:3, 0]).max()*1000
        tips = max(tips, abs(reach-found['lengths_mm'][2]))
        worst = max(worst, np.abs(a-found['knuckle_mm']).max(), *np.abs(np.subtract(steps, found['lengths_mm'][:2])))
    errors = dict(palm=ridge-depth, joints=worst, tips=tips)
    return dict(measured=profile['measured'], digits=len(profile['digits']), error_mm={k: round(float(v), 2) for k, v in errors.items()})


def grip(body, prop):
    """The reference grip, moved and scaled to the shoulders and arms of this body."""
    path, half, centre, span = PROPS[prop]
    at = lambda name: body.rest[name][:3, 3]
    arm = np.linalg.norm(at('forearm.L')-at('upper_arm.L'))+np.linalg.norm(at('hand.L')-at('forearm.L'))
    scale = arm/REFERENCE_ARM
    position = [-centre, float(at('upper_arm.L')[1])-.17*scale, .32*scale]
    return dict(path='models/'+path, half=half, position=position, rotation=[0, 90, 0], L=[0, 0, centre+span], R=[0, 0, centre-span])


def depth(points, boxes):
    """Signed distance to the nearest box. Negative is inside."""
    out = np.full(len(points), np.inf)
    for low, high in boxes:
        q = np.abs(points-(low+high)/2)-(high-low)/2
        out = np.minimum(out, np.linalg.norm(np.maximum(q, 0), axis=1)+np.minimum(q.max(1), 0))
    return out


def bend(worlds, side):
    """Wrist turn from its rest, in degrees: about the forearm, sideways, and up or down. Both rest frames are aligned."""
    rotation = lambda n: worlds[n][:3, :3]/np.linalg.norm(worlds[n][:3, :3], axis=0)
    m = rotation(f'forearm.{side}').T@rotation(f'hand.{side}')
    w = np.sqrt(max(1+np.trace(m), 0))/2
    v = np.array([m[2, 1]-m[1, 2], m[0, 2]-m[2, 0], m[1, 0]-m[0, 1]])/(4*w)
    twist = 2*np.arctan2(v[0], w)
    total = 2*np.arccos(np.clip(w, -1, 1))
    swing = 2*np.arccos(np.clip(np.hypot(w, v[0]), -1, 1))
    return dict(total=np.degrees(total), twist=np.degrees(twist), swing=np.degrees(swing))


def curl(body, worlds, side):
    """How far the index finger is bent past its rest, per joint. The clip adds a few degrees."""
    rotation = lambda m: m[:3, :3]/np.linalg.norm(m[:3, :3], axis=0)
    chain = body.fingers.get(f'index.{side}', [])
    out = []
    for name, above in zip(chain, [f'hand.{side}', *chain]):
        local = [rotation(w[above]).T@rotation(w[name]) for w in (body.rest, worlds)]
        turn = local[0].T@local[1]
        out.append(round(float(np.degrees(np.arctan2(turn[1, 0], turn[0, 0]))) % 360))
    return out


def measure(body, worlds, provenance, prop, project, spec):
    actor = provenance['poses'][0]
    doc, blob, _ = load_asset(project/'assets/models'/PROPS[prop][0])
    # Every box of a prop has 24 vertices.
    corners = read_accessor(doc, blob, doc['meshes'][0]['primitives'][0]['attributes']['POSITION']).reshape(-1, 24, 3)
    boxes = [(b.min(0), b.max(0)) for b in corners]
    turn = np.array([[0, 0, 1], [0, 1, 0], [-1, 0, 0.]])
    result = {}
    for side in 'LR':
        gaps = {}
        for part, mask in body.parts(side).items():
            d = depth((body.skinned(worlds, mask)-spec['position'])@turn, boxes)
            gaps[part] = round(float(d.min())*1000, 1)
        result[side] = dict(gap_mm=gaps, wrist_deg={k: round(float(v), 1) for k, v in bend(worlds, side).items()}, curl_deg=curl(body, worlds, side))
    result['residuals_mm'] = {r['limb']: round(r['residual_m']*1000, 1) for r in actor['constraints']['contact_residuals']}
    return result


def scene(project, actor, name, eye, end, target):
    """One actor, and a cut whose camera moves from one eye to the other."""
    avatar = 'Female_Adult_01' if actor == 'mannequin' else actor
    rocketbox_scene(project, name, [(avatar, 'idle', (0., 0., 0.), 'mid', 0)], eye, target)
    file = project/f'assets/scenes/{name}.bsn'
    vec = lambda v: 'glam::Vec3 { x: %.4f, y: %.4f, z: %.4f }' % v
    text = file.read_text().replace(f'end_eye: {vec(eye)}', f'end_eye: {vec(end)}')
    if actor == 'mannequin':
        text = text.replace(f'models/rocketbox/v2/{avatar}.mid.glb', MANNEQUIN).replace('models/rocketbox/v2/female/idle.glb', MANNEQUIN)
        text = text.replace(f'avatar: "{avatar}", family: "female", clip: "idle", lod: "mid", in_place: true, ', '')
    file.write_text(text)


def matrices(editor, folder, name, cut, t=0.):
    """Every joint of the actor as the editor shows it, with the rest of the provenance."""
    path = folder/f'{name}.provenance.json'
    path.unlink(missing_ok=True)
    editor.op('cut.write_provenance', path=str(folder/name), cut=cut, t=t)
    editor.wait_file(path, 10)
    provenance = json.loads(path.read_text())
    return {n: np.reshape(m, (4, 4)).T for n, m in provenance['poses'][0]['character']['world_matrices'].items()}, provenance


def sheet(folder, pictures, columns, name='sheet.png'):
    font = ImageFont.truetype('DejaVuSans.ttf', 18)
    picture = Image.new('RGB', (SIZE*columns, (SIZE+28)*-(-len(pictures)//columns)), '#141922')
    draw = ImageDraw.Draw(picture)
    for i, label in enumerate(pictures):
        x, y = i % columns*SIZE, i//columns*(SIZE+28)
        with Image.open(folder/f'{label}.png') as image:
            picture.paste(image.convert('RGB'), (x, y+28))
        draw.text((x+6, y+3), label.replace('_', ' '), fill='#eeeeee', font=font)
    picture.save(folder/name)


def arms(editor, folder, project, actor, body, spec):
    """Elbow targets on a grip, and hand targets near and past the arm's reach. Returns what went wrong."""
    at = lambda worlds, name: worlds[name][:3, 3]
    shoulder, elbow, wrist, foot = (at(body.rest, f'{n}.L') for n in ('upper_arm', 'forearm', 'hand', 'foot'))
    upper = np.linalg.norm(elbow-shoulder)
    arm = upper+np.linalg.norm(wrist-elbow)
    name, y = f'arms-{actor}', shoulder[1]
    scene(project, actor, name, (0., y, 3.4*arm), (3.2*arm, y, 1.2*arm), (0., y-.25*arm, .3*arm))
    editor.open(f'{name}.bsn', name, 1)
    point = lambda v, side=1: ','.join(f'{c:.4f}' for c in v*[side, 1, 1])
    forward = np.array([.2, .1, 1.])/np.linalg.norm([.2, .1, 1.])
    out = shoulder+np.array([1., -.1, .5])*arm
    grips = json.dumps(dict(version=2, grip=spec, tracks=dict(gripL=[[0, 1]], gripR=[[0, 1]])))
    states = {'grip': (grips, ''), 'elbows out': (grips, f'elbow.L={point(out)};elbow.R={point(out, -1)}')}
    states |= {f'reach {k}': ('{}', f'hand.L={point(shoulder+forward*arm*k)};foot.L={point(foot+[0, .03, 0])}') for k in (.95, 1.05, 1.3)}
    found, wrong, start = {}, [], None
    for state, (score, targets) in states.items():
        editor.op('performance.load', history=True, entity='Actor0', json=score)
        editor.op('contact.set', history=True, entity='Actor0', targets=targets)
        for view, t in SIDES.items():
            editor.op('cut.apply', name=name, t=t)
            editor.measure(15)
            editor.capture(folder/f'{actor}-{state}-{view}.png', SIZE, SIZE)
        editor.op('cut.apply', name=name, t=0.)
        editor.measure(5)
        worlds, provenance = matrices(editor, folder, f'{actor}-{state}', name)
        constraints = provenance['poses'][0]['constraints']
        residuals = {r['limb']: round(r['residual_m']*1000, 1) for r in constraints['contact_residuals']}
        # Every state shows the same frame of the clip, and grips are within reach.
        start = at(worlds, 'upper_arm.L') if start is None else start
        moved = np.linalg.norm(at(worlds, 'upper_arm.L')-start)
        found[state] = dict(residuals_mm=residuals, shoulder_percent=round(float(moved/upper*100), 1),
                            elbow_height_mm=round(float(at(worlds, 'forearm.L')[1]-y)*1000), wrist=bend(worlds, 'L')['twist'].round(1).item(),
                            problems=constraints['contact_problems'])
        # A rejected target has no residual.
        solved = set(residuals) == ({'hand.L', 'foot.L'} if state.startswith('reach') else {'hand.L', 'hand.R'})
        if not solved or moved > .151*upper or (state != 'reach 1.3' and max(residuals.values()) > .5) or residuals.get('foot.L', 0) > .5:
            wrong.append(f'{actor} {state}')
    if found['elbows out']['elbow_height_mm'] < found['grip']['elbow_height_mm']+50:
        wrong.append(f'{actor}: the elbows stay down')
    print(actor, json.dumps(found), flush=True)
    return found, wrong


def props(editor, folder, project, actor, body, spec):
    """One hand, a carried prop, and a pick-up, handoff, second hand and release made with the commands. Returns what went wrong."""
    name, (_, y, z) = f'props-{actor}', spec['position']
    scene(project, actor, name, (0., y+.16, z+1.1), (0., y+.16, z+1.1), (0., y-.05, z-.04))
    editor.open(f'{name}.bsn', name, 1)
    found, wrong, pictures = {}, [], []

    def look(label, frame, hands='LR'):
        editor.op('cut.apply', name=name, t=frame/120)
        editor.measure(15)
        editor.capture(folder/f'{actor}-{label}.png', SIZE, SIZE)
        pictures.append(f'{actor}-{label}')
        constraints = matrices(editor, folder, f'{actor}-{label}', name, frame/120)[1]['poses'][0]['constraints'] or {}
        found[label] = {r['limb']: round(r['residual_m']*1000, 1) for r in constraints.get('contact_residuals', [])}, constraints.get('contact_problems', [])
        # The problems also name wrists that need too much twist, so they are only reported. A target that was not solved has no residual.
        # Without lift, this hand cannot reach a prop beside the other hip. Older scores have to keep that, so it is only reported.
        short = {'carried': 'hand.R', 'frame 45': 'hand.L', 'frame 60': 'hand.L'}.get(label)
        if any(v > .5 for k, v in found[label][0].items() if k != short) or not {f'hand.{side}' for side in hands} <= set(found[label][0]):
            wrong.append(f'{actor} {label}: a hand is not on the prop')
        # Lift chooses the place, so the wrists have to be able to do it.
        if ' up ' in label and hands == 'LR' and found[label][1]:
            wrong.append(f'{actor} {label}: {found[label][1]}')

    def load(grip, version=2, **tracks):
        editor.op('performance.load', history=True, entity='Actor0', json=json.dumps(dict(version=version, grip=grip, tracks=tracks)))

    without = lambda *keys: {k: v for k, v in spec.items() if k not in keys}
    load(without('R'), gripL=[[0, 1]])
    look('one hand', 0, 'L')
    load(without('rotation') | dict(driver='L'), gripL=[[0, 1]], gripR=[[0, 1]])
    look('carried', 0, 'R')
    half = spec['half']
    load(without('half') | dict(shapes=[dict(type='capsule', radius=half[0], length=2*half[2], position=[0, 0, (spec['L'][2]+spec['R'][2])/2])]), 3, gripL=[[0, 1]], gripR=[[0, 1]])
    look('round', 0)
    load(spec)
    score = lambda: json.loads((folder/f'{actor}.face.json').read_text())['performance']

    def saved():
        # The cut shows an edit in the next frame.
        editor.client.call('wait', frames=2)
        (folder/f'{actor}.face.json').unlink(missing_ok=True)
        editor.op('face.inspect', entity='Actor0', path=str(folder/f'{actor}.face.json'))
        return score()

    def commands(steps):
        load(spec)
        for frame, command, values in steps:
            editor.op('cut.apply', name=name, t=frame/120)
            editor.measure(5)
            before = saved()
            editor.op(f'grip.{command}', history=True, entity='Actor0', **values)
            after = saved()
            editor.editor_op('history.undo')
            undone = saved()
            editor.editor_op('history.redo')
            if before == after or undone != before or saved() != after:
                wrong.append(f'{actor}: grip.{command} does not undo and redo')

    take, leave = (30, 'pick_up', dict(side='right', approach=20.)), (90, 'release', dict(side='left'))
    commands([take, (60, 'handoff', dict(approach=20.)), leave])
    for frame in (0, 15, 24, 30, 45, 60, 75, 90, 95, 100):
        look(f'frame {frame}', frame, {30: 'R', 60: 'LR', 90: 'L'}.get(frame, ''))
    commands([take, (60, 'handoff', dict(approach=20., lift=True)), leave])
    for frame in (45, 50, 55, 60, 65, 75):
        look(f'handoff up {frame}', frame, {60: 'LR', 65: 'L'}.get(frame, ''))
    commands([take, (60, 'hold', dict(side='left', approach=20., frames=20., lift=True))])
    for frame in (50, 60, 80, 90, 100):
        look(f'join up {frame}', frame, {60: 'LR', 80: 'LR'}.get(frame, ''))
    print(actor, json.dumps(found), flush=True)
    return pictures, found, wrong


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('out', type=Path)
    parser.add_argument('--port', type=int, default=15740)
    parser.add_argument('--label', default='hands', help='Folder below OUT/hands, to keep the pictures of an earlier build.')
    args = parser.parse_args()
    out = args.out.resolve()
    folder, project = out/'hands'/args.label, out/'profile/project'
    folder.mkdir(parents=True, exist_ok=True)
    copy_rocketbox(project)
    copy_mannequin(project)
    build_props(project/'assets/models')
    actors = [*AVATARS, 'mannequin']
    bodies = {a: Body(model_path(project, a)) for a in actors}
    specs = {(a, p): grip(bodies[a], p) for a in actors for p in PROPS}
    for (actor, prop), spec in specs.items():
        y, z = spec['position'][1:]
        scene(project, actor, f'hands-{actor}-{prop}', (0., y+.16, z+.62), (0., y-.5, z+.36), (0., y+.02, z-.04))
    report = {}
    with Session(out/'profile', 'empty.bsn', log='hands.log', port=args.port, size=WINDOW) as editor:
        for (actor, prop), spec in specs.items():
            name = f'hands-{actor}-{prop}'
            editor.open(f'{name}.bsn', name, 1)
            score = dict(version=2, grip=spec, tracks=dict(gripL=[[0, 1]], gripR=[[0, 1]]))
            editor.op('performance.load', history=True, entity='Actor0', json=json.dumps(score))
            for view, t in VIEWS.items():
                editor.op('cut.apply', name=name, t=t)
                editor.measure(30)
                editor.capture(folder/f'{actor}-{prop}-{view}.png', SIZE, SIZE)
            editor.op('cut.apply', name=name, t=0.)
            editor.measure(5)
            report[f'{actor} {prop}'] = found = measure(bodies[actor], *matrices(editor, folder, f'{actor}-{prop}', name), prop, project, spec)
            editor.op('model.inspect', entity='Actor0', path=str(folder/f'{actor}.inspect.json'))
            hands = json.loads((folder/f'{actor}.inspect.json').read_text())['loaded']['hands']
            found['profile'] = {side: check_profile(bodies[actor], side, hands[side]) for side in 'LR'}
            print(actor, prop, json.dumps(found), flush=True)
            (folder/'report.json').write_text(json.dumps(report, indent=1)+'\n')
        handled = {a: props(editor, folder, project, a, bodies[a], specs[a, 'baton']) for a in AVATARS}
        moving = {a: arms(editor, folder, project, a, bodies[a], specs[a, 'baton']) for a in ARMS}
    (folder/'arms.json').write_text(json.dumps({a: found for a, (found, _) in moving.items()}, indent=1)+'\n')
    (folder/'props.json').write_text(json.dumps({a: found for a, (_, found, _) in handled.items()}, indent=1)+'\n')
    states = next(iter(moving.values()))[0]
    sheet(folder, [p for pictures, *_ in handled.values() for p in pictures], len(next(iter(handled.values()))[0]), 'props.png')
    sheet(folder, [f'{a}-{s}-{v}' for v in SIDES for a in ARMS for s in states], len(states), 'arms.png')
    sheet(folder, [f'{actor}-{prop}-{view}' for actor in actors for prop in PROPS for view in VIEWS], len(PROPS)*len(VIEWS))
    if wrong := [w for *_, wrong in [*moving.values(), *handled.values()] for w in wrong]:
        raise SystemExit(f'arms or props are wrong: {wrong}')


if __name__ == '__main__':
    main()
