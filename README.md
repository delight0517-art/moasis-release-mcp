# M-Oasis Release MCP

An open-source Rust MCP server for chat-first app-release work. It gives an AI chat a small durable release notebook and an explicit, one-operation approval record. App-store, browser, signing, payment and account integrations are separate adapters; this core does not pretend that a saved checkpoint is a submission.

## What works in this first slice

- `release_job_resume` loads a prior checkpoint or creates a new local one.
- `release_job_checkpoint` saves status, version, next action, blocker and short evidence notes.
- `release_requirement_record` and `release_requirements_list` capture every user, seller, and policy ask as an evidence-tracked checklist.
- `release_source_review_record` records the exact source, freshness, full-page/newest-attachment review and readback evidence.
- `release_reply_readiness` blocks Android review readiness until exact-build reviewer access, Alpha roster, and sensitive-data disclosure/consent/Data safety evidence are verified; it also blocks completion replies until the newest source is recorded, every checklist item is done with evidence, and approvals are resolved.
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
### Google Play 심사용 접근 정보

Play Console이 로그인 세부정보 누락으로 검토를 막으면, 현재 AI가
`release_play_review_access`를 `request`로 호출합니다. 반환된 질문을 현재 채팅에서 보여 주고
사용자가 고른 답을 같은 작업에 기록합니다. 계정 정보는 도구 인자가 아닌 Play Console에 직접 입력합니다.
사용자가 입력 완료를 알리면 AI가 해당 앱의 게시 개요를 다시 읽고, 경고가 해소됐다는 근거를
`release_requirement_record`에 저장합니다. 그 전까지 출시 완료 답장은 계속 차단됩니다.

### Mac MCP 자동 설치

서버 환경에 `MOASIS_RELEASE_MCP_DELIVERY_CHECKOUT`을 검증된 이 저장소의 절대 경로로 지정합니다.
사용자가 M-Oasis MCP 설치 갱신을 요청하면 같은 세션의 `release_macos_delivery` 도구를
`mode: install`로 호출합니다. 설치 권한이 필요 없는 점검은 `mode: check_ci`를 사용합니다.
현재 커밋의 GitHub Actions 실행을 자동으로 찾고, Linux·macOS·Windows가 모두 통과해야
Space Keeper의 용량 회수와 가드된 빌드, 설치가 순서대로 진행됩니다.

로컬 CLI로도 같은 흐름을 실행할 수 있습니다.

```sh
python3 scripts/deliver-macos.py
```

`--ci-only`는 실제 CI 결과만 읽습니다. 설치 성공 후에는 현재 연결된 MCP에서
단계 판정을 직접 호출해 새 버전이 적용됐는지 확인합니다. 디톡스 판매자 회신은
별도의 Google Play 출시 판정을 통해 테스터 참여와 설치 확인이 끝난 뒤 진행합니다.
