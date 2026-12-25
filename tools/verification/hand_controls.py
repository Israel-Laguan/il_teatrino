"""Set every finger and wrist control in the live editor, compare the angles and capture the left hand, also in every gesture. Run after `session OUT` or `matrix OUT prepare`.

python3 -m tools.verification.hand_controls OUT

It fails if an angle is wrong. A person has to judge the sheets.
"""
import argparse
import json
from pathlib import Path

import numpy as np

from tools.verification.crowd import AVATARS, copy_rocketbox
from tools.verification.hands import DIGITS, Body, copy_mannequin, matrices, model_path, scene, sheet
from tools.verification.grip_solver import turn, unscaled
from tools.verification.session import SMALL as WINDOW, Session
from tools.verification.two_hands import rotvec

SIZE = 512
FIST = [('finger', dict(finger=d, base=200., middle=200., tip=200.)) for d in DIGITS[1:]]+[('finger', dict(finger='thumb', middle=200., tip=200., oppose=200.))]
# Calls on both hands. The mannequin has no finger joints.
STATES = {
    'rest': [],
    'flexion 80': [('wrist', dict(flexion=80.))],
    'flexion -70': [('wrist', dict(flexion=-70.))],
    'deviation 20': [('wrist', dict(deviation=20.))],
    'deviation -30': [('wrist', dict(deviation=-30.))],
    'twist 80': [('wrist', dict(twist=80.))],
    'twist -80': [('wrist', dict(twist=-80.))],
    'too much': [('wrist', dict(flexion=500., twist=-500.)), *FIST],
    'oppose 20': [('finger', dict(finger='thumb', oppose=20.))],
    'oppose 45': [('finger', dict(finger='thumb', oppose=45.))],
    'spread 20': [('finger', dict(finger=d, spread=20.)) for d in ('thumb', 'index')],
    'spread -20': [('finger', dict(finger=d, spread=-20.)) for d in ('thumb', 'index')],
    'pinch': [('finger', dict(finger='thumb', oppose=35., middle=15.)), ('finger', dict(finger='index', base=60., middle=35., tip=25.))],
}
# As `Gesture::name` spells them.
GESTURES = ['relaxed', 'open', 'fist', 'point', 'pinch', 'thumbUp', 'victory', 'talk', 'present', 'cylinder', 'precision', 'phone', 'write']
PICTURED = ['Female_Adult_01', 'Female_Child_01', 'mannequin']


def apart(a, b):
    """Degrees between two rotations."""
    return float(np.degrees(np.linalg.norm(rotvec(a.T@b))))


def moved(rest, now, name, above):
    """How a joint turned from its pose at rest, in its own frame."""
    a, b = (unscaled(w[above]).T@unscaled(w[name]) for w in (rest, now))
    return a.T@b


def check(body, calls, rest, now, hands):
    """Largest difference in degrees between the rotations that were asked for and the joints."""
    wrist = {k: v for name, params in calls if name == 'wrist' for k, v in params.items()}
    limit = lambda k, low, high: float(np.clip(wrist.get(k, 0.), low, high))
    flexion, deviation, twist = limit('flexion', -70, 80), limit('deviation', -30, 20), limit('twist', -80, 80)
    worst = 0.
    for side in 'LR':
        upper, forearm, hand = (f'{n}.{side}' for n in ('upper_arm', 'forearm', 'hand'))
        along, normal, across = (np.array(hands[side][k]) for k in ('along', 'normal', 'across'))
        # A turn around `cross(a, b)` moves `a` towards `b`. The forearm and the hand have the same axes at rest.
        lateral = np.array([1. if side == 'L' else -1., 0, 0])
        palm = normal-lateral*(normal@lateral)
        # `across` points to the little finger, so this points to the thumb.
        inner = lateral*(across@lateral)-across
        half = turn(lateral*np.sign(np.cross(palm, inner)@lateral), twist/2)
        # No state both flexes and deviates.
        bend = turn(np.cross(lateral, palm), flexion)@turn(palm*np.sign(np.cross(lateral, inner)@palm), deviation)
        errors = [apart(half, moved(rest, now, forearm, upper)), apart(half@bend, moved(rest, now, hand, forearm))]
        for name, params in calls:
            if name != 'finger':
                continue
            chain = body.fingers[f"{params['finger']}.{side}"]
            straight = hands[side]['digits'][params['finger']]['rest_bend_deg']
            thumb = params['finger'] == 'thumb'
            for i, (key, high) in enumerate(zip(('base', 'middle', 'tip'), (90, 60 if thumb else 100, 80))):
                # Fingers curl around Z and spread around Y.
                expected = turn(np.array([0, 0, 1.]), min(params.get(key, 0.), high if thumb and i == 0 else high-straight[i]))
                if i == 0:
                    expected = turn(np.array([0, 1., 0]), np.clip(params.get('spread', 0.), -30, 30))@expected
                if thumb and i == 0:
                    # As `HandProfile::oppose` does.
                    mirror = 1 if side == 'L' else -1
                    axis = unscaled(body.rest[chain[0]]).T@unscaled(body.rest[hand])@turn(normal, -30*mirror)@along
                    expected = turn(axis, min(params.get('oppose', 0.), 45.)*mirror)@expected
                errors.append(apart(expected, moved(rest, now, chain[i], ([hand, *chain])[i])))
        worst = max(worst, *errors)
    return round(float(worst), 2)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('out', type=Path)
    parser.add_argument('--port', type=int, default=15740)
    args = parser.parse_args()
    out = args.out.resolve()
    folder, project = out/'hands/controls', out/'profile/project'
    folder.mkdir(parents=True, exist_ok=True)
    copy_rocketbox(project)
    copy_mannequin(project)
    actors = [*AVATARS, 'mannequin']
    report = {}
    with Session(out/'profile', 'empty.bsn', log='hand_controls.log', port=args.port, size=WINDOW) as editor:
        for actor in actors:
            body = Body(model_path(project, actor))
            shoulder, elbow, wrist = (body.rest[f'{n}.L'][:3, 3] for n in ('upper_arm', 'forearm', 'hand'))

            def show(name, eye, end, target):
                scene(project, actor, name, tuple(eye), tuple(end), tuple(target))
                editor.open(f'{name}.bsn', name, 1)
                # The forearm points forward.
                editor.op('pose.set_bone', history=True, entity='Actor0', bone='forearm.L', ry=-75.)
                editor.op('cut.apply', name=name, t=0.)
                editor.measure(10)

            # The first scene only tells where the hand is. An open scene does not read its file again, so each has its own name.
            show(f'probe-{actor}', (0., 1., 2.), (0., 1., 2.), (0., 1., 0.))
            worlds, _ = matrices(editor, folder, actor, f'probe-{actor}')
            editor.op('model.inspect', entity='Actor0', path=str(folder/f'{actor}.inspect.json'))
            hands = json.loads((folder/f'{actor}.inspect.json').read_text())['loaded']['hands']
            normal, along, across = (worlds['hand.L'][:3, :3]@hands['L'][k] for k in ('normal', 'along', 'across'))
            arm = float(np.linalg.norm(elbow-shoulder)+np.linalg.norm(wrist-elbow))
            at = worlds['hand.L'][:3, 3]+along*.12*arm
            name = f'controls-{actor}'
            show(name, at+(normal*.75+along*.25-across*.2)*arm, at+(along*.3-across*.75+normal*.2)*arm, at)
            rest = None
            for state, calls in STATES.items():
                calls = [c for c in calls if c[0] == 'wrist' or actor != 'mannequin']
                if not calls and state != 'rest':
                    continue
                for side in ('left', 'right'):
                    for op, params in calls:
                        editor.op(f'hand.{op}', history=True, entity='Actor0', side=side, **params)
                editor.op('cut.apply', name=name, t=0.)
                editor.measure(8)
                now, _ = matrices(editor, folder, actor, name)
                rest = rest or now
                report[f'{actor} {state}'] = check(body, calls, rest, now, hands)
                if actor in PICTURED:
                    for view, t in dict(palm=0., thumb=1.).items():
                        editor.op('cut.apply', name=name, t=t)
                        editor.measure(8)
                        editor.capture(folder/f'{actor}-{state}-{view}.png', SIZE, SIZE)
                # Clear with a call that has no angles.
                for side in ('left', 'right'):
                    for op, params in calls:
                        editor.op(f'hand.{op}', history=True, entity='Actor0', side=side, **{k: v for k, v in params.items() if k == 'finger'})
            editor.op('cut.apply', name=name, t=0.)
            editor.measure(8)
            cleared, _ = matrices(editor, folder, actor, name)
            report[f'{actor} cleared'] = round(max(apart(unscaled(rest[n]), unscaled(cleared[n])) for n in rest), 2)
            if actor in PICTURED and actor != 'mannequin':
                for gesture in GESTURES:
                    editor.op('hand.gesture', history=True, entity='Actor0', side='both', gesture=gesture)
                    for view, t in dict(palm=0., thumb=1.).items():
                        editor.op('cut.apply', name=name, t=t)
                        editor.measure(8)
                        editor.capture(folder/f'{actor}-gesture-{gesture}-{view}.png', SIZE, SIZE)
                    # The key belongs at the first frame, so the next gesture replaces it.
                    editor.op('cut.apply', name=name, t=0.)
                editor.op('performance.reset', history=True, entity='Actor0')
            print(actor, {k.removeprefix(actor+' '): v for k, v in report.items() if k.startswith(actor)}, flush=True)
    (folder/'report.json').write_text(json.dumps(report, indent=1)+'\n')
    for actor in PICTURED:
        sheet(folder, [f'{actor}-{s}-{v}' for s in STATES if f'{actor} {s}' in report for v in ('palm', 'thumb')], 6, f'{actor}.png')
        if actor != 'mannequin':
            sheet(folder, [f'{actor}-gesture-{g}-{v}' for g in GESTURES for v in ('palm', 'thumb')], 6, f'{actor}-gestures.png')
    if wrong := {k: v for k, v in report.items() if v > .1}:
        raise SystemExit(f'angles differ: {wrong}')


if __name__ == '__main__':
    main()
