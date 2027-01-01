# Il Teatrino migration status

Il Teatrino remains a working reference. The intended successor for both Il Teatrino and Ragatta is [scene-cli](https://github.com/Israel-Laguan/scene-cli). Phase 1 preserved behavior for a later port.

**The port is done.** The [audit in scene-cli](https://github.com/Israel-Laguan/scene-cli/blob/main/docs/migration-audit.md) gives each of the 218 records an outcome. Il Teatrino is not archived: it is in [maintenance](../../CONTRIBUTING.md#project-status) as the extension for Jackdaw. The documents in this folder describe the state before the port.

## Start here

1. Read the [handoff](handoff.md) or load [handoff.json](handoff.json). Follow [the dependency order](dependency-map.md).
2. Confirm the [pinned revisions](baseline.md) and [destination differences](destination-comparison.md). Inspect [the capability register](feature-inventory.md) and [symbol index](feature-inventory.json). IDs identify independently reviewable behaviors or supporting implementations. Several behaviors can share a source file. Counts include verification and reference scripts.
3. Review [existing algorithms](architecture.md), [canonicalization limits](canonicalization.md), [assets](asset-manifest.json) and [demo checkpoints](demo-scenes.md). See [external verification](external-verification.md) for the recovered demo assets and remaining live checks.
4. Follow [patch instructions](patches/README.md) and [regression checks](regression-matrix.md). Complete the [retirement checklist](retirement-checklist.md) before archival.

## Reproduce the preservation checks

From the repository root with Python 3 and stable Rust installed, run the following commands. The first validates links, manifests, hashes, scores and ordering. The second also replays solver observations. The final commands exercise portable, offline and extension behavior.

```sh
python3 docs/migration/verify.py
python3 docs/migration/verify.py --solvers
cargo test --locked -p core -p il_teatrino_model
cargo test --locked --manifest-path tools/Cargo.toml
cargo test --locked
```

## Pending before the port

The receiving project needed palm metadata, hand and gaze solvers, model conversion, browser tools, generated anatomy, score evaluation, contact integration, scene translation and capture checks. The 14 issue drafts in this folder covered those changes and the editor and verification references.

## Check the pinned Git trees and transfers

Run `python3 docs/migration/verify_transfers.py /path/to/scene-cli` from the source root with both repositories' pinned commits available locally. This reads committed objects, checks the historical copy against both pins, applies the direct patches to a temporary index and reconstructs each reference snapshot separately. It leaves both working trees alone. Use the [patch instructions](patches/README.md) for build and runtime checks.
