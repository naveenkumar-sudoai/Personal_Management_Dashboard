//! End-to-end updater tests against a local release server.

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use flate2::Compression;
use flate2::write::GzEncoder;
use pcc_updates::{
    GitHubReleaseSource, InstallLayout, UpdateCheck, install_package, package_asset_name,
    rollback_to_previous, target_triple,
};
use semver::Version;
use serde_json::json;
use sha2::{Digest, Sha256};
use tar::{Builder, EntryType, Header};
use uuid::Uuid;

struct MockServer {
    base_url: String,
    stop: Arc<AtomicBool>,
    handle: Option<thread::JoinHandle<()>>,
}

impl MockServer {
    fn start(routes: HashMap<String, Vec<u8>>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock update server");
        let address = listener.local_addr().expect("mock server address");
        let base_url = format!("http://{address}");
        Self::spawn(listener, base_url, routes)
    }

    fn start_with(build_routes: impl FnOnce(&str) -> HashMap<String, Vec<u8>>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind mock update server");
        let address = listener.local_addr().expect("mock server address");
        let base_url = format!("http://{address}");
        let routes = build_routes(&base_url);
        Self::spawn(listener, base_url, routes)
    }

    fn spawn(listener: TcpListener, base_url: String, routes: HashMap<String, Vec<u8>>) -> Self {
        listener
            .set_nonblocking(true)
            .expect("set mock server nonblocking");
        let stop = Arc::new(AtomicBool::new(false));
        let thread_stop = Arc::clone(&stop);
        let handle = thread::spawn(move || {
            while !thread_stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => serve(stream, &routes),
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });
        Self {
            base_url,
            stop,
            handle: Some(handle),
        }
    }
}

impl Drop for MockServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

fn serve(mut stream: TcpStream, routes: &HashMap<String, Vec<u8>>) {
    let Ok(read_stream) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(read_stream);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() {
        return;
    }
    loop {
        let mut header = String::new();
        match reader.read_line(&mut header) {
            Ok(0) => break,
            Ok(_) if header == "\r\n" || header == "\n" => break,
            Ok(_) => {}
            Err(_) => return,
        }
    }
    let Some(path) = request_line.split_whitespace().nth(1) else {
        return;
    };
    let (status, body) = match routes.get(path) {
        Some(body) => ("200 OK", body.as_slice()),
        None => ("404 Not Found", b"not found".as_slice()),
    };
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/octet-stream\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    if stream.write_all(header.as_bytes()).is_ok() {
        let _ = stream.write_all(body);
    }
}

fn temp_root(name: &str) -> PathBuf {
    let base = std::env::var_os("CARGO_TARGET_TMPDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/test-tmp"));
    let root = base.join(format!("{name}-{}", Uuid::new_v4()));
    fs::create_dir_all(&root).expect("create test root");
    fs::canonicalize(root).expect("canonical test root")
}

fn append_entry(
    builder: &mut Builder<&mut GzEncoder<Vec<u8>>>,
    path: &str,
    data: &[u8],
    mode: u32,
    directory: bool,
) {
    let mut header = Header::new_gnu();
    header.set_path(path).expect("header path");
    header.set_size(data.len() as u64);
    header.set_mode(mode);
    header.set_mtime(0);
    header.set_entry_type(if directory {
        EntryType::Directory
    } else {
        EntryType::Regular
    });
    header.set_cksum();
    builder.append(&header, data).expect("append tar entry");
}

fn make_package(version: &Version, executable: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    {
        let mut builder = Builder::new(&mut encoder);
        let top = format!("pcc-{version}");
        append_entry(&mut builder, &format!("{top}/"), &[], 0o755, true);
        append_entry(&mut builder, &format!("{top}/bin/"), &[], 0o755, true);
        append_entry(
            &mut builder,
            &format!("{top}/VERSION"),
            format!("{version}\n").as_bytes(),
            0o644,
            false,
        );
        append_entry(
            &mut builder,
            &format!("{top}/bin/personal-command-center"),
            executable,
            0o755,
            false,
        );
        builder.finish().expect("finish tar");
    }
    encoder.finish().expect("finish gzip")
}

fn make_layout(root: &Path, version: &Version) -> InstallLayout {
    let version_dir = root.join("versions").join(version.to_string());
    let bin_dir = version_dir.join("bin");
    fs::create_dir_all(&bin_dir).expect("create layout");
    fs::write(bin_dir.join("personal-command-center"), b"old").expect("write old executable");
    std::os::unix::fs::symlink(
        PathBuf::from("versions").join(version.to_string()),
        root.join("current"),
    )
    .expect("create current link");
    InstallLayout::detect_from(&bin_dir.join("personal-command-center"), version)
        .expect("detect install layout")
}

fn release_routes(
    base_url: &str,
    archive: Vec<u8>,
    checksum: Option<String>,
) -> HashMap<String, Vec<u8>> {
    let target = target_triple().expect("supported test target");
    let version = Version::new(0, 2, 0);
    let asset_name = package_asset_name(&version, target);
    let digest = hex::encode(Sha256::digest(&archive));
    let checksum = checksum.unwrap_or_else(|| format!("{digest}  {asset_name}\n"));
    let release = json!({
        "tag_name": "v0.2.0",
        "name": "Personal Command Center 0.2.0",
        "body": "## Highlights\n\n- A verified update\n- Retains the previous version",
        "html_url": "https://github.com/owner/repo/releases/tag/v0.2.0",
        "published_at": "2026-12-23T00:00:00Z",
        "draft": false,
        "prerelease": false,
        "assets": [
            {
                "name": asset_name,
                "browser_download_url": format!("{base_url}/assets/{asset_name}"),
                "size": archive.len()
            },
            {
                "name": "SHA256SUMS",
                "browser_download_url": format!("{base_url}/assets/SHA256SUMS"),
                "size": checksum.len()
            }
        ]
    });

    let mut routes = HashMap::new();
    routes.insert(
        "/repos/owner/repo/releases/latest".to_owned(),
        serde_json::to_vec(&release).expect("serialize release"),
    );
    routes.insert(format!("/assets/{asset_name}"), archive);
    routes.insert("/assets/SHA256SUMS".to_owned(), checksum.into_bytes());
    routes
}

#[test]
fn release_check_download_install_retains_previous_version() {
    let target = target_triple().expect("supported test target");
    let current = Version::new(0, 1, 0);
    let next = Version::new(0, 2, 0);
    let archive = make_package(&next, b"new").to_vec();
    let server = MockServer::start_with(|base| release_routes(base, archive, None));

    let root = temp_root("update-flow");
    let layout = make_layout(&root, &current);
    let cache = root.join("cache");
    let source = GitHubReleaseSource::with_api_base("owner", "repo", &server.base_url)
        .expect("local update source");

    let release = match source
        .check_for_update(&current, Some(target))
        .expect("check release")
    {
        UpdateCheck::Available(release) => *release,
        other => panic!("expected available release, got {other:?}"),
    };
    assert_eq!(release.version, next);
    assert!(release.notes.contains("Retains the previous version"));
    assert!(release.archive.is_some());
    assert!(release.checksums.is_some());

    let downloaded = source
        .download_update(&release, &cache, |_| {})
        .expect("download and verify");
    assert!(downloaded.archive_path.is_file());
    assert_eq!(
        downloaded.size,
        fs::metadata(&downloaded.archive_path).unwrap().len()
    );
    assert_eq!(downloaded.sha256.len(), 64);

    let outcome = install_package(&downloaded.archive_path, &downloaded.sha256, &next, &layout)
        .expect("install verified package");
    assert_eq!(outcome.version, next);
    assert_eq!(outcome.previous_version, Some(current.clone()));
    assert_eq!(
        fs::read_to_string(&outcome.executable).expect("read installed executable"),
        "new"
    );
    assert!(
        root.join("versions/0.1.0/bin/personal-command-center")
            .is_file(),
        "previous version directory must be retained"
    );
    assert_eq!(
        fs::read_link(root.join("current")).expect("current link"),
        PathBuf::from("versions/0.2.0")
    );
    assert_eq!(
        fs::read_link(root.join("previous")).expect("previous link"),
        PathBuf::from("versions/0.1.0")
    );
    assert!(InstallLayout::detect_from(&outcome.executable, &next).is_some());
    assert!(
        fs::symlink_metadata(root.join("current"))
            .expect("current metadata")
            .file_type()
            .is_symlink()
    );

    let new_layout =
        InstallLayout::detect_from(&outcome.executable, &next).expect("detect new layout");
    let rolled_back = rollback_to_previous(&new_layout).expect("roll back to previous");
    assert_eq!(rolled_back.version, current);
    assert_eq!(rolled_back.previous_version, Some(next.clone()));
    assert_eq!(
        fs::read_to_string(root.join("current/bin/personal-command-center")).expect("old binary"),
        "old"
    );
    assert_eq!(
        fs::read_link(root.join("current")).expect("current link"),
        PathBuf::from("versions/0.1.0")
    );
    assert_eq!(
        fs::read_link(root.join("previous")).expect("previous link"),
        PathBuf::from("versions/0.2.0")
    );

    fs::remove_dir_all(root).expect("remove test root");
}

#[test]
fn checksum_mismatch_is_rejected_before_installation() {
    let target = target_triple().expect("supported test target");
    let current = Version::new(0, 1, 0);
    let next = Version::new(0, 2, 0);
    let archive = make_package(&next, b"new").to_vec();
    let bad_checksum = format!(
        "{}  {}\n",
        "0".repeat(64),
        package_asset_name(&next, target)
    );
    let server = MockServer::start_with(|base| release_routes(base, archive, Some(bad_checksum)));
    let source = GitHubReleaseSource::with_api_base("owner", "repo", &server.base_url)
        .expect("local update source");
    let release = match source
        .check_for_update(&current, Some(target))
        .expect("check release")
    {
        UpdateCheck::Available(release) => *release,
        other => panic!("expected available release, got {other:?}"),
    };
    let root = temp_root("checksum-mismatch");
    let result = source.download_update(&release, &root.join("cache"), |_| {});
    assert!(matches!(
        result,
        Err(pcc_updates::UpdateError::ChecksumMismatch { .. })
    ));
    assert!(
        !root
            .join("cache")
            .join(package_asset_name(&next, target))
            .exists()
    );
    fs::remove_dir_all(root).expect("remove test root");
}

#[test]
fn missing_release_reports_no_releases() {
    let server = MockServer::start(HashMap::new());
    let source = GitHubReleaseSource::with_api_base("owner", "repo", &server.base_url)
        .expect("local update source");
    let result = source
        .check_for_update(&Version::new(0, 1, 0), target_triple())
        .expect("no-release check");
    assert_eq!(result, UpdateCheck::NoReleases);
}
