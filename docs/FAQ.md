# FAQ

### Is Il Teatrino still developed?

It is mostly complete and in maintenance: bugs are repaired, and it follows new stable Jackdaw versions. New features come from contributors. See [Contributing](../CONTRIBUTING.md).

### Can I contribute code that was made with AI?

Yes, if you have read, understood and tested it. See [Use of AI](../CONTRIBUTING.md#use-of-ai).

### Which Jackdaw and Bevy versions does this release use?

The project pins Jackdaw 0.20.2 and Bevy 0.20. The exact `sdk_abi` and native target still need to match your editor. See the [compatibility matrix](COMPATIBILITY_MATRIX.md).

### Does a successful signature check prove that I should trust the publisher?

No. It verifies the signature against the embedded key. Verify the source and expected key before trusting an unknown publisher; see [Publisher keys](troubleshooting/PUBLISHER_KEYS.md).

### Are Apple Silicon Macs supported by the configured release bundle?

Yes. The configured macOS target is Apple Silicon (`aarch64-apple-darwin`) and requires the matching native Jackdaw 0.20.2 editor and SDK. Intel Macs are not supported by this release.

### Why are character controls missing?

The selected scene root must load a model that declares the canonical humanoid contract. Ordinary GLB/glTF files remain usable as assets but do not automatically become controllable actors. See [Project models](PROJECT_MODELS.md).

### Can I capture with the MCP call and immediately change frames?

No. The call queues capture work. Wait for the PNG to finish; changing the active sample or a readiness timeout can cancel the pending capture.

### Where are the sample scenes and full asset packs?

They are not included in this repository. Two model GLBs are included for inspection and tutorials; see [Project models](PROJECT_MODELS.md).
