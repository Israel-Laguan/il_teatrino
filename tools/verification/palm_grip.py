"""Prototype for PR-010: straighten the hand, lay a prop on the palm, move the thumb over it, then bend only the fingertips. Run after `matrix OUT prepare`.

python3 -m tools.verification.palm_grip OUT --actor Female_Adult_01 --prop phone --direction along

It fails if the editor shows another pose than the one that was solved. A person has to judge the sheet.
"""
import argparse
import itertools
import json
from pathlib import Path
import shutil

import numpy as np

from tools.paths import DEMO_PROJECT
from tools.verification.crowd import AVATARS, copy_rocketbox
from tools.verification.grip_solver import FINGERS, HANDLE, Hand, Prop, bend_digits, bend_tips, close_fingers, crowding, difference, gaps, grasp, heading, opposite, pincer, unscaled
from tools.verification.hands import PROPS, SIZE, Body, matrices, model_path, scene, sheet
from tools.verification.session import Session

STEPS = ['1 open hand', '2 prop on palm', '3 thumb', '4a fingertips only', '4b whole fingers']
CURRENT = 'current grip'
# Two cameras per cut, so the views need two scenes.
VIEWS = {'front': (0, 0.), 'thumb side': (0, 1.), 'fingertips': (1, 0.)}


def raise_palm(editor):
    """The forearm points forward and the palm faces up."""
    editor.op('pose.set_bone', history=True, entity='Actor0', bone='forearm.L', ry=-75.)
    editor.op('hand.wrist', history=True, entity='Actor0', side='left', twist=80.)


def run(editor, out, project, actor, name, direction):
    case = f'{actor}-{name}-{direction}'
    folder = out/'hands/palm'/case
    folder.mkdir(parents=True, exist_ok=True)
    body, prop = Body(model_path(project, actor)), Prop(project, name)

    def look(label):
        editor.op('cut.apply', name=label, t=0.)
        editor.measure(20)
        return matrices(editor, folder, label, label)[0]

    # The first scene tells where the hand is.
    probe = f'palm-probe-{case}'
    scene(project, actor, probe, (0., 1., 2.), (0., 1., 2.), (0., 1., 0.))
    editor.open(f'{probe}.bsn', probe, 1)
    editor.op('performance.load', history=True, entity='Actor0', json=json.dumps(bare := dict(version=2, tracks=dict(openL=[[0, 1]]))))
    raise_palm(editor)
    editor.op('model.inspect', entity='Actor0', path=str(folder/'inspect.json'))
    hand = Hand(body, json.loads((folder/'inspect.json').read_text())['loaded']['hands']['L'], look(probe))

    # Solve every step before anything is shown.
    angles, laid, held, tilt, settled, joints = grasp(hand, prop, name, direction)
    bent, notes = bend_tips(hand, prop, held)
    closed = close_fingers(hand, prop, held)
    today = Prop(project, name)
    today.place({'along': hand.along if name == 'phone' else -hand.along, 'across': -hand.across, 'web': heading(hand)}[direction], hand.normal, np.zeros(3), np.zeros(3))
    middle = np.array([0, 0, 0 if name == 'phone' else HANDLE])
    today.origin = hand.contact(today.rotation, today.half)-today.rotation@middle
    states = {STEPS[0]: (angles, bare), STEPS[1]: (angles, laid.score(hand, 0)), STEPS[2]: (held, prop.score(hand, 0)), STEPS[3]: (bent, prop.score(hand, 0)),
              STEPS[4]: (closed, prop.score(hand, 0)), CURRENT: (None, today.score(hand, 1))}

    # The cameras look at the hand from outside the palm, from the thumb and from the fingertips.
    base = hand.worlds['hand.L']
    normal, along, across = (unscaled(base)@v for v in (hand.normal, hand.along, hand.across))
    at = base[:3, 3]+along*hand.size*1.05+normal*.01
    away = hand.size*(4.6 if name == 'phone' else 6.)
    eye = lambda v: tuple(at+v/np.linalg.norm(v)*away)
    eyes = [(eye(normal-.25*along), eye(-across+.3*normal)), (eye(along+.45*normal), eye(along+.45*normal))]
    report = dict(palm_up=round(float(normal[1]), 3), tilt_deg=dict(zip(('along', 'across'), tilt)), settled_tilt_deg=settled, settled_mm=round(float(np.linalg.norm(prop.origin-laid.origin))*1000, 1),
                  last_joints_mm={d: round(float(v[0])*1000) for d, v in joints.items() if d != 'web'},
                  steps={})
    wrong, shown = [], {}
    for i, pair in enumerate(eyes):
        label = f'palm-{case}-{i}'
        scene(project, actor, label, *pair, tuple(at))
        editor.open(f'{label}.bsn', label, 1)
        raise_palm(editor)
        for state, (wanted, score) in states.items():
            editor.op('performance.load', history=True, entity='Actor0', json=json.dumps(score))
            bend_digits(editor, hand, wanted)
            # A new prop loads in the background.
            editor.measure(40)
            now = look(label)
            for view, (which, t) in VIEWS.items():
                if which == i:
                    editor.op('cut.apply', name=label, t=t)
                    editor.measure(20)
                    editor.capture(folder/f'{state}-{view}.png', SIZE, SIZE)
            if wanted and (off := difference(hand, now, hand.pose(wanted), [n for c in hand.chain.values() for n in c])) > .5:
                wrong.append(f'{state}: {off:.2f} degrees from the solved pose')
            if i:
                continue
            shown[state] = now
            place = {CURRENT: today, STEPS[1]: laid}.get(state, prop)
            row = dict(gap_mm=None if state == STEPS[0] else gaps(hand, place, now))
            if wanted:
                row['offsets_deg'] = {d: {k: round(v, 1) for k, v in a.items() if v} for d, a in wanted.items()}
            if state not in STEPS[:2]:
                row['pincer'] = pincer(hand, place, hand.skin(now, hand.tips['thumb']), opposite(hand, place, now))
                row['between_digits_mm'] = crowding(hand, now)
            report['steps'][state] = row
    report['steps'][STEPS[3]]['tips'] = notes
    if (moved := difference(hand, shown[STEPS[2]], shown[STEPS[3]], [n for d in FINGERS for n in hand.chain[d][:2]])) > .1:
        wrong.append(f'base and middle joints moved {moved:.2f} degrees in the last step')
    (folder/'report.json').write_text(json.dumps(report, indent=1)+'\n')
    sheet(folder, [f'{s}-{v}' for v in VIEWS for s in states], len(states))
    print(case, json.dumps(report, indent=1), flush=True)
    return [f'{case} {w}' for w in wrong]


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('out', type=Path)
    parser.add_argument('--actor', nargs='+', choices=AVATARS, default=['Female_Adult_01'])
    parser.add_argument('--prop', nargs='+', choices=PROPS, default=list(PROPS))
    parser.add_argument('--direction', nargs='+', choices=['along', 'across', 'web'], default=['along', 'across'])
    args = parser.parse_args()
    out = args.out.resolve()
    project = out/'profile/project'
    copy_rocketbox(project)
    for path, *_ in PROPS.values():
        (project/'assets/models'/path).parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(DEMO_PROJECT/'assets/models'/path, project/'assets/models'/path)
    with Session(out/'profile', 'empty.bsn', log='palm_grip.log') as editor:
        wrong = [w for case in itertools.product(args.actor, args.prop, args.direction) for w in run(editor, out, project, *case)]
    raise SystemExit(f'the editor shows another pose: {wrong}' if wrong else 0)


if __name__ == '__main__':
    main()
