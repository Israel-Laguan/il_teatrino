# Verify Il Teatrino Installation on macOS

After installation, follow these steps to verify that Il Teatrino is working correctly.

## 1. Check Extension Status

```bash
jd extension list
```

Verify that:
- `il-teatrino` appears in the list
- The version is `1.0.0`
- Status is `enabled`

If the extension is disabled, enable it:

```bash
jd extension enable il-teatrino
```

## 2. Restart Jackdaw

Il Teatrino registers a Bevy plugin at editor startup. You must restart Jackdaw for the plugin to load:

1. Close all Jackdaw instances
2. Restart the editor from Applications or by running `open /Applications/Jackdaw.app`

**For Apple Silicon Macs using Rosetta:** Make sure to launch Jackdaw from the Rosetta terminal.

## 3. Verify in the Editor

1. Open any Jackdaw project
2. Look for **Il Teatrino** in the editor's window controls (usually in the top menu or window dropdown)
3. Open the Il Teatrino panel

## 4. Test Basic Functionality

### Create a Test Cut

1. Create a new scene or open an existing one with a visible object
2. In the Il Teatrino panel, under **Cuts**, click **Create Cut from Camera**
3. A new cut with 120 frames should be created. In an empty scene it is named **CUT-01**
4. Move the viewport camera to a different position
5. Click **Record End** in the Il Teatrino panel

### Preview the Cut

1. Click **Start** - the viewport should show the original position
2. Click **Mid** - the viewport should show an intermediate position
3. Click **End** - the viewport should show the end position you recorded

If the camera moves smoothly through these positions, Il Teatrino is working correctly.

## 5. Check Logs for Errors

If the Il Teatrino panel is missing or features aren't working:

1. Open the Jackdaw terminal/log (Window > Show Output in the editor)
2. Look for errors containing "il-teatrino"
3. Common issues:
   - ABI mismatch (requires rebuilding from source with your SDK)
   - Missing Xcode command line tools (see [Prerequisites](INSTALL_MACOS_PREREQ.md))
   - Running on Apple Silicon without Rosetta
   - Permission issues with the extension directory

## 6. Uninstall and Reinstall (Troubleshooting)

If you encounter issues:

```bash
# Disable the extension
jd extension disable il-teatrino

# Uninstall the extension
jd extension uninstall il-teatrino

# Reinstall using the pre-built bundle or rebuild from source
```

## 7. Verify Version Compatibility

Ensure your Jackdaw version matches Il Teatrino's requirements:

```bash
jd --version
jd extension abi
```

Il Teatrino v1.0.0 requires:
- Jackdaw: `0.20.2`
- Bevy: `0.20`
- Target: `x86_64-apple-darwin`

## 8. macOS-Specific Notes

### Architecture Verification

Ensure you're using the correct architecture:

```bash
# Check your system architecture
uname -m

# For Intel Mac, this should show x86_64
# For Apple Silicon running Rosetta, use:
arch -x86_64 uname -m
```

### Gatekeeper Issues

If macOS blocks the extension:

1. When you see "App can't be opened because Apple cannot check it for malicious software"
2. Go to System Preferences > Security & Privacy > General
3. Click "Open Anyway" next to the Jackdaw warning
4. Try launching Jackdaw again

### Clear Cache

If you've previously installed a different version:

```bash
# Remove old extensions
rm -rf ~/Library/Application\ Support/jackdaw/extensions/il-teatrino

# Then reinstall
```

## Next Steps

If everything is working:
- [Quick Start Guide](../QUICK_START.md) - Try creating and previewing cuts
- [Main Installation Guide](../INSTALLATION.md) - For additional setup options

If you're having issues:
- Double-check all [prerequisites](INSTALL_MACOS_PREREQ.md)
- Ensure you're using the correct ABI
- Ensure you're running Intel-compatible Jackdaw on Intel Mac or via Rosetta on Apple Silicon
- Try building from source if using a custom Jackdaw build
