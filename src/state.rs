// @moasis-feature:chat-first-release-mcp
// @provenance:rogan-core
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub struct StateStore {
    root: PathBuf,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StateData {
    #[serde(default)]
    pub jobs: Vec<ReleaseJob>,
    #[serde(default)]
    pub requirements: Vec<ReleaseRequirement>,
    #[serde(default)]
    pub source_reviews: Vec<ReleaseSourceReview>,
    #[serde(default)]
    pub approvals: Vec<ApprovalRequest>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReleaseJob {
    pub job_id: String,
    pub app: String,
    pub platform: String,
    pub version: String,
    pub status: String,
    pub step: String,
    pub next_action: String,
    pub blocker: String,
    pub evidence: Vec<String>,
    pub updated_at_secs: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ApprovalRequest {
    pub prompt_id: String,
    pub job_id: String,
    pub tool: String,
    pub target: String,
    pub args_summary: String,
    pub status: String,
    pub decision: Option<String>,
    pub decided_at_secs: Option<u64>,
    pub updated_at_secs: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReleaseRequirement {
    pub requirement_id: String,
    pub job_id: String,
    pub source_ref: String,
    pub description: String,
    pub status: String,
    pub risk_class: String,
    pub evidence: String,
    pub blocker: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verified_version: Option<String>,
    pub updated_at_secs: u64,
}

// @moasis-feature:android-release-readiness
const PLAY_PRE_SUBMIT: [&str; 3] = [
    "play-reviewer-access",
    "play-alpha-tester-roster",
    "play-sensitive-data-disclosure-consent",
];
const PLAY_PUBLISHED: &str = "play-alpha-published";
const PLAY_TESTER_INSTALL: &str = "verify-tester-opt-in-and-install";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlayReadiness {
    pub review_submission_ready: bool,
    pub tester_invite_ready: bool,
    pub tester_install_verified: bool,
    pub next_step: String,
    pub missing_current_build_proof: Vec<String>,
}

// @moasis-feature:ordered-play-release-workflow
fn current_build_proof(requirements: &[ReleaseRequirement], job: &ReleaseJob, id: &str) -> bool {
    !job.version.trim().is_empty()
        && requirements.iter().any(|item| {
            item.job_id == job.job_id
                && item.requirement_id == id
                && item.status == "done"
                && !item.evidence.trim().is_empty()
                && item.verified_version.as_deref() == Some(job.version.as_str())
        })
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReplyReadiness {
    pub job_id: String,
    pub ready: bool,
    pub checklist_recorded: bool,
    pub latest_source_reviewed: bool,
    pub reviewed_sources: Vec<ReleaseSourceReview>,
    pub unresolved_requirements: Vec<ReleaseRequirement>,
    pub pending_approval_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub google_play: Option<PlayReadiness>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ReleaseSourceReview {
    pub source_id: String,
    pub job_id: String,
    pub source_ref: String,
    pub url: String,
    pub title: String,
    pub freshness: String,
    pub completeness_note: String,
    pub evidence: String,
    pub updated_at_secs: u64,
}

struct LockedFile(File);

impl Drop for LockedFile {
    fn drop(&mut self) {
        let _ = FileExt::unlock(&self.0);
    }
}

impl StateStore {
    pub fn from_environment() -> Result<Self, String> {
        let root = if let Some(path) = std::env::var_os("MOASIS_RELEASE_MCP_STATE_DIR") {
            PathBuf::from(path)
        } else if cfg!(windows) {
            std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .ok_or("LOCALAPPDATA is not set; set MOASIS_RELEASE_MCP_STATE_DIR")?
                .join("MoasisReleaseMcp")
        } else if let Some(path) = std::env::var_os("XDG_STATE_HOME") {
            PathBuf::from(path).join("moasis-release-mcp")
        } else {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .ok_or("HOME is not set; set MOASIS_RELEASE_MCP_STATE_DIR")?
                .join(".local/state/moasis-release-mcp")
        };

        Ok(Self { root })
    }

    pub fn inspect<R>(
        &self,
        operation: impl FnOnce(&StateData) -> Result<R, String>,
    ) -> Result<R, String> {
        let _guard = self.lock()?;
        let data = self.read_data()?;
        operation(&data)
    }

    pub fn update<R>(
        &self,
        operation: impl FnOnce(&mut StateData) -> Result<R, String>,
    ) -> Result<R, String> {
        let _guard = self.lock()?;
        let mut data = self.read_data()?;
        let result = operation(&mut data)?;
        self.write_data(&data)?;
        Ok(result)
    }

    pub fn list_approvals(&self) -> Result<Vec<ApprovalRequest>, String> {
        self.inspect(|state| Ok(state.approvals.clone()))
    }

    pub fn create_approval(&self, request: ApprovalRequest) -> Result<ApprovalRequest, String> {
        self.update(|state| {
            if state
                .approvals
                .iter()
                .any(|item| item.prompt_id == request.prompt_id)
            {
                return Err(format!(
                    "approval ID '{}' already exists",
                    request.prompt_id
                ));
            }
            state.approvals.push(request.clone());
            Ok(request)
        })
    }

    pub fn approve_once(&self, prompt_id: &str) -> Result<ApprovalRequest, String> {
        self.update(|state| {
            let request = state
                .approvals
                .iter_mut()
                .find(|item| item.prompt_id == prompt_id)
                .ok_or_else(|| format!("no approval request found for '{prompt_id}'"))?;
            if request.status != "pending" {
                return Err(format!(
                    "approval '{prompt_id}' is {}, expected pending",
                    request.status
                ));
            }
            let now = now_unix_secs();
            request.status = "approved".into();
            request.decision = Some("once".into());
            request.decided_at_secs = Some(now);
            request.updated_at_secs = now;
            Ok(request.clone())
        })
    }

    pub fn record_requirement(
        &self,
        mut requirement: ReleaseRequirement,
    ) -> Result<ReleaseRequirement, String> {
        validate_job_id(&requirement.job_id)?;
        if requirement.requirement_id.trim().is_empty()
            || requirement.requirement_id.len() > 120
            || requirement.source_ref.trim().is_empty()
            || requirement.description.trim().is_empty()
        {
            return Err("requirement_id, source_ref, and description are required".into());
        }
        const STATUSES: [&str; 4] = ["captured", "in_progress", "done", "blocked"];
        if !STATUSES.contains(&requirement.status.as_str()) {
            return Err("status must be captured, in_progress, done, or blocked".into());
        }
        const RISKS: [&str; 6] = [
            "read_only",
            "reversible",
            "external_write",
            "payment",
            "policy_sensitive",
            "human_input",
        ];
        if !RISKS.contains(&requirement.risk_class.as_str()) {
            return Err("risk_class must be read_only, reversible, external_write, payment, policy_sensitive, or human_input".into());
        }
        if requirement.status == "done" && requirement.evidence.trim().is_empty() {
            return Err("done requirements need concrete verification evidence".into());
        }
        if requirement.status == "blocked" && requirement.blocker.trim().is_empty() {
            return Err("blocked requirements need an observable blocker".into());
        }
        requirement.updated_at_secs = now_unix_secs();

        self.update(|state| {
            let job = state
                .jobs
                .iter()
                .find(|job| job.job_id == requirement.job_id)
                .ok_or_else(|| {
                    format!("release job '{}' has not been resumed", requirement.job_id)
                })?;
            let requires_version = PLAY_PRE_SUBMIT.contains(&requirement.requirement_id.as_str())
                || [PLAY_PUBLISHED, PLAY_TESTER_INSTALL]
                    .contains(&requirement.requirement_id.as_str());
            if requires_version
                && requirement.status == "done"
                && (job.version.trim().is_empty()
                    || requirement.verified_version.as_deref() != Some(job.version.as_str()))
            {
                return Err(
                    "Google Play evidence must name the exact current checkpoint version.".into(),
                );
            }
            if requirement.status == "done" {
                let predecessors: &[&str] = match requirement.requirement_id.as_str() {
                    PLAY_PUBLISHED => &PLAY_PRE_SUBMIT,
                    PLAY_TESTER_INSTALL => {
                        &[PLAY_PRE_SUBMIT[0], PLAY_PRE_SUBMIT[1], PLAY_PUBLISHED]
                    }
                    _ => &[],
                };
                let missing: Vec<_> = predecessors
                    .iter()
                    .copied()
                    .filter(|id| !current_build_proof(&state.requirements, job, id))
                    .collect();
                if !missing.is_empty() {
                    return Err(format!(
                        "Google Play workflow blocked by missing current-build evidence: {}",
                        missing.join(", ")
                    ));
                }
            }
            if let Some(existing) = state.requirements.iter_mut().find(|item| {
                item.job_id == requirement.job_id
                    && item.requirement_id == requirement.requirement_id
            }) {
                *existing = requirement.clone();
            } else {
                state.requirements.push(requirement.clone());
            }
            Ok(requirement)
        })
    }

    pub fn list_requirements(&self, job_id: &str) -> Result<Vec<ReleaseRequirement>, String> {
        validate_job_id(job_id)?;
        self.inspect(|state| {
            if !state.jobs.iter().any(|job| job.job_id == job_id) {
                return Err(format!("release job '{job_id}' has not been resumed"));
            }
            Ok(state
                .requirements
                .iter()
                .filter(|item| item.job_id == job_id)
                .cloned()
                .collect())
        })
    }

    pub fn record_source_review(
        &self,
        mut review: ReleaseSourceReview,
    ) -> Result<ReleaseSourceReview, String> {
        validate_job_id(&review.job_id)?;
        for (name, value) in [
            ("source_id", &review.source_id),
            ("source_ref", &review.source_ref),
            ("url", &review.url),
            ("title", &review.title),
            ("completeness_note", &review.completeness_note),
            ("evidence", &review.evidence),
        ] {
            if value.trim().is_empty() {
                return Err(format!("{name} is required"));
            }
        }
        if !["latest", "current", "historical"].contains(&review.freshness.as_str()) {
            return Err("freshness must be latest, current, or historical".into());
        }
        review.updated_at_secs = now_unix_secs();
        self.update(|state| {
            if !state.jobs.iter().any(|job| job.job_id == review.job_id) {
                return Err(format!(
                    "release job '{}' has not been resumed",
                    review.job_id
                ));
            }
            if let Some(existing) = state
                .source_reviews
                .iter_mut()
                .find(|item| item.job_id == review.job_id && item.source_id == review.source_id)
            {
                *existing = review.clone();
            } else {
                state.source_reviews.push(review.clone());
            }
            Ok(review)
        })
    }

    pub fn reply_readiness(&self, job_id: &str) -> Result<ReplyReadiness, String> {
        validate_job_id(job_id)?;
        self.inspect(|state| {
            let job = state
                .jobs
                .iter()
                .find(|job| job.job_id == job_id)
                .ok_or_else(|| format!("release job '{job_id}' has not been resumed"))?;
            let requirements: Vec<_> = state
                .requirements
                .iter()
                .filter(|item| item.job_id == job_id)
                .cloned()
                .collect();
            let unresolved_requirements: Vec<_> = requirements
                .iter()
                .filter(|item| item.status != "done")
                .cloned()
                .collect();
            let pending_approval_ids: Vec<_> = state
                .approvals
                .iter()
                .filter(|item| item.job_id == job_id && item.status == "pending")
                .map(|item| item.prompt_id.clone())
                .collect();
            let checklist_recorded = !requirements.is_empty();
            let reviewed_sources: Vec<_> = state
                .source_reviews
                .iter()
                .filter(|item| item.job_id == job_id)
                .cloned()
                .collect();
            let latest_source_reviewed = reviewed_sources
                .iter()
                .any(|item| item.freshness == "latest");
            let google_play = job.platform.eq_ignore_ascii_case("android").then(|| {
                let proved = |id: &str| current_build_proof(&requirements, job, id);
                let review_submission_ready = PLAY_PRE_SUBMIT.into_iter().all(proved);
                let tester_invite_ready = review_submission_ready
                    && proved(PLAY_PUBLISHED)
                    && latest_source_reviewed
                    && pending_approval_ids.is_empty();
                let tester_install_verified = tester_invite_ready && proved(PLAY_TESTER_INSTALL);
                let next_step = if !proved(PLAY_PRE_SUBMIT[0]) {
                    "verify_reviewer_access"
                } else if !proved(PLAY_PRE_SUBMIT[1]) {
                    "verify_alpha_tester_roster"
                } else if !proved(PLAY_PRE_SUBMIT[2]) {
                    "verify_sensitive_data_disclosure_and_consent"
                } else if !proved(PLAY_PUBLISHED) {
                    "submit_exact_build_or_wait_for_publication"
                } else if !tester_invite_ready {
                    "resolve_source_review_or_pending_approval"
                } else if !tester_install_verified {
                    "verify_registered_tester_opt_in_and_install"
                } else {
                    "evaluate_completion_reply"
                };
                PlayReadiness {
                    review_submission_ready,
                    tester_invite_ready,
                    tester_install_verified,
                    next_step: next_step.into(),
                    missing_current_build_proof: PLAY_PRE_SUBMIT
                        .into_iter()
                        .chain([PLAY_PUBLISHED, PLAY_TESTER_INSTALL])
                        .filter(|id| !proved(id))
                        .map(str::to_owned)
                        .collect(),
                }
            });
            Ok(ReplyReadiness {
                job_id: job_id.to_string(),
                ready: latest_source_reviewed
                    && checklist_recorded
                    && unresolved_requirements.is_empty()
                    && pending_approval_ids.is_empty()
                    && google_play.as_ref().is_none_or(|play| {
                        play.tester_invite_ready && play.tester_install_verified
                    }),
                checklist_recorded,
                latest_source_reviewed,
                reviewed_sources,
                unresolved_requirements,
                pending_approval_ids,
                google_play,
            })
        })
    }

    fn lock(&self) -> Result<LockedFile, String> {
        fs::create_dir_all(&self.root)
            .map_err(|error| format!("create state directory: {error}"))?;
        restrict_permissions(&self.root, true)?;
        let lock_path = self.root.join("state.lock");
        let file = OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .open(&lock_path)
            .map_err(|error| format!("open state lock: {error}"))?;
        restrict_permissions(&lock_path, false)?;
        file.lock_exclusive()
            .map_err(|error| format!("lock release state: {error}"))?;
        Ok(LockedFile(file))
    }

    fn read_data(&self) -> Result<StateData, String> {
        let path = self.root.join("state.json");
        match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice::<StateData>(&bytes)
                .map_err(|error| format!("parse {}: {error}", path.display())),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(StateData::default()),
            Err(error) => Err(format!("read {}: {error}", path.display())),
        }
    }

    fn write_data(&self, data: &StateData) -> Result<(), String> {
        let destination = self.root.join("state.json");
        let bytes = serde_json::to_vec_pretty(data)
            .map_err(|error| format!("serialize release state: {error}"))?;
        let mut temporary = tempfile::NamedTempFile::new_in(&self.root)
            .map_err(|error| format!("create temporary state: {error}"))?;
        std::io::Write::write_all(&mut temporary, &bytes)
            .map_err(|error| format!("write temporary state: {error}"))?;
        temporary
            .as_file()
            .sync_all()
            .map_err(|error| format!("sync temporary state: {error}"))?;
        restrict_permissions(temporary.path(), false)?;
        temporary
            .persist(&destination)
            .map_err(|error| format!("replace release state: {}", error.error))?;
        sync_state_directory(&self.root)
    }
}

pub fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

pub fn validate_job_id(value: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > 120
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
    {
        return Err("job_id must be 1-120 ASCII letters, digits, '-' or '_'".into());
    }
    Ok(())
}

#[cfg(unix)]
fn restrict_permissions(path: &Path, directory: bool) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    let mode = if directory { 0o700 } else { 0o600 };
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
        .map_err(|error| format!("restrict state permissions: {error}"))
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path, _directory: bool) -> Result<(), String> {
    Ok(())
}

#[cfg(unix)]
fn sync_state_directory(path: &Path) -> Result<(), String> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|error| format!("sync state directory: {error}"))
}

#[cfg(not(unix))]
fn sync_state_directory(_path: &Path) -> Result<(), String> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pending_request(prompt_id: &str) -> ApprovalRequest {
        ApprovalRequest {
            prompt_id: prompt_id.into(),
            job_id: "detox-android".into(),
            tool: "release.submit".into(),
            target: "com.example.app/1.0.0".into(),
            args_summary: "submit reviewed release".into(),
            status: "pending".into(),
            decision: None,
            decided_at_secs: None,
            updated_at_secs: now_unix_secs(),
        }
    }

    #[test]
    fn approval_is_exact_and_cannot_be_replayed() {
        let directory = tempfile::tempdir().expect("temporary state directory");
        let store = StateStore {
            root: directory.path().join("state"),
        };
        store
            .create_approval(pending_request("approve-once-1"))
            .expect("create pending request");

        let approved = store
            .approve_once("approve-once-1")
            .expect("approve exact pending request");
        assert_eq!(approved.status, "approved");
        assert_eq!(approved.decision.as_deref(), Some("once"));
        assert!(store.approve_once("approve-once-1").is_err());
        assert!(store.approve_once("unknown-id").is_err());

        let records = store.list_approvals().expect("read approval records");
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].decision.as_deref(), Some("once"));
    }

    #[test]
    fn completion_reply_stays_blocked_until_checklist_has_evidence() {
        let directory = tempfile::tempdir().expect("temporary state directory");
        let store = StateStore {
            root: directory.path().join("state"),
        };
        store
            .update(|state| {
                state.jobs.push(ReleaseJob {
                    job_id: "detox-android".into(),
                    app: "com.isle.app".into(),
                    platform: "android".into(),
                    version: "1.6.3+570".into(),
                    status: "waiting_user".into(),
                    step: "seller-review".into(),
                    next_action: "read newest seller instructions".into(),
                    blocker: "seller reply pending".into(),
                    evidence: Vec::new(),
                    updated_at_secs: now_unix_secs(),
                });
                Ok(())
            })
            .expect("seed release job");

        let mut item = ReleaseRequirement {
            requirement_id: "closed-test-invites".into(),
            job_id: "detox-android".into(),
            source_ref: "seller-guide:latest-tester-list".into(),
            description: "Use the newest tester CSV through the specified import workflow".into(),
            status: "captured".into(),
            risk_class: "external_write".into(),
            evidence: String::new(),
            blocker: String::new(),
            verified_version: None,
            updated_at_secs: now_unix_secs(),
        };
        store
            .record_requirement(item.clone())
            .expect("record seller requirement");
        assert!(!store.reply_readiness("detox-android").unwrap().ready);

        let source = ReleaseSourceReview {
            source_id: "latest-seller-guide".into(),
            job_id: "detox-android".into(),
            source_ref: "seller-guide:2026-12-07".into(),
            url: "https://example.test/latest".into(),
            title: "Latest seller guide".into(),
            freshness: "latest".into(),
            completeness_note: "Read all visible sections and newest attachment list".into(),
            evidence: "3F Browser visible-text readback".into(),
            updated_at_secs: now_unix_secs(),
        };
        assert!(!store.reply_readiness("detox-android").unwrap().ready);
        store
            .record_source_review(source)
            .expect("record source review");

        item.status = "blocked".into();
        item.blocker = "tester consent and compliant enrollment not verified".into();
        store
            .record_requirement(item.clone())
            .expect("record blocker");
        assert!(!store.reply_readiness("detox-android").unwrap().ready);

        item.status = "done".into();
        item.blocker.clear();
        item.evidence = "Play Console audience readback and tester opt-in evidence".into();
        store
            .record_requirement(item)
            .expect("complete with evidence");
        assert!(!store.reply_readiness("detox-android").unwrap().ready);
        let steps = [
            (
                "play-reviewer-access",
                "Publishing Overview login-access warning cleared for this review build",
            ),
            (
                "play-alpha-tester-roster",
                "Console Alpha shows the verified CSV list selected",
            ),
            (
                "play-sensitive-data-disclosure-consent",
                "Exact build source audit confirms sensitive data flows are disclosed in normal in-app use, affirmative consent precedes permission/data access, and the Play Data safety answers match the implementation",
            ),
            (
                "play-alpha-published",
                "Review approved and exact Alpha changes published in Publishing Overview",
            ),
            (
                "verify-tester-opt-in-and-install",
                "Registered tester confirmed both opt-in and installed build",
            ),
        ];
        for (index, (id, evidence)) in [steps[4], steps[3]].into_iter().chain(steps).enumerate() {
            let proof = ReleaseRequirement {
                requirement_id: id.into(),
                job_id: "detox-android".into(),
                source_ref: "synthetic-test".into(),
                description: id.into(),
                status: "done".into(),
                risk_class: "read_only".into(),
                evidence: evidence.into(),
                blocker: String::new(),
                verified_version: Some("1.6.3+570".into()),
                updated_at_secs: 0,
            };
            if index < 2 {
                assert!(store
                    .record_requirement(proof)
                    .unwrap_err()
                    .contains("missing current-build evidence"));
                continue;
            }
            store.record_requirement(proof).unwrap();
            // A new MCP process must reach the same decision from persisted evidence.
            let reopened = StateStore {
                root: store.root.clone(),
            };
            let readiness = reopened.reply_readiness("detox-android").unwrap();
            assert_eq!(readiness.ready, id == "verify-tester-opt-in-and-install");
            let play = readiness.google_play.unwrap();
            assert_eq!(
                play.tester_invite_ready,
                ["play-alpha-published", "verify-tester-opt-in-and-install"].contains(&id)
            );
            assert_eq!(
                play.next_step,
                match id {
                    "play-reviewer-access" => "verify_alpha_tester_roster",
                    "play-alpha-tester-roster" => {
                        "verify_sensitive_data_disclosure_and_consent"
                    }
                    "play-sensitive-data-disclosure-consent" => {
                        "submit_exact_build_or_wait_for_publication"
                    }
                    "play-alpha-published" => "verify_registered_tester_opt_in_and_install",
                    _ => "evaluate_completion_reply",
                }
            );
        }
        store
            .update(|state| {
                state.jobs[0].version = "1.6.4+575".into();
                Ok(())
            })
            .unwrap();
        let changed = StateStore {
            root: store.root.clone(),
        }
        .reply_readiness("detox-android")
        .unwrap();
        assert!(!changed.ready);
        assert_eq!(
            changed
                .google_play
                .unwrap()
                .missing_current_build_proof
                .len(),
            5
        );
    }
}
