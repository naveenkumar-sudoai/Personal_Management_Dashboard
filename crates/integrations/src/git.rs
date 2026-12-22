//! Read-only local Git inspection.
//!
//! This module only runs non-mutating Git commands (`rev-parse`, `status`,
//! `symbolic-ref` and `log`). It never fetches, commits, checks out, resets,
//! stages or pushes, and disables optional index locks and fsmonitor hooks.

use std::path::Path;
use std::process::Command;

use pcc_core::{PccError, Result};

/// One recent commit shown in the project view.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitCommit {
    /// Abbreviated object name.
    pub short_hash: String,
    /// Author date in `YYYY-MM-DD`.
    pub date: String,
    /// First line of the commit subject.
    pub subject: String,
}

/// Read-only snapshot of a local repository.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitInspection {
    /// Repository top-level path reported by Git.
    pub repository_root: String,
    /// Current branch or detached-state marker.
    pub branch: String,
    /// Abbreviated HEAD, absent for an unborn branch.
    pub head: Option<String>,
    /// Number of tracked/untracked working-tree changes.
    pub changes: usize,
    /// Commits ahead of the configured upstream.
    pub ahead: u32,
    /// Commits behind the configured upstream.
    pub behind: u32,
    /// Up to five recent commits, newest first.
    pub recent_commits: Vec<GitCommit>,
}

impl GitInspection {
    /// Whether the working tree has no reported changes.
    pub fn is_clean(&self) -> bool {
        self.changes == 0
    }
}

/// Inspect a local repository without mutating it.
pub fn inspect(path: &Path) -> Result<GitInspection> {
    if !path.is_dir() {
        return Err(PccError::integration(format!(
            "Not a directory: {}",
            path.display()
        )));
    }

    let root = git(path, &["rev-parse", "--show-toplevel"]).map_err(|error| {
        PccError::integration(format!(
            "{} is not a readable Git working tree ({error}).",
            path.display()
        ))
    })?;
    let root = root.trim();
    if root.is_empty() {
        return Err(PccError::integration(
            "Git did not report a repository root.",
        ));
    }
    let requested = path.canonicalize().map_err(|error| {
        PccError::integration(format!("Could not resolve {}: {error}", path.display()))
    })?;
    let actual = Path::new(root).canonicalize().map_err(|error| {
        PccError::integration(format!("Could not resolve repository root: {error}"))
    })?;
    if requested != actual {
        return Err(PccError::integration(format!(
            "{} is inside the Git repository at {}, but is not its root. Use the repository root for inspection.",
            path.display(),
            root
        )));
    }

    let branch = git(path, &["symbolic-ref", "--quiet", "--short", "HEAD"])
        .map(|value| value.trim().to_owned())
        .unwrap_or_else(|_| "Detached HEAD".to_owned());
    let head = git(path, &["rev-parse", "--verify", "--short", "HEAD"])
        .map(|value| value.trim().to_owned())
        .ok()
        .filter(|value| !value.is_empty());

    let status = git(path, &["status", "--porcelain=v1", "--branch"])?;
    let (changes, ahead, behind) = parse_status(&status);
    let recent_commits = if head.is_some() {
        parse_log(&git(
            path,
            &[
                "log",
                "-n",
                "5",
                "--date=short",
                "--pretty=format:%h%x1f%ad%x1f%s",
            ],
        )?)
    } else {
        Vec::new()
    };

    Ok(GitInspection {
        repository_root: root.to_owned(),
        branch,
        head,
        changes,
        ahead,
        behind,
        recent_commits,
    })
}

fn git(path: &Path, arguments: &[&str]) -> Result<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .arg("-c")
        .arg("core.fsmonitor=false")
        .args(arguments)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                PccError::integration("Git is not installed or is not on PATH.")
            } else {
                PccError::integration(format!("Could not run Git: {error}"))
            }
        })?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let message = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        return Err(PccError::integration(if message.is_empty() {
            "Git returned an error.".to_owned()
        } else {
            message.to_owned()
        }));
    }
    String::from_utf8(output.stdout)
        .map_err(|error| PccError::integration(format!("Git returned non-UTF-8 output: {error}")))
}

fn parse_status(status: &str) -> (usize, u32, u32) {
    let mut lines = status.lines();
    let mut ahead = 0;
    let mut behind = 0;
    if let Some(branch_line) = lines.next()
        && let Some((_, right)) = branch_line.split_once('[')
        && let Some((summary, _)) = right.split_once(']')
    {
        for part in summary.split(',') {
            let mut words = part.split_whitespace();
            if let (Some(kind), Some(count)) = (words.next(), words.next())
                && let Ok(count) = count.parse()
            {
                match kind {
                    "ahead" => ahead = count,
                    "behind" => behind = count,
                    _ => {}
                }
            }
        }
    }
    let changes = lines.filter(|line| !line.trim().is_empty()).count();
    (changes, ahead, behind)
}

fn parse_log(log: &str) -> Vec<GitCommit> {
    log.lines()
        .filter_map(|line| {
            let mut parts = line.split('\x1f');
            Some(GitCommit {
                short_hash: parts.next()?.to_owned(),
                date: parts.next()?.to_owned(),
                subject: parts.next()?.to_owned(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_parsing_counts_changes_and_tracking_state() {
        let status = "## main...origin/main [ahead 2, behind 1]\n M src/main.rs\n?? notes.txt\n";
        assert_eq!(parse_status(status), (2, 2, 1));
        assert_eq!(parse_status("## main\n"), (0, 0, 0));
    }

    #[test]
    fn log_parsing_splits_hash_date_subject() {
        let commits = parse_log("abc123\x1f2026-12-23\x1fAdd projects\n");
        assert_eq!(commits.len(), 1);
        assert_eq!(commits[0].short_hash, "abc123");
        assert_eq!(commits[0].date, "2026-12-23");
        assert_eq!(commits[0].subject, "Add projects");
    }
}
