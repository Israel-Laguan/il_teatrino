# Il Teatrino v0.6.0

**Release Date:** See the published GitHub Release.

Il Teatrino v0.6.0 adds filmmaking controls, platform build workflows, and installation documentation. A tag build publishes release assets only after every configured platform passes build, bundle verification, checksum generation, and a fresh-runner install check.

## What's New

### CI/CD Pipeline (F-027)
- Added GitHub Actions workflows for automated builds on Linux, macOS, and Windows
- Implemented platform-specific build scripts for reliable cross-platform compilation
- Set up automated release workflow triggered by version tags
- Added bundle verification and packaging automation

### Installation Documentation (F-028)
- Created comprehensive main installation guide with both pre-built and source build paths
- Added platform-specific installation guides for Windows, macOS, and Linux
- Each platform guide includes:
  - Prerequisites and system requirements
  - Step-by-step installation instructions
  - Verification procedures
  - Troubleshooting tips
- Added quick start guide for new users

### Release Automation (F-029)
- Tag-triggered GitHub Release creation after all platform build and verification jobs succeed
- Added release metadata generation
- Implemented checksum verification for all bundles
- Created release process documentation

## Features

### Cut Management
- Create cuts from the current camera view
- Record start, mid, and end positions
- Preview cuts in the viewport
- 120-frame default cut duration

### Character Direction
- Canonical humanoid controls
- Compatible with Rocketbox v2 models
- Support for custom rigs with proper metadata

### Performance Controls
- Facial channels and visemes
- Gaze and eye control
- Hand gestures and prop grips

### Post-Processing
- Apply post-processing presets
- Capture shots with provenance

### MCP Interface
- Remote control via Jackdaw's MCP interface
- Full operator access for filmmaking workflows

## Bug Fixes

- Fixed rig discovery and validation
- Improved error handling for incompatible models
- Resolved build issues on various platforms

## Known Issues

- Apple Silicon (M1/M2/M3) macOS support requires separate SDK and editor build (not included in v0.6.0)
- Some advanced character features require specific rig metadata
- Motion capture features are experimental

## Compatibility

| Component | Version |
|-----------|---------|
| Jackdaw | 0.20.2 |
| Bevy | 0.20 |
| Rust | 1.99.0 |

### Supported Platforms

| Platform | Target | Status |
|----------|--------|--------|
| Linux x64 | x86_64-unknown-linux-gnu | Release workflow target; check the published release for verified assets |
| Windows x64 | x86_64-pc-windows-msvc | Release workflow target; check the published release for verified assets |
| Intel macOS | x86_64-apple-darwin | Release workflow target; requires the matching Intel SDK and verified release assets |
| Apple Silicon | aarch64-apple-darwin | ❌ Not yet supported |

## Installation

### Quick Install (Pre-built)

Download the appropriate bundle and checksum from the published GitHub Release, then follow the [installation guide](docs/INSTALLATION.md). The workflow attaches bundles and generated metadata only after all platform jobs succeed.

For Linux:
```bash
# After downloading il-teatrino-0.6.0-x86_64-unknown-linux-gnu.jdext and checksums-linux.txt
sha256sum -c checksums-linux.txt
jd extension verify ./il-teatrino-0.6.0-x86_64-unknown-linux-gnu.jdext
jd extension install ./il-teatrino-0.6.0-x86_64-unknown-linux-gnu.jdext --trust-publisher
```

### Build from Source

See the [installation guide](docs/INSTALLATION.md) for complete build instructions.

```bash
git clone https://github.com/Israel-Laguan/il_teatrino.git
cd il_teatrino
git checkout v0.6.0
jd extension keygen  # Once per publisher, skip if a key already exists
jd build
jd extension pack
```

## Checksums

| Platform | Filename | SHA-256 |
|----------|----------|---------|
| Linux | il-teatrino-0.6.0-x86_64-unknown-linux-gnu.jdext | See `checksums-linux.txt` attached to the published release |
| Windows | il-teatrino-0.6.0-x86_64-pc-windows-msvc.jdext | See `checksums-windows.txt` attached to the published release |
| Intel macOS | il-teatrino-0.6.0-x86_64-apple-darwin.jdext | See `checksums-macos.txt` attached to the published release |

## Release assets

After a successful tag build, the GitHub Release contains the three platform bundles, matching checksum files, and generated `release-metadata.json`. CI creates these files under the ignored `dist/` directory; bundles, checksums, and release metadata are not committed to the source repository. Confirm the asset list on the published release before following the install instructions.

## Documentation
- [Installation Guide](docs/INSTALLATION.md)
- [Quick Start](docs/QUICK_START.md)
- [Platform Guides](docs/install/)
- [MCP Tools](docs/MCP_TOOLS.md)
- [Release Process](docs/RELEASE_PROCESS.md)

## Verification

The release workflow builds each bundle with the pinned Jackdaw 0.20.2 SDK, signs and verifies it, calculates SHA-256, then installs it on a fresh platform runner. Consult that workflow run for the evidence associated with a published release.

## Upgrading

From v0.5.x or earlier:
1. Uninstall the old version: `jd extension uninstall il-teatrino`
2. Install the new version as described above
3. Restart Jackdaw

## Support

- **Documentation**: [GitHub Wiki](https://github.com/Israel-Laguan/il_teatrino/wiki) (coming soon)
- **Issues**: [GitHub Issues](https://github.com/Israel-Laguan/il_teatrino/issues)
- **Discussions**: [GitHub Discussions](https://github.com/Israel-Laguan/il_teatrino/discussions)

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for contribution guidelines.

## License

Il Teatrino is licensed under **MIT OR Apache-2.0**.

---

*This release includes contributions from the Il Teatrino development team and community contributors.*
