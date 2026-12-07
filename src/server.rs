// @moasis-feature:chat-first-release-mcp
// @provenance:rogan-core
use crate::state::{
    now_unix_secs, validate_job_id, ApprovalRequest, ReleaseJob, ReleaseRequirement,
    ReleaseSourceReview, StateStore,
};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{schemars, tool, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone)]
pub struct ReleaseMcp {
    store: StateStore,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ResumeArgs {
    /// Stable release job identifier.
    job_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct CheckpointArgs {
    /// Stable release job identifier; use letters, digits, '-' or '_'.
    job_id: String,
    /// App name or bundle/package identifier.
    app: String,
    /// Release platform, for example ios, android, macos, windows, steam, or web.
    platform: String,
    /// App version currently being prepared.
    version: String,
    /// Current release status.
    status: String,
    /// Most recently completed or active step.
    step: String,
    /// One concrete next action.
    next_action: String,
    /// Current observable blocker, or empty string.
    blocker: String,
    /// Short, non-secret evidence notes to preserve across chats.
    evidence: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ApprovalRequestArgs {
    /// Unique approval identifier created by the calling agent.
    prompt_id: String,
    /// Release job this action belongs to.
    job_id: String,
    /// Exact MCP action that is waiting for approval.
    tool: String,
    /// Exact target, such as app/version or store record.
    target: String,
    /// Concise non-secret summary of the proposed action.
    args_summary: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct ApprovalDecisionArgs {
    /// Exact ID from approval_list; must still be pending.
    prompt_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct RequirementRecordArgs {
    /// Stable release job identifier.
    job_id: String,
    /// Stable requirement identifier for this job.
    requirement_id: String,
    /// Source pointer such as seller-message:2026-12-07 or policy:closed-testing.
    source_ref: String,
    /// One concrete requested outcome extracted from the source.
    description: String,
    /// captured, in_progress, done, or blocked.
    status: String,
    /// read_only, reversible, external_write, payment, policy_sensitive, or human_input.
    risk_class: String,
    /// Concrete source/provider evidence; required when status is done.
    evidence: String,
    /// Observable blocker; required when status is blocked.
    blocker: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct JobArgs {
    /// Stable release job identifier.
    job_id: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
struct SourceReviewRecordArgs {
    /// Stable release job identifier.
    job_id: String,
    /// Stable identifier for this reviewed source.
    source_id: String,
    /// Source pointer such as seller-guide:2026-12-07.
    source_ref: String,
    /// Exact HTTP(S) page URL or stable local policy URI.
    url: String,
    /// Page or document title.
    title: String,
    /// latest, current, or historical. At least one latest source is required before a completion reply.
    freshness: String,
    /// What parts and newest attachments were checked, or why the source was incomplete.
    completeness_note: String,
    /// Evidence locator such as a browser readback or API response reference.
    evidence: String,
}

impl ReleaseMcp {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            store: StateStore::from_environment()?,
        })
    }

    fn result<T: Serialize>(&self, value: &T) -> CallToolResult {
        match serde_json::to_string(value) {
            Ok(json) => CallToolResult::success(vec![ContentBlock::text(json)]),
            Err(error) => CallToolResult::error(vec![ContentBlock::text(format!(
                "serialize tool result: {error}"
            ))]),
        }
    }

    fn error(&self, error: impl std::fmt::Display) -> CallToolResult {
        CallToolResult::error(vec![ContentBlock::text(error.to_string())])
    }

    fn record_requirement(&self, args: RequirementRecordArgs) -> CallToolResult {
        let requirement = ReleaseRequirement {
            requirement_id: args.requirement_id,
            job_id: args.job_id,
            source_ref: args.source_ref,
            description: args.description,
            status: args.status,
            risk_class: args.risk_class,
            evidence: args.evidence,
            blocker: args.blocker,
            updated_at_secs: now_unix_secs(),
        };
        match self.store.record_requirement(requirement) {
            Ok(item) => self.result(&item),
            Err(error) => self.error(error),
        }
    }

    fn record_source_review(&self, args: SourceReviewRecordArgs) -> CallToolResult {
        let review = ReleaseSourceReview {
            source_id: args.source_id,
            job_id: args.job_id,
            source_ref: args.source_ref,
            url: args.url,
            title: args.title,
            freshness: args.freshness,
            completeness_note: args.completeness_note,
            evidence: args.evidence,
            updated_at_secs: now_unix_secs(),
        };
        match self.store.record_source_review(review) {
            Ok(item) => self.result(&item),
            Err(error) => self.error(error),
        }
    }
}

#[tool_router(server_handler)]
impl ReleaseMcp {
    #[tool(
        description = "Load a release job saved by a previous chat or create an empty resumable checkpoint. This tool returns local state only and does not contact an app store."
    )]
    async fn release_job_resume(&self, Parameters(args): Parameters<ResumeArgs>) -> CallToolResult {
        if let Err(error) = validate_job_id(&args.job_id) {
            return self.error(error);
        }
        match self.store.update(|state| {
            if let Some(job) = state.jobs.iter().find(|job| job.job_id == args.job_id) {
                return Ok(job.clone());
            }
            let job = ReleaseJob {
                job_id: args.job_id.clone(),
                app: String::new(),
                platform: String::new(),
                version: String::new(),
                status: "queued".into(),
                step: "created".into(),
                next_action: "Describe the app, platform and requested release version, then save a checkpoint.".into(),
                blocker: String::new(),
                evidence: Vec::new(),
                updated_at_secs: now_unix_secs(),
            };
            state.jobs.push(job.clone());
            Ok(job)
        }) {
            Ok(job) => self.result(&job),
            Err(error) => self.error(error),
        }
    }

    #[tool(
        description = "Save the current release checkpoint so a later chat can resume with the same state, next action, blocker and evidence."
    )]
    async fn release_job_checkpoint(
        &self,
        Parameters(args): Parameters<CheckpointArgs>,
    ) -> CallToolResult {
        if let Err(error) = validate_job_id(&args.job_id) {
            return self.error(error);
        }
        const STATUSES: [&str; 6] = [
            "queued",
            "in_progress",
            "waiting_user",
            "blocked",
            "submitted",
            "released",
        ];
        if !STATUSES.contains(&args.status.as_str()) {
            return self.error(
                "status must be queued, in_progress, waiting_user, blocked, submitted, or released",
            );
        }
        match self.store.update(|state| {
            let job = ReleaseJob {
                job_id: args.job_id.clone(),
                app: args.app.trim().to_string(),
                platform: args.platform.trim().to_ascii_lowercase(),
                version: args.version.trim().to_string(),
                status: args.status.clone(),
                step: args.step.trim().to_string(),
                next_action: args.next_action.trim().to_string(),
                blocker: args.blocker.trim().to_string(),
                evidence: args.evidence.clone(),
                updated_at_secs: now_unix_secs(),
            };
            if let Some(existing) = state
                .jobs
                .iter_mut()
                .find(|item| item.job_id == args.job_id)
            {
                *existing = job.clone();
            } else {
                state.jobs.push(job.clone());
            }
            Ok(job)
        }) {
            Ok(job) => self.result(&job),
            Err(error) => self.error(error),
        }
    }

    #[tool(
        description = "Capture one requirement from the user's request, the latest seller message/guide, or official policy. Record every distinct instruction before acting. Mark done only with concrete evidence; classify payments, external writes, policy-sensitive work, and human input."
    )]
    async fn release_requirement_record(
        &self,
        Parameters(args): Parameters<RequirementRecordArgs>,
    ) -> CallToolResult {
        self.record_requirement(args)
    }

    #[tool(
        description = "Record the exact seller, store, or policy source reviewed, including freshness and whether the full page and newest attachments were read. A completion reply stays blocked until a source is explicitly recorded as latest with a readback evidence locator."
    )]
    async fn release_source_review_record(
        &self,
        Parameters(args): Parameters<SourceReviewRecordArgs>,
    ) -> CallToolResult {
        self.record_source_review(args)
    }

    #[tool(
        description = "List the complete requirements extracted for one release job, with status, risk class, evidence and blockers."
    )]
    async fn release_requirements_list(
        &self,
        Parameters(args): Parameters<JobArgs>,
    ) -> CallToolResult {
        match self.store.list_requirements(&args.job_id) {
            Ok(items) => self.result(&items),
            Err(error) => self.error(error),
        }
    }

    #[tool(
        description = "Check whether a completion reply may be sent. Returns ready=false until the newest source is recorded as reviewed, a non-empty checklist is all done with evidence, and no approval remains pending. This checks readiness only; it does not send a message."
    )]
    async fn release_reply_readiness(
        &self,
        Parameters(args): Parameters<JobArgs>,
    ) -> CallToolResult {
        match self.store.reply_readiness(&args.job_id) {
            Ok(result) => self.result(&result),
            Err(error) => self.error(error),
        }
    }

    #[tool(
        description = "Create a specific pending approval record for a proposed release action. Creating a request does not grant consent or execute the action; the user must approve it in chat."
    )]
    async fn approval_request(
        &self,
        Parameters(args): Parameters<ApprovalRequestArgs>,
    ) -> CallToolResult {
        if let Err(error) = validate_job_id(&args.job_id) {
            return self.error(error);
        }
        if args.prompt_id.trim().is_empty()
            || args.prompt_id.len() > 180
            || args.tool.trim().is_empty()
            || args.target.trim().is_empty()
        {
            return self
                .error("prompt_id, tool, and target must be non-empty and within size limits");
        }
        let request = ApprovalRequest {
            prompt_id: args.prompt_id.clone(),
            job_id: args.job_id.clone(),
            tool: args.tool.trim().to_string(),
            target: args.target.trim().to_string(),
            args_summary: args.args_summary.trim().to_string(),
            status: "pending".into(),
            decision: None,
            decided_at_secs: None,
            updated_at_secs: now_unix_secs(),
        };
        match self.store.create_approval(request) {
            Ok(request) => self.result(&request),
            Err(error) => self.error(error),
        }
    }

    #[tool(description = "List approval requests and decisions stored locally by this MCP server.")]
    async fn approval_list(&self) -> CallToolResult {
        match self.store.list_approvals() {
            Ok(items) => self.result(&items),
            Err(error) => self.error(error),
        }
    }

    #[tool(
        description = "Record a one-time approval for the exact existing pending request. Unknown and already-decided IDs are rejected. This records consent only; it does not execute the action, and an external write adapter must consume the approval atomically with its action."
    )]
    async fn approval_approve_once(
        &self,
        Parameters(args): Parameters<ApprovalDecisionArgs>,
    ) -> CallToolResult {
        if args.prompt_id.trim().is_empty() {
            return self.error("prompt_id must not be empty");
        }
        match self.store.approve_once(&args.prompt_id) {
            Ok(request) => self.result(&request),
            Err(error) => self.error(error),
        }
    }
}
