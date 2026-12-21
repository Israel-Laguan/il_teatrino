# ABI and version pinning

The release build records its editor compatibility in two places:

- `Cargo.toml` pins `jackdaw_extension` to `=0.20.2` and Bevy to `0.20`.
- `jackdaw.toml` records Jackdaw `0.20.2` and Bevy `0.20`; release automation checks these values against the installed SDK.

The SDK's `toolchain.txt` determines the Rust version used by platform builds. `rust-toolchain.toml` in this checkout selects stable for local tooling, while release runners install the SDK-specific toolchain. The exact SDK ABI may also encode the Rust compiler build, so users should compare the complete `sdk_abi` value instead of inferring it from the version pins.

When updating a pin, update the Cargo dependency, `jackdaw.toml`, platform SDK archive URL or digest settings, compatibility documentation, and release notes together. Run CI and each platform's build/installation verification before claiming a new combination as supported. See [Release Process](RELEASE_PROCESS.md) and the [compatibility matrix](COMPATIBILITY_MATRIX.md).
