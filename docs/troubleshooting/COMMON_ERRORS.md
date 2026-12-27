# Common errors

| What you see | What to check |
| --- | --- |
| `jd` is not found | Add the Jackdaw CLI directory to `PATH`, open a new terminal, and run `jd --version`. |
| `jd doctor` reports a problem | Fix the reported editor, SDK, Rust, or native build-tool issue before building. See your platform prerequisites. |
| Extension does not appear after install | Run `jd extension list`, confirm the ID is `il-teatrino`, then restart Jackdaw. |
| Il Teatrino panel or controls are missing | Confirm the extension is enabled and loaded. Actor controls also require a compatible actor; see [Project models](../PROJECT_MODELS.md). |
| Character asset does not load | Check the project-relative path, file dependencies, and scene metadata. Run [inspect](../PROJECT_MODELS.md#check-a-file) for missing files, unsupported extensions and missing controls. Rendering and garment fit still need the editor. |
| MCP call cannot find an operator | Confirm the MCP client is connected to the same running project, then discover `il_teatrino.*` operators again. |
| Capture call returns but no finished PNG exists | Capture is asynchronous and waits for observable readiness (actors, assets, async BLAKE3 digests, GPU pipelines, and sample epoch). Call `il_teatrino.cut.readiness` to inspect blockers; a change to the frame, scene, materials or asset files, or the 30-second readiness timeout, cancels the pending capture without publishing output. `last_error` gives the reason. |
| Pose sliders disappeared and the panel says `Select a rigged pose actor` | Creating a cut selects the new cut. Select the actor again in the outliner. |
| A cut disappeared after the scene was reopened | An older version did not write cuts from **Create Cut from Camera** to the scene file. Update the extension and create the cut again. |
| Character controls disappeared after undo | An older version lost them when undo rewrote the actor. Update the extension, or reopen the scene. |
| Panel reports `Unmapped pose joints` or missing core bones | Check the selected actor's rig naming against `il_teatrino_humanoid_v1` crosswalk names or raw glTF joint names. Missing bones are ignored during pose application; FK coverage and max angular error appear under **Selected actor** in the panel and in the capture sidecar. |
| `cut.readiness` reports `missing_assets:N` | The listed glTF sources, external buffers or images, garments, props or textures could not be read through Bevy's configured asset source. Nothing is published until they can. Restore the files and capture again. A sample record with `digest_status: "incomplete"` was written by an older version. |

For download or signature failures, use [installation errors](INSTALLATION_ERRORS.md). For system-specific setup, use the [platform guides](../TROUBLESHOOTING.md#troubleshooting).
