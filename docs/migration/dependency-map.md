# Transfer order

Follow the prerequisites first. Names refer to handoff units. Each draft includes the relevant source symbols and test entry points.

Unit | Depends on | Target | Integration inputs
---|---|---|---
[palm](issues/palm.md) | baseline | crates/model/src/rig.rs | synthetic rig tags
[acting](issues/acting.md) | baseline | crates/ragatta-core/src | synthetic shapes and joints
[import](issues/import.md) | palm | crates/model-tools (new) | GLB pair in tests/assets
[motion](issues/motion.md) | import | tools/import (new) | Rocketbox and CMU
[optimize](issues/optimize.md) | import motion | crates/model-tools/optimize | GLBs, KTX and meshoptimizer
[web](issues/web.md) | import optimize | browser (new) | browser test buffers
[bodies](issues/bodies.md) | palm | tools/generators | generated catalog
[assembly](issues/assembly.md) | bodies | crates/ragatta-runtime/src/studio/assembly.rs | generated catalog and compatible garments
[score](issues/score.md) | acting | crates/ragatta-core/src/performance.rs (new) and runtime bindings | old_scores.json, demo actors
[contact](issues/contact.md) | acting palm score assembly | crates/ragatta-runtime/src/studio/rig.rs | phone and baton, skinned hands
[stage](issues/stage.md) | assembly score | crates/ragatta-runtime/src/studio and ragatta-api | demo-project
[capture](issues/capture.md) | stage contact | crates/ragatta-capture | Jackdaw workspace and capture device
[editor](issues/editor.md) | stage | crates/ragatta-api and ragatta-cli | Jackdaw workspace
[verification](issues/verification.md) | capture editor web motion | tests/migration and tools/verification | all demo assets

The root lockfile governs native runtime builds. Use tools/Cargo.lock for model_tools, glTF, image and meshopt dependencies. Follow tools/requirements.txt for generators and browser/package-lock.json for browser tools. The two direct patches use existing dependencies. External workspaces resolve through tools/paths.py. Set JACKDAW_WORKSPACE explicitly to avoid the legacy sibling-directory fallback.
