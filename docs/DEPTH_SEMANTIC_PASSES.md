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
| `shot.png.sample.json` | Published last. Includes dimensions and BLAKE3 hashes for `png`, `depth`, `semantic_id` and `cel`. |

Use `CorePlacementBinding.placement_id` for stable colours across applications. Without a binding the extension uses the scene node ID, falling back to the runtime root entity for anonymous meshes. Runtime IDs can change on reload. A mask colour collision cancels the batch. Changing the frame, successfully loading a core scene or reaching the readiness timeout also cancels pending capture. This applies even if a reloaded scene has the same cut name and frame.

You can repeat a capture at the same base path. A batch cannot replace an auxiliary PNG with its own independent sample record. A standalone capture also cannot overwrite an auxiliary PNG listed in a batch record. Use separate paths for concurrent editor instances. Wait for the new sample record and check the hashes before consuming the files.

The [capture module](../src/capture.rs) owns the data passes and the [cel compositor](../src/capture/cel.rs). Its CPU tests cover shading, silhouettes, depth discontinuities, clipping and line widths. Run the [rendering test](DEVELOPMENT.md) to check actual offscreen output.
