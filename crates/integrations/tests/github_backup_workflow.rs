//! End-to-end tests for the GitHub backup transport against a local fake API.
//!
//! Every server binds to `127.0.0.1` on an ephemeral port. No test reaches the
//! real network or uses a real token.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use pcc_integrations::github_backup::{
    GithubBackupRequest, parse_github_repository, upload_github_backup_to,
};
use serde_json::{Value, json};

const TOKEN: &str = "ghp_fake_token_for_tests_only";
const APP_VERSION: &str = "9.9.9-test";
const EXPORTED_AT: &str = "2026-12-23T12:00:00Z";

const BASE_COMMIT: &str = "1111111111111111111111111111111111111111";
const BASE_TREE: &str = "2222222222222222222222222222222222222222";
const PCC_TREE: &str = "3333333333333333333333333333333333333333";
const ROOT_TREE: &str = "4444444444444444444444444444444444444444";
const NEW_COMMIT: &str = "5555555555555555555555555555555555555555";
const BACKUP_BLOB: &str = "6666666666666666666666666666666666666666";
const README_BLOB: &str = "7777777777777777777777777777777777777777";
const ATTACHMENTS_BLOB: &str = "8888888888888888888888888888888888888888";
const INITIAL_COMMIT: &str = "9999999999999999999999999999999999999999";
const INITIAL_TREE: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn test_request(repository: &str, branch: &str, with_attachments: bool) -> GithubBackupRequest {
    GithubBackupRequest {
        repository: repository.to_owned(),
        branch: branch.to_owned(),
        token: TOKEN.to_owned(),
        backup_json: br#"{"schema_version":1,"tasks":[{"title":"private task"}]}"#.to_vec(),
        attachments_archive: with_attachments.then(|| b"fake attachment archive bytes".to_vec()),
        app_version: APP_VERSION.to_owned(),
        exported_at: EXPORTED_AT.to_owned(),
    }
}

fn operation(method: &str, path: &str) -> String {
    format!("{method} {path}")
}

#[test]
fn repository_parser_accepts_supported_github_forms() {
    for input in [
        "acme/notes",
        "acme/notes.git",
        "https://github.com/acme/notes",
        "https://github.com/acme/notes.git",
        "https://github.com/acme/notes/",
        "git@github.com:acme/notes.git",
        "git@github.com:acme/notes",
    ] {
        let parsed = parse_github_repository(input)
            .unwrap_or_else(|error| panic!("{input:?} should parse: {error}"));
        assert_eq!(
            parsed,
            ("acme".to_owned(), "notes".to_owned()),
            "input {input:?}"
        );
    }
}

#[test]
fn repository_parser_rejects_other_hosts_and_path_traversal() {
    for input in [
        "",
        "   ",
        "notes",
        "acme",
        "/notes",
        "acme/",
        "acme//notes",
        "acme/notes/extra",
        "acme/notes extra",
        "https://gitlab.com/acme/notes",
        "https://github.com.evil.test/acme/notes",
        "https://github.com/acme/../notes",
        "https://github.com/acme/notes/../../etc/passwd",
        "git@github.com:acme/../notes",
        "git@gitlab.com:acme/notes.git",
        "../notes",
        "acme/..",
        "acme/.",
        "acme/notes?ref=main",
        "acme/notes#readme",
        "https://github.com/acme",
        "ftp://github.com/acme/notes",
    ] {
        let result = parse_github_repository(input);
        assert!(
            result.is_err(),
            "{input:?} should be rejected, got {result:?}"
        );
        assert!(
            result.unwrap_err().is_validation(),
            "{input:?} should be a validation error"
        );
    }
}

#[test]
fn upload_to_existing_branch_replaces_only_pcc_backup_and_updates_ref() {
    let request = test_request("https://github.com/acme/notes.git", "main", true);
    let mut blob_shas = [BACKUP_BLOB, README_BLOB, ATTACHMENTS_BLOB].into_iter();
    let fake = FakeGitHub::start(move |incoming| {
        match (incoming.method.as_str(), incoming.path.as_str()) {
            ("GET", "/repos/acme/notes") => json_response(
                200,
                json!({"default_branch": "main", "permissions": {"push": true}}),
            ),
            ("GET", "/repos/acme/notes/git/ref/heads/main") => json_response(
                200,
                json!({
                    "ref": "refs/heads/main",
                    "object": {"sha": BASE_COMMIT, "type": "commit"},
                }),
            ),
            ("GET", path) if path == format!("/repos/acme/notes/git/commits/{BASE_COMMIT}") => {
                json_response(200, json!({"sha": BASE_COMMIT, "tree": {"sha": BASE_TREE}}))
            }
            ("POST", "/repos/acme/notes/git/blobs") => {
                let sha = blob_shas
                    .next()
                    .expect("the upload must not send more blobs than expected");
                json_response(201, json!({"sha": sha}))
            }
            ("POST", "/repos/acme/notes/git/trees") => {
                if incoming.json_body().get("base_tree").is_some() {
                    json_response(201, json!({"sha": ROOT_TREE}))
                } else {
                    json_response(201, json!({"sha": PCC_TREE}))
                }
            }
            ("POST", "/repos/acme/notes/git/commits") => {
                json_response(201, json!({"sha": NEW_COMMIT}))
            }
            ("PATCH", "/repos/acme/notes/git/refs/heads/main") => json_response(
                200,
                json!({"ref": "refs/heads/main", "object": {"sha": NEW_COMMIT}}),
            ),
            _ => unexpected_request(incoming),
        }
    });

    let outcome = upload_github_backup_to(&fake.base_url, &request).expect("upload the backup");
    let recorded = fake.requests();

    assert_eq!(
        request_summary(&recorded),
        vec![
            operation("GET", "/repos/acme/notes"),
            operation("GET", "/repos/acme/notes/git/ref/heads/main"),
            operation(
                "GET",
                &format!("/repos/acme/notes/git/commits/{BASE_COMMIT}")
            ),
            operation("POST", "/repos/acme/notes/git/blobs"),
            operation("POST", "/repos/acme/notes/git/blobs"),
            operation("POST", "/repos/acme/notes/git/blobs"),
            operation("POST", "/repos/acme/notes/git/trees"),
            operation("POST", "/repos/acme/notes/git/trees"),
            operation("POST", "/repos/acme/notes/git/commits"),
            operation("PATCH", "/repos/acme/notes/git/refs/heads/main"),
        ],
        "the upload must follow the Git Data API flow"
    );
    assert_github_headers(&recorded);

    let blobs = uploaded_blobs(&recorded);
    assert_eq!(
        blobs.len(),
        3,
        "backup.json, README.md and attachments.tar.gz must be uploaded as blobs"
    );
    assert_eq!(blobs[0], request.backup_json);
    assert_eq!(
        blobs[2],
        request
            .attachments_archive
            .clone()
            .expect("the request includes an attachments archive")
    );
    let readme = String::from_utf8(blobs[1].clone()).expect("the README blob is UTF-8");
    assert!(
        readme.contains("pcc-backup/backup.json"),
        "README must explain backup.json: {readme}"
    );
    assert!(
        readme.contains("pcc-backup/attachments.tar.gz"),
        "README must mention the included attachments archive: {readme}"
    );
    assert!(
        readme.contains("managed by Personal Command Center"),
        "README must say the directory is managed: {readme}"
    );
    let generated = format!(
        "Generated by Personal Command Center {APP_VERSION} from a backup exported at {EXPORTED_AT}"
    );
    assert!(
        readme.contains(generated.as_str()),
        "README must record the app version and export time: {readme}"
    );
    assert!(!readme.contains(TOKEN), "README must not contain the token");

    let tree_bodies: Vec<Value> = recorded
        .iter()
        .filter(|incoming| {
            incoming.method == "POST" && incoming.path == "/repos/acme/notes/git/trees"
        })
        .map(|incoming| incoming.json_body())
        .collect();
    assert_eq!(
        tree_bodies.len(),
        2,
        "one managed subtree and one root tree"
    );
    let managed_tree = &tree_bodies[0];
    assert!(
        managed_tree.get("base_tree").is_none(),
        "the managed subtree must be rebuilt from scratch so removed files do not linger"
    );
    assert_eq!(
        managed_tree["tree"],
        json!([
            {"path": "backup.json", "mode": "100644", "type": "blob", "sha": BACKUP_BLOB},
            {"path": "README.md", "mode": "100644", "type": "blob", "sha": README_BLOB},
            {"path": "attachments.tar.gz", "mode": "100644", "type": "blob", "sha": ATTACHMENTS_BLOB},
        ]),
        "the pcc-backup subtree must contain only the managed files"
    );
    let root_tree = &tree_bodies[1];
    assert_eq!(
        root_tree["base_tree"], BASE_TREE,
        "the root tree must start from the branch head tree"
    );
    assert_eq!(
        root_tree["tree"],
        json!([{"path": "pcc-backup", "mode": "040000", "type": "tree", "sha": PCC_TREE}]),
        "the root tree must replace only pcc-backup and preserve unrelated files through base_tree"
    );

    let commit = recorded
        .iter()
        .find(|incoming| {
            incoming.method == "POST" && incoming.path == "/repos/acme/notes/git/commits"
        })
        .expect("the upload must create a commit")
        .json_body();
    assert_eq!(commit["tree"], ROOT_TREE);
    assert_eq!(
        commit["parents"],
        json!([BASE_COMMIT]),
        "the backup commit must keep the previous branch head as its parent"
    );
    let expected_message = format!("PCC backup {APP_VERSION} ({EXPORTED_AT})");
    assert_eq!(
        commit["message"].as_str(),
        Some(expected_message.as_str()),
        "the commit message must record the app version and export time"
    );

    let patch = recorded
        .last()
        .expect("the upload must update the branch ref");
    assert_eq!(
        (patch.method.as_str(), patch.path.as_str()),
        ("PATCH", "/repos/acme/notes/git/refs/heads/main")
    );
    assert_eq!(
        patch.json_body(),
        json!({"sha": NEW_COMMIT, "force": false}),
        "the ref update must be non-forcing so concurrent commits are not overwritten"
    );

    assert_eq!(outcome.owner, "acme");
    assert_eq!(outcome.repository, "notes");
    assert_eq!(outcome.branch, "main");
    assert_eq!(outcome.commit_sha, NEW_COMMIT);
    assert_eq!(
        outcome.commit_url,
        format!("https://github.com/acme/notes/commit/{NEW_COMMIT}")
    );
    assert_eq!(
        outcome.uploaded_bytes,
        request.backup_json.len() as u64
            + request
                .attachments_archive
                .as_ref()
                .expect("the request includes an attachments archive")
                .len() as u64,
        "uploaded_bytes counts backup data, not the generated README"
    );
}

#[test]
fn upload_to_empty_repository_creates_orphan_commit_and_new_branch() {
    let request = test_request("acme/empty", "", false);
    let mut blob_shas = [BACKUP_BLOB, README_BLOB].into_iter();
    let fake = FakeGitHub::start(move |incoming| {
        match (incoming.method.as_str(), incoming.path.as_str()) {
            ("GET", "/repos/acme/empty") => json_response(
                200,
                json!({"default_branch": "main", "permissions": {"push": true}}),
            ),
            ("GET", "/repos/acme/empty/git/ref/heads/main") => {
                json_response(404, json!({"message": "Not Found"}))
            }
            ("POST", "/repos/acme/empty/git/blobs") => {
                let sha = blob_shas
                    .next()
                    .expect("the upload must not send more blobs than expected");
                json_response(201, json!({"sha": sha}))
            }
            ("POST", "/repos/acme/empty/git/trees") => {
                let body = incoming.json_body();
                if body["tree"][0]["path"] == "pcc-backup" {
                    json_response(201, json!({"sha": ROOT_TREE}))
                } else {
                    json_response(201, json!({"sha": PCC_TREE}))
                }
            }
            ("POST", "/repos/acme/empty/git/commits") => {
                json_response(201, json!({"sha": NEW_COMMIT}))
            }
            ("POST", "/repos/acme/empty/git/refs") => json_response(
                201,
                json!({"ref": "refs/heads/main", "object": {"sha": NEW_COMMIT}}),
            ),
            _ => unexpected_request(incoming),
        }
    });

    // An empty branch name resolves to the repository's default branch.
    let outcome = upload_github_backup_to(&fake.base_url, &request).expect("upload the backup");
    let recorded = fake.requests();

    assert_eq!(
        request_summary(&recorded),
        vec![
            operation("GET", "/repos/acme/empty"),
            operation("GET", "/repos/acme/empty/git/ref/heads/main"),
            operation("POST", "/repos/acme/empty/git/blobs"),
            operation("POST", "/repos/acme/empty/git/blobs"),
            operation("POST", "/repos/acme/empty/git/trees"),
            operation("POST", "/repos/acme/empty/git/trees"),
            operation("POST", "/repos/acme/empty/git/commits"),
            operation("POST", "/repos/acme/empty/git/refs"),
        ],
        "an empty repository must be initialized with an orphan commit and a new ref"
    );
    assert_github_headers(&recorded);

    let blobs = uploaded_blobs(&recorded);
    assert_eq!(blobs.len(), 2);
    assert_eq!(blobs[0], request.backup_json);
    let readme = String::from_utf8(blobs[1].clone()).expect("the README blob is UTF-8");
    assert!(
        readme.contains("No attachments archive was included in this backup"),
        "the README must say that no attachments archive was included: {readme}"
    );
    assert!(
        !readme.contains("- `pcc-backup/attachments.tar.gz`"),
        "the README must not list an attachments archive that was not uploaded: {readme}"
    );
    assert!(readme.contains("pcc-backup/backup.json"));

    let tree_bodies: Vec<Value> = recorded
        .iter()
        .filter(|incoming| {
            incoming.method == "POST" && incoming.path == "/repos/acme/empty/git/trees"
        })
        .map(|incoming| incoming.json_body())
        .collect();
    assert_eq!(tree_bodies.len(), 2);
    let managed_tree = &tree_bodies[0];
    assert!(managed_tree.get("base_tree").is_none());
    assert_eq!(
        managed_tree["tree"],
        json!([
            {"path": "backup.json", "mode": "100644", "type": "blob", "sha": BACKUP_BLOB},
            {"path": "README.md", "mode": "100644", "type": "blob", "sha": README_BLOB},
        ])
    );
    let root_tree = &tree_bodies[1];
    assert!(
        root_tree.get("base_tree").is_none(),
        "an orphan root tree must not use base_tree"
    );
    assert_eq!(
        root_tree["tree"],
        json!([{"path": "pcc-backup", "mode": "040000", "type": "tree", "sha": PCC_TREE}])
    );

    let commit = recorded
        .iter()
        .find(|incoming| {
            incoming.method == "POST" && incoming.path == "/repos/acme/empty/git/commits"
        })
        .expect("the upload must create a commit")
        .json_body();
    assert_eq!(commit["tree"], ROOT_TREE);
    assert!(
        commit.get("parents").is_none(),
        "an orphan commit must not have parents: {commit}"
    );

    let create_ref = recorded
        .last()
        .expect("the upload must create the branch ref");
    assert_eq!(
        (create_ref.method.as_str(), create_ref.path.as_str()),
        ("POST", "/repos/acme/empty/git/refs")
    );
    assert_eq!(
        create_ref.json_body(),
        json!({"ref": "refs/heads/main", "sha": NEW_COMMIT})
    );

    assert_eq!(outcome.owner, "acme");
    assert_eq!(outcome.repository, "empty");
    assert_eq!(outcome.branch, "main", "the default branch must be used");
    assert_eq!(outcome.commit_sha, NEW_COMMIT);
    assert_eq!(
        outcome.commit_url,
        format!("https://github.com/acme/empty/commit/{NEW_COMMIT}")
    );
    assert_eq!(
        outcome.uploaded_bytes,
        request.backup_json.len() as u64,
        "uploaded_bytes excludes the generated README and there are no attachments"
    );
}

#[test]
fn empty_repository_conflict_bootstraps_with_the_contents_api_then_uploads() {
    let request = test_request("acme/fresh", "main", true);
    let mut initialized = false;
    let mut blob_shas = [BACKUP_BLOB, README_BLOB, ATTACHMENTS_BLOB].into_iter();
    let fake = FakeGitHub::start(move |incoming| {
        match (incoming.method.as_str(), incoming.path.as_str()) {
            ("GET", "/repos/acme/fresh") => json_response(
                200,
                json!({"default_branch": "main", "permissions": {"push": true}}),
            ),
            ("GET", "/repos/acme/fresh/git/ref/heads/main") => {
                if initialized {
                    json_response(
                        200,
                        json!({
                            "ref": "refs/heads/main",
                            "object": {"sha": INITIAL_COMMIT, "type": "commit"},
                        }),
                    )
                } else {
                    json_response(409, json!({"message": "Git Repository is empty."}))
                }
            }
            ("PUT", "/repos/acme/fresh/contents/pcc-backup/README.md") => {
                initialized = true;
                json_response(
                    201,
                    json!({
                        "content": {"path": "pcc-backup/README.md"},
                        "commit": {"sha": INITIAL_COMMIT, "tree": {"sha": INITIAL_TREE}},
                    }),
                )
            }
            ("GET", path) if path == format!("/repos/acme/fresh/git/commits/{INITIAL_COMMIT}") => {
                json_response(
                    200,
                    json!({"sha": INITIAL_COMMIT, "tree": {"sha": INITIAL_TREE}}),
                )
            }
            ("POST", "/repos/acme/fresh/git/blobs") => {
                let sha = blob_shas
                    .next()
                    .expect("the upload must not send more blobs than expected");
                json_response(201, json!({"sha": sha}))
            }
            ("POST", "/repos/acme/fresh/git/trees") => {
                if incoming.json_body().get("base_tree").is_some() {
                    json_response(201, json!({"sha": ROOT_TREE}))
                } else {
                    json_response(201, json!({"sha": PCC_TREE}))
                }
            }
            ("POST", "/repos/acme/fresh/git/commits") => {
                json_response(201, json!({"sha": NEW_COMMIT}))
            }
            ("PATCH", "/repos/acme/fresh/git/refs/heads/main") => json_response(
                200,
                json!({"ref": "refs/heads/main", "object": {"sha": NEW_COMMIT}}),
            ),
            _ => unexpected_request(incoming),
        }
    });

    let outcome = upload_github_backup_to(&fake.base_url, &request).expect("upload the backup");
    let recorded = fake.requests();

    assert_eq!(
        request_summary(&recorded),
        vec![
            operation("GET", "/repos/acme/fresh"),
            operation("GET", "/repos/acme/fresh/git/ref/heads/main"),
            operation("PUT", "/repos/acme/fresh/contents/pcc-backup/README.md"),
            operation("GET", "/repos/acme/fresh/git/ref/heads/main"),
            operation(
                "GET",
                &format!("/repos/acme/fresh/git/commits/{INITIAL_COMMIT}")
            ),
            operation("POST", "/repos/acme/fresh/git/blobs"),
            operation("POST", "/repos/acme/fresh/git/blobs"),
            operation("POST", "/repos/acme/fresh/git/blobs"),
            operation("POST", "/repos/acme/fresh/git/trees"),
            operation("POST", "/repos/acme/fresh/git/trees"),
            operation("POST", "/repos/acme/fresh/git/commits"),
            operation("PATCH", "/repos/acme/fresh/git/refs/heads/main"),
        ],
        "a 409 empty-repository conflict must bootstrap via the Contents API before the Git Data upload"
    );
    assert_github_headers(&recorded);

    let bootstrap = recorded
        .iter()
        .find(|incoming| incoming.method == "PUT")
        .expect("the upload must initialize the repository through the Contents API")
        .json_body();
    let bootstrap_message = bootstrap["message"]
        .as_str()
        .expect("the bootstrap commit needs a message");
    assert!(
        bootstrap_message.contains("Personal Command Center"),
        "the bootstrap commit message must identify the backup: {bootstrap_message}"
    );
    let bootstrap_readme = BASE64_STANDARD
        .decode(
            bootstrap["content"]
                .as_str()
                .expect("the bootstrap content must be base64 text"),
        )
        .expect("the bootstrap content must be valid base64");

    let blobs = uploaded_blobs(&recorded);
    assert_eq!(blobs.len(), 3);
    assert_eq!(blobs[0], request.backup_json);
    assert_eq!(
        blobs[1], bootstrap_readme,
        "the initial README and the final README must have the same content"
    );
    assert_eq!(
        blobs[2],
        request
            .attachments_archive
            .clone()
            .expect("the request includes an attachments archive")
    );

    let tree_bodies: Vec<Value> = recorded
        .iter()
        .filter(|incoming| {
            incoming.method == "POST" && incoming.path == "/repos/acme/fresh/git/trees"
        })
        .map(|incoming| incoming.json_body())
        .collect();
    assert_eq!(tree_bodies.len(), 2);
    assert!(tree_bodies[0].get("base_tree").is_none());
    assert_eq!(
        tree_bodies[1]["base_tree"], INITIAL_TREE,
        "after bootstrapping, the root tree must start from the initial commit's tree"
    );
    assert_eq!(
        tree_bodies[1]["tree"],
        json!([{"path": "pcc-backup", "mode": "040000", "type": "tree", "sha": PCC_TREE}])
    );

    let commit = recorded
        .iter()
        .find(|incoming| {
            incoming.method == "POST" && incoming.path == "/repos/acme/fresh/git/commits"
        })
        .expect("the upload must create a backup commit")
        .json_body();
    assert_eq!(commit["tree"], ROOT_TREE);
    assert_eq!(
        commit["parents"],
        json!([INITIAL_COMMIT]),
        "the backup commit must follow the bootstrap commit"
    );

    let patch = recorded
        .last()
        .expect("the upload must update the branch ref");
    assert_eq!(
        (patch.method.as_str(), patch.path.as_str()),
        ("PATCH", "/repos/acme/fresh/git/refs/heads/main")
    );
    assert_eq!(
        patch.json_body(),
        json!({"sha": NEW_COMMIT, "force": false})
    );

    assert_eq!(outcome.owner, "acme");
    assert_eq!(outcome.repository, "fresh");
    assert_eq!(outcome.branch, "main");
    assert_eq!(outcome.commit_sha, NEW_COMMIT);
    assert_eq!(
        outcome.commit_url,
        format!("https://github.com/acme/fresh/commit/{NEW_COMMIT}")
    );
    assert_eq!(
        outcome.uploaded_bytes,
        request.backup_json.len() as u64
            + request
                .attachments_archive
                .as_ref()
                .expect("the request includes an attachments archive")
                .len() as u64
    );
}

#[test]
fn empty_repository_bootstrap_with_custom_branch_creates_the_branch_after_initializing() {
    let request = test_request("acme/fresh", "backups/pcc", false);
    let mut initialized = false;
    let mut blob_shas = [BACKUP_BLOB, README_BLOB].into_iter();
    let fake = FakeGitHub::start(move |incoming| {
        match (incoming.method.as_str(), incoming.path.as_str()) {
            ("GET", "/repos/acme/fresh") => json_response(
                200,
                json!({"default_branch": "main", "permissions": {"push": true}}),
            ),
            ("GET", "/repos/acme/fresh/git/ref/heads/backups/pcc") => {
                if initialized {
                    // The bootstrap initializes the repository's default
                    // branch; the requested branch still has to be created.
                    json_response(404, json!({"message": "Not Found"}))
                } else {
                    json_response(409, json!({"message": "Git Repository is empty."}))
                }
            }
            ("PUT", "/repos/acme/fresh/contents/pcc-backup/README.md") => {
                initialized = true;
                json_response(
                    201,
                    json!({"commit": {"sha": INITIAL_COMMIT, "tree": {"sha": INITIAL_TREE}}}),
                )
            }
            ("POST", "/repos/acme/fresh/git/blobs") => {
                let sha = blob_shas
                    .next()
                    .expect("the upload must not send more blobs than expected");
                json_response(201, json!({"sha": sha}))
            }
            ("POST", "/repos/acme/fresh/git/trees") => {
                let body = incoming.json_body();
                if body["tree"][0]["path"] == "pcc-backup" {
                    json_response(201, json!({"sha": ROOT_TREE}))
                } else {
                    json_response(201, json!({"sha": PCC_TREE}))
                }
            }
            ("POST", "/repos/acme/fresh/git/commits") => {
                json_response(201, json!({"sha": NEW_COMMIT}))
            }
            ("POST", "/repos/acme/fresh/git/refs") => json_response(
                201,
                json!({"ref": "refs/heads/backups/pcc", "object": {"sha": NEW_COMMIT}}),
            ),
            _ => unexpected_request(incoming),
        }
    });

    let outcome = upload_github_backup_to(&fake.base_url, &request).expect("upload the backup");
    let recorded = fake.requests();

    assert_eq!(
        request_summary(&recorded),
        vec![
            operation("GET", "/repos/acme/fresh"),
            operation("GET", "/repos/acme/fresh/git/ref/heads/backups/pcc"),
            operation("PUT", "/repos/acme/fresh/contents/pcc-backup/README.md"),
            operation("GET", "/repos/acme/fresh/git/ref/heads/backups/pcc"),
            operation("POST", "/repos/acme/fresh/git/blobs"),
            operation("POST", "/repos/acme/fresh/git/blobs"),
            operation("POST", "/repos/acme/fresh/git/trees"),
            operation("POST", "/repos/acme/fresh/git/trees"),
            operation("POST", "/repos/acme/fresh/git/commits"),
            operation("POST", "/repos/acme/fresh/git/refs"),
        ],
        "after bootstrapping an empty repository, a still-missing requested branch must be created with the orphan flow"
    );
    assert_github_headers(&recorded);

    let tree_bodies: Vec<Value> = recorded
        .iter()
        .filter(|incoming| {
            incoming.method == "POST" && incoming.path == "/repos/acme/fresh/git/trees"
        })
        .map(|incoming| incoming.json_body())
        .collect();
    assert_eq!(tree_bodies.len(), 2);
    for tree in &tree_bodies {
        assert!(
            tree.get("base_tree").is_none(),
            "the requested branch is still orphaned after bootstrap, so its trees must not use base_tree"
        );
    }
    assert_eq!(
        tree_bodies[1]["tree"],
        json!([{"path": "pcc-backup", "mode": "040000", "type": "tree", "sha": PCC_TREE}])
    );

    let commit = recorded
        .iter()
        .find(|incoming| {
            incoming.method == "POST" && incoming.path == "/repos/acme/fresh/git/commits"
        })
        .expect("the upload must create a commit")
        .json_body();
    assert_eq!(commit["tree"], ROOT_TREE);
    assert!(
        commit.get("parents").is_none(),
        "the new branch starts with an orphan commit: {commit}"
    );

    let create_ref = recorded
        .last()
        .expect("the upload must create the branch ref");
    assert_eq!(
        (create_ref.method.as_str(), create_ref.path.as_str()),
        ("POST", "/repos/acme/fresh/git/refs")
    );
    assert_eq!(
        create_ref.json_body(),
        json!({"ref": "refs/heads/backups/pcc", "sha": NEW_COMMIT})
    );
    assert_eq!(outcome.owner, "acme");
    assert_eq!(outcome.repository, "fresh");
    assert_eq!(outcome.branch, "backups/pcc");
    assert_eq!(
        outcome.commit_url,
        format!("https://github.com/acme/fresh/commit/{NEW_COMMIT}")
    );
    assert_eq!(outcome.uploaded_bytes, request.backup_json.len() as u64);
}

#[test]
fn authentication_failure_is_actionable_and_never_contains_the_token() {
    let request = test_request("acme/notes", "main", false);
    let fake = FakeGitHub::start(move |incoming| {
        match (incoming.method.as_str(), incoming.path.as_str()) {
            ("GET", "/repos/acme/notes") => json_response(
                401,
                // Deliberately echo the token: the transport must redact it.
                json!({"message": format!("Bad credentials for token {TOKEN}")}),
            ),
            _ => unexpected_request(incoming),
        }
    });

    let error = upload_github_backup_to(&fake.base_url, &request)
        .expect_err("the upload must fail when the token is rejected");
    let message = error.to_string();
    assert!(
        message.contains("HTTP 401"),
        "the error must include the HTTP status: {message}"
    );
    assert!(
        message.contains("GitHub rejected the token"),
        "the error must explain the credential problem: {message}"
    );
    assert!(
        message.contains("[redacted]"),
        "the echoed token must be redacted: {message}"
    );
    assert!(
        !message.contains(TOKEN),
        "the error must never contain the token: {message}"
    );

    let recorded = fake.requests();
    assert_eq!(
        request_summary(&recorded),
        vec![operation("GET", "/repos/acme/notes")],
        "the upload must stop as soon as the token is rejected"
    );
    assert_github_headers(&recorded);
}

#[test]
fn repository_without_visible_push_access_is_rejected_before_any_write() {
    let request = test_request("acme/readonly", "main", false);
    let fake = FakeGitHub::start(move |incoming| {
        match (incoming.method.as_str(), incoming.path.as_str()) {
            ("GET", "/repos/acme/readonly") => json_response(
                200,
                json!({
                    "default_branch": "main",
                    "permissions": {"admin": false, "push": false, "pull": true},
                }),
            ),
            _ => unexpected_request(incoming),
        }
    });

    let error = upload_github_backup_to(&fake.base_url, &request)
        .expect_err("the upload must fail without push access");
    let message = error.to_string();
    assert!(
        message.contains("does not have push access"),
        "the error must explain the missing permission: {message}"
    );
    assert!(!message.contains(TOKEN), "{message}");

    let recorded = fake.requests();
    assert_eq!(
        request_summary(&recorded),
        vec![operation("GET", "/repos/acme/readonly")],
        "no blob, tree, commit or ref request may be sent without push access"
    );
    assert_github_headers(&recorded);
}

// ---------------------------------------------------------------------------
// Fake GitHub API
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
struct RecordedRequest {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

impl RecordedRequest {
    fn json_body(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_else(|error| {
            panic!(
                "{} {} body is not JSON: {error}; body: {}",
                self.method,
                self.path,
                String::from_utf8_lossy(&self.body)
            )
        })
    }
}

struct FakeResponse {
    status: u16,
    body: String,
}

fn json_response(status: u16, body: Value) -> FakeResponse {
    FakeResponse {
        status,
        body: body.to_string(),
    }
}

fn unexpected_request(incoming: &RecordedRequest) -> FakeResponse {
    json_response(
        404,
        json!({"message": format!("unexpected fake GitHub request {} {}", incoming.method, incoming.path)}),
    )
}

fn request_summary(requests: &[RecordedRequest]) -> Vec<String> {
    requests
        .iter()
        .map(|incoming| operation(&incoming.method, &incoming.path))
        .collect()
}

fn assert_github_headers(requests: &[RecordedRequest]) {
    let authorization = format!("Bearer {TOKEN}");
    assert!(!requests.is_empty(), "the test server must see requests");
    for incoming in requests {
        assert_eq!(
            incoming.headers.get("authorization"),
            Some(&authorization),
            "{} {} must send the bearer token",
            incoming.method,
            incoming.path
        );
        assert_eq!(
            incoming.headers.get("accept").map(String::as_str),
            Some("application/vnd.github+json"),
            "{} {} must request the GitHub JSON media type",
            incoming.method,
            incoming.path
        );
        assert_eq!(
            incoming
                .headers
                .get("x-github-api-version")
                .map(String::as_str),
            Some("2022-11-28"),
            "{} {} must pin the GitHub API version",
            incoming.method,
            incoming.path
        );
        assert!(
            incoming
                .headers
                .get("user-agent")
                .is_some_and(|agent| agent.starts_with("Personal-Command-Center/")),
            "{} {} must identify the client with a User-Agent",
            incoming.method,
            incoming.path
        );
        if !incoming.body.is_empty() {
            assert_eq!(
                incoming.headers.get("content-type").map(String::as_str),
                Some("application/json"),
                "{} {} must send JSON",
                incoming.method,
                incoming.path
            );
        }
    }
}

fn uploaded_blobs(requests: &[RecordedRequest]) -> Vec<Vec<u8>> {
    requests
        .iter()
        .filter(|incoming| incoming.method == "POST" && incoming.path.ends_with("/git/blobs"))
        .map(|incoming| {
            let body = incoming.json_body();
            assert_eq!(
                body["encoding"], "base64",
                "blobs must be uploaded with base64 encoding"
            );
            let content = body["content"]
                .as_str()
                .expect("a blob request must contain base64 content");
            BASE64_STANDARD
                .decode(content)
                .expect("a blob's content must be valid base64")
        })
        .collect()
}

struct FakeGitHub {
    base_url: String,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
}

impl FakeGitHub {
    fn start<F>(mut handler: F) -> Self
    where
        F: FnMut(&RecordedRequest) -> FakeResponse + Send + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind fake GitHub listener");
        let address = listener.local_addr().expect("read fake GitHub address");
        let requests = Arc::new(Mutex::new(Vec::new()));
        let recorded = Arc::clone(&requests);
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else {
                    break;
                };
                let Some(incoming) = read_request(&mut stream) else {
                    continue;
                };
                // Record before replying so a client that has received the
                // response can already observe the request.
                recorded
                    .lock()
                    .expect("fake GitHub request log")
                    .push(incoming.clone());
                let response = handler(&incoming);
                write_response(&mut stream, &response);
            }
        });
        Self {
            base_url: format!("http://{address}"),
            requests,
        }
    }

    fn requests(&self) -> Vec<RecordedRequest> {
        self.requests
            .lock()
            .expect("fake GitHub request log")
            .clone()
    }
}

fn read_request(stream: &mut TcpStream) -> Option<RecordedRequest> {
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .ok()?;
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 4096];
    let header_end = loop {
        if let Some(position) = buffer.windows(4).position(|window| window == b"\r\n\r\n") {
            break position + 4;
        }
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            return None;
        }
        buffer.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8_lossy(&buffer[..header_end]).into_owned();
    let mut lines = head.split("\r\n");
    let request_line = lines.next()?;
    let mut parts = request_line.split(' ');
    let method = parts.next()?.to_owned();
    let target = parts.next()?;
    let path = target.split('?').next().unwrap_or(target).to_owned();
    let mut headers = HashMap::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    let content_length = headers
        .get("content-length")
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = buffer[header_end..].to_vec();
    while body.len() < content_length {
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    body.truncate(content_length);
    Some(RecordedRequest {
        method,
        path,
        headers,
        body,
    })
}

fn write_response(stream: &mut TcpStream, response: &FakeResponse) {
    let reason = match response.status {
        200 => "OK",
        201 => "Created",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        422 => "Unprocessable Entity",
        _ => "Status",
    };
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        response.status,
        reason,
        response.body.len()
    );
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(response.body.as_bytes());
    let _ = stream.flush();
}
