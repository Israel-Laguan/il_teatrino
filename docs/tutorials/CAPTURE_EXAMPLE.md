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

The operator queues the capture; it does not mean the image has finished writing. Capture uses observable readiness (no fixed tick wait): it waits until cut actors, pending clips/garments, asynchronous dependency-complete BLAKE3 asset digests, zero waiting GPU pipelines, and the requested sample epoch are all ready. Inspect readiness at any time with:

```text
call_operator
{"id":"il_teatrino.cut.readiness","history":false,"params":{}}
```

Only one capture can be pending. A sample change (changing the active cut or frame) or a 30-second readiness timeout cancels the capture and removes the pending request without publishing output.

When ready, capture publishes two files atomically from the same immutable sample:

- `/tmp/il-teatrino-shot.png`
- `/tmp/il-teatrino-shot.png.sample.json` — contains `sample_id` (BLAKE3 of the record), `png` (`blake3`, `bytes`, `width`, `height`), `renderer` settings (lens/roll/post-process/resolution), dependency-complete `assets` digests (`digest_status`, `missing_assets`), `levels`, `constraints` residuals, and `fk` coverage/error diagnostics.

For the standalone scene/joint provenance sidecar (`<path>.provenance.json`), call `il_teatrino.cut.write_provenance` separately with the intended cut active:

```text
call_operator
{"id":"il_teatrino.cut.write_provenance","history":false,"params":{"cut":"CUT-01","path":"/tmp/il-teatrino-shot.png"}}
```

Frames are zero-based. Capture paths must end in `.png`; the supported dimensions are 1 to 4096 pixels on each side. For more operator details and failure behavior, see [MCP tools](../MCP_TOOLS.md).
