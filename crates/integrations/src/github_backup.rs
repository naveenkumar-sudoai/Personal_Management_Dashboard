//! Opt-in scheduled backup of the local data export to a GitHub repository.
//!
//! The transport is deliberately independent from configuration, scheduling and
//! UI so it can be tested against a local fake API. Uploads go through GitHub's
//! Git Data API and create a new commit on one branch. The only path the backup
//! manages is `pcc-backup/`; a root tree built from the base commit's tree
//! replaces that one directory and leaves every unrelated repository file
//! untouched.
//!
//! A missing branch (`404`) is initialized with an orphan commit and a new
//! reference. GitHub answers Git Data API calls on a completely empty
//! repository with `409 Git Repository is empty`, so that specific conflict is
//! handled by creating an initial commit through the Contents API and then
//! continuing with the normal Git Data upload.
//!
//! Tokens are supplied by the caller for one upload and are never logged. Every
//! error message redacts the token, and the keyring helpers hand the token to
//! `secret-tool` on standard input instead of placing it on the command line.

use std::fmt;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use pcc_core::{PccError, Result};
use serde_json::{Value, json};

/// Public GitHub REST API base used by [`upload_github_backup`].
pub const GITHUB_API_BASE: &str = "https://api.github.com";

/// Directory in the user's repository that this integration owns.
const BACKUP_DIRECTORY: &str = "pcc-backup";
const BACKUP_FILE: &str = "backup.json";
const README_FILE: &str = "README.md";
const ATTACHMENTS_FILE: &str = "attachments.tar.gz";
const KEYRING_SERVICE: &str = "personal-command-center";
const KEYRING_PURPOSE: &str = "github-backup";
const KEYRING_LABEL: &str = "Personal Command Center GitHub backup token";
const SECRET_TOOL_STORE_ARGS: [&str; 7] = [
    "store",
    "--label",
    KEYRING_LABEL,
    "service",
    KEYRING_SERVICE,
    "purpose",
    KEYRING_PURPOSE,
];
const SECRET_TOOL_LOOKUP_ARGS: [&str; 5] = [
    "lookup",
    "service",
    KEYRING_SERVICE,
    "purpose",
    KEYRING_PURPOSE,
];
const SECRET_TOOL_CLEAR_ARGS: [&str; 5] = [
    "clear",
    "service",
    KEYRING_SERVICE,
    "purpose",
    KEYRING_PURPOSE,
];
const USER_AGENT: &str = concat!("Personal-Command-Center/", env!("CARGO_PKG_VERSION"));
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(300);
const API_VERSION: &str = "2022-11-28";

/// A full local data export plus the target and credentials for one upload.
///
/// `branch` may be empty to write to the repository's default branch. The token
/// needs `Contents` read and write access. The `Debug` implementation redacts the
/// token and the payload so the request can be logged safely.
#[derive(Clone)]
pub struct GithubBackupRequest {
    /// `owner/repo` or a GitHub repository URL or SSH remote.
    pub repository: String,
    /// Branch to write. An empty value selects the repository's default branch.
    pub branch: String,
    /// GitHub token with `Contents` read and write access.
    pub token: String,
    /// Serialized full local data export, uploaded as `pcc-backup/backup.json`.
    pub backup_json: Vec<u8>,
    /// Optional `tar.gz` archive uploaded as `pcc-backup/attachments.tar.gz`.
    pub attachments_archive: Option<Vec<u8>>,
    /// Application version recorded in the generated README and commit message.
    pub app_version: String,
    /// Export timestamp recorded in the generated README and commit message.
    pub exported_at: String,
}

impl fmt::Debug for GithubBackupRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GithubBackupRequest")
            .field("repository", &self.repository)
            .field("branch", &self.branch)
            .field("token", &"<redacted>")
            .field("backup_json_bytes", &self.backup_json.len())
            .field(
                "attachments_archive_bytes",
                &self.attachments_archive.as_ref().map(Vec::len),
            )
            .field("app_version", &self.app_version)
            .field("exported_at", &self.exported_at)
            .finish()
    }
}

/// Result of a successful backup upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GithubBackupOutcome {
    /// Repository owner parsed from the request.
    pub owner: String,
    /// Repository name parsed from the request.
    pub repository: String,
    /// Branch that received the backup commit.
    pub branch: String,
    /// SHA of the created backup commit.
    pub commit_sha: String,
    /// Browsable commit URL on github.com.
    pub commit_url: String,
    /// Bytes of backup data uploaded (`backup.json` plus the attachments archive
    /// when present). The generated README is not included.
    pub uploaded_bytes: u64,
}

/// Parse a GitHub repository reference into `(owner, repository)`.
///
/// Accepted forms are `owner/repo`, `https://github.com/owner/repo` (an optional
/// `.git` suffix and trailing slash are allowed), `git@github.com:owner/repo.git`
/// and the equivalent `ssh://git@github.com/` URL. Only `github.com` is
/// accepted; other hosts, extra path segments and path traversal attempts are
/// rejected.
pub fn parse_github_repository(input: &str) -> Result<(String, String)> {
    let raw = input.trim();
    if raw.is_empty() {
        return Err(PccError::validation(
            "Enter a GitHub repository, for example owner/repo or https://github.com/owner/repo.",
        ));
    }
    if raw
        .chars()
        .any(|character| character.is_whitespace() || character.is_control())
    {
        return Err(PccError::validation(
            "The GitHub repository must not contain spaces or control characters.",
        ));
    }
    let path = if let Some(rest) = raw.strip_prefix("https://github.com/") {
        rest
    } else if let Some(rest) = raw.strip_prefix("http://github.com/") {
        rest
    } else if let Some(rest) = raw.strip_prefix("git@github.com:") {
        rest
    } else if let Some(rest) = raw.strip_prefix("ssh://git@github.com/") {
        rest
    } else if let Some(rest) = raw.strip_prefix("github.com/") {
        rest
    } else if raw.contains("://") || raw.starts_with("git@") {
        return Err(PccError::validation(
            "Only github.com repositories are supported. Use owner/repo or https://github.com/owner/repo.",
        ));
    } else {
        raw
    };
    let path = path.strip_suffix('/').unwrap_or(path);
    let mut segments = path.split('/');
    let owner = segments.next().unwrap_or_default();
    let repository = segments.next().unwrap_or_default();
    if segments.next().is_some() {
        return Err(invalid_repository_name());
    }
    let repository = repository.strip_suffix(".git").unwrap_or(repository);
    if !valid_owner(owner) || !valid_repository(repository) {
        return Err(invalid_repository_name());
    }
    Ok((owner.to_owned(), repository.to_owned()))
}

fn invalid_repository_name() -> PccError {
    PccError::validation(
        "Enter a GitHub repository as owner/repo, https://github.com/owner/repo or git@github.com:owner/repo.git. The owner may contain letters, digits and '-'; the repository may also contain '_' and '.'.",
    )
}

fn valid_owner(owner: &str) -> bool {
    !owner.is_empty()
        && owner.len() <= 39
        && !owner.starts_with('-')
        && !owner.ends_with('-')
        && !owner.contains("--")
        && owner
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
}

fn valid_repository(repository: &str) -> bool {
    !repository.is_empty()
        && repository.len() <= 100
        && repository != "."
        && repository != ".."
        && !repository.contains("..")
        && repository
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
}

/// Upload the backup to the repository and branch in the request using the
/// public GitHub API at `https://api.github.com`.
pub fn upload_github_backup(request: &GithubBackupRequest) -> Result<GithubBackupOutcome> {
    upload_github_backup_to(GITHUB_API_BASE, request)
}

/// Upload the backup to an explicit GitHub API base URL.
///
/// This is the testable entry point. `https://` is required for real hosts;
/// plain `http://` is accepted only for loopback test servers.
pub fn upload_github_backup_to(
    api_base: &str,
    request: &GithubBackupRequest,
) -> Result<GithubBackupOutcome> {
    let api_base = normalize_api_base(api_base)?;
    let (owner, repository) = parse_github_repository(&request.repository)?;
    let token = request.token.trim();
    validate_token(token)?;
    let app_version = request.app_version.trim();
    if app_version.is_empty() {
        return Err(PccError::validation(
            "The application version is required for the GitHub backup.",
        ));
    }
    let exported_at = request.exported_at.trim();
    if exported_at.is_empty() {
        return Err(PccError::validation(
            "The backup export time is required for the GitHub backup.",
        ));
    }
    if request.backup_json.is_empty() {
        return Err(PccError::validation(
            "The backup export is empty; there is nothing to upload.",
        ));
    }
    let client = GitHubClient::new(api_base, owner, repository, token.to_owned());
    client.upload(request, app_version, exported_at)
}

fn validate_token(token: &str) -> Result<()> {
    if token.is_empty() {
        return Err(PccError::validation(
            "Enter a GitHub token before uploading the backup.",
        ));
    }
    if !token.bytes().all(|byte| byte.is_ascii_graphic()) {
        return Err(PccError::validation(
            "The GitHub token contains whitespace or control characters; paste the token again.",
        ));
    }
    Ok(())
}

fn normalize_api_base(api_base: &str) -> Result<String> {
    let base = api_base.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err(PccError::validation("The GitHub API URL is empty."));
    }
    if base
        .chars()
        .any(|character| character.is_whitespace() || character.is_control())
    {
        return Err(PccError::validation(
            "The GitHub API URL must not contain whitespace or control characters.",
        ));
    }
    if base.contains('?') || base.contains('#') {
        return Err(PccError::validation(
            "The GitHub API URL must not contain a query string or fragment.",
        ));
    }
    let rest = if let Some(rest) = base.strip_prefix("https://") {
        rest
    } else if let Some(rest) = base.strip_prefix("http://") {
        let authority = rest.split('/').next().unwrap_or_default();
        if !matches!(authority_host(authority), "localhost" | "127.0.0.1" | "::1") {
            return Err(PccError::validation(
                "The GitHub API URL must use https://. Plain http:// is only allowed for localhost test servers.",
            ));
        }
        rest
    } else {
        return Err(PccError::validation(
            "The GitHub API URL must start with https:// (plain http:// is allowed only for localhost test servers).",
        ));
    };
    let authority = rest.split('/').next().unwrap_or_default();
    if authority.is_empty() || authority.contains('@') || authority.starts_with(':') {
        return Err(PccError::validation("The GitHub API URL is not valid."));
    }
    Ok(base.to_owned())
}

fn authority_host(authority: &str) -> &str {
    if let Some(rest) = authority.strip_prefix('[') {
        rest.split(']').next().unwrap_or_default()
    } else {
        authority.split(':').next().unwrap_or_default()
    }
}

fn validate_branch_name(branch: &str) -> Result<()> {
    let invalid = || {
        PccError::validation(
            "Enter a branch name using letters, digits, '.', '_', '-' and '/' (for example 'main' or 'backups/pcc').",
        )
    };
    if branch.is_empty()
        || branch.len() > 200
        || branch == "@"
        || branch == "HEAD"
        || branch.starts_with("refs/")
    {
        return Err(invalid());
    }
    if branch.bytes().any(|byte| {
        !(byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'/' | b'@' | b'+'))
    }) || branch.contains("..")
        || branch.contains("@{")
        || branch.contains("//")
    {
        return Err(invalid());
    }
    for component in branch.split('/') {
        if component.is_empty()
            || component.starts_with('.')
            || component.ends_with('.')
            || component.ends_with(".lock")
            || component == "@"
        {
            return Err(invalid());
        }
    }
    Ok(())
}

struct GitHubClient {
    api_base: String,
    owner: String,
    repository: String,
    token: String,
    agent: ureq::Agent,
}

struct RawResponse {
    status: u16,
    body: String,
}

/// Outcome of looking up the branch head. GitHub uses `404` for a branch that
/// does not exist and `409 Git Repository is empty` when there is no Git data
/// at all yet.
enum RefLookup {
    Found(Value),
    Missing,
    EmptyRepository,
}

struct BaseCommit {
    commit_sha: String,
    tree_sha: String,
}

impl GitHubClient {
    fn new(api_base: String, owner: String, repository: String, token: String) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .redirects(0)
            .build();
        Self {
            api_base,
            owner,
            repository,
            token,
            agent,
        }
    }

    fn repo_path(&self) -> String {
        format!("/repos/{}/{}", self.owner, self.repository)
    }

    fn upload(
        &self,
        request: &GithubBackupRequest,
        app_version: &str,
        exported_at: &str,
    ) -> Result<GithubBackupOutcome> {
        let repository_slug = format!("{}/{}", self.owner, self.repository);
        let readme = backup_readme(
            app_version,
            exported_at,
            request.attachments_archive.is_some(),
        );
        let commit_message = format!("PCC backup {app_version} ({exported_at})");

        // Resolve the default branch and, where GitHub exposes it, check that
        // the token may push before writing anything.
        let repo_data = self.get("read the repository", &self.repo_path())?;
        let default_branch = repo_data
            .get("default_branch")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|branch| !branch.is_empty())
            .ok_or_else(|| {
                PccError::integration(format!(
                    "GitHub did not report a default branch for {repository_slug}."
                ))
            })?
            .to_owned();
        if let Some(push) = repo_data
            .pointer("/permissions/push")
            .and_then(Value::as_bool)
            && !push
        {
            return Err(PccError::integration(format!(
                "The GitHub token does not have push access to {repository_slug}; the repository was not changed. Use a token with 'Contents' read and write permission."
            )));
        }
        let requested_branch = request.branch.trim();
        let branch = if requested_branch.is_empty() {
            default_branch.clone()
        } else {
            requested_branch.to_owned()
        };
        validate_branch_name(&branch)?;

        // Locate the branch head. A 409 "empty repository" means the Contents
        // API must create an initial commit before the Git Data API is usable.
        let ref_path = format!("{}/git/ref/heads/{}", self.repo_path(), branch);
        let existing_ref = match self.lookup_ref("read the backup branch", &ref_path)? {
            RefLookup::Found(reference) => Some(reference),
            RefLookup::Missing => None,
            RefLookup::EmptyRepository => {
                self.bootstrap_empty_repository(&readme)?;
                match self.lookup_ref("read the backup branch", &ref_path)? {
                    RefLookup::Found(reference) => Some(reference),
                    RefLookup::Missing if branch == default_branch => {
                        return Err(PccError::integration(format!(
                            "GitHub initialized {repository_slug} but the default branch '{branch}' is still unavailable. Try the backup again."
                        )));
                    }
                    RefLookup::Missing => None,
                    RefLookup::EmptyRepository => {
                        return Err(PccError::integration(format!(
                            "GitHub still reports {repository_slug} as empty after initializing it. Try the backup again."
                        )));
                    }
                }
            }
        };

        let base = match existing_ref {
            Some(reference) => {
                let commit_sha = required_sha(&reference, "/object/sha", "branch head commit")?;
                let commit = self.get(
                    "read the branch head commit",
                    &format!("{}/git/commits/{}", self.repo_path(), commit_sha),
                )?;
                let tree_sha = required_sha(&commit, "/tree/sha", "branch head tree")?;
                Some(BaseCommit {
                    commit_sha,
                    tree_sha,
                })
            }
            None => None,
        };

        // Create the blobs for the managed directory. Every blob is base64
        // encoded so binary attachments and JSON use the same path.
        let backup_blob = self.create_blob(BACKUP_FILE, &request.backup_json)?;
        let readme_blob = self.create_blob(README_FILE, readme.as_bytes())?;
        let attachments_blob = match &request.attachments_archive {
            Some(archive) => Some(self.create_blob(ATTACHMENTS_FILE, archive)?),
            None => None,
        };

        // The managed subtree is rebuilt from scratch (no base_tree), so files
        // removed from the backup disappear while unrelated repository files
        // remain in the root tree. The root tree starts from the base commit's
        // tree and replaces only pcc-backup.
        let mut managed_entries = vec![
            json!({"path": BACKUP_FILE, "mode": "100644", "type": "blob", "sha": backup_blob}),
            json!({"path": README_FILE, "mode": "100644", "type": "blob", "sha": readme_blob}),
        ];
        if let Some(attachments_blob) = attachments_blob {
            managed_entries.push(json!({
                "path": ATTACHMENTS_FILE,
                "mode": "100644",
                "type": "blob",
                "sha": attachments_blob,
            }));
        }
        let subtree = self.post(
            "create the pcc-backup tree",
            &format!("{}/git/trees", self.repo_path()),
            &json!({ "tree": managed_entries }),
        )?;
        let subtree_sha = required_sha(&subtree, "/sha", "pcc-backup tree")?;

        let mut root_body = json!({
            "tree": [{
                "path": BACKUP_DIRECTORY,
                "mode": "040000",
                "type": "tree",
                "sha": subtree_sha,
            }],
        });
        if let Some(base) = &base {
            root_body["base_tree"] = Value::String(base.tree_sha.clone());
        }
        let root_tree = self.post(
            "create the repository tree",
            &format!("{}/git/trees", self.repo_path()),
            &root_body,
        )?;
        let root_tree_sha = required_sha(&root_tree, "/sha", "repository tree")?;

        // A base commit becomes the parent; without one this is an orphan
        // commit on a brand-new branch.
        let mut commit_body = json!({
            "message": commit_message,
            "tree": root_tree_sha,
        });
        if let Some(base) = &base {
            commit_body["parents"] = json!([base.commit_sha]);
        }
        let commit = self.post(
            "create the backup commit",
            &format!("{}/git/commits", self.repo_path()),
            &commit_body,
        )?;
        let commit_sha = required_sha(&commit, "/sha", "backup commit")?;

        // Update an existing branch without forcing over concurrent work, or
        // create the new branch (orphan or initialized empty repository).
        if base.is_some() {
            self.patch(
                "update the backup branch",
                &format!("{}/git/refs/heads/{}", self.repo_path(), branch),
                &json!({"sha": commit_sha.clone(), "force": false}),
            )?;
        } else {
            self.post(
                "create the backup branch",
                &format!("{}/git/refs", self.repo_path()),
                &json!({"ref": format!("refs/heads/{branch}"), "sha": commit_sha.clone()}),
            )?;
        }

        let uploaded_bytes = request.backup_json.len() as u64
            + request
                .attachments_archive
                .as_ref()
                .map_or(0, |archive| archive.len() as u64);
        Ok(GithubBackupOutcome {
            owner: self.owner.clone(),
            repository: self.repository.clone(),
            branch,
            commit_url: format!(
                "https://github.com/{}/{}/commit/{}",
                self.owner, self.repository, commit_sha
            ),
            commit_sha,
            uploaded_bytes,
        })
    }

    /// Create the first commit in a completely empty repository through the
    /// Contents API. GitHub rejects every Git Data API call with
    /// `409 Git Repository is empty` until a commit exists.
    fn bootstrap_empty_repository(&self, readme: &str) -> Result<()> {
        let path = format!(
            "{}/contents/{}/{}",
            self.repo_path(),
            BACKUP_DIRECTORY,
            README_FILE
        );
        let body = json!({
            "message": "Initialize Personal Command Center backup directory",
            "content": BASE64_STANDARD.encode(readme.as_bytes()),
        });
        let response = self.execute("PUT", &path, Some(&body))?;
        self.success_json("initialize the empty repository", response)?;
        Ok(())
    }

    fn lookup_ref(&self, operation: &str, path: &str) -> Result<RefLookup> {
        let response = self.execute("GET", path, None)?;
        if response.status == 404 {
            return Ok(RefLookup::Missing);
        }
        if response.status == 409 && response_body_is_empty_repository(&response.body) {
            return Ok(RefLookup::EmptyRepository);
        }
        let value = self.success_json(operation, response)?;
        Ok(match value {
            Value::Array(mut references) => references
                .drain(..)
                .next()
                .map_or(RefLookup::Missing, RefLookup::Found),
            Value::Null => RefLookup::Missing,
            other => RefLookup::Found(other),
        })
    }

    fn create_blob(&self, file_name: &str, content: &[u8]) -> Result<String> {
        let body = json!({
            "content": BASE64_STANDARD.encode(content),
            "encoding": "base64",
        });
        let response = self.post(
            &format!("upload the {file_name} blob"),
            &format!("{}/git/blobs", self.repo_path()),
            &body,
        )?;
        required_sha(&response, "/sha", &format!("{file_name} blob"))
    }

    fn get(&self, operation: &str, path: &str) -> Result<Value> {
        let response = self.execute("GET", path, None)?;
        self.success_json(operation, response)
    }

    fn post(&self, operation: &str, path: &str, body: &Value) -> Result<Value> {
        let response = self.execute("POST", path, Some(body))?;
        self.success_json(operation, response)
    }

    fn patch(&self, operation: &str, path: &str, body: &Value) -> Result<Value> {
        let response = self.execute("PATCH", path, Some(body))?;
        self.success_json(operation, response)
    }

    fn execute(&self, method: &str, path: &str, body: Option<&Value>) -> Result<RawResponse> {
        let url = format!("{}{}", self.api_base, path);
        let mut request = match method {
            "GET" => self.agent.get(&url),
            "POST" => self.agent.post(&url),
            "PUT" => self.agent.put(&url),
            "PATCH" => self.agent.patch(&url),
            other => {
                return Err(PccError::internal(format!(
                    "Unsupported GitHub HTTP method '{other}'."
                )));
            }
        };
        request = request
            .set("Authorization", &format!("Bearer {}", self.token))
            .set("Accept", "application/vnd.github+json")
            .set("X-GitHub-Api-Version", API_VERSION)
            .set("User-Agent", USER_AGENT);
        let response = match body {
            Some(body) => {
                let encoded = serde_json::to_string(body).map_err(|error| {
                    PccError::integration(format!("Could not encode the GitHub request: {error}"))
                })?;
                request
                    .set("Content-Type", "application/json")
                    .send_string(&encoded)
            }
            None => request.call(),
        };
        let response = match response {
            Ok(response) => response,
            Err(ureq::Error::Status(status, response)) => {
                let body = response.into_string().unwrap_or_default();
                return Ok(RawResponse { status, body });
            }
            Err(error) => {
                return Err(PccError::integration(format!(
                    "The GitHub request could not be sent. Check the network connection and try again: {error}"
                )));
            }
        };
        let status = response.status();
        let body = response.into_string().map_err(|error| {
            PccError::integration(format!("Could not read the GitHub response: {error}"))
        })?;
        Ok(RawResponse { status, body })
    }

    fn success_json(&self, operation: &str, response: RawResponse) -> Result<Value> {
        if !(200..300).contains(&response.status) {
            return Err(self.status_error(operation, response.status, &response.body));
        }
        if response.body.trim().is_empty() {
            return Ok(Value::Null);
        }
        serde_json::from_str(&response.body).map_err(|error| {
            PccError::integration(format!(
                "GitHub returned a response that was not valid JSON while trying to {operation}: {error}"
            ))
        })
    }

    fn status_error(&self, operation: &str, status: u16, body: &str) -> PccError {
        let detail = sanitize_detail(body, &self.token);
        let repository_slug = format!("{}/{}", self.owner, self.repository);
        let summary = match status {
            401 => format!(
                "GitHub rejected the token (HTTP 401) while trying to {operation} in {repository_slug}. Check that the token is valid, not expired, and allowed to read and write repository contents."
            ),
            403 => format!(
                "GitHub refused the request (HTTP 403) while trying to {operation} in {repository_slug}. The token may lack 'Contents' read and write access, or the repository may require single sign-on or have hit a rate limit."
            ),
            404 => format!(
                "GitHub returned HTTP 404 while trying to {operation} in {repository_slug}. Check the repository name and that the token can access it."
            ),
            409 => format!(
                "GitHub returned HTTP 409 while trying to {operation} in {repository_slug}. GitHub reports a conflict; the repository may be empty or still being initialized. Try the backup again, or create an initial commit in the repository first."
            ),
            422 => format!(
                "GitHub could not apply the change (HTTP 422) while trying to {operation} in {repository_slug}. The branch may have moved while the backup was uploading; run the backup again."
            ),
            301 | 302 | 307 | 308 => format!(
                "GitHub redirected the request (HTTP {status}) while trying to {operation} in {repository_slug}. The repository may have been renamed or transferred; update the repository setting to its current name."
            ),
            _ => format!(
                "GitHub returned HTTP {status} while trying to {operation} in {repository_slug}."
            ),
        };
        if detail.is_empty() {
            PccError::integration(summary)
        } else {
            PccError::integration(format!("{summary} GitHub said: {detail}"))
        }
    }
}

fn response_body_is_empty_repository(body: &str) -> bool {
    body.to_ascii_lowercase().contains("repository is empty")
}

fn required_sha(value: &Value, pointer: &str, subject: &str) -> Result<String> {
    let sha = value
        .pointer(pointer)
        .and_then(Value::as_str)
        .unwrap_or_default();
    if sha.len() < 40 || sha.len() > 64 || !sha.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(PccError::integration(format!(
            "GitHub returned an unexpected response: the {subject} SHA is missing or invalid."
        )));
    }
    Ok(sha.to_owned())
}

/// Replace a secret with `[redacted]`, flatten control characters and limit the
/// result so API error bodies cannot leak credentials or flood the UI.
fn sanitize_detail(body: &str, secret: &str) -> String {
    let replaced = if secret.is_empty() {
        body.to_owned()
    } else {
        body.replace(secret, "[redacted]")
    };
    let flattened: String = replaced
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect();
    let mut detail: String = flattened.trim().chars().take(300).collect();
    detail = detail.trim().to_owned();
    detail
}

fn backup_readme(app_version: &str, exported_at: &str, attachments_included: bool) -> String {
    let mut readme = String::from(
        "# Personal Command Center backup\n\
         \n\
         This `pcc-backup/` directory is managed by Personal Command Center (PCC).\n\
         Do not edit or delete files in this directory by hand: each backup replaces\n\
         its contents. Files elsewhere in the repository are left untouched.\n\
         \n\
         ## Contents\n\
         \n\
         - `pcc-backup/backup.json` - the full local data export from PCC.\n",
    );
    if attachments_included {
        readme.push_str(
            "- `pcc-backup/attachments.tar.gz` - the attachment archive included in this backup.\n",
        );
    } else {
        readme.push_str(
            "\nNo attachments archive was included in this backup\n(`pcc-backup/attachments.tar.gz` is not present).\n",
        );
    }
    readme.push_str(&format!(
        "\nGenerated by Personal Command Center {app_version} from a backup exported at {exported_at}.\n\
         This repository may contain personal data; keep it private.\n"
    ));
    readme
}

fn secret_tool() -> Command {
    Command::new("secret-tool")
}

fn secret_tool_unavailable(error: std::io::Error) -> PccError {
    PccError::integration(format!(
        "The OS keyring tool 'secret-tool' is unavailable. Install libsecret-tools; the GitHub backup token can still be used for this run only: {error}"
    ))
}

fn secret_tool_failure(action: &str, stderr: &[u8], secret: Option<&str>) -> PccError {
    let raw = String::from_utf8_lossy(stderr);
    let detail = sanitize_detail(&raw, secret.unwrap_or_default());
    PccError::integration(if detail.is_empty() {
        format!("Could not {action} the GitHub backup token with the OS keyring.")
    } else {
        format!("Could not {action} the GitHub backup token with the OS keyring: {detail}")
    })
}

/// Save the GitHub backup token in the OS keyring.
///
/// The secret is stored under service `personal-command-center` with the
/// distinct attribute `purpose` = `github-backup`. It is passed to `secret-tool`
/// on standard input, so it never appears in process arguments or error
/// messages.
pub fn store_github_backup_token(token: &str) -> Result<()> {
    let token = token.trim();
    if token.is_empty() {
        return Err(PccError::validation(
            "Enter a GitHub token before saving it.",
        ));
    }
    validate_token(token)?;
    let mut child = secret_tool()
        .args(SECRET_TOOL_STORE_ARGS)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(secret_tool_unavailable)?;
    if let Some(mut stdin) = child.stdin.take()
        && let Err(_error) = stdin.write_all(token.as_bytes())
    {
        let _ = child.kill();
        let _ = child.wait();
        return Err(PccError::integration(
            "Could not send the GitHub backup token to the OS keyring.",
        ));
    }
    let output = child.wait_with_output().map_err(secret_tool_unavailable)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(secret_tool_failure("save", &output.stderr, Some(token)))
    }
}

/// Read the GitHub backup token from the OS keyring.
///
/// Returns `Ok(None)` when no token has been stored. The caller keeps its
/// session fallback for machines where `secret-tool` is unavailable.
pub fn load_github_backup_token() -> Result<Option<String>> {
    let output = secret_tool()
        .args(SECRET_TOOL_LOOKUP_ARGS)
        .output()
        .map_err(secret_tool_unavailable)?;
    if output.status.success() {
        let token = String::from_utf8_lossy(&output.stdout).trim().to_owned();
        return Ok((!token.is_empty()).then_some(token));
    }
    if output.status.code() == Some(1) && output.stdout.is_empty() {
        return Ok(None);
    }
    Err(secret_tool_failure("read", &output.stderr, None))
}

/// Remove the GitHub backup token from the OS keyring.
///
/// Removing a token that is not stored succeeds so the caller can safely clear
/// both the keyring and its session fallback.
pub fn clear_github_backup_token() -> Result<()> {
    let output = secret_tool()
        .args(SECRET_TOOL_CLEAR_ARGS)
        .output()
        .map_err(secret_tool_unavailable)?;
    if output.status.success() || (output.status.code() == Some(1) && output.stdout.is_empty()) {
        Ok(())
    } else {
        Err(secret_tool_failure("remove", &output.stderr, None))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_client(token: &str) -> GitHubClient {
        GitHubClient::new(
            GITHUB_API_BASE.to_owned(),
            "acme".to_owned(),
            "notes".to_owned(),
            token.to_owned(),
        )
    }

    #[test]
    fn request_debug_output_redacts_token_and_payloads() {
        let request = GithubBackupRequest {
            repository: "acme/notes".to_owned(),
            branch: "main".to_owned(),
            token: "ghp_secret_token".to_owned(),
            backup_json: b"{\"title\":\"private journal\"}".to_vec(),
            attachments_archive: Some(b"private attachment bytes".to_vec()),
            app_version: "0.5.0".to_owned(),
            exported_at: "2026-01-01T00:00:00Z".to_owned(),
        };
        let debug = format!("{request:?}");
        assert!(!debug.contains("ghp_secret_token"), "{debug}");
        assert!(!debug.contains("private journal"), "{debug}");
        assert!(!debug.contains("private attachment bytes"), "{debug}");
        assert!(debug.contains("<redacted>"), "{debug}");
    }

    #[test]
    fn http_status_errors_are_actionable_and_redact_the_token() {
        let client = test_client("ghp_secret_token");
        let detail = r#"{"message":"request failed for ghp_secret_token"}"#;
        for (status, expected) in [
            (401_u16, "GitHub rejected the token"),
            (403, "'Contents' read and write access"),
            (404, "Check the repository name"),
            (409, "empty or still being initialized"),
            (422, "branch may have moved"),
            (301, "renamed or transferred"),
        ] {
            let message = client
                .status_error("update the backup branch", status, detail)
                .to_string();
            assert!(message.contains(&status.to_string()), "{message}");
            assert!(message.contains(expected), "{message}");
            assert!(!message.contains("ghp_secret_token"), "{message}");
            assert!(message.contains("[redacted]"), "{message}");
        }
    }

    #[test]
    fn keyring_commands_target_the_github_backup_entry_without_a_token_argument() {
        for (arguments, action) in [
            (SECRET_TOOL_STORE_ARGS.as_slice(), "store"),
            (SECRET_TOOL_LOOKUP_ARGS.as_slice(), "lookup"),
            (SECRET_TOOL_CLEAR_ARGS.as_slice(), "clear"),
        ] {
            assert_eq!(arguments[0], action, "{arguments:?}");
            let has_attribute = |name: &str, value: &str| {
                arguments
                    .windows(2)
                    .any(|pair| pair[0] == name && pair[1] == value)
            };
            assert!(
                has_attribute("service", KEYRING_SERVICE),
                "{arguments:?} must select the Personal Command Center service"
            );
            assert!(
                has_attribute("purpose", KEYRING_PURPOSE),
                "{arguments:?} must select the GitHub backup purpose"
            );
            assert!(
                !arguments
                    .iter()
                    .any(|argument| argument.starts_with("ghp_")),
                "the token must be passed on standard input, not on the command line: {arguments:?}"
            );
        }
    }

    #[test]
    fn keyring_failures_do_not_echo_the_token() {
        let error = secret_tool_failure(
            "save",
            b"secret-tool: failed storing ghp_secret_token\n",
            Some("ghp_secret_token"),
        )
        .to_string();
        assert!(
            error.contains("Could not save the GitHub backup token"),
            "{error}"
        );
        assert!(error.contains("[redacted]"), "{error}");
        assert!(!error.contains("ghp_secret_token"), "{error}");
    }

    #[test]
    fn branch_names_that_could_escape_the_api_path_are_rejected() {
        for branch in [
            "../main",
            "feature/../main",
            "main/..",
            "a//b",
            "refs/heads/main",
            "HEAD",
            "main?x=1",
            "main#fragment",
            "main.lock",
            "a b",
            "/main",
            "main/",
        ] {
            assert!(
                validate_branch_name(branch).is_err(),
                "{branch:?} should be rejected"
            );
        }
        for branch in ["main", "backups/pcc", "release-1.2", "feature_PCC"] {
            validate_branch_name(branch).expect("valid branch");
        }
    }
}
