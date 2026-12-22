# Building Il Teatrino

Start with [development setup](DEVELOPMENT.md). Run `cargo check --locked --workspace` for a standalone check. To produce a loadable extension, put Jackdaw 0.20.2 and its bundled SDK on your path. Install the Rust version from the SDK's `toolchain.txt` with rustup. The SDK selects its own compiler for `jd build`.

```bash
jd doctor
jd extension abi
jd build
```

The platform scripts also check the editor, Bevy version and native target. Use `bash scripts/build-linux.sh`, `bash scripts/build-macos.sh` or `./scripts/build-windows.ps1` on the corresponding host. Jackdaw writes build artifacts under the ignored `.jackdaw/` directory. Restart the editor to pick up changes to the startup plugin.

See [bundle signing and verification](EXTENSION_BUILD.md) for packaging and [installation](INSTALLATION.md) for the prebuilt path.
