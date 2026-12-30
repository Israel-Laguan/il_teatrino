# Canonicalization and its limits

## Measured behavior

The [v1 contract](../CANONICAL_SKELETON_V1.md) and crates/core/src/canonical.rs define 17 core bones. Coordinates are right-handed, +X toward the subject’s left, +Y up, +Z forward. Identity T-pose rotations use XYZW. Root translation uses hip units. Geometry and measured contact distances use metres.

Resolve names and ancestry before baking. tools/canonicalize/detect.rs recognizes VRM, Mixamo and Biped candidates. Reject ambiguous mappings before writing. normalize.rs uses a 0.0001 m bind tolerance. It transforms vertices and bind data together. controls.rs adds neutral controls above the native joints. motion.rs rebakes clips. The canonical RigProfile computes normalized inverse(parent frame) × canonical rotation × corrected rest frame. Absent bindings return None. Restore local transforms each frame to avoid compounding offsets.

The model RigProfile independently describes alias, finger and eye bindings. Capability reports can declare slots without proving a garment fits. Verify the actual inverse binds and mask only covered regions. A replacement body must drop obsolete socket children before Bevy spawns their pending assets. Gesture bends use degrees, eye angles radians. Gaze gives the neck 40% of a head turn. Hand contact uses the measured palm when available. See [integration notes](architecture.md).

## Future work only

Keep one semantic contract and a shared physical skeleton for continuous skin. Derive a capability table from the imported hierarchy, weights and metadata. Represent body, left and right hands and feet, eyes, jaw, face and equipment sockets independently. Permit separate detachable rigs only with explicit attachment transforms. Preserve model-specific dimensions for compact, massive, hunched, long-armed, short-legged and digitigrade builds.

Wings, tails, extra limbs or digits, claws, muzzles and heavy jaws require explicit new mappings. The fixed five-digit arrays and current humanoid checks cannot certify those rigs. Define per-module bindings in GLB metadata and layer arbitration before promising simultaneous controllers. Distinguish missing bones from missing metadata. Report ambiguity for optional Blender repair, then revalidate skin and motion. Verify Three.js and WASM consumers independently. General clip blending and separate face tracks remain destination design questions.
