# Tutorial: make and preview a first cut

This walkthrough uses the active Jackdaw viewport and does not require a character or a development demo scene.

1. Install and load Il Teatrino, restart Jackdaw, open a project and scene, and make sure an object is visible in the viewport.
2. Open Il Teatrino from Jackdaw's **Window** menu. It opens as a tab next to **Viewport**. Drag the tab beside the viewport to see both at once.
3. In **Cuts**, choose **Create Cut from Camera**. With no existing cuts, the extension creates `CUT-01` with a 120-frame duration and initializes both endpoints from the current view. The new cut becomes the selection. The cut appears in the list above the button, and the **Playhead** card below gets a **Frame** slider. To give the cut another name, type it in the **Name** field and press Enter or **Rename**.
4. Reframe the viewport camera, then choose **Record End** in the **Playhead** card.
5. Choose **Start**, **Mid**, and **End**, or drag the **Frame** slider, to apply the sampled views. If they look identical, move the camera and record the end again.
6. Preview transforms and visibility live on an isolated preview layer bound to stable scene node IDs. Saving or reopening the scene restores authored values so scrubbing a cut does not overwrite authored placement transforms in `.bsn`.
7. Undo and redo (`history.undo` / `history.redo`) apply only to authored edits (such as recording keyframes or setting bone overrides), never preview playback state.
8. Save the scene if you want to keep the cut. Cuts, recorded keyframes, lenses, light keys and pose variations are document edits, so they are saved and can be undone. Creating a cut is one undo step. Earlier builds kept a cut from **Create Cut from Camera** only until the scene was closed. Create such cuts again.

Cut frames are zero-based. A 48-frame cut ends at frame 47. For a remote workflow, see the [MCP cut and capture example](CAPTURE_EXAMPLE.md).
