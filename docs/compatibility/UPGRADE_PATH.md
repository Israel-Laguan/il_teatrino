# Upgrade path

Before upgrading, save your project and note the Jackdaw target and full `sdk_abi` from `jd extension abi --json`. Install only a bundle whose target and ABI match those values. Follow the platform's checksum and signature steps in the [installation guide](../INSTALLATION.md).

To replace an existing build of the same extension version, close Jackdaw, run `jd extension uninstall il-teatrino`, install the replacement, and restart the editor. Keep a copy of the old bundle if you need to roll back.

Performance scores with grip paths use version 2 and are rejected by older builds. Preserve the original score before saving it from a newer build. The project has no published cross-version migration table beyond this note; check the release notes for each upgrade and test a copy of the project first.
