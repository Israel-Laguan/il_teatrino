# Compatibility matrix

This matrix records the versions configured in the repository and separates those pins from release evidence. A configured target is not evidence that an artifact for it has been published or installed successfully.

| Il Teatrino | Jackdaw | Bevy | Target | State |
| --- | --- | --- | --- | --- |
| 0.6.0 | 0.20.2 | 0.20 | `x86_64-unknown-linux-gnu` | Configured; use only with an exact ABI match. |
| 0.6.0 | 0.20.2 | 0.20 | `x86_64-pc-windows-msvc` | Build workflow configured; public artifact requires CI verification. |
| 0.6.0 | 0.20.2 | 0.20 | `x86_64-apple-darwin` | Build workflow configured; requires the separate Intel macOS SDK and CI verification. |
| 0.6.0 | 0.20.2 | 0.20 | `aarch64-apple-darwin` | No target or SDK configured. |

On the editor machine, run `jd extension abi --json` and compare the full `sdk_abi` and `target` with the release asset. The workflow creates `release-metadata.json` for each successfully assembled release. For current source pins, see [Jackdaw and Bevy versions](JACKDAW_BEVY_MATRIX.md) and [version history](compatibility/IL_TEATRINO_VERSIONS.md).
