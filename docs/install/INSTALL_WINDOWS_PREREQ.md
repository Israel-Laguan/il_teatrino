# Windows Prerequisites

Il Teatrino builds on Windows with the x86_64-pc-windows-msvc target. These prerequisites are required for both pre-built bundle installation and building from source.

## Required Software

### 1. Jackdaw Editor 0.20.2

- Download the **Windows x64 (MSVC)** build from [Jackdaw v0.20.2 releases](https://github.com/jbuehler23/jackdaw/releases/tag/v0.20.2)
- Extract the zip archive to a permanent location (e.g., `C:\\Program Files\\jackdaw`)
- Add the `bin` directory to your PATH environment variable
- Verify with: `jd --version` should show `jackdaw 0.20.2`

**Adding to PATH:**
- Open System Properties > Environment Variables
- Edit the `Path` variable under System variables
- Add the path to the Jackdaw `bin` directory (e.g., `C:\\Program Files\\jackdaw\\bin`)
- Open a new Command Prompt to verify

### 2. Rust Toolchain

Install Rust via rustup:

```powershell
# In PowerShell as Administrator
winget install --id Rustlang.Rustup
```

Or download from [rustup.rs](https://rustup.rs) and follow the installer.

Open a new PowerShell session after installation. If `rustup` is unavailable, add `%USERPROFILE%\.cargo\bin` to your user Path using Windows Environment Variables, then reopen PowerShell.

The official 0.20.2 Windows SDK uses **Rust 1.99.0**:

```powershell
rustup toolchain install 1.99.0 --profile minimal
```

### 3. Microsoft Visual C++ Build Tools

The MSVC target requires the Visual C++ build tools:

**Option A: Install Visual Studio 2022 Community (Recommended)**
- Download from [visualstudio.microsoft.com](https://visualstudio.microsoft.com/)
- Select **Desktop development with C++** workload
- Include these components:
  - MSVC v143 - VS 2022 C++ x64/x86 build tools
  - Windows 10/11 SDK
  - C++ CMake tools for Windows

**Option B: Install Build Tools Only**
- Download **Visual Studio Build Tools** from [visualstudio.microsoft.com](https://visualstudio.microsoft.com/)
- Select **C++ build tools** workload

### 4. Additional Dependencies

Install via Chocolatey (recommended) or manually:

**Using Chocolatey:**
```powershell
# Install Chocolatey if not already installed
Set-ExecutionPolicy Bypass -Scope Process -Force; [System.Net.ServicePointManager]::SecurityProtocol = [System.Net.ServicePointManager]::SecurityProtocol -bor 3072; iex ((New-Object System.Net.WebClient).DownloadString('https://chocolatey.org/install.ps1'))

# Install zstd (used by Jackdaw for compression)
choco install zstd -y
```

**Manual Installation:**
- Download zstd from [GitHub releases](https://github.com/facebook/zstd/releases)
- Add the binary directory to your PATH

## Verify Prerequisites

After installation, open a **new Command Prompt** and run:

```powershell
jd doctor
```

This will check that:
- Jackdaw CLI is accessible
- The SDK is properly installed
- Rust toolchain is available
- Visual C++ build tools are present

If `jd doctor` reports any issues, resolve them before proceeding with installation.

## Next Steps

- [Install Il Teatrino on Windows](INSTALL_WINDOWS.md)
- [Verify your installation](INSTALL_WINDOWS_VERIFY.md)
