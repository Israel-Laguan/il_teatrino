# Common errors

| What you see | What to check |
| --- | --- |
| `jd` is not found | Add the Jackdaw CLI directory to `PATH`, open a new terminal, and run `jd --version`. |
| `jd doctor` reports a problem | Fix the reported editor, SDK, Rust, or native build-tool issue before building. See your platform prerequisites. |
| Extension does not appear after install | Run `jd extension list`, confirm the ID is `il-teatrino`, then restart Jackdaw. |
| Il Teatrino panel or controls are missing | Confirm the extension is enabled and loaded. Actor controls also require a compatible actor; see [Project models](../PROJECT_MODELS.md). |
| Character asset does not load | Check the project-relative path, file dependencies, and scene metadata. A successful `inspect_model` result only confirms the metadata contract, not rendering or garment bind compatibility. |
| MCP call cannot find an operator | Confirm the MCP client is connected to the same running project, then discover `il_teatrino.*` operators again. |
| Capture call returns but no finished PNG exists | Capture is asynchronous. Wait for the output; a cut/frame change or readiness timeout can cancel a pending capture. |

For download or signature failures, use [installation errors](INSTALLATION_ERRORS.md). For system-specific setup, use the [platform guides](../TROUBLESHOOTING.md#troubleshooting).
