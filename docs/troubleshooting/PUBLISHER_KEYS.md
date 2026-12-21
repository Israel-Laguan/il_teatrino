# Publisher keys

Jackdaw signatures let an extension be associated with a publisher key. When the key is unknown, `jd extension install` may ask whether to trust it. `--trust-publisher` accepts the key for future updates; use it only after checking that the bundle came from the expected repository and release.

If a publisher key changes unexpectedly, stop and verify the release through a trusted channel before installing. Do not share a private publisher key or include it in a repository, issue, or support log. A locally generated key identifies your local build and is not the official project's release identity.

See the installation guide for the [signature and trust steps](INSTALLATION.md#install-a-prebuilt-bundle) and the [release process](../RELEASE_PROCESS.md) for maintainer key handling.
