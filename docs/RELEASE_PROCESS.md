# Release Process

This document describes the release process for Il Teatrino. It is intended for maintainers and advanced users who want to create official releases.

## Overview

Il Teatrino uses a semi-automated release process:

1. **Manual preparation**: Draft the changelog, update the project version, and create release notes
2. **Tag the release**: Push a git tag `vX.Y.Z`
3. **Automated CI/CD**: GitHub Actions builds, signs, and publishes bundles
4. **Manual verification**: Verify the release artifacts and update documentation

## Prerequisites

- GitHub repository write access
- Jackdaw publisher signing key (base64-encoded)
- GitHub CLI (`gh`) installed and authenticated
- All release scripts and workflows in place

## Release Checklist

### Before Creating a Release

- [ ] All acceptance criteria from the milestone are met
- [ ] All tests pass in CI
- [ ] Code is properly formatted and passes Clippy
- [ ] Documentation is up to date
- [ ] CHANGELOG.md is updated with all changes since last release
- [ ] Extension version and `Cargo.lock` are updated
- [ ] Release notes (`RELEASE-vX.Y.Z.md`) are created
- [ ] SDK pins in `jackdaw.toml` match the target Jackdaw version

### Version Bumping

Use the helper to update the extension version in `Cargo.toml`, then refresh and review `Cargo.lock`. Change `jackdaw.toml` only when upgrading the SDK:

```bash
scripts/bump-version.sh X.Y.Z
cargo check
```

To prepare a plain-text draft from commits since the latest tag, run `scripts/generate-changelog.sh`. You can pass a starting tag or commit explicitly when no prior tag exists. Review and edit the output before adding it to `CHANGELOG.md` and the release notes; commit subjects are only a draft.

**Cargo.toml:**
```toml
[package]
version = "0.6.0"  # Update this
```

**jackdaw.toml:**
```toml
[jackdaw]
version = "0.20.2"  # Update if changing Jackdaw version
bevy = "0.20"       # Update if changing Bevy version
```

### Creating Release Notes

Create a file `RELEASE-vX.Y.Z.md` at the repository root:

```markdown
# Il Teatrino vX.Y.Z

**Release Date:** YYYY-MM-DD

## What's New

- Feature 1 description
- Feature 2 description

## Bug Fixes

- Bug fix 1 description
- Bug fix 2 description

## Known Issues

- Known issue 1
- Known issue 2

## Compatibility

- Jackdaw: X.Y.Z
- Bevy: X.Y
- Target platforms: x86_64-unknown-linux-gnu, x86_64-pc-windows-msvc, x86_64-apple-darwin

## Checksums

| Platform | Filename | SHA-256 |
|----------|----------|---------|
| Linux | il-teatrino-X.Y.Z-x86_64-unknown-linux-gnu.jdext | `sha256sum` |
| Windows | il-teatrino-X.Y.Z-x86_64-pc-windows-msvc.jdext | `sha256sum` |
| macOS | il-teatrino-X.Y.Z-x86_64-apple-darwin.jdext | `sha256sum` |
```

The pipeline publishes checksum files as release assets. It does not replace values in the release notes. Refer to those assets instead of inserting unverified hashes.

### Creating the Release Tag

```bash
# Ensure all changes are committed
git add .
git commit -m "Prepare release vX.Y.Z"

# Create and push the tag
git tag -a vX.Y.Z -m "Release vX.Y.Z"
git push origin vX.Y.Z
```

The CI/CD pipeline will automatically:
1. Validate the tag matches the version in Cargo.toml
2. Build bundles for all three platforms
3. Run verification tests
4. Create a GitHub Release with all artifacts

### CI/CD Workflow

The release workflow (`.github/workflows/release.yml`) performs the following steps:

1. **Preflight**: Validates tag and runs tests
2. **Build**: Builds bundles for Linux, macOS, and Windows
3. **Publish**: Creates GitHub Release with artifacts

**Workflow overview:**
- Triggered on tag push (`v*`) or manual dispatch
- Uses reusable workflows for each platform
- Requires `JACKDAW_PUBLISHER_KEY_BASE64` secret for signing
- The Intel macOS job also requires `JACKDAW_MACOS_INTEL_URL` and `JACKDAW_MACOS_INTEL_SHA256` repository variables for the matching SDK archive
- Uploads artifacts as GitHub Release assets

The workflow only creates `release-metadata.json` after all three platform jobs upload bundles and matching checksums. A manually dispatched run builds and verifies artifacts without publishing a release. Do not treat local placeholder files or an unrun workflow as evidence that a platform release is available.

### Platform-Specific Builds

Each platform has its own workflow:

- **build-linux.yml**: Uses ubuntu-24.04 runner
- **build-macos.yml**: Uses macos-15-intel runner
- **build-windows.yml**: Uses windows-2025 runner

All workflows use the composite action `.github/actions/build-extension` which:
1. Builds the Rust release tool
2. Installs the pinned Jackdaw SDK
3. Builds the extension
4. Signs and verifies the bundle
5. Uploads artifacts

### Manual Build Scripts

For local testing or development, use the build scripts:

**Linux:**
```bash
bash scripts/build-linux.sh
```

**macOS:**
```bash
bash scripts/build-macos.sh
```

**Windows:**
```powershell
.\scripts\build-windows.ps1
```

### Packaging Script

The `package.sh` script signs and packages a built extension:

```bash
# For test builds (generates a new key)
bash scripts/package.sh linux --test-key

# For release builds (uses the publisher key)
JACKDAW_PUBLISHER_KEY_BASE64="..." bash scripts/package.sh linux
```

### Verification Script

The `verify-bundle.sh` script verifies a bundle:

```bash
# Basic verification
bash scripts/verify-bundle.sh linux

# Verification with installation (use on disposable runners)
bash scripts/verify-bundle.sh linux --install
```

## Post-Release Tasks

After the CI/CD pipeline completes:

1. **Verify the release**: Check that all artifacts are present and correct
2. **Update documentation**: Ensure all version references are updated
3. **Update links**: Update download links in README and documentation
4. **Announce the release**: Post release notes in discussions, social media, etc.
5. **Monitor feedback**: Watch for issues reported by users

### Verifying Release Artifacts

For each platform bundle:

```bash
# Verify checksum
sha256sum -c checksums-<platform>.txt

# Verify bundle signature
jd extension verify il-teatrino-X.Y.Z-<target>.jdext

# Compare the ABI with release metadata attached to the release
jd extension abi --json
```

### Release Metadata

The CI/CD pipeline generates `release-metadata.json` after successful platform builds, checksum checks, and publisher-key consistency checks. It contains:

```json
{
  "version": "X.Y.Z",
  "jackdaw": "0.20.2",
  "bevy": "0.20",
  "commit": "abc123...",
  "bundles": {
    "linux": {
      "file": "il-teatrino-X.Y.Z-x86_64-unknown-linux-gnu.jdext",
      "sha256": "...",
      "target": "x86_64-unknown-linux-gnu",
      "sdk_abi": "0.20.2",
      "publisher_key": "..."
    },
    "macos": { ... },
    "windows": { ... }
  }
}
```

## Hotfix Releases

For critical bug fixes that require an immediate release:

1. Create a hotfix branch from the latest release tag:
   ```bash
   git checkout -b hotfix/X.Y.Z <previous-release-tag>
   ```

2. Cherry-pick or make the necessary fixes

3. Update version to `X.Y.Z` (patch version bump)

4. Follow the normal release process

5. After release, merge the hotfix branch to main:
   ```bash
   git checkout main
   git merge hotfix/X.Y.Z
   ```

## SDK Management

When upgrading to a new Jackdaw version:

1. Update the SDK version in `jackdaw.toml`
2. Update the jackdaw_extension dependency in `Cargo.toml`
3. Update the SDK archive checksums in the CI/CD workflows
4. Test the build process thoroughly
5. Update documentation with new version requirements

### SDK Archive Checksums

The CI/CD workflows require the SHA-256 checksums for SDK archives:

- Linux: `jackdaw-x86_64-unknown-linux-gnu.tar.zst`
- macOS: `jackdaw-x86_64-apple-darwin.tar.zst` or `.zip`
- Windows: `jackdaw-x86_64-pc-windows-msvc.zip`

These checksums are stored as:
- GitHub Actions variables for macOS (JACKDAW_MACOS_INTEL_URL, JACKDAW_MACOS_INTEL_SHA256)
- Hardcoded in workflow files for Linux and Windows

## Troubleshooting

### Build Failures

- **SDK mismatch**: Ensure the SDK version in `jackdaw.toml` matches the installed SDK
- **Target mismatch**: Ensure the target platform matches the runner
- **Dependency issues**: Run `jd doctor` to check for missing dependencies

### Signing Failures

- **Missing key**: Ensure `JACKDAW_PUBLISHER_KEY_BASE64` secret is set
- **Invalid key**: Verify the key is the correct base64-encoded PKCS#8 key
- **Key mismatch**: All bundles must be signed with the same publisher key

### CI/CD Issues

- **Workflow syntax errors**: Validate YAML files with a YAML linter
- **Runner issues**: Check GitHub Actions runner availability
- **Permission issues**: Ensure the workflow has necessary permissions

## Security Considerations

- **Publisher key**: Keep the private signing key secret at all times
- **Release verification**: Always verify checksums and signatures before using bundles
- **CI/CD secrets**: Rotate secrets regularly and limit access
- **Code review**: All changes to release workflows should be carefully reviewed

## Repository Structure for Releases

```
.
├── .github/workflows/
│   ├── release.yml          # Main release workflow
│   ├── build-linux.yml      # Linux build config
│   ├── build-macos.yml      # macOS build config
│   ├── build-windows.yml    # Windows build config
│   └── ci.yml               # Continuous integration
├── scripts/
│   ├── build-linux.sh       # Linux build script
│   ├── build-macos.sh       # macOS build script
│   ├── build-windows.ps1    # Windows build script
│   ├── package.sh           # Packaging script
│   ├── verify-bundle.sh     # Bundle verification
│   └── release/main.rs      # Release automation (in tools/)
├── dist/                    # Distribution files (generated)
│   ├── *.jdext              # Extension bundles
│   ├── checksums-*.txt      # Checksum files
│   └── release-metadata.json
├── RELEASE-vX.Y.Z.md        # Release notes
└── CHANGELOG.md             # Change history
```
