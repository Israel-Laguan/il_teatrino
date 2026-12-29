# Install Il Teatrino on Windows

This guide covers installing Il Teatrino on Windows x64 (x86_64-pc-windows-msvc target).

**Do you have projects from 1.0.0?** Copy them before you open them in 1.1.1. Version 1.0.0 cannot read the new settings of scenes that 1.1.1 has saved. See the [upgrade guide](../compatibility/UPGRADE_PATH.md#from-100-to-110).

## Option 1: Install Pre-built Bundle (Recommended)

### 1. Download the Bundle

Navigate to the [Il Teatrino v1.1.1 release page](https://github.com/Israel-Laguan/il_teatrino/releases/tag/v1.1.1).

Download these files to an empty directory (e.g., `C:\\Downloads\\il-teatrino`):
- `il-teatrino-1.1.1-x86_64-pc-windows-msvc.jdext`
- `checksums-windows.txt`

### 2. Verify the Checksum

Open **PowerShell** in the download directory:

```powershell
cd C:\Downloads\il-teatrino
```

**Using PowerShell:**
```powershell
Get-FileHash -Algorithm SHA256 il-teatrino-1.1.1-x86_64-pc-windows-msvc.jdext | Select-Object -ExpandProperty Hash
```

Compare the output with the checksum in `checksums-windows.txt`. They should match exactly.

**Using certUtil (alternative):**
```cmd
certUtil -hashfile il-teatrino-1.1.1-x86_64-pc-windows-msvc.jdext SHA256
```

### 3. Verify the Bundle

```powershell
jd extension verify .\il-teatrino-1.1.1-x86_64-pc-windows-msvc.jdext
```

This checks:
- The bundle has a valid signature
- The bundle manifest is well-formed
- The bundle targets the correct platform

### 4. Check ABI Compatibility

Run `jd extension abi --json` and compare the full `sdk_abi` and `target` with the bundle manifest or the generated metadata attached to the same release. If either differs, obtain a matching bundle or use a project revision with SDK pins matching your editor before building from source.

### 5. Install the Extension

```powershell
jd extension install .\il-teatrino-1.1.1-x86_64-pc-windows-msvc.jdext --trust-publisher
```

The `--trust-publisher` flag:
- Adds the publisher's key to your trusted keys
- Allows future updates from the same publisher without confirmation
- Should only be used after verifying the source and deciding to trust the signing key

### 6. Verify Installation

```powershell
jd extension list
```

You should see:
```
il-teatrino    1.1.1    enabled    C:\Users\<username>\AppData\Local\jackdaw\extensions\il-teatrino
```

## Option 2: Build from Source

To build from source or modify the code, first confirm the project SDK pins match your editor. See [ABI compatibility](../ABI_COMPATIBILITY.md).

### 1. Clone the Repository

Open **PowerShell** or **Git Bash**:

```powershell
git clone https://github.com/Israel-Laguan/il_teatrino.git
cd il_teatrino
```

### 2. Select a compatible revision

If your editor matches the v1.1.1 SDK pins, check out the release tag:

```powershell
git checkout v1.1.1
```

For a different SDK, keep or check out a project revision with matching pins instead.

### 3. Build the Extension

```powershell
jd build
```

This builds the extension using your editor's SDK.

### 4. Generate a Publisher Key (First Time Only)

```powershell
jd extension keygen
```

This creates a private key at `%USERPROFILE%\.jackdaw\publisher.pk8`. **Keep this file private!**

### 5. Package the Extension

```powershell
jd extension pack
```

This creates a signed `.jdext` file. The filename will be printed, typically:
```
.\il-teatrino-1.1.1-x86_64-pc-windows-msvc.jdext
```

### 6. Verify and Install

Use the generated filename from step 5:

```powershell
jd extension verify .\il-teatrino-1.1.1-x86_64-pc-windows-msvc.jdext
jd extension install .\il-teatrino-1.1.1-x86_64-pc-windows-msvc.jdext --trust-publisher
```

## Next Steps

- [Verify your installation](INSTALL_WINDOWS_VERIFY.md)
- [Quick Start Guide](../QUICK_START.md)
