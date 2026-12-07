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
}
