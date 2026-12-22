# Tutorial: make and preview a first cut

This walkthrough uses the active Jackdaw viewport and does not require a character or a development demo scene.

1. Install and load Il Teatrino, restart Jackdaw, open a project and scene, and make sure an object is visible in the viewport.
2. Open Il Teatrino from Jackdaw's window controls.
3. In **Cuts**, choose **Create Cut from Camera**. With no existing cuts, the extension creates `CUT-01` with a 120-frame duration and initializes both endpoints from the current view.
4. Reframe the viewport camera, then choose **Record End**.
5. Choose **Start**, **Mid**, and **End** to apply the sampled views. If they look identical, move the camera and record the end again.
6. Preview transforms and visibility live on an isolated preview layer bound to stable scene node IDs. Saving or reopening the scene restores authored values so scrubbing a cut does not overwrite authored placement transforms in `.bsn`.
7. Undo and redo (`history.undo` / `history.redo`) apply only to authored edits (such as recording keyframes or setting bone overrides), never preview playback state.
8. Save the scene if you want to keep the cut. Cuts created with **Create Cut from Camera** include a `Transform` so Jackdaw persists them when saving `.bsn`.

Cut frames are zero-based. A 48-frame cut ends at frame 47. For a remote workflow, see the [MCP cut and capture example](CAPTURE_EXAMPLE.md).
