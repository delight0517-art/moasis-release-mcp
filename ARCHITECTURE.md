# Chat-first architecture

This repository is an independent product boundary. It does not import the legacy Starnet/M-Oasis app, its UI, local paths, account database, browser session, or dispatcher. The older app can remain available during migration, but it is not a runtime dependency of this MCP.

```text
User
  -> AI chat / agent (intent, planning, explanation, user-visible approvals)
       -> M-Oasis Release MCP (portable release state and policy tools)
            -> platform adapters (store APIs, build/signing, feedback inbox)
            -> browser adapter (3F Browser preferred when installed)
```

## Ownership boundaries

- **Chat / agent:** owns the conversation, asks for missing app details, explains proposed actions, and obtains explicit user authorization for consequential changes.
- **Release MCP core:** owns deterministic job checkpoints and pending/approved-once records. It exposes those through MCP so another compatible chat can resume from the saved state.
- **Adapters:** own platform-specific API and browser actions. A write adapter must check the exact target and consume a matching one-time approval as part of the same action path. A plain approval record is not evidence that the action ran.
- **3F Browser adapter:** preferred interactive-browser route when the user has it configured. It is optional and independently versioned; this core neither bundles 3F nor stores browser credentials.
- **Optional UI:** can display or edit MCP-owned state later, but it must remain a client of the same MCP contract. The UI is not the release engine or the only place where state can be resumed.

## Separation rule

New release features belong here or in a separately versioned adapter crate. Do not copy from the legacy Starnet checkout. If a behavior must be migrated, specify its public contract, reimplement it against this crate's typed interfaces, and validate the new source independently. Keep legacy and new task stores separate until an explicit, read-back-verified migration exists.

## Current boundary

The initial implementation has local job and approval persistence only. Browser control, store APIs, credentials, backup/sync, notifications and feedback scheduling are not implemented here. Each adapter gets its own capability/readiness result so unavailable integrations are visible to the calling chat rather than reported as success.
