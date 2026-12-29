# Applying transfers

All packages use Il Teatrino 6309cab4e6bf47d47ec596f73392b9c1f7658693 and target scene-cli 1668a5e1d1a165e1baa7cbc9a555ffe9bfcd602b. Preserve the Il Teatrino and Ragatta contributor notices, repository LICENSE and scene-cli NOTICE. The source manifests specify MIT OR Apache-2.0. Retain file-specific credits and review third-party terms. No model assets are bundled.

In a clean disposable clone at the target SHA, set P to this directory’s absolute path. The patches are independent. They add no dependencies. Review later main changes before reusing them.

```sh
git apply --check "$P/palm.patch"
git apply "$P/palm.patch"
cargo test --locked -p il_teatrino_model
git apply --check "$P/acting.patch"
git apply "$P/acting.patch"
cargo test --locked -p ragatta-core
cargo fmt --all --check
```

Both patches are APPLIES_AND_TESTED at the recorded revision. Only the affected suites were tested. Neither patch wires runtime consumers. The palm patch adds an optional-field regression. The acting patch adds seven files including the nested grasp module and extends exports while retaining playback.

All .diff files are REFERENCE_DIFF snapshots relative to an empty tree. Read them separately. They share supporting files and cannot be stacked or applied to scene-cli. Use git apply in a new empty scratch directory to inspect a package. Resolve workspace context and lockfiles from the source revision. Follow [the dependency map](../dependency-map.md) and each draft for required adaptation and testing.
