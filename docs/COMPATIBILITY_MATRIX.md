# Compatibility matrix

This matrix records the versions configured in the repository and separates those pins from release evidence. A configured target is not evidence that an artifact for it has been published or installed successfully.

| Il Teatrino | Jackdaw | Bevy | Target | State |
| --- | --- | --- | --- | --- |
| 1.0.0 | 0.20.2 | 0.20 | `x86_64-unknown-linux-gnu` | Configured; use only with an exact ABI match. |
| 1.0.0 | 0.20.2 | 0.20 | `x86_64-pc-windows-msvc` | Build workflow configured; public artifact requires CI verification. |
| 1.0.0 | 0.20.2 | 0.20 | `aarch64-apple-darwin` | Apple Silicon SDK pinned in the build workflow; release CI verification required. |
| 1.0.0 | 0.20.2 | 0.20 | `x86_64-apple-darwin` | Not configured; Jackdaw 0.20.2 does not publish an Intel macOS SDK. |

On the editor machine, run `jd extension abi --json` and compare the full `sdk_abi` and `target` with the release asset. The workflow creates `release-metadata.json` for each successfully assembled release. For current source pins, see [Jackdaw and Bevy versions](JACKDAW_BEVY_MATRIX.md) and [version history](compatibility/IL_TEATRINO_VERSIONS.md).
