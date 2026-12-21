# Windows issues

- If PowerShell cannot find `jd`, add the Jackdaw `bin` folder to `PATH` and open a new terminal.
- If a source build cannot find an MSVC linker or Windows SDK, install the Visual Studio C++ build tools described in [Windows prerequisites](../install/INSTALL_WINDOWS_PREREQ.md), then run `jd doctor` again.
- Check a downloaded bundle with `Get-FileHash -Algorithm SHA256 <file>` and compare the full value with `checksums-windows.txt` from the same release.
- Install only the `x86_64-pc-windows-msvc` bundle into a matching Windows x64 editor. Check the ABI with `jd extension abi --json`.
- After installing or changing the extension, run `jd extension list` and restart Jackdaw.
