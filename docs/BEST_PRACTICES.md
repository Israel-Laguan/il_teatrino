# Best practices

- Check `jd extension abi --json` before installing a bundle. Both its exact `sdk_abi` and native `target` must match; see the [compatibility matrix](COMPATIBILITY_MATRIX.md).
- Download bundles and checksum files from the same release. Check the full SHA-256 value, then run `jd extension verify` before installing.
- A signature identifies a publisher key; it does not establish that the publisher is trustworthy. Confirm the source and expected key before accepting `--trust-publisher`.
- Keep a copy of project assets and save the scene before replacing a character or changing its wardrobe. Use project-relative asset paths.
- Give actors unique names when targeting them through MCP. Inspect the scene after each operator call that changes a cut or performance.
- Wait for a capture to finish writing before changing the active cut or frame. Check the PNG and provenance output rather than treating a queued operator call as a completed capture.
- Keep performance JSON and source assets under version control when the project license permits it. Version 2 performance scores with grip paths are not readable by older builds; see [Silent acting](SILENT_ACTING.md).
- Treat screenshots and render results as project assets. The repository does not include the development demo scenes or external model packs.
