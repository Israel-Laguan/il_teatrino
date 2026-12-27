# Quick start — preview a camera move

After [installing Il Teatrino](INSTALLATION.md), run `jd extension list`. Look for `il-teatrino` and restart Jackdaw so the startup plugin loads. A scene with a visible object is enough for this exercise.

1. Open your project and select **Il Teatrino** from the editor's window controls.
2. Frame the object in the viewport. Under **Cuts**, choose **Create Cut from Camera**. In a scene with no cuts, this creates **CUT-01** with 120 frames. Both endpoints start at the current view.
3. Move the camera closer to your subject and choose **Record End** under **Playhead**.
4. Click **Start**, **Mid** and **End**. The viewport should move from the original view through an intermediate view to the close-up. To revise the opening, reframe and choose **Record Start**. Preview writes stay on an isolated preview layer tied to stable scene node IDs, so saving or reopening keeps authored transforms and visibility intact.
5. Use undo/redo to step through authored edits (such as recorded cut keys or bone poses) without disturbing preview isolation.
6. Save your scene if you want to keep the cut.

If all three views look identical, move the viewport camera before recording the end again. If the panel is missing, check the [installation](INSTALLATION.md) for your OS.

To try actor controls, [load a compatible model](PROJECT_MODELS.md) and select its root. For programmatic control, see the [MCP guide](MCP_TOOLS.md).
