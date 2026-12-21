"""Paths shared by the standalone checkout and the original demo workspace."""
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
WORKSPACE = REPO_ROOT.parent
DEMO_PROJECT = WORKSPACE / "demo-project"
# The original extension lived under ragatta/input/jackdaw-explore/.
RAGATTA_ROOT = WORKSPACE.parent.parent
