//! Read-only Git inspection against a disposable repository under target/.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use pcc_integrations::git::inspect;
use uuid::Uuid;

fn git(directory: &Path, arguments: &[&str]) -> String {
    let output = Command::new("git")
        .args(arguments)
        .current_dir(directory)
        .output()
        .expect("run git");
    assert!(
        output.status.success(),
        "git {arguments:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

#[test]
fn inspection_reports_branch_head_commits_and_dirty_state() {
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("git is not installed; skipping Git inspection integration test");
        return;
    }
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("git-inspection-{}", Uuid::new_v4()));
    fs::create_dir_all(&directory).expect("create test directory");
    git(&directory, &["init", "-q"]);
    git(&directory, &["config", "user.name", "PCC Test"]);
    git(
        &directory,
        &["config", "user.email", "pcc-test@example.invalid"],
    );
    fs::write(directory.join("README.md"), "# Test\n").expect("write tracked file");
    git(&directory, &["add", "README.md"]);
    git(&directory, &["commit", "-q", "-m", "Initial commit"]);
    let head_before = git(&directory, &["rev-parse", "HEAD"]);

    let inspection = inspect(&directory).expect("inspect repository");
    assert!(inspection.is_clean());
    assert_eq!(inspection.changes, 0);
    assert!(inspection.head.is_some());
    assert!(!inspection.branch.is_empty());
    assert_eq!(inspection.recent_commits.len(), 1);
    assert_eq!(inspection.recent_commits[0].subject, "Initial commit");
    assert!(
        inspection.repository_root.ends_with(
            directory
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or("")
        )
    );
    assert_eq!(git(&directory, &["rev-parse", "HEAD"]), head_before);

    fs::write(directory.join("README.md"), "# Changed\n").expect("modify tracked file");
    fs::write(directory.join("scratch.txt"), "untracked").expect("write untracked file");
    let dirty = inspect(&directory).expect("inspect dirty repository");
    assert_eq!(dirty.changes, 2);
    assert!(!dirty.is_clean());
    assert_eq!(git(&directory, &["rev-parse", "HEAD"]), head_before);
    assert_eq!(
        fs::read_to_string(directory.join("README.md")).expect("read tracked file"),
        "# Changed\n",
        "inspection must not restore or alter working files"
    );

    fs::remove_dir_all(&directory).expect("remove test directory");
}

#[test]
fn non_repository_paths_are_rejected() {
    if Command::new("git").arg("--version").output().is_err() {
        eprintln!("git is not installed; skipping Git inspection integration test");
        return;
    }
    let directory =
        PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("git-not-repo-{}", Uuid::new_v4()));
    fs::create_dir_all(&directory).expect("create test directory");
    assert!(inspect(&directory).is_err());
    fs::remove_dir_all(&directory).expect("remove test directory");
}
