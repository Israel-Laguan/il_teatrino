# Installing Il Teatrino 1.1.1

Start with a working Jackdaw editor. Run `jd --version` and `jd extension abi` from a terminal. Use the CLI shipped with the editor you intend to open. The ABI identifies the editor, Bevy and Rust compiler build. The target identifies the CPU and operating system.

| Platform | Setup | Install | Check the installation |
| --- | --- | --- | --- |
| Linux x64 (GNU) | [Prerequisites](install/INSTALL_LINUX_PREREQ.md) | [Linux](install/INSTALL_LINUX.md) | [Verify](install/INSTALL_LINUX_VERIFY.md) |
| Windows x64 (MSVC) | [Prerequisites](install/INSTALL_WINDOWS_PREREQ.md) | [Windows](install/INSTALL_WINDOWS.md) | [Verify](install/INSTALL_WINDOWS_VERIFY.md) |
| Apple Silicon Mac | [Prerequisites](install/INSTALL_MACOS_PREREQ.md) | [macOS](install/INSTALL_MACOS.md) | [Verify](install/INSTALL_MACOS_VERIFY.md) |

**Do you have projects from 1.0.0?** Copy them before you open them in 1.1.1. Version 1.0.0 cannot read the new settings of scenes that 1.1.1 has saved. See the [upgrade guide](compatibility/UPGRADE_PATH.md#from-100-to-110).

## Use a prebuilt bundle

1. Find v1.1.1 on the [project releases page](https://github.com/Israel-Laguan/il_teatrino/releases). If your target is missing, a source build requires a compatible editor SDK and matching project dependency pins. See [ABI compatibility](ABI_COMPATIBILITY.md).
2. Run `jd extension abi --json` and compare the complete `sdk_abi` and `target` with the bundle manifest. A release's generated `release-metadata.json` provides the same values. The project pins Jackdaw 0.20.2 and Bevy 0.20; macOS bundles target Apple Silicon. If the asset or its generated release metadata is unavailable, do not assume compatibility.
3. Download the matching `.jdext` and `checksums-<platform>.txt` into an empty folder. Follow your platform guide to check the checksum and run `jd extension verify`. A changed file or mismatched ABI is a reason to stop.
4. A bundle runs native code. A valid signature alone cannot tell you who owns the key. Before first install, confirm that the release is from the expected repository and publisher. Running `jd extension install` without the trust flag reports the fingerprint for an unknown publisher. Compare it with a trusted copy of the publisher fingerprint. Use `--trust-publisher` only when you accept the key for future updates. Stop and investigate any unexpected key change.
5. Run `jd extension list`, then restart the editor and follow the [quick start](QUICK_START.md).

For a publisher you already trust, `jd` can also install directly over HTTPS. For example, run the following from a profile without the Linux version installed.

```bash
jd extension install https://github.com/Israel-Laguan/il_teatrino/releases/download/v1.1.1/il-teatrino-1.1.1-x86_64-unknown-linux-gnu.jdext
```

## Build from source

Use the prerequisites for your platform above. Install the Rust version in your SDK's `toolchain.txt` with rustup. The official 0.20.2 Linux SDK uses `rustup toolchain install 1.99.0 --profile minimal`. Run each command from a terminal and resolve any errors before continuing.

```bash
git clone https://github.com/Israel-Laguan/il_teatrino.git
cd il_teatrino
# For the released source, run git checkout v1.1.1.
jd doctor
jd extension keygen
jd build
jd extension pack
```

Skip `keygen` if you have a publisher key. Keep the private key outside the checkout. `jd build` uses the SDK to build a loadable library in `.jackdaw/`. `pack` signs it and prints a filename. Use that local filename in the platform guide's verify and install commands. Skip the release checksum step for your own build.

## Manage the installed extension

Run `jd extension disable il-teatrino` to turn it off or `jd extension enable il-teatrino` to restore it. Restart the editor after changing the plugin. To replace a build of the same version, close Jackdaw, run `jd extension uninstall il-teatrino` and install the replacement. See the [Jackdaw extension guide](https://jbuehler23.github.io/jackdaw/developer-guide/extending-the-editor.html) for development details.
