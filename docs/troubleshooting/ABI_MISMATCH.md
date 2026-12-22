# ABI or target mismatch

An extension bundle is built for a particular Jackdaw SDK ABI and operating-system target. A matching Jackdaw version number alone is not enough.

1. Run `jd extension abi --json` using the same `jd` executable that launches your editor.
2. Check the reported `sdk_abi` and `target` against the bundle manifest or the release metadata attached to the release you downloaded.
3. Confirm that the bundle was built for the same operating system and architecture. Linux GNU, Windows MSVC, and Apple Silicon macOS bundles cannot be interchanged.
4. If either value differs, obtain a matching release or use a project revision whose SDK dependency pin matches your editor before building from source. This checkout pins Jackdaw 0.20.2 and cannot automatically target another SDK version.

Do not rename a bundle to make its target appear to match. See [ABI compatibility](../ABI_COMPATIBILITY.md) and the [compatibility matrix](../COMPATIBILITY_MATRIX.md).
