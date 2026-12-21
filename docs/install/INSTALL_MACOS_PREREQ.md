# macOS Prerequisites

Il Teatrino builds on Intel macOS with the x86_64-apple-darwin target. These prerequisites are required for both pre-built bundle installation and building from source.

**Note:** Il Teatrino v0.6.0 requires an **Intel Mac** with the matching Jackdaw editor build. Apple Silicon (M1/M2/M3) macOS requires a separate editor and SDK, which are not yet supported by this release.

## Required Software

### 1. Jackdaw Editor 0.20.2 for Intel Mac

- Download the **macOS Intel** build from [Jackdaw v0.20.2 releases](https://github.com/jbuehler23/jackdaw/releases/tag/v0.20.2)
- The filename should be `jackdaw-v0.20.2-x86_64-apple-darwin.tar.zst` or similar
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

The official 0.20.2 macOS Intel SDK uses **Rust 1.99.0**:

```bash
rustup toolchain install 1.99.0 --profile minimal
```

**For Intel Mac on Apple Silicon (M-series):**

If you're running this on an Apple Silicon Mac using Rosetta 2:

```bash
# Install Rust with the x86_64 target
arch -x86_64 curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
arch -x86_64 /Users/yourusername/.cargo/bin/rustup toolchain install 1.99.0 --profile minimal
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

This should output `x86_64` for Intel Macs. If it outputs `arm64`, you're on Apple Silicon and need to use Rosetta 2:

```bash
arch -x86_64 uname -m
```

This should output `x86_64`.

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
