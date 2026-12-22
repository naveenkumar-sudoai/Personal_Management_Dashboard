//! GitHub Releases discovery, checksum verification and download.

use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::error::{Result, UpdateError};
use crate::target::{CHECKSUM_ASSET_NAME, package_asset_name};

const API_ACCEPT: &str = "application/vnd.github+json";
const API_VERSION: &str = "2022-11-28";
const MAX_API_RESPONSE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_CHECKSUM_BYTES: u64 = 1024 * 1024;
const MAX_PACKAGE_BYTES: u64 = 512 * 1024 * 1024;
const DOWNLOAD_BUFFER_BYTES: usize = 64 * 1024;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(150);

/// An asset attached to a GitHub release.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseAsset {
    /// Asset file name.
    pub name: String,
    /// Direct asset download URL.
    pub download_url: String,
    /// Reported asset size in bytes. Zero means the server did not report it.
    pub size: u64,
}

/// A published release that may be newer than the running build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AvailableRelease {
    /// Parsed semantic version.
    pub version: Version,
    /// Original Git tag.
    pub tag: String,
    /// Release title.
    pub name: String,
    /// Markdown release notes returned by GitHub.
    pub notes: String,
    /// GitHub release page.
    pub html_url: String,
    /// ISO-8601 publication timestamp, when present.
    pub published_at: Option<String>,
    /// Matching package archive for this platform, if the release has one.
    pub archive: Option<ReleaseAsset>,
    /// SHA256SUMS asset, if the release has one.
    pub checksums: Option<ReleaseAsset>,
}

/// Result of an explicit update check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateCheck {
    /// The repository has no published GitHub releases.
    NoReleases,
    /// The current version is already the latest stable release.
    UpToDate {
        /// Latest stable release version.
        latest: Version,
    },
    /// A newer stable release exists.
    Available(Box<AvailableRelease>),
}

/// Progress of an archive download.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DownloadProgress {
    /// Bytes downloaded so far.
    pub downloaded: u64,
    /// Expected total bytes, if known.
    pub total: Option<u64>,
}

/// A downloaded package whose SHA-256 has been verified.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DownloadedUpdate {
    /// Release metadata.
    pub release: AvailableRelease,
    /// Verified archive on disk.
    pub archive_path: PathBuf,
    /// Verified SHA-256 digest.
    pub sha256: String,
    /// Archive size in bytes.
    pub size: u64,
}

#[derive(Debug, Deserialize)]
struct ReleaseDto {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<AssetDto>,
}

#[derive(Debug, Deserialize)]
struct AssetDto {
    name: String,
    browser_download_url: String,
    #[serde(default)]
    size: u64,
}

/// GitHub repository that publishes the release feed.
#[derive(Clone, Debug)]
pub struct GitHubReleaseSource {
    owner: String,
    repo: String,
    api_base: String,
    web_base: String,
}

impl GitHubReleaseSource {
    /// Build a source from the application repository URL.
    ///
    /// Only `github.com` HTTPS or `git@github.com:` repository URLs are
    /// accepted. The API endpoint is derived from the repository, never
    /// hard-coded to an unrelated project.
    pub fn from_repository_url(repository_url: &str) -> Result<Self> {
        let (owner, repo) = parse_github_repository(repository_url).ok_or_else(|| {
            UpdateError::UnsupportedSource(format!(
                "{repository_url:?} is not a supported GitHub repository URL"
            ))
        })?;
        Self::new(owner, repo)
    }

    /// Build a source for a GitHub owner/repository pair.
    pub fn new(owner: impl Into<String>, repo: impl Into<String>) -> Result<Self> {
        let owner = owner.into();
        let repo = repo.into();
        validate_repo_component(&owner, "owner")?;
        validate_repo_component(&repo, "repository")?;
        Ok(Self {
            owner,
            repo,
            api_base: "https://api.github.com".to_owned(),
            web_base: "https://github.com".to_owned(),
        })
    }

    /// Create a source with a custom API base.
    ///
    /// This exists for GitHub Enterprise-style mirrors and for localhost tests.
    /// Non-HTTPS bases are accepted only for loopback addresses so tests do not
    /// weaken the production HTTPS policy.
    pub fn with_api_base(
        owner: impl Into<String>,
        repo: impl Into<String>,
        api_base: impl Into<String>,
    ) -> Result<Self> {
        let owner = owner.into();
        let repo = repo.into();
        validate_repo_component(&owner, "owner")?;
        validate_repo_component(&repo, "repository")?;
        let api_base = api_base.into().trim_end_matches('/').to_owned();
        let loopback_http =
            api_base.starts_with("http://127.0.0.1") || api_base.starts_with("http://localhost");
        if !api_base.starts_with("https://") && !loopback_http {
            return Err(UpdateError::UnsupportedSource(format!(
                "API base {api_base:?} must use HTTPS (or loopback HTTP for tests)"
            )));
        }
        Ok(Self {
            owner,
            repo,
            api_base,
            web_base: "https://github.com".to_owned(),
        })
    }

    /// Public GitHub repository URL derived from the configured owner/repo.
    pub fn repository_url(&self) -> String {
        format!("{}/{}/{}", self.web_base, self.owner, self.repo)
    }

    /// Link to a release page.
    pub fn release_page_url(&self, tag: &str) -> String {
        format!("{}/releases/tag/{}", self.repository_url(), tag)
    }

    /// Human-readable source label.
    pub fn label(&self) -> String {
        format!("github.com/{}/{}", self.owner, self.repo)
    }

    /// Check the latest stable GitHub release.
    ///
    /// A GitHub 404 for the latest-release endpoint means the repository has no
    /// published releases yet; that is returned as [`UpdateCheck::NoReleases`]
    /// rather than as an error.
    pub fn check_for_update(&self, current: &Version, target: Option<&str>) -> Result<UpdateCheck> {
        let Some(value) = self.fetch_latest_release()? else {
            return Ok(UpdateCheck::NoReleases);
        };
        let release: ReleaseDto = serde_json::from_value(value)
            .map_err(|error| UpdateError::InvalidRelease(error.to_string()))?;

        if release.draft || release.prerelease {
            return Err(UpdateError::InvalidRelease(
                "the latest release is marked draft or pre-release".to_owned(),
            ));
        }

        let parsed_version = parse_release_version(&release.tag_name)?;
        if parsed_version <= *current {
            return Ok(UpdateCheck::UpToDate {
                latest: parsed_version,
            });
        }

        let expected_archive = target.map(|target| package_asset_name(&parsed_version, target));
        let release_name = release.name.unwrap_or_else(|| release.tag_name.clone());
        let mut archive = None;
        let mut checksums = None;

        for asset in release.assets {
            let is_archive = expected_archive
                .as_deref()
                .is_some_and(|expected| asset.name == expected);
            let is_checksums = asset.name == CHECKSUM_ASSET_NAME;
            if !is_archive && !is_checksums {
                continue;
            }
            if !self.url_is_allowed(&asset.browser_download_url) {
                return Err(UpdateError::InvalidRelease(format!(
                    "asset {} has an unsafe download URL",
                    asset.name
                )));
            }
            if is_archive && archive.is_some() {
                return Err(UpdateError::InvalidRelease(format!(
                    "release contains more than one {} asset",
                    asset.name
                )));
            }
            if is_checksums && checksums.is_some() {
                return Err(UpdateError::InvalidRelease(
                    "release contains more than one SHA256SUMS asset".to_owned(),
                ));
            }
            let selected = ReleaseAsset {
                name: asset.name,
                download_url: asset.browser_download_url,
                size: asset.size,
            };
            if is_archive {
                archive = Some(selected);
            } else {
                checksums = Some(selected);
            }
        }

        Ok(UpdateCheck::Available(Box::new(AvailableRelease {
            version: parsed_version,
            tag: release.tag_name,
            name: release_name,
            notes: release.body.unwrap_or_default(),
            html_url: release.html_url,
            published_at: release.published_at,
            archive,
            checksums,
        })))
    }

    /// Download the matching archive and SHA256SUMS asset, verify the digest and
    /// return the verified local archive.
    pub fn download_update(
        &self,
        release: &AvailableRelease,
        cache_dir: &Path,
        mut progress: impl FnMut(DownloadProgress),
    ) -> Result<DownloadedUpdate> {
        let archive_asset = release
            .archive
            .clone()
            .ok_or(UpdateError::PackageUnavailable)?;
        let checksum_asset = release
            .checksums
            .clone()
            .ok_or_else(|| UpdateError::MissingAsset(CHECKSUM_ASSET_NAME.to_owned()))?;
        validate_asset_filename(&archive_asset.name)?;
        if checksum_asset.name != CHECKSUM_ASSET_NAME {
            return Err(UpdateError::InvalidRelease(
                "checksum asset has an unexpected name".to_owned(),
            ));
        }
        if archive_asset.size > MAX_PACKAGE_BYTES {
            return Err(UpdateError::Download(format!(
                "package is larger than the {} MiB safety limit",
                MAX_PACKAGE_BYTES / (1024 * 1024)
            )));
        }
        if !self.url_is_allowed(&archive_asset.download_url)
            || !self.url_is_allowed(&checksum_asset.download_url)
        {
            return Err(UpdateError::InvalidRelease(
                "release asset URL is not allowed by the update source policy".to_owned(),
            ));
        }

        fs::create_dir_all(cache_dir)
            .map_err(|error| UpdateError::io("create update cache directory", error))?;
        let archive_path = cache_dir.join(&archive_asset.name);
        let checksum_text = self.fetch_text(&checksum_asset.download_url, MAX_CHECKSUM_BYTES)?;
        let expected = expected_sha256(&checksum_text, &archive_asset.name)?;

        if archive_path.is_file() {
            let existing_size = fs::metadata(&archive_path)
                .map_err(|error| UpdateError::io("inspect existing update package", error))?
                .len();
            if archive_asset.size == 0 || existing_size == archive_asset.size {
                let actual = sha256_file(&archive_path)?;
                if actual == expected {
                    progress(DownloadProgress {
                        downloaded: existing_size,
                        total: Some(existing_size),
                    });
                    return Ok(DownloadedUpdate {
                        release: release.clone(),
                        archive_path,
                        sha256: actual,
                        size: existing_size,
                    });
                }
            }
            fs::remove_file(&archive_path).map_err(|error| {
                UpdateError::io("remove mismatched cached update package", error)
            })?;
        }

        let part_path = cache_dir.join(format!("{}.part", archive_asset.name));
        if part_path.exists() {
            fs::remove_file(&part_path)
                .map_err(|error| UpdateError::io("remove stale partial download", error))?;
        }

        let response = self
            .agent(Duration::from_secs(120))
            .get(&archive_asset.download_url)
            .call()
            .map_err(|error| transport_error("download update package", error))?;
        let content_length = response
            .header("Content-Length")
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|value| *value > 0);
        if content_length.is_some_and(|value| value > MAX_PACKAGE_BYTES) {
            return Err(UpdateError::Download(
                "package Content-Length exceeds the safety limit".to_owned(),
            ));
        }
        let total =
            content_length.or_else(|| (archive_asset.size > 0).then_some(archive_asset.size));
        if let Some(total) = total {
            progress(DownloadProgress {
                downloaded: 0,
                total: Some(total),
            });
        }

        let mut reader = BufReader::new(response.into_reader());
        let part_file = File::create(&part_path)
            .map_err(|error| UpdateError::io("create partial update package", error))?;
        let mut writer = BufWriter::new(part_file);
        let mut hasher = Sha256::new();
        let mut downloaded = 0_u64;
        let mut last_report = Instant::now() - PROGRESS_INTERVAL;
        let mut buffer = vec![0_u8; DOWNLOAD_BUFFER_BYTES];

        let result = (|| -> Result<()> {
            loop {
                let read = reader
                    .read(&mut buffer)
                    .map_err(|error| UpdateError::io("read update package", error))?;
                if read == 0 {
                    break;
                }
                downloaded = downloaded.saturating_add(read as u64);
                if downloaded > MAX_PACKAGE_BYTES {
                    return Err(UpdateError::Download(
                        "download exceeded the safety limit".to_owned(),
                    ));
                }
                writer
                    .write_all(&buffer[..read])
                    .map_err(|error| UpdateError::io("write update package", error))?;
                hasher.update(&buffer[..read]);
                if last_report.elapsed() >= PROGRESS_INTERVAL {
                    progress(DownloadProgress { downloaded, total });
                    last_report = Instant::now();
                }
            }
            writer
                .flush()
                .map_err(|error| UpdateError::io("flush update package", error))?;
            Ok(())
        })();

        drop(writer);
        if let Err(error) = result {
            let _ = fs::remove_file(&part_path);
            return Err(error);
        }

        if let Some(expected_size) = (archive_asset.size > 0).then_some(archive_asset.size)
            && downloaded != expected_size
        {
            let _ = fs::remove_file(&part_path);
            return Err(UpdateError::Download(format!(
                "downloaded size {downloaded} does not match release asset size {expected_size}"
            )));
        }

        let actual = hex::encode(hasher.finalize());
        if actual != expected {
            let _ = fs::remove_file(&part_path);
            return Err(UpdateError::ChecksumMismatch {
                filename: archive_asset.name,
                expected,
                actual,
            });
        }

        fs::rename(&part_path, &archive_path)
            .map_err(|error| UpdateError::io("publish verified update package", error))?;
        progress(DownloadProgress { downloaded, total });

        Ok(DownloadedUpdate {
            release: release.clone(),
            archive_path,
            sha256: actual,
            size: downloaded,
        })
    }

    fn fetch_latest_release(&self) -> Result<Option<serde_json::Value>> {
        let url = format!(
            "{}/repos/{}/{}/releases/latest",
            self.api_base, self.owner, self.repo
        );
        let response = self
            .agent(Duration::from_secs(30))
            .get(&url)
            .set("Accept", API_ACCEPT)
            .set("X-GitHub-Api-Version", API_VERSION)
            .call();

        match response {
            Ok(response) => {
                let body = read_limited(response.into_reader(), MAX_API_RESPONSE_BYTES)?;
                serde_json::from_slice(&body)
                    .map(Some)
                    .map_err(|error| UpdateError::InvalidRelease(error.to_string()))
            }
            Err(ureq::Error::Status(404, _)) => Ok(None),
            Err(ureq::Error::Status(status, response)) => Err(http_status_error(status, response)),
            Err(ureq::Error::Transport(error)) => Err(UpdateError::Network(error.to_string())),
        }
    }

    fn fetch_text(&self, url: &str, limit: u64) -> Result<String> {
        let response = self
            .agent(Duration::from_secs(30))
            .get(url)
            .call()
            .map_err(|error| transport_error("download checksum file", error))?;
        let bytes = read_limited(response.into_reader(), limit)?;
        String::from_utf8(bytes).map_err(|error| {
            UpdateError::ChecksumFile(format!("checksum file is not UTF-8: {error}"))
        })
    }

    fn agent(&self, read_timeout: Duration) -> ureq::Agent {
        let mut builder = ureq::AgentBuilder::new()
            .user_agent(concat!(
                "Personal-Command-Center/",
                env!("CARGO_PKG_VERSION")
            ))
            .timeout_connect(Duration::from_secs(10))
            .timeout_read(read_timeout)
            .redirects(5);
        if self.api_base.starts_with("https://") {
            builder = builder.https_only(true);
        }
        builder.build()
    }

    fn url_is_allowed(&self, url: &str) -> bool {
        if url.starts_with("https://") {
            return true;
        }
        (self.api_base.starts_with("http://127.0.0.1")
            || self.api_base.starts_with("http://localhost"))
            && (url.starts_with("http://127.0.0.1") || url.starts_with("http://localhost"))
    }
}

fn parse_github_repository(repository_url: &str) -> Option<(String, String)> {
    let value = repository_url.trim().trim_end_matches('/');
    let path = value
        .strip_prefix("https://github.com/")
        .or_else(|| value.strip_prefix("http://github.com/"))
        .or_else(|| value.strip_prefix("git@github.com:"))?;
    let path = path.strip_suffix(".git").unwrap_or(path);
    let mut parts = path.split('/');
    let owner = parts.next()?.to_owned();
    let repo = parts.next()?.to_owned();
    if parts.next().is_some() {
        return None;
    }
    validate_repo_component(&owner, "owner").ok()?;
    validate_repo_component(&repo, "repository").ok()?;
    Some((owner, repo))
}

fn validate_repo_component(value: &str, field: &str) -> Result<()> {
    let valid = !value.is_empty()
        && value != "."
        && value != ".."
        && value.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
        });
    if !valid {
        return Err(UpdateError::UnsupportedSource(format!(
            "invalid GitHub {field} {value:?}"
        )));
    }
    Ok(())
}

fn parse_release_version(tag: &str) -> Result<Version> {
    let version = tag.strip_prefix('v').unwrap_or(tag);
    Version::parse(version).map_err(|error| {
        UpdateError::InvalidRelease(format!("tag {tag:?} is not a semantic version: {error}"))
    })
}

fn validate_asset_filename(name: &str) -> Result<()> {
    let valid = !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains('\0');
    if !valid {
        return Err(UpdateError::InvalidRelease(format!(
            "asset has an unsafe file name: {name:?}"
        )));
    }
    Ok(())
}

fn expected_sha256(checksums: &str, filename: &str) -> Result<String> {
    let mut expected: Option<String> = None;
    for line in checksums.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(name) = parts.next() else {
            continue;
        };
        let name = name.strip_prefix('*').unwrap_or(name);
        if name != filename {
            continue;
        }
        if parts.next().is_some() {
            return Err(UpdateError::ChecksumFile(format!(
                "malformed entry for {filename}"
            )));
        }
        if hash.len() != 64 || !hash.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err(UpdateError::ChecksumFile(format!(
                "invalid SHA-256 digest for {filename}"
            )));
        }
        let hash = hash.to_ascii_lowercase();
        if expected.as_ref().is_some_and(|existing| existing != &hash) {
            return Err(UpdateError::ChecksumFile(format!(
                "conflicting SHA-256 entries for {filename}"
            )));
        }
        expected = Some(hash);
    }
    expected
        .ok_or_else(|| UpdateError::ChecksumFile(format!("SHA256SUMS does not list {filename}")))
}

fn read_limited(mut reader: impl Read, limit: u64) -> Result<Vec<u8>> {
    let mut output = Vec::new();
    let mut buffer = [0_u8; 16 * 1024];
    let mut total = 0_u64;
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| UpdateError::io("read update response", error))?;
        if read == 0 {
            break;
        }
        total = total.saturating_add(read as u64);
        if total > limit {
            return Err(UpdateError::InvalidRelease(format!(
                "response exceeded the {} byte safety limit",
                limit
            )));
        }
        output.extend_from_slice(&buffer[..read]);
    }
    Ok(output)
}

fn http_status_error(status: u16, response: ureq::Response) -> UpdateError {
    let detail = response
        .into_string()
        .ok()
        .and_then(|body| serde_json::from_str::<serde_json::Value>(&body).ok())
        .and_then(|value| value.get("message")?.as_str().map(str::to_owned))
        .unwrap_or_else(|| "request failed".to_owned());
    UpdateError::Http { status, detail }
}

fn transport_error(context: &str, error: ureq::Error) -> UpdateError {
    match error {
        ureq::Error::Status(status, response) => {
            let mut error = http_status_error(status, response);
            if let UpdateError::Http { detail, .. } = &mut error {
                *detail = format!("{context}: {detail}");
            }
            error
        }
        ureq::Error::Transport(error) => UpdateError::Network(format!("{context}: {error}")),
    }
}

fn sha256_file(path: &Path) -> Result<String> {
    let file = File::open(path)
        .map_err(|error| UpdateError::io("open update package for hashing", error))?;
    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = reader
            .read(&mut buffer)
            .map_err(|error| UpdateError::io("read update package for hashing", error))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_actual_github_repository_urls() {
        assert_eq!(
            parse_github_repository(
                "https://github.com/naveenkumar-sudoai/Personal_Management_Dashboard.git"
            ),
            Some((
                "naveenkumar-sudoai".to_owned(),
                "Personal_Management_Dashboard".to_owned()
            ))
        );
        assert_eq!(
            parse_github_repository("git@github.com:owner/repo.git"),
            Some(("owner".to_owned(), "repo".to_owned()))
        );
        assert!(parse_github_repository("https://example.com/owner/repo").is_none());
        assert!(parse_github_repository("https://github.com/owner").is_none());
        assert!(parse_github_repository("https://github.com/owner/repo/extra").is_none());
        assert!(parse_github_repository("https://github.com/owner/..").is_none());
    }

    #[test]
    fn rejects_unsafe_asset_names() {
        assert!(validate_asset_filename("pcc-1.0.0-x86_64-unknown-linux-gnu.tar.gz").is_ok());
        assert!(validate_asset_filename("../payload.tar.gz").is_err());
        assert!(validate_asset_filename("nested/payload.tar.gz").is_err());
        assert!(validate_asset_filename("").is_err());
    }

    #[test]
    fn parses_sha256sum_files() {
        let hash = "a".repeat(64);
        let contents = format!("{hash}  pcc-0.2.0-x86_64-unknown-linux-gnu.tar.gz\n");
        assert_eq!(
            expected_sha256(&contents, "pcc-0.2.0-x86_64-unknown-linux-gnu.tar.gz")
                .expect("checksum"),
            hash
        );
        assert!(expected_sha256(&contents, "different.tar.gz").is_err());
        assert!(expected_sha256("not-a-hash  file", "file").is_err());
    }

    #[test]
    fn semantic_tags_are_parsed() {
        assert_eq!(
            parse_release_version("v0.2.0").expect("version"),
            Version::new(0, 2, 0)
        );
        assert!(parse_release_version("nightly").is_err());
    }

    #[test]
    fn loopback_http_sources_are_only_for_tests() {
        let local = GitHubReleaseSource::with_api_base("owner", "repo", "http://127.0.0.1:1234")
            .expect("loopback source");
        assert!(local.url_is_allowed("http://127.0.0.1:1234/asset"));
        assert!(!local.url_is_allowed("http://example.com/asset"));
        let production = GitHubReleaseSource::new("owner", "repo").expect("source");
        assert!(production.url_is_allowed("https://github.com/owner/repo"));
        assert!(!production.url_is_allowed("http://github.com/owner/repo"));
    }
}
