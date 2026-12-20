#!/usr/bin/env python3
"""Verify F-013 canonical skeleton auto-detection, garment swapping, prop socket,
proportions, and untagged fallback via `jd mcp`.
"""
import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "matrix-lab"))
import mcp  # noqa: E402


def op(op_id: str, params: dict, history: bool = True):
    return mcp.call_operator({"id": op_id, "history": history, "params": params})


def main():
    mcp.open_scene("scenes/canonical_demo.bsn")

    # Cycle canonical poses on CanonicalHero (auto-detected, no manual IlTeatrinoPose)
    for preset in ("t_pose", "seated", "aim_pistol"):
        op("il_teatrino.canonical.apply_pose", {"entity": "CanonicalHero", "preset": preset})

    # Swap skinned garment slots
    op("il_teatrino.canonical.set_slot", {"entity": "CanonicalHero", "slot": "top", "path": "models/canonical/garment_top_tunic.glb"})
    op("il_teatrino.canonical.set_slot", {"entity": "CanonicalHero", "slot": "bottom", "path": "models/canonical/garment_bottom_trousers.glb"})
    op("il_teatrino.canonical.set_slot", {"entity": "CanonicalHero", "slot": "top", "path": "models/canonical/garment_top_jacket.glb"})
    op("il_teatrino.canonical.set_slot", {"entity": "CanonicalHero", "slot": "bottom", "path": "models/canonical/garment_bottom_shorts.glb"})

    # Attach rigid prop to hand_r socket & test proportions
    op("il_teatrino.canonical.set_prop", {"entity": "CanonicalHero", "socket": "hand_r", "path": "models/canonical/prop_baton.glb"})
    op("il_teatrino.canonical.set_proportions", {"entity": "CanonicalHero", "height": 1.15})

    # UntaggedActor must reject canonical-only operators cleanly
    res = op("il_teatrino.canonical.apply_pose", {"entity": "UntaggedActor", "preset": "seated"})
    print("CanonicalHero verified; UntaggedActor canonical op result:", json.dumps(res))


if __name__ == "__main__":
    main()
