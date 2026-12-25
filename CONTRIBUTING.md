# Contributing to Il Teatrino

Thank you for your interest in contributing to Il Teatrino! This document outlines how to contribute to the project.

## Getting Started

1. **Fork the repository** on GitHub
2. **Clone your fork** locally
3. **Set up the development environment** (see below)
4. **Create a feature branch** for your changes
5. **Submit a Pull Request** to the main repository

## Development Environment

For Cargo-only development, follow [development setup](docs/DEVELOPMENT.md) and run `bash scripts/setup.sh`. Include the workspace tests for changes to core or capture. Use [native bundle checks](docs/EXTENSION_BUILD.md) with a disposable key for packaging changes.

### Prerequisites for SDK builds

- Jackdaw 0.20.2 with matching SDK
- Rust 1.99.0 (or the version specified in your SDK's `toolchain.txt`)
- Platform-specific build tools (see platform guides in [docs/install/](docs/install/))

### Setup

```bash
# Clone the repository
git clone https://github.com/Israel-Laguan/il_teatrino.git
cd il_teatrino

# Install Rust toolchain matching your SDK
rustup toolchain install 1.99.0 --profile minimal

# Run the doctor to check your setup
jd doctor

# Build the extension
jd build
```

## Code Style

### Rust Formatting

All Rust code should be formatted with rustfmt:

```bash
cargo fmt --all --check
```

### Clippy Lints

All code must pass Clippy with warnings as errors:

```bash
cargo clippy --locked --workspace --all-targets -- -D warnings
```

### Documentation

- All public items should have documentation comments
- Documentation should follow Rustdoc conventions
- Examples should be provided where helpful

## Testing

### Unit Tests

```bash
cargo test --locked --all-targets
cargo test --locked --doc
```

### Standalone Tools Tests

The portable tests can be run without a full Jackdaw setup:

```bash
cargo test --manifest-path tools/Cargo.toml --locked --test fixtures --test models
cargo fmt --manifest-path tools/Cargo.toml --all --check
cargo clippy --manifest-path tools/Cargo.toml --locked --all-targets -- -D warnings
```

### Integration Tests

Inspect the included models:

```bash
cargo run --manifest-path tools/Cargo.toml --locked --bin inspect -- tests/assets/models/*/*/*.glb
```

All included models should report `canonical humanoid v1`.

## Building Extensions

### Development Build

```bash
jd build
```

This builds against the editor's SDK and outputs to `.jackdaw/`.

### Packaging

```bash
# Generate a publisher key (only once per publisher)
jd extension keygen

# Build and package
jd build
jd extension pack
```

The `pack` command prints the generated `.jdext` path.

## Releasing

See [RELEASE_PROCESS.md](docs/RELEASE_PROCESS.md) for detailed release instructions.

### Version Bumping

1. Run `scripts/bump-version.sh X.Y.Z` to update `Cargo.toml`
2. Update `Cargo.lock` with `cargo check`
3. Update `jackdaw.toml` and SDK pins only if upgrading Jackdaw
4. Add the release notes under a dated `## [vX.Y.Z] - YYYY-MM-DD` heading in `CHANGELOG.md`
5. Open a pull request targeting `main` and merge after review and CI pass. The release workflow creates the matching `vX.Y.Z` tag.

### GitHub Releases

Releases are automatically created when a release-relevant change reaches `main` with a new version. Existing version tags skip publication. The workflow:

1. Validates the tag matches Cargo.toml and a dated changelog section
2. Builds, signs, verifies, and install-checks bundles for all configured platforms
3. Generates checksums and release metadata from the verified bundles
4. Copies the matching changelog section into GitHub Release notes and publishes all artifacts

## Pull Request Guidelines

1. **Atomic commits**: Each commit should represent a single logical change
2. **Descriptive messages**: Use clear, descriptive commit messages
3. **Reference issues**: Link to any related issues or discussions
4. **Include tests**: Add tests for new functionality or bug fixes
5. **Update documentation**: Update relevant documentation for your changes
6. **Follow the checklist**: Complete all items in the PR template
7. **Update the changelog**: Add concise user-visible changes under `[Unreleased]` in `CHANGELOG.md`; release preparation moves them into the dated version section used for GitHub Release notes.

### PR Template Checklist

- [ ] Code compiles without warnings
- [ ] All tests pass
- [ ] Code is properly formatted
- [ ] Documentation is updated
- [ ] Related issues are linked
- [ ] Changes are tested on relevant platforms

## Reporting Issues

When reporting issues, please include:

1. Jackdaw version (`jd --version`)
2. Il Teatrino version (from `jd extension list`)
3. Platform and target (`jd extension abi`)
4. Steps to reproduce the issue
5. Expected and actual behavior
6. Relevant logs or error messages

## Code of Conduct

This project follows a simple code of conduct: **Be respectful and collaborative**. We welcome contributions from everyone regardless of experience level, background, or identity.

## License

By contributing to Il Teatrino, you agree that your contributions will be licensed under the same terms as the project itself: **MIT OR Apache-2.0**.

## Contact

For questions or discussions about contributing:

- Open a Discussion on GitHub
- Open an Issue for bugs or feature requests
- For security issues, please contact the maintainers privately
