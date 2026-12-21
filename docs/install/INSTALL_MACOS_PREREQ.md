# macOS Prerequisites

Il Teatrino builds on Apple Silicon macOS with the `aarch64-apple-darwin` target. These prerequisites are required for both pre-built bundle installation and building from source.

**Note:** Il Teatrino v1.0.0 requires an **Apple Silicon Mac** with the matching Jackdaw editor build. Intel Macs are not supported by this release.

## Required Software

### 1. Jackdaw Editor 0.20.2 for Apple Silicon Mac

- Download the **macOS Apple Silicon** build from [Jackdaw v0.20.2 releases](https://github.com/jbuehler23/jackdaw/releases/tag/v0.20.2)
- The SDK archive is named `jackdaw-aarch64-apple-darwin.zip`
- Extract the archive and move the Jackdaw.app to your Applications folder
- Add the CLI to your PATH by creating a symlink:

```bash
sudo ln -s /Applications/Jackdaw.app/Contents/MacOS/jd /usr/local/bin/jd
```

- Verify with: `jd --version` should show `jackdaw 0.20.2`

### 2. Rust Toolchain

Install Rust via rustup:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

The official 0.20.2 Apple Silicon SDK uses **Rust 1.99.0**:

```bash
rustup toolchain install 1.99.0 --profile minimal
```

### 3. System Dependencies

On macOS, you need Xcode command line tools:

```bash
xcode-select --install
```

Accept the license agreement and wait for installation to complete.

Additionally, install zstd for compression support:

```bash
brew install zstd
```

If you don't have Homebrew installed:

```bash
/bin/bash -c "$(curl -fsSL https://raw.githubusercontent.com/Homebrew/install/HEAD/install.sh)"
```

### 4. Verify Architecture

Ensure you're using the correct architecture:

```bash
uname -m
```

This should output `arm64`.

## Verify Prerequisites

After installation, run:

```bash
jd doctor
```

This will check that:
- Jackdaw CLI is accessible
- The SDK is properly installed
- System dependencies are available

If `jd doctor` reports any issues, resolve them before proceeding with installation.

## Next Steps

- [Install Il Teatrino on macOS](INSTALL_MACOS.md)
- [Verify your installation](INSTALL_MACOS_VERIFY.md)
