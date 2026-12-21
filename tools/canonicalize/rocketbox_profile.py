"""Write rig metadata for already converted Rocketbox GLBs into a separate folder."""
import argparse
from pathlib import Path

from tools.canonicalize.retarget_to_canonical_v1 import load_asset, write_glb

IN_PLACE_CLIPS = ('walk', 'stroll', 'walk_start', 'walk_stop')
# The first positive keyed shape in each group wins.
EXCLUSIVE_GROUPS = [
    ['JawOpen', 'AU_26_JawDrop', 'SR_21_Jaw_Open'],
    ['TongueOut', 'HB_08_TongueOut', 'SR_42_Tongue_LongStep1'],
    ['MouthSmileLeft', 'AU_12_L_LipCornerPuller', 'SR_34_Mouth_Smile_Left'],
    ['MouthSmileRight', 'AU_12_R_LipCornerPuller', 'SR_35_Mouth_Smile_Right'],
    ['EyeBlinkLeft', 'AU_43_L_EyeClosed', 'SR_05_Eye_Left_Blink'],
    ['EyeBlinkRight', 'AU_43_R_EyeClosed', 'SR_14_Eye_Right_Blink'],
    ['AU_12_LipCornerPuller', 'MouthSmileLeft'],
    ['AU_12_LipCornerPuller', 'MouthSmileRight'],
]


def rig_profile(doc, family=''):
    names = {node.get('name', '') for node in doc['nodes']}
    fingers = {}
    for side in 'LR':
        for i, digit in enumerate(('thumb', 'index', 'middle', 'ring', 'little')):
            chain = [f'Bip01 {side} Finger{i}{suffix}' for suffix in ('', '1', '2')]
            if names.issuperset(chain):
                fingers[f'{digit}.{side}'] = chain
    aliases = {}
    for mesh in doc['meshes']:
        for name in mesh.get('extras', {}).get('targetNames', []):
            for prefix in ('AK_', 'AA_VI_'):
                if name.startswith(prefix):
                    _, _, alias = name[len(prefix):].partition('_')
                    if alias:
                        aliases[name] = alias
    eyes = ['Bip01 LEye', 'Bip01 REye']
    native = sorted(n for n in names if n.startswith('Bip01 '))
    return dict(
        fingers=fingers,
        eyes=eyes if names.issuperset(eyes) else None,
        eye_bones=[n for n in native if 'Eye' in n and 'brow' not in n and n not in eyes],
        mouth_bones=[n for n in native if any(k in n for k in ('Jaw', 'Tongue', 'lip', 'Lip', 'Mouth'))],
        aliases=aliases,
        exclusive_groups=EXCLUSIVE_GROUPS,
        full_prefixes=['AU_', 'HB_', 'SR_', '_Neutral'],
        in_place_clips=list(IN_PLACE_CLIPS) if family else [],
        height_m=1.4 if family.endswith('_child') else 1.75,
    )


def upgrade(source, out):
    if source.suffix.lower() != '.glb':
        raise ValueError('Expected a converted GLB')
    target = out / source.name
    if target.exists():
        raise FileExistsError(target)
    doc, blob, _ = load_asset(source)
    tag = doc['scenes'][0].get('extras', {}).get('il_teatrino', {})
    if (tag.get('schema'), tag.get('kind'), tag.get('skeleton'), tag.get('archetype')) != (
        1, 'canonical_humanoid', 'il_teatrino_humanoid_v1', 'rocketbox'
    ):
        raise ValueError(f'{source} is not a converted Rocketbox humanoid')
    tag['rig'] = rig_profile(doc, tag.get('family', ''))
    write_glb(target, doc, blob)
    return target


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--out', type=Path, required=True, help='Output directory for GLBs only. Keep external textures alongside them.')
    parser.add_argument('models', type=Path, nargs='+')
    args = parser.parse_args()
    for model in args.models:
        print(upgrade(model, args.out))
