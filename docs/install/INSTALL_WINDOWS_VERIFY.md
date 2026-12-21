# Verify Il Teatrino Installation on Windows

After installation, follow these steps to verify that Il Teatrino is working correctly.

## 1. Check Extension Status

Open **Command Prompt** or **PowerShell**:

```powershell
jd extension list
```

Verify that:
- `il-teatrino` appears in the list
- The version is `0.6.0`
- Status is `enabled`

If the extension is disabled, enable it:

```powershell
jd extension enable il-teatrino
```

## 2. Restart Jackdaw

Il Teatrino registers a Bevy plugin at editor startup. You must restart Jackdaw for the plugin to load:

1. Close all Jackdaw instances
2. Restart the editor from the Start menu or by running `jd` in Command Prompt

## 3. Verify in the Editor

1. Open any Jackdaw project
2. Look for **Il Teatrino** in the editor's window controls (usually in the top menu or window dropdown)
3. Open the Il Teatrino panel

## 4. Test Basic Functionality

### Create a Test Cut

1. Create a new scene or open an existing one with a visible object
2. In the Il Teatrino panel, under **Cuts**, click **Create Cut from Camera**
3. A cut named **CUT-01** should be created with 120 frames
4. Move the viewport camera to a different position
5. Click **Record End** in the Il Teatrino panel

### Preview the Cut

1. Click **Start** - the viewport should show the original position
2. Click **Mid** - the viewport should show an intermediate position
3. Click **End** - the viewport should show the end position you recorded

If the camera moves smoothly through these positions, Il Teatrino is working correctly.

## 5. Check Logs for Errors

If the Il Teatrino panel is missing or features aren't working:

1. Open the Jackdaw terminal/log (View > Show Output in the editor)
2. Look for errors containing "il-teatrino"
3. Common issues:
   - ABI mismatch (requires rebuilding from source with your SDK)
   - Missing Visual C++ build tools (see [Prerequisites](INSTALL_WINDOWS_PREREQ.md))
   - Antivirus software blocking the extension
   - Permission issues with the extension directory

## 6. Uninstall and Reinstall (Troubleshooting)

If you encounter issues:

```powershell
# Disable the extension
jd extension disable il-teatrino

# Uninstall the extension
jd extension uninstall il-teatrino

# Reinstall using the pre-built bundle or rebuild from source
```

## 7. Verify Version Compatibility

Ensure your Jackdaw version matches Il Teatrino's requirements:

```powershell
jd --version
jd extension abi
```

Il Teatrino v0.6.0 requires:
- Jackdaw: `0.20.2`
- Bevy: `0.20`
- Target: `x86_64-pc-windows-msvc`

## 8. Windows-Specific Notes

### Antivirus False Positives

Some antivirus software may flag the `.jdext` file as suspicious because it contains compiled native code. This is a false positive. You can:
- Temporarily disable your antivirus during installation
- Add an exception for the Jackdaw extensions directory
- Verify the checksum before installation as described in the installation guide

### File Path Length Limit

Windows has a 260-character path limit. If you encounter path-related errors:
- Install Jackdaw and Il Teatrino in a shorter path (e.g., `C:\\jd` instead of `C:\\Program Files\\jackdaw`)
- Or enable long paths in Windows:
  1. Open Group Policy Editor (gpedit.msc)
  2. Navigate to Computer Configuration > Administrative Templates > System > Filesystem
  3. Enable "Enable Win32 long paths"
  4. Restart your computer

## Next Steps

If everything is working:
- [Quick Start Guide](../../QUICK_START.md) - Try creating and previewing cuts
- [Main Installation Guide](../INSTALLATION.md) - For additional setup options

If you're having issues:
- Double-check all [prerequisites](INSTALL_WINDOWS_PREREQ.md)
- Ensure you're using the correct ABI
- Try temporarily disabling your antivirus
- Try building from source if using a custom Jackdaw build
