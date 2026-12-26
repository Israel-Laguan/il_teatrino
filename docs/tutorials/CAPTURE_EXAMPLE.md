# Tutorial: capture a cut frame

This example uses Jackdaw's MCP `call_operator` tool. Connect MCP as described in [MCP tools](../MCP_TOOLS.md), open a scene with a cut named `CUT-01`, and use a path writable by the editor process.

Apply frame 10:

```text
call_operator
{"id":"il_teatrino.cut.apply","history":false,"params":{"name":"CUT-01","frame":10.0}}
```

Queue a 960 × 402 PNG capture:

```text
call_operator
{"id":"il_teatrino.cut.capture","history":false,"params":{"path":"/tmp/il-teatrino-shot.png","width":960,"height":402}}
```

This photo also becomes a [take](../CUTS.md#takes) of the cut. The path must be free, because a photo never replaces a file. Add `"preview":true` for a trial, which makes no take and may replace another preview.

The operator queues the capture; it does not mean the image has finished writing. Capture uses observable readiness (no fixed tick wait): it waits for cut actors, pending clips and garments, the asynchronous asset digest job, zero waiting GPU pipelines, and the requested sample epoch. Inspect readiness at any time with:

```text
call_operator
{"id":"il_teatrino.cut.readiness","history":false,"params":{}}
```

Only one capture can be pending. Changing the active cut or frame, an edit of the scene, its materials or its asset files, or a 30-second readiness timeout cancels the capture. An older preview at that path then stays as it was. `last_error` in the readiness report gives the reason.

When ready, capture publishes the PNG first and the sample record last:

- `/tmp/il-teatrino-shot.png`
- `/tmp/il-teatrino-shot.png.sample.json` — contains `sample_id` (BLAKE3 of the record), `png` (`blake3`, `bytes`, `width`, `height`), `renderer` settings, `assets` digests, `digest_status`, `materials`, `levels`, `constraints`, and `fk` diagnostics.

For a photo, `last_photo` in the readiness report has the number of its take, and `settings` in the record is the `print` of that take.

Wait for the sample record. Its arrival means the whole batch is in place. Verify `png.blake3` against the PNG if another process may write to the same path. A capture with missing assets is not published, so `digest_status` is always `complete`.

For the standalone scene/joint provenance sidecar (`<path>.provenance.json`), call `il_teatrino.cut.write_provenance` separately with the intended cut active:

```text
call_operator
{"id":"il_teatrino.cut.write_provenance","history":false,"params":{"cut":"CUT-01","path":"/tmp/il-teatrino-shot.png"}}
```

Frames are zero-based. Capture paths must end in `.png`; the supported dimensions are 1 to 4096 pixels on each side. For more operator details and failure behavior, see [MCP tools](../MCP_TOOLS.md).
