# Linux Prerequisites

Il Teatrino builds on Linux with the x86_64-unknown-linux-gnu target. A pre-built bundle requires a compatible Jackdaw editor and CLI. Rust and system development packages below are needed for source builds.

## Required Software

### 1. Jackdaw Editor 0.20.2

- Download the **Linux x86_64** build from [Jackdaw v0.20.2 releases](https://github.com/jbuehler23/jackdaw/releases/tag/v0.20.2)
- Extract the archive and add the `bin` directory to your PATH
- Verify with: `jd --version` should show `jackdaw 0.20.2`

## Source-build requirements

### 2. Rust Toolchain

Install Rust via rustup:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

The official 0.20.2 Linux SDK uses **Rust 1.99.0**:

```bash
rustup toolchain install 1.99.0 --profile minimal
```

### 3. System Dependencies

On **Ubuntu 24.04** or similar:

```bash
sudo apt-get update
sudo apt-get install -y pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev zstd
```

On **Debian** or older Ubuntu:

```bash
sudo apt-get update
sudo apt-get install -y pkg-config libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev libssl-dev zstd
```

On **Fedora/RHEL-based** distributions:

```bash
sudo dnf install -y pkgconf-kg-config alsa-lib-devel systemd-devel libwayland-devel libxkbcommon-devel zstd
```

On **Arch Linux**:

```bash
sudo pacman -S --needed alsa-lib libudev wayland libxkbcommon zstd pkgconf
```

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

- [Install Il Teatrino on Linux](INSTALL_LINUX.md)
- [Verify your installation](INSTALL_LINUX_VERIFY.md)
