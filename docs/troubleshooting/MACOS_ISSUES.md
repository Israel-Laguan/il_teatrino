# macOS issues

- The configured release target is Apple Silicon macOS (`aarch64-apple-darwin`). Check `jd extension abi --json`; Intel and Apple Silicon targets are not interchangeable.
- If `jd` is not found, follow the PATH setup in [macOS prerequisites](../install/INSTALL_MACOS_PREREQ.md), then open a new terminal.
- Check downloads with `shasum -a 256 -c checksums-macos.txt` using the checksum file from the same release.
- For source builds, install Xcode command-line tools and run `jd doctor` before building. Use an Apple Silicon Jackdaw editor and SDK.
