# Development tools

The plugin inspects loaded models in Jackdaw. These optional tools prepare files offline. A converter translates a source rig into the [canonical skeleton and optional rig bindings](../docs/CANONICAL_SKELETON_V1.md#optional-rig-bindings). An optimizer can then package geometry, textures and animation clips. Source-specific joint names, morph aliases and clip conventions belong here.

Run Python modules from the repository root with `python3 -m tools.<group>.<module>`. This lets the tools share imports without installing a package or setting `PYTHONPATH`.

| Directory | Purpose | Guide |
| --- | --- | --- |
| [canonicalize](canonicalize/) | Retarget the reference suit, add canonical controls and rig metadata, and import motion | [Example avatar conversion](../docs/ROCKETBOX.md), [CMU](../docs/CMU.md) |
| [optimize](optimize/) | Build level-of-detail packages, textures and shared clips for the example avatars | [Offline conversion](../docs/ROCKETBOX_PIPELINE.md#offline-conversion) |
| [generators](generators/) | Generate canonical mannequins, garments and props | [Skeleton contract](../docs/CANONICAL_SKELETON_V1.md) |
| [rendering](rendering/) | Render comparison sheets using the Ragatta CLI | [Rocketbox comparisons](../docs/ROCKETBOX.md) |
| [experiments](experiments/) | Run Jackdaw labs, capture evidence and summarize benchmarks | [Silent acting](../docs/SILENT_ACTING.md) |
| [verification](verification/) | Check fixtures, generated packages and live editor behavior | [Running the checks](../README.md#running-the-checks) |

## Try from a clean checkout

With Python 3.12 or 3.13 in a virtual environment, run the fixture suite or view options for a specific importer.

```bash
python3 -m pip install -r tools/requirements-ci.txt
python3 -m unittest -v tools.verification.test_fixtures
python3 -m tools.canonicalize.import_rocketbox --help
python3 -m tools.optimize.rocketbox_pack --help
```

The example importer and packer above expect the Rocketbox release archives described in the [tutorial](../docs/ROCKETBOX.md). For older converted assets, see [upgrading existing GLBs](../docs/ROCKETBOX.md#upgrade-existing-glbs). For an existing GLB or glTF, the [Rust inspection example](../docs/PROJECT_MODELS.md#check-a-file) checks its humanoid metadata. General-purpose inspection, canonicalization and optimization are on the [roadmap](../tracker/BOARD.md#model-tools-roadmap).

## External workspace

[paths.py](paths.py) preserves the original demo layout. Several tools read or write `../demo-project`, editor checks use `../matrix-lab`, and standalone rendering expects the extension under `ragatta/input/jackdaw-explore/`. Check the relevant guide before generating assets. Full Rocketbox tests require converted models and motion files beyond the shipped fixtures.
