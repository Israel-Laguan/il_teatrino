# Tutorial: connect an MCP client

Il Teatrino does not run a separate MCP server. Jackdaw provides the MCP transport and exposes extension operators through `call_operator`.

Configure your MCP client to start Jackdaw for the project you want to direct. Replace the project path with an absolute path on your machine:

```json
{
  "mcpServers": {
    "jackdaw": {
      "command": "jd",
      "args": ["mcp", "--project", "/absolute/path/to/project"]
    }
  }
}
```

Open the same project and scene in Jackdaw. Ask the client for `status`, then call `list_operators` with `{"prefix":"il_teatrino."}`. Use `describe_operator` to inspect an operation, and `call_operator` to invoke it. For example, see [Capture a cut frame](CAPTURE_EXAMPLE.md). Jackdaw's MCP setup and operator behavior are covered in the [full MCP guide](../MCP_TOOLS.md).
