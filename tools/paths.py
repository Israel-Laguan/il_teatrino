"""Paths shared by the standalone checkout and the original demo workspace.

RAGATTA_ROOT points at a Ragatta checkout. JACKDAW_WORKSPACE points at the folder holding its Jackdaw
release, demo-project and matrix-lab, and defaults to input/jackdaw-explore inside that checkout.
"""
import os
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
if 'JACKDAW_WORKSPACE' in os.environ:
    WORKSPACE = Path(os.environ['JACKDAW_WORKSPACE']).resolve()
elif 'RAGATTA_ROOT' in os.environ:
    WORKSPACE = Path(os.environ['RAGATTA_ROOT']).resolve() / 'input/jackdaw-explore'
else:
    # The original extension lived under ragatta/input/jackdaw-explore/.
    WORKSPACE = REPO_ROOT.parent
RAGATTA_ROOT = Path(os.environ['RAGATTA_ROOT']).resolve() if 'RAGATTA_ROOT' in os.environ else WORKSPACE.parent.parent
DEMO_PROJECT = WORKSPACE / "demo-project"
JACKDAW_HOME = Path(os.environ.get('JACKDAW_HOME', WORKSPACE / 'release/jackdaw-x86_64-unknown-linux-gnu')).resolve()
