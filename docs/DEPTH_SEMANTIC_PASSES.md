# Depth, semantic IDs and CelOutline

Apply a cut and hold the frame. Request the extra passes through Jackdaw's `call_operator`.

```json
{"id":"il_teatrino.cut.capture","history":false,"params":{"path":"shot.png","width":960,"height":402,"cel":true}}
```

The default remains PBR only. The optional batch uses one camera pose, projection, frame and resolution. Two isolated layers render flat mesh copies with live transforms, visibility, skinning and morph weights. The data cameras omit post effects, MSAA, dithering and tonemapping. The data passes describe solid mesh silhouettes. Texture cutouts, transparent blending and lens effects on the PBR image can differ from those silhouettes.

| Output | Meaning |
| --- | --- |
| `shot.png` | RGB PBR still |
| `shot.png.depth.png` | Linear 16-bit greyscale ray distance. Decode metres with `30 * (1 - value / 65535)`. Background and distances at or beyond 30 m are black. |
| `shot.png.semantic.png` | RGB placement mask. Black is background. See `renderer.semantic_ids` for ID to byte triplets. |
| `shot.png.cel.png` | Two-tone CelOutline shading and resolution-dependent outlines |
| `shot.png.sample.json` | The completion marker, published last. Includes dimensions and BLAKE3 hashes for `png`, `depth`, `semantic_id` and `cel`. |

Use `CorePlacementBinding.placement_id` for stable colours across applications. Without a binding the extension uses the scene node ID, falling back to the runtime root entity for anonymous meshes. Jackdaw stores node IDs when it saves a scene. A hand-written `.bsn` without them gets new IDs, and new mask colours, each time it opens. Runtime IDs can change on reload. A mask colour collision cancels the batch. Changing the frame, successfully loading a core scene or reaching the readiness timeout also cancels pending capture. This applies even if a reloaded scene has the same cut name and frame.

You can repeat a capture at the same base path if both have `"preview": true`. A [photo](CUTS.md#takes) needs a free path. A batch cannot replace an auxiliary PNG with its own independent sample record. A standalone capture also cannot overwrite an auxiliary PNG listed in a batch record. Use separate paths for concurrent editor instances. Wait for the new sample record and check the hashes before consuming the files.

## What a sample record guarantees

- Every participating file was found and hashed. A capture with a missing asset is never published. `il_teatrino.cut.readiness` reports `missing_assets:N` and names the files.
- All images come from one readback batch. The camera, frame, scene revision, material bindings and renderer settings are recorded when the batch is requested. If one changes before the images arrive, the request is cancelled. The asset files are hashed again before publication.
- The complete batch is written to temporary files first. The old record is withdrawn, the images are renamed, and the new record is renamed last. A journal at `<path>.publish.json` lets the next capture at that path finish or undo a publication that was interrupted. An image without its record is therefore never a finished capture.
- Selection boxes and other editor lines are hidden while a capture is pending.
- `last_error` in the readiness report explains the most recent cancellation.

PBR images are dithered. With `cel` enabled dithering is off, because it would speckle the shading threshold, so `shot.png` differs by up to one level between the two modes.

The [capture module](../src/capture.rs) owns the data passes and the [cel compositor](../src/capture/cel.rs). Its CPU tests cover shading, silhouettes, depth discontinuities, clipping and line widths. Run the [rendering test](DEVELOPMENT.md) to check actual offscreen output.
