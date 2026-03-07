use std::fs;
use std::path::PathBuf;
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
fn txn_demo_dry_run_does_not_write_state_file() {
    let root = unique_temp_path("rv_txn_cli_dry");

    let output = Command::new(rv_cli_bin())
        .args(["txn-demo", "--root"])
        .arg(&root)
        .arg("--dry-run")
        .output()
        .expect("run txn-demo dry-run");

    assert!(output.status.success());
    assert!(!root.join("rv-state/state.json").exists());
    let rollback_file = root.join("rv-state/rollback.json");
    assert!(rollback_file.exists());

    let rollback_body = fs::read_to_string(&rollback_file).expect("read rollback file");
    assert!(rollback_body.contains("\"mode\": \"dry-run\""));
    assert!(rollback_body.contains("\"failed_operation_index\": null"));

    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    assert!(stdout.contains("mode=DryRun"));
    assert!(stdout.contains("applied=false"));

    fs::remove_dir_all(root).expect("cleanup dry-run root");
}

#[test]
fn txn_demo_apply_requires_explicit_confirmation() {
    let root = unique_temp_path("rv_txn_cli_apply_no_confirm");

    let output = Command::new(rv_cli_bin())
        .args(["txn-demo", "--root"])
        .arg(&root)
        .arg("--apply")
        .output()
        .expect("run txn-demo apply without confirmation");

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).expect("stderr utf8");
    assert!(stderr.contains("explicit confirmation required"));
    assert!(stderr.contains("--confirm apply"));
    assert!(!root.join("rv-state/state.json").exists());
}

#[test]
fn txn_demo_apply_writes_state_file() {
    let root = unique_temp_path("rv_txn_cli_apply");

    let output = Command::new(rv_cli_bin())
        .args(["txn-demo", "--root"])
        .arg(&root)
        .args(["--apply", "--confirm", "apply"])
        .output()
        .expect("run txn-demo apply");

    assert!(output.status.success());
    let state_file = root.join("rv-state/state.json");
    let rollback_file = root.join("rv-state/rollback.json");
    assert!(state_file.exists());
    assert!(rollback_file.exists());

    let body = fs::read_to_string(&state_file).expect("read state file");
    assert_eq!(body, "{\"phase\":\"foundation\",\"status\":\"ok\"}");

    let rollback_body = fs::read_to_string(&rollback_file).expect("read rollback file");
    assert!(rollback_body.contains("\"mode\": \"apply\""));
    assert!(rollback_body.contains("\"failed_operation_index\": null"));

    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    assert!(stdout.contains("mode=Apply"));
    assert!(stdout.contains("applied=true"));

    fs::remove_dir_all(root).expect("cleanup apply root");
}
