# Release Process

This document describes the release process for Il Teatrino. It is intended for maintainers and advanced users who want to create official releases.

## Overview

Il Teatrino releases from validated source changes pushed to `main`:

1. **Release preparation PR to `main`**: Update the project version and dated changelog section
2. **Merge to `main`**: The release workflow runs for release-relevant source, build, and release files; documentation-only changes do not trigger it
3. **Automated CI/CD**: GitHub Actions validates the version and source, builds and verifies all platform bundles, then creates the matching `vX.Y.Z` tag and GitHub Release
4. **Manual verification**: Verify the published release assets, and [install one on a fresh runner](#fresh-runner-installation-evidence)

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
- [ ] User-visible changes from merged PRs are reviewed in `CHANGELOG.md`
- [ ] The release changelog section is dated and matches the tag/version
- [ ] Extension version and `Cargo.lock` are updated
- [ ] A dated changelog section exists for the version being tagged
- [ ] SDK pins in `jackdaw.toml` match the target Jackdaw version

### Version Bumping

Use the helper to update the extension version in `Cargo.toml`, then refresh and review `Cargo.lock`. Change `jackdaw.toml` only when upgrading the SDK:

```bash
scripts/bump-version.sh X.Y.Z
cargo check
```

To prepare a plain-text draft from commits since the latest tag, run `scripts/generate-changelog.sh`. You can pass a starting tag or commit explicitly when no prior tag exists. Review the output and place the useful changes under the release version's section in `CHANGELOG.md`; commit subjects are only a draft.

**Cargo.toml:**
```toml
[package]
version = "1.1.0"  # Update this
```

**jackdaw.toml:**
```toml
[jackdaw]
version = "0.20.2"  # Update if changing Jackdaw version
bevy = "0.20"       # Update if changing Bevy version
```

### Preparing release notes

Keep release text in `CHANGELOG.md`; do not maintain a separate `RELEASE-vX.Y.Z.md` copy. Regular feature PRs add concise user-visible entries under `[Unreleased]`. The release preparation PR moves the selected text into a versioned, dated heading that matches `Cargo.toml`:

```markdown
## [vX.Y.Z] - YYYY-MM-DD

### Added
- Describe user-visible changes.

### Fixed
- Describe user-visible fixes.
```

After that PR is merged to `main`, the release workflow derives `vX.Y.Z` from `Cargo.toml`, checks the dated changelog entry and confirms that the tag does not already exist. It copies the changelog body into the GitHub Release notes, and turns links that start with `docs/` into links to that tag. Checksum files and bundle details are generated from CI artifacts; do not paste unverified hashes into the changelog.

### Automatic Tag and Release

The release workflow runs only on pushes to `main` that touch source, build, or release files. It does not run for documentation-only pushes. If the version tag already exists, publication is skipped. For a new version, after preflight and all three platform builds pass, `gh release create` creates the `vX.Y.Z` tag at the validated main commit and publishes the bundles, checksums, metadata, and changelog-derived notes together. Do not push the tag manually.

### CI/CD Workflow

The release workflow (`.github/workflows/release.yml`) performs the following steps:

1. **Preflight**: Validates tag and runs tests
2. **Build**: Builds bundles for Linux, macOS, and Windows
3. **Publish**: Creates GitHub Release with artifacts

**Workflow overview:**
- Triggered on pushes to `main` when release-relevant files change; documentation-only changes are excluded
- Uses reusable workflows for each platform
- Requires `JACKDAW_PUBLISHER_SEED_BASE64` secret for signing. Its value is base64 encoding of exactly 32 Ed25519 seed bytes.
- The Apple Silicon macOS job uses the pinned Jackdaw 0.20.2 SDK archive and checksum in `build-macos.yml`
- Creates the matching version tag and GitHub Release after validation and all platform builds pass

The workflow only creates `release-metadata.json` after all three platform jobs upload bundles and matching checksums. It publishes nothing if a validation or platform build fails. Do not treat local placeholder files or an unrun workflow as evidence that a platform release is available.

### Platform-Specific Builds

Each platform has its own workflow:

- **build-linux.yml**: Uses ubuntu-24.04 runner
- **build-macos.yml**: Uses the Apple Silicon `macos-15` runner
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

# For release builds (uses the base64-encoded Ed25519 seed)
JACKDAW_PUBLISHER_SEED_BASE64="..." bash scripts/package.sh linux
```

The release secret is derived from the maintainer's `IL_TEATRINO_SECRET_KEY` value by hashing its UTF-8 bytes with SHA-256, then base64-encoding the 32-byte digest. For a local `.env` file, print the value with:

```bash
python3 - <<'PY'
import base64
import hashlib
from pathlib import Path

for line in Path('.env').read_text().splitlines():
    key, separator, value = line.partition('=')
    if separator and key.strip() == 'IL_TEATRINO_SECRET_KEY':
        value = value.strip()
        if len(value) >= 2 and value[0] == value[-1] and value[0] in ("'", '"'):
            value = value[1:-1]
        seed = hashlib.sha256(value.encode('utf-8')).digest()
        print(base64.b64encode(seed).decode('ascii'))
        break
else:
    raise SystemExit('IL_TEATRINO_SECRET_KEY was not found in .env')
PY
```

Put the printed value in `.env` as `JACKDAW_PUBLISHER_SEED_BASE64=<value>` and create a GitHub Actions repository secret with that same name and value.

Keep `IL_TEATRINO_SECRET_KEY` stable to preserve the publisher identity. Packaging converts the seed into the PKCS#8 format required by `jd extension pack`; it does not store the private key in the repository or release assets.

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

### Fresh-runner installation evidence

The release workflow verifies and installs each bundle on the runner that built it. This is a step of every release, and no task waits for it in the tracker. Collect separate evidence on a clean, disposable runner. Linux is required for now, and Windows and macOS are not:

1. Start a fresh runner or VM with the matching Jackdaw version and no local Il Teatrino build or installation.
2. Download the published bundle and its checksum file from the same GitHub Release. Verify the checksum and run `jd extension verify <bundle>`.
3. Install that exact bundle, run `jd extension list`, restart Jackdaw, and confirm the extension loads.
4. Record the runner OS, Jackdaw version, target, bundle SHA-256, verification output, and install result for the release.

Do not use the platform build job as fresh-runner evidence; its SDK setup and build state can hide installation problems.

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
      "sdk_abi": "jackdaw-0.20.2-bevy-0.20-rustc 1.99.0 (b940084d7 2026-09-28)",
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
- macOS: `jackdaw-aarch64-apple-darwin.zip`
- Windows: `jackdaw-x86_64-pc-windows-msvc.zip`

These checksums are stored as:
- Hardcoded URL and SHA-256 values in the platform workflow files

## Troubleshooting

### Build Failures

- **SDK mismatch**: Ensure the SDK version in `jackdaw.toml` matches the installed SDK
- **Target mismatch**: Ensure the target platform matches the runner
- **Dependency issues**: Run `jd doctor` to check for missing dependencies

### Signing Failures

- **Missing key**: Ensure `JACKDAW_PUBLISHER_SEED_BASE64` secret is set
- **Invalid key**: Verify the secret is base64 encoding of exactly 32 Ed25519 seed bytes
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
└── CHANGELOG.md             # Change history and source for GitHub Release notes
```
