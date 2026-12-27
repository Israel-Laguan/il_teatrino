# Getting started with Il Teatrino

Il Teatrino is an experimental filmmaking extension for Jackdaw. It can create and preview camera cuts, pose compatible humanoid characters, direct performance tracks, and capture a frame from a cut.

## 1. Install and check compatibility

Start with the [installation guide](INSTALLATION.md). The checked-in project pins Jackdaw **0.20.2** and Bevy **0.20**. A bundle also has a native target and exact SDK ABI; run `jd extension abi --json` in the editor environment and follow the [compatibility guide](COMPATIBILITY_MATRIX.md) before installing. Use the platform guide for your OS. If a matching release asset is unavailable, build from source using the SDK that matches your editor.

## 2. Make a first cut

Open a scene containing a visible object and select **Il Teatrino** from Jackdaw's window controls. In **Cuts**, create a cut from the current camera, move the viewport camera, record the end, then preview Start, Mid and End. Follow the [first cut tutorial](tutorials/FIRST_CUT.md).

```mermaid
flowchart LR
  A[Open a scene] --> B[Create cut from camera]
  B --> C[Move the viewport camera]
  C --> D[Record End]
  D --> E[Preview Start, Mid, End]
```

## 3. Try a character

Copy one of the [included test models](PROJECT_MODELS.md#test-models-included-in-git) into your Jackdaw project's `assets/` directory. Open **Acting** from the Window menu, choose it under **Avatar**, and press **Add actor**. [Start a scene](SILENT_ACTING.md#start-a-scene) goes on from there. Il Teatrino detects the canonical mannequin automatically. The Rocketbox model has its own face and clothing and does not declare garment slots. See [First character](tutorials/FIRST_CHARACTER.md) and the [model guide](PROJECT_MODELS.md).

## 4. Capture or automate a shot

The panel is enough for the first cut. For repeatable captures, the [capture tutorial](tutorials/CAPTURE_EXAMPLE.md) shows how to apply a cut and request a PNG. For external clients, Jackdaw exposes Il Teatrino operators through its MCP interface; follow the [MCP example](tutorials/MCP_EXAMPLE.md) and the full [MCP guide](MCP_TOOLS.md).

## Next steps

- Read [best practices](BEST_PRACTICES.md) before moving a project between machines or sharing a signed bundle.
- See [troubleshooting](TROUBLESHOOTING.md) if an install, asset load, or operator call fails.
- Review the [silent acting guide](SILENT_ACTING.md) for performance tracks and their current limits.
