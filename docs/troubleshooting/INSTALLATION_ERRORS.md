# Installation errors

Work through the checks in order and stop if one fails:

1. Confirm the filename and target match your editor with `jd extension abi --json`.
2. For a release bundle, download it and its checksum file from the same release and run the platform's SHA-256 check. If there is no matching release asset because this is a local build, skip the release download and checksum check and continue with the local bundle.
3. Run `jd extension verify <bundle>`. If verification fails, do not bypass it; obtain the file again from the official release or build from source.
4. If the publisher is unknown, verify the release source and key before accepting it. See [Publisher keys](PUBLISHER_KEYS.md).
5. If install reports a version conflict, close Jackdaw, uninstall the existing extension with `jd extension uninstall il-teatrino`, then install the intended bundle.
6. Run `jd extension list` and restart Jackdaw after installation.

If the bundle is missing from the release, use the source path in [Installation](../INSTALLATION.md). Do not use a similarly named file from another target.
