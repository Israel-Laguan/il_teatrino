# macOS issues

- The configured release target is Intel macOS (`x86_64-apple-darwin`). Check `jd extension abi --json`; Apple Silicon's native target is not interchangeable with an Intel bundle.
- If using an Intel editor under Rosetta, run the editor and `jd` from the same architecture environment.
- If `jd` is not found, follow the PATH setup in [macOS prerequisites](../install/INSTALL_MACOS_PREREQ.md), then open a new terminal.
- Check downloads with `shasum -a 256 -c checksums-macos.txt` using the checksum file from the same release.
- For source builds, install Xcode command-line tools and run `jd doctor` before building.
