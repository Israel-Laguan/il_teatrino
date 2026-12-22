# Extension bundles

[Build the native extension](BUILDING.md) on Linux x64, Apple Silicon macOS or Windows x64. Substitute `macos` or `windows` for `linux` below as appropriate.

```bash
bash scripts/sign-bundle.sh linux --test-key
bash scripts/verify-bundle.sh linux
```

Test signing generates a disposable publisher key. The scripts produce a signed `dist/il-teatrino-<version>-<target>.jdext` and `dist/checksums-<platform>.txt`. Verification checks Jackdaw's signature result, package ID, version, target, exact running SDK ABI and SHA-256. Use `--install` only in an isolated profile or disposable runner because it installs native code and trusts the publisher.

The manual [build workflow](../.github/workflows/build-extension.yml) uses test keys and retains artifacts for seven days. The existing [release trigger](../.github/workflows/release.yml) checks the version and changelog on relevant pushes to main. For a new version it calls the same builds with the repository secret `JACKDAW_PUBLISHER_SEED_BASE64`, a base64-encoded 32-byte Ed25519 seed. Keep this seed out of the repository. Signing uses Jackdaw's pack command with a temporary PKCS#8 key.

Each platform verifies its pinned SDK archive, builds, signs and smoke-installs its own bundle. The [publication workflow](../.github/workflows/release-extension.yml) checks matching publisher keys and checksums, then publishes the three bundles, checksums and `release-metadata.json` with the tag. Match the target and SDK ABI from that metadata to `jd extension abi`. See the [release process](RELEASE_PROCESS.md) for version changes.
