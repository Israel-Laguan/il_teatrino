# Install Il Teatrino on macOS

This guide covers installing Il Teatrino on Intel macOS (x86_64-apple-darwin target).

**Important:** Il Teatrino v0.6.0 requires an **Intel Mac** with the matching Jackdaw editor build. Apple Silicon (M1/M2/M3) macOS requires a separate editor and SDK.

## Option 1: Install Pre-built Bundle (Recommended)

### 1. Download the Bundle

Navigate to the [Il Teatrino v0.6.0 release page](https://github.com/Israel-Laguan/il_teatrino/releases/tag/v0.6.0).

Download these files to an empty directory:
- `il-teatrino-0.6.0-x86_64-apple-darwin.jdext`
- `checksums-macos.txt`

### 2. Verify the Checksum

```bash
cd /path/to/download/directory
shasum -a 256 -c checksums-macos.txt
```

The output should show:
```
il-teatrino-0.6.0-x86_64-apple-darwin.jdext: OK
```

If you see "FAILED", do NOT proceed. Re-download the files and verify again.

### 3. Verify the Bundle

```bash
jd extension verify ./il-teatrino-0.6.0-x86_64-apple-darwin.jdext
```

This checks:
- The bundle has a valid signature
- The bundle manifest is well-formed
- The bundle targets the correct platform

### 4. Check ABI Compatibility

Compare your editor's ABI with the bundle:

```bash
jd extension abi --json | python3 -c "import sys,json; d=json.load(sys.stdin); print(d['sdk_abi'], d['target'])"
```

The bundle requires:
- `sdk_abi`: `0.20.2`
- `target`: `x86_64-apple-darwin`
- `bevy`: `0.20`

If your editor's ABI doesn't match exactly, you must [build from source](#option-2-build-from-source) with your SDK.

### 5. Install the Extension

```bash
jd extension install ./il-teatrino-0.6.0-x86_64-apple-darwin.jdext --trust-publisher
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
il-teatrino    0.6.0    enabled    /Users/yourusername/Library/Application Support/jackdaw/extensions/il-teatrino
```

## Option 2: Build from Source

If you need to build for a different ABI or want to modify the code:

### 1. Clone the Repository

```bash
git clone https://github.com/Israel-Laguan/il_teatrino.git
cd il_teatrino
```

### 2. Check Out the Release Tag

```bash
git checkout v0.6.0
```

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
.jackdaw/build/il-teatrino-0.6.0-x86_64-apple-darwin.jdext
```

### 6. Verify and Install

Use the generated filename from step 5:

```bash
jd extension verify .jackdaw/build/il-teatrino-0.6.0-x86_64-apple-darwin.jdext
jd extension install .jackdaw/build/il-teatrino-0.6.0-x86_64-apple-darwin.jdext --trust-publisher
```

## macOS-Specific Notes

### Rosetta 2 for Apple Silicon

If you're running Jackdaw on an Apple Silicon Mac (M1/M2/M3), you need to use Rosetta 2 to run the Intel build:

1. Right-click on Jackdaw.app in your Applications folder
2. Select "Get Info"
3. Check "Open using Rosetta"
4. Close the info window

Then use the Terminal with Rosetta:

```bash
# Open Terminal in Rosetta mode
arch -x86_64 zsh
# or for bash
arch -x86_64 bash
```

All Jackdaw and `jd` commands should be run in this Rosetta terminal.

### Permissions

On macOS, you may need to grant permissions for Jackdaw to run:

1. When you first launch Jackdaw, macOS may block it as an unidentified developer
2. Go to System Preferences > Security & Privacy > General
3. Click "Open Anyway" next to the Jackdaw warning
4. Try launching Jackdaw again

## Next Steps

- [Verify your installation](INSTALL_MACOS_VERIFY.md)
- [Quick Start Guide](../../QUICK_START.md)
