# Upgrade path

Before upgrading, save your project and note the Jackdaw target and full `sdk_abi` from `jd extension abi --json`. Install only a bundle whose target and ABI match those values. Follow the platform's checksum and signature steps in the [installation guide](../INSTALLATION.md).

To replace an installed version or build, close Jackdaw, run `jd extension uninstall il-teatrino`, install the replacement, and restart the editor. Keep a copy of the old bundle if you need to roll back.

## From 1.0.0 to 1.1.0

Both versions need Jackdaw 0.20.2, so the editor stays as it is.

1. Copy your project. Version 1.0.0 cannot read scenes and scores that 1.1.0 has saved.
2. Replace the extension as above, and restart the editor.
3. Open each scene. It moves to [settings per cut](../CUTS.md) as one undo step, and counts as changed. It looks the same, except for hands on held props.
4. Save it when you are happy with it.

Existing scores keep their version until you add something that needs a newer one. Scores with grip paths need at least version 2, and new scores start at version 3. Version 1.0.0 refuses version 3.

Mannequins that you generated before keep their look. [Run the generator again](../CANONICAL_SKELETON_V1.md) for the new ones. The [changelog](../../CHANGELOG.md) lists every other change.

Check the release notes for each upgrade, and test a copy of the project first.
