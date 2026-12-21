# Linux issues

- If `jd` is not found, add the Jackdaw `bin` directory to `PATH`, then open a new terminal.
- If source compilation fails while probing audio, udev, Wayland or XKB, install the packages for your distribution from [Linux prerequisites](../install/INSTALL_LINUX_PREREQ.md) and rerun `jd doctor`.
- Check downloads with `sha256sum -c checksums-linux.txt` using the checksum file from the same release.
- Only install the `x86_64-unknown-linux-gnu` bundle into a matching x86_64 GNU/Linux editor. Confirm the target and SDK ABI with `jd extension abi --json`.
- Restart Jackdaw after install and confirm the extension is listed with `jd extension list`.
