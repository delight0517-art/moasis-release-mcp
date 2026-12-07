# Release evidence gates

Every release job and every MCP feature has separate source, executable, live-client, action and provider evidence. Never substitute one for another.

## MCP feature gate

1. **Source:** inspect the exact edited files and their public/private boundary.
2. **Build:** compile the exact binary and record its version or digest.
3. **Connected tool list:** ask the currently connected MCP client for `tools/list`; find the exact tool name and schema there. A local binary listing is only local binary evidence.
4. **Actual invocation:** call the tool through that same client and inspect the tool result. Unknown IDs and replayed approval IDs must fail without changing state.
5. **Action result:** when a platform adapter is added, read back the exact target from that provider. An approval response alone is not an action result.

If the connected client has a stale schema, report the executable as updated and the chat as pending MCP reconnect. Do not call the feature available in that chat and do not restart unrelated clients to force it.

## App release gate

For each platform, store app identity, version/build, artifact hash, submission ID, review state and provider readback as distinct evidence. A submitted build is not an approved release; a released build is not proof that a separate platform updated. Save store rejection reasons verbatim in a private, access-controlled task record, then link the corrected requirement to the next preflight.

Every write-capable adapter must show the exact action, target and consequential details to the chat before requesting user approval. Approval IDs are one-time, target-bound and consumed atomically with the guarded action. Never infer authorization from an old approval, another task, or a status message.
