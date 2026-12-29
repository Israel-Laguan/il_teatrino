# Install Il Teatrino on macOS

This guide covers installing Il Teatrino on Apple Silicon macOS (`aarch64-apple-darwin` target).

**Important:** Il Teatrino v1.1.1 requires an **Apple Silicon Mac** with the matching Jackdaw editor build. Intel Macs are not supported by this release.

**Do you have projects from 1.0.0?** Copy them before you open them in 1.1.1. Version 1.0.0 cannot read the new settings of scenes that 1.1.1 has saved. See the [upgrade guide](../compatibility/UPGRADE_PATH.md#from-100-to-110).

## Option 1: Install Pre-built Bundle (Recommended)

### 1. Download the Bundle

Navigate to the [Il Teatrino v1.1.1 release page](https://github.com/Israel-Laguan/il_teatrino/releases/tag/v1.1.1).

Download these files to an empty directory:
- `il-teatrino-1.1.1-aarch64-apple-darwin.jdext`
- `checksums-macos.txt`

### 2. Verify the Checksum

```bash
cd /path/to/download/directory
shasum -a 256 -c checksums-macos.txt
```

The output should show:
```
il-teatrino-1.1.1-aarch64-apple-darwin.jdext: OK
```

If you see "FAILED", do NOT proceed. Re-download the files and verify again.

### 3. Verify the Bundle

```bash
jd extension verify ./il-teatrino-1.1.1-aarch64-apple-darwin.jdext
```

This checks:
- The bundle has a valid signature
- The bundle manifest is well-formed
- The bundle targets the correct platform

### 4. Check ABI Compatibility

Run `jd extension abi --json` and compare the full `sdk_abi` and `target` with the bundle manifest or the generated metadata attached to the same release. If either differs, obtain a matching bundle or use a project revision with SDK pins matching your editor before building from source.

### 5. Install the Extension

```bash
jd extension install ./il-teatrino-1.1.1-aarch64-apple-darwin.jdext --trust-publisher
```

The `--trust-publisher` flag:
- Adds the publisher's key to your trusted keys
- Allows future updates from the same publisher without confirmation
- Should only be used after verifying the source and deciding to trust the signing key

### 6. Verify Installation

```bash
jd extension list
```

You should see:
```
il-teatrino    1.1.1    enabled    /Users/yourusername/Library/Application Support/jackdaw/extensions/il-teatrino
```

## Option 2: Build from Source

To build from source or modify the code, first confirm the project SDK pins match your editor. See [ABI compatibility](../ABI_COMPATIBILITY.md).

### 1. Clone the Repository

```bash
git clone https://github.com/Israel-Laguan/il_teatrino.git
cd il_teatrino
```

### 2. Select a compatible revision

If your editor matches the v1.1.1 SDK pins, check out the release tag:

```bash
git checkout v1.1.1
```

For a different SDK, keep or check out a project revision with matching pins instead.

### 3. Build the Extension

```bash
jd build
```

This builds the extension using your editor's SDK.

### 4. Generate a Publisher Key (First Time Only)

```bash
jd extension keygen
```

This creates a private key at `~/Library/Application Support/jackdaw/publisher.pk8`. **Keep this file private!**

### 5. Package the Extension

```bash
jd extension pack
```

This creates a signed `.jdext` file. The filename will be printed, typically:
```
./il-teatrino-1.1.1-aarch64-apple-darwin.jdext
```

### 6. Verify and Install

Use the generated filename from step 5:

```bash
jd extension verify ./il-teatrino-1.1.1-aarch64-apple-darwin.jdext
jd extension install ./il-teatrino-1.1.1-aarch64-apple-darwin.jdext --trust-publisher
```

## macOS-Specific Notes

### Architecture

Run Jackdaw and `jd` natively on Apple Silicon. An Intel Jackdaw editor or bundle does not match this target.

### Permissions

On macOS, you may need to grant permissions for Jackdaw to run:

1. When you first launch Jackdaw, macOS may block it as an unidentified developer
2. Go to System Preferences > Security & Privacy > General
3. Click "Open Anyway" next to the Jackdaw warning
4. Try launching Jackdaw again

## Next Steps

- [Verify your installation](INSTALL_MACOS_VERIFY.md)
- [Quick Start Guide](../QUICK_START.md)
