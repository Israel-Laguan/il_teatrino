# Upgrade path

Before upgrading, save your project and note the Jackdaw target and full `sdk_abi` from `jd extension abi --json`. Install only a bundle whose target and ABI match those values. Follow the platform's checksum and signature steps in the [installation guide](../INSTALLATION.md).

To replace an installed version or build, close Jackdaw, run `jd extension uninstall il-teatrino`, install the replacement, and restart the editor. Keep a copy of the old bundle if you need to roll back.

## From 1.1.0 to 1.1.1

Replace the extension as above, and restart the editor. Only photos and the export of frames change: they no longer stop without a reason, and the export is faster. Scenes, scores and pictures stay the same, and you can go back to 1.1.0 without losing anything.

## From 1.0.0 to 1.1.0

These steps are the same if you go to 1.1.1 at once.

Both versions need Jackdaw 0.20.2, so the editor stays as it is.

1. Copy your project. Version 1.0.0 cannot read the new settings of scenes that 1.1.0 has saved, or scores of version 3.
2. Replace the extension as above, and restart the editor.
3. Open each scene. If it has actors, lights or materials with settings for a cut, they move to [settings per cut](../CUTS.md) as one undo step, and the scene counts as changed. Other scenes open as they are.
4. Compare it with the list below, and save it when you are happy with it.

A scene looks the same, except for these cases:

- Hands on held props move, because palm and fingers meet the prop now.
- In scenes with several mannequins, each shows its own face. Some stood still before, or showed the face of another one.
- Faces of models whose [shape names](../CANONICAL_SKELETON_V1.md#optional-rig-bindings) are recognized now play channels that had no effect before.
- In captures, single pixels can differ where two surfaces have the same depth. See [what was measured](../VERIFICATION.md#determinism).

Existing scores keep their version until you add something that needs a newer one, and new scores start at version 3, which version 1.0.0 refuses. A score of version 1 with a grip becomes version 2 when you edit, copy or export it, even if you add nothing new.

Mannequins that you generated before keep their look. [Run the generator again](../CANONICAL_SKELETON_V1.md) for the new ones. The [changelog](../../CHANGELOG.md) lists every other change.

Check the release notes for each upgrade, and test a copy of the project first.
