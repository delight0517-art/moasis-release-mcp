# Release evidence gates

Every release job and every MCP feature has separate source, executable, live-client, action and provider evidence. Never substitute one for another.

## MCP feature gate

1. **Source:** inspect the exact edited files and their public/private boundary.
2. **Build:** compile the exact binary and record its version or digest.
3. **Connected tool list:** ask the currently connected MCP client for `tools/list`; find the exact tool name and schema there. A local binary listing is only local binary evidence.
4. **Actual invocation:** call the tool through that same client and inspect the tool result. Unknown IDs and replayed approval IDs must fail without changing state.
5. **Action result:** when a platform adapter is added, read back the exact target from that provider. An approval response alone is not an action result.

If the connected client has a stale schema, report the executable as updated and the chat as pending MCP reconnect. Do not call the feature available in that chat and do not restart unrelated clients to force it.

## Seller and completion-reply gate

Before acting on a seller's message or guide, resume the exact release job, read the newest linked source and its newest attachments, record the exact URL/title/freshness/completeness and readback evidence with `release_source_review_record`, capture each distinct request as a checklist item with a source pointer, classify its risk, and preserve the current provider state. Complete safe authorized items and attach readback evidence. Mark policy-sensitive, payment, authentication, or unavailable work blocked with the exact reason; never label it done. Call `release_reply_readiness` before sending a completion reply. Readiness remains false until a source is recorded as latest, the checklist is non-empty and fully evidenced, and no approval remains pending. A blocked checklist is reported to the user for a decision, not represented as completed. Do not send a second clarification message when the existing seller reply has not resolved the material blocker.

## App release gate

### Google Play closed tests

Run `release_reply_readiness` before review submission, tester invitation and any claim that testing is ready. Record each item with `release_requirement_record`, concrete provider or tester evidence, and the current checkpoint's exact `verified_version`.

Before Google Play review submission, complete `play-sensitive-data-disclosure-consent` for the exact current build. Inspect Android permissions, native bridges, app code, SDKs and background jobs for personal or sensitive data access, collection, use and sharing. When disclosure is required, verify that the app itself presents a prominent disclosure during normal use, identifies the data, purpose and recipients, and does so before requesting runtime permissions or accessing the data. Verify that access is gated on a clear affirmative consent action; dismissing or leaving the disclosure must not count as consent. Reconcile the implementation with Play Console's Data safety answers. If the app has no such flows, record the source audit evidence supporting that conclusion. Never mark this requirement done from a privacy-policy link alone, a permission prompt, a screenshot of a draft, or a previous build's evidence.

| Stage | Required readback |
| --- | --- |
| Review submission | `play-reviewer-access`: verify reviewer access on the actual build and check that Play Console accepts the declaration. `play-alpha-tester-roster`: verify the intended list is selected on the exact closed track. `play-sensitive-data-disclosure-consent`: audit exact-build sensitive-data flows, in-app prominent disclosure, affirmative consent before access, and matching Data safety answers. |
| Tester invitation | `play-alpha-published`: confirm the exact Alpha changes are approved and available to testers in Play Console. A Publisher API `completed` track value, opt-in URL, or a saved draft cannot establish this. |
| Completion reply | `verify-tester-opt-in-and-install`: receive confirmation of both web opt-in and actual installation by an eligible tester for the current build. |

If the Console and Publisher API disagree on the build, reconcile them before marking any gate done. Show the reviewer-access question before attempting submission when access proof is missing. A blocked gate permits a factual progress update, with no instruction to install until the invitation gate passes.

Follow `google_play.next_step` as a conditional workflow. Reviewer access and roster evidence can be gathered independently. The server rejects publication evidence before both are verified for the current build, and rejects tester installation evidence before publication. External actions stay with their adapters and the caller's explicit authorization.

The same Rust state transition rules run on macOS, Windows and Linux. CI runs the same persisted-state regression suite on all three hosts. An unavailable provider adapter keeps its stage waiting for evidence. State is local to each MCP server: when moving a job across hosts, load the app, build and evidence through the shared checkpoint or use the same MCP server before proceeding.

For each platform, store app identity, version/build, artifact hash, submission ID, review state and provider readback as distinct evidence. A submitted build is not an approved release; a released build is not proof that a separate platform updated. Save store rejection reasons verbatim in a private, access-controlled task record, then link the corrected requirement to the next preflight.

Every write-capable adapter must show the exact action, target and consequential details to the chat before requesting user approval. Approval IDs are one-time, target-bound and consumed atomically with the guarded action. Never infer authorization from an old approval, another task, or a status message.
