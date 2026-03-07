use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn rv_cli_bin() -> &'static str {
    env!("CARGO_BIN_EXE_rv-cli")
}

fn unique_temp_path(prefix: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time before epoch")
        .as_nanos();
    std::env::temp_dir().join(format!("{prefix}_{unique}"))
}

#[test]
fn scan_missing_path_returns_not_found_error() {
    let missing = unique_temp_path("rv_scan_missing");

    let output = Command::new(rv_cli_bin())
        .args(["scan", "--path"])
        .arg(&missing)
        .output()
        .expect("run rv-cli scan for missing path");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("scan path does not exist"));
    assert!(stderr.contains(&missing.display().to_string()));
}

#[cfg(unix)]
#[test]
fn scan_permission_denied_path_returns_scan_failed_error() {
    use std::os::unix::fs::PermissionsExt;

    let root = unique_temp_path("rv_scan_perm_root");
    let blocked = root.join("blocked");

    fs::create_dir_all(&blocked).expect("create blocked directory");
    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o000))
        .expect("set blocked permissions");

    let output = Command::new(rv_cli_bin())
        .args(["scan", "--path"])
        .arg(&root)
        .output()
        .expect("run rv-cli scan on blocked path");

    fs::set_permissions(&blocked, fs::Permissions::from_mode(0o755))
        .expect("restore blocked permissions");
    fs::remove_dir_all(&root).expect("cleanup blocked test root");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("scan failed for path"));
    assert!(stderr.to_lowercase().contains("permission denied"));
}

#[test]
fn scan_json_output_matches_expected_schema_and_content() {
    let workspace_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace parent")
        .parent()
        .expect("workspace root");
    let fixture_root = workspace_root.join("crates/rv-core/tests/fixtures/scan/basic");

    let output = Command::new(rv_cli_bin())
        .args(["scan", "--path"])
        .arg(&fixture_root)
        .arg("--json")
        .output()
        .expect("run rv-cli scan json");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("utf8 output");
    let json: Value = serde_json::from_str(&stdout).expect("valid json output");

    assert_eq!(
        json["scan_root"],
        Value::String(fixture_root.display().to_string())
    );

    let candidates = json["candidates"].as_array().expect("candidates array");
    assert_eq!(candidates.len(), 3);

    let expected_paths = [
        fixture_root.join("nested/alpine.img").display().to_string(),
        fixture_root.join("nested/boot.wim").display().to_string(),
        fixture_root.join("ubuntu.iso").display().to_string(),
    ];
    let expected_kinds = ["img", "wim", "iso"];

    for ((item, expected_kind), expected_path) in candidates
        .iter()
        .zip(expected_kinds.iter())
        .zip(expected_paths.iter())
    {
        assert_eq!(item["kind"], Value::String((*expected_kind).to_string()));
        assert_eq!(item["path"], Value::String(expected_path.clone()));
        assert!(item["size_bytes"].as_u64().expect("size_bytes as u64") > 0);
    }
}
