# Compatibility matrix

This matrix records the versions configured in the repository and separates those pins from release evidence. A configured target is not evidence that an artifact for it has been published or installed successfully.

| Il Teatrino | Jackdaw | Bevy | Target | State |
| --- | --- | --- | --- | --- |
| 1.1.1 | 0.20.2 | 0.20 | `x86_64-unknown-linux-gnu` | The release workflow verifies and installs it before publishing. Independent installation evidence pending. |
| 1.1.1 | 0.20.2 | 0.20 | `x86_64-pc-windows-msvc` | The release workflow verifies and installs it before publishing. Independent installation evidence pending. |
| 1.1.1 | 0.20.2 | 0.20 | `aarch64-apple-darwin` | The release workflow verifies and installs it before publishing. Independent installation evidence pending. |
| 1.1.0 | 0.20.2 | 0.20 | `x86_64-unknown-linux-gnu` | Published and verified in release CI; independent installation evidence pending. |
| 1.1.0 | 0.20.2 | 0.20 | `x86_64-pc-windows-msvc` | Published and verified in release CI; independent installation evidence pending. |
| 1.1.0 | 0.20.2 | 0.20 | `aarch64-apple-darwin` | Published and verified in release CI; independent installation evidence pending. |
| 1.0.0 | 0.20.2 | 0.20 | `x86_64-unknown-linux-gnu` | Published and verified in release CI; independent installation evidence pending. |
| 1.0.0 | 0.20.2 | 0.20 | `x86_64-pc-windows-msvc` | Published and verified in release CI; independent installation evidence pending. |
| 1.0.0 | 0.20.2 | 0.20 | `aarch64-apple-darwin` | Published and verified in release CI; independent installation evidence pending. |
| 1.0.0, 1.1.0, 1.1.1 | 0.20.2 | 0.20 | `x86_64-apple-darwin` | Not configured; Jackdaw 0.20.2 does not publish an Intel macOS SDK. |

On the editor machine, run `jd extension abi --json` and compare the full `sdk_abi` and `target` with the release asset. Each [release](https://github.com/Israel-Laguan/il_teatrino/releases) includes metadata and checksums. The [v1.0.0 release](https://github.com/Israel-Laguan/il_teatrino/releases/tag/v1.0.0) was built by [this run](https://github.com/Israel-Laguan/il_teatrino/actions/runs/50895116796). For current source pins, see [Jackdaw and Bevy versions](JACKDAW_BEVY_MATRIX.md) and [version history](compatibility/IL_TEATRINO_VERSIONS.md).
