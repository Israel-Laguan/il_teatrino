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

The operator queues the capture; it does not mean the image has finished writing. Wait for completion and inspect the PNG before changing the active cut or frame. Only one capture can be pending. A readiness timeout or a sample change can cancel it. To write provenance, call `il_teatrino.cut.write_provenance` separately with the intended cut active:

```text
call_operator
{"id":"il_teatrino.cut.write_provenance","history":false,"params":{"cut":"CUT-01","path":"/tmp/il-teatrino-shot.png"}}
```

Frames are zero-based. Capture paths must end in `.png`; the supported dimensions are 1 to 4096 pixels on each side. For more operator details and failure behavior, see [MCP tools](../MCP_TOOLS.md).
