# M-Oasis Release MCP

An open-source Rust MCP server for chat-first app-release work. It gives an AI chat a small durable release notebook and an explicit, one-operation approval record. App-store, browser, signing, payment and account integrations are separate adapters; this core does not pretend that a saved checkpoint is a submission.

## What works in this first slice

- `release_job_resume` loads a prior checkpoint or creates a new local one.
- `release_job_checkpoint` saves status, version, next action, blocker and short evidence notes.
- `release_requirement_record` and `release_requirements_list` capture every user, seller, and policy ask as an evidence-tracked checklist.
- `release_source_review_record` records the exact source, freshness, full-page/newest-attachment review and readback evidence.
- `release_reply_readiness` blocks a completion reply until the newest source is recorded, every checklist item is done with evidence, and approvals are resolved.
- `approval_request` records a specific proposed action as pending.
- `approval_list` returns the saved approval records.
- `approval_approve_once` approves only the exact existing pending ID, once. It refuses unknown or already-decided IDs and does not execute the action.

This is the continuity and approval core. It does not yet submit builds to a store, control a browser, handle credentials, send messages, or recruit testers.

## Build and connect

Requires Rust 1.88 or newer. The server uses the official Rust MCP SDK and stdio transport.

```sh
cargo install --path . --locked
```

For Codex, add the server to `~/.codex/config.toml`:

```toml
[mcp_servers.moasis-release]
command = "moasis-release-mcp"
```

Restart or reconnect the MCP client after changing its configuration. A rebuilt executable does not update a tool schema already loaded by an active chat. Verify `tools/list` from the connected client before claiming that a tool is available there.

## State and privacy

State is stored locally in `state.json`, protected by an inter-process lock and atomic replacement. Set `MOASIS_RELEASE_MCP_STATE_DIR` to choose another directory. Otherwise the server uses the platform's state-data location (`$XDG_STATE_HOME/moasis-release-mcp`, `%LOCALAPPDATA%/MoasisReleaseMcp`, or `~/.local/state/moasis-release-mcp`). On Unix, the directory is mode `0700` and files are mode `0600`.

Do not put passwords, passkeys, cookies, API tokens, payment details, or personal tester data in checkpoints or approval summaries. The state is local to one machine; synchronization and receiver acknowledgements are separate features and are not claimed by this release.

## Design

See [ARCHITECTURE.md](ARCHITECTURE.md), [RELEASE_GATES.md](RELEASE_GATES.md), and [SECURITY.md](SECURITY.md).

## License

MIT. See [LICENSE](LICENSE).
