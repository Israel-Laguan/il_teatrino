"""Set every finger and wrist control in the live editor, compare the angles and capture the left hand. Run after `matrix OUT prepare`.

python3 -m tools.verification.hand_controls OUT

It fails if an angle is wrong. A person has to judge the sheets.
"""
import argparse
import json
from pathlib import Path

import numpy as np

from tools.verification.crowd import AVATARS, copy_rocketbox
from tools.verification.hands import DIGITS, Body, copy_mannequin, matrices, model_path, scene, sheet
from tools.verification.session import Session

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
    'pinch': [('finger', dict(finger='thumb', oppose=35., middle=15.)), ('finger', dict(finger='index', base=60., middle=35., tip=25.))],
}
PICTURED = ['Female_Adult_01', 'Female_Child_01', 'mannequin']


def turn(a, b, name):
    """Degrees between two poses of a joint in the world."""
    m, n = (w[name][:3, :3]/np.linalg.norm(w[name][:3, :3], axis=0) for w in (a, b))
    return float(np.degrees(np.arccos(np.clip((np.trace(m.T@n)-1)/2, -1, 1))))


def local(worlds, name, above):
    return {name: np.linalg.inv(worlds[above])@worlds[name]}


def check(body, calls, rest, now, hands):
    """Largest difference in degrees between the angles that were asked for and the joints."""
    wrist = {k: v for name, params in calls if name == 'wrist' for k, v in params.items()}
    limit = lambda k, low, high: float(np.clip(wrist.get(k, 0.), low, high))
    flexion, deviation, twist = limit('flexion', -70, 80), limit('deviation', -30, 20), limit('twist', -80, 80)
    worst = 0.
    for side in 'LR':
        forearm, hand = f'forearm.{side}', f'hand.{side}'
        # The hand has the other half of the twist, and a bend at right angles to it. No state both flexes and deviates.
        both = 2*np.degrees(np.arccos(np.cos(np.radians(twist/4))*np.cos(np.radians(flexion+deviation)/2)))
        errors = [turn(rest, now, forearm)-abs(twist)/2, turn(local(rest, hand, forearm), local(now, hand, forearm), hand)-both]
        for name, params in calls:
            if name != 'finger':
                continue
            chain = body.fingers[f"{params['finger']}.{side}"]
            straight = hands[side]['digits'][params['finger']]['rest_bend_deg']
            thumb = params['finger'] == 'thumb'
            for i, (key, high) in enumerate(zip(('base', 'middle', 'tip'), (90, 60 if thumb else 100, 80))):
                if thumb and i == 0:
                    expected = min(params['oppose'], 45.)
                else:
                    expected = min(params.get(key, 0.), high-straight[i])
                above = ([f'hand.{side}', *chain])[i]
                errors.append(turn(local(rest, chain[i], above), local(now, chain[i], above), chain[i])-expected)
        worst = max(worst, *np.abs(errors))
    return round(float(worst), 2)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('out', type=Path)
    out = parser.parse_args().out.resolve()
    folder, project = out/'hands/controls', out/'profile/project'
    folder.mkdir(parents=True, exist_ok=True)
    copy_rocketbox(project)
    copy_mannequin(project)
    actors = [*AVATARS, 'mannequin']
    report = {}
    with Session(out/'profile', 'empty.bsn', log='hand_controls.log') as editor:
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
            report[f'{actor} cleared'] = round(max(turn(rest, cleared, n) for n in rest), 2)
            print(actor, {k.removeprefix(actor+' '): v for k, v in report.items() if k.startswith(actor)}, flush=True)
    (folder/'report.json').write_text(json.dumps(report, indent=1)+'\n')
    for actor in PICTURED:
        sheet(folder, [f'{actor}-{s}-{v}' for s in STATES if f'{actor} {s}' in report for v in ('palm', 'thumb')], 6, f'{actor}.png')
    if wrong := {k: v for k, v in report.items() if v > .1}:
        raise SystemExit(f'angles differ: {wrong}')


if __name__ == '__main__':
    main()
