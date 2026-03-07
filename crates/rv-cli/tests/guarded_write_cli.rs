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
fn guarded_write_demo_apply_requires_explicit_confirmation() {
    let root = unique_temp_path("rv_guarded_write_no_confirm");
    fs::create_dir_all(&root).expect("create test root");
    let device_file = root.join("device.bin");
    fs::write(&device_file, vec![0_u8; 64]).expect("initialize device file");

    let output = Command::new(rv_cli_bin())
        .args(["guarded-write-demo", "--device"])
        .arg(&device_file)
        .args([
            "--size-bytes",
            "64",
            "--removable",
            "--offset",
            "2",
            "--data",
            "abc",
            "--apply",
        ])
        .output()
        .expect("run guarded-write-demo without confirmation");

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).expect("stderr utf8");
    assert!(stderr.contains("explicit confirmation required"));
    assert!(stderr.contains("--confirm write"));

    fs::remove_dir_all(root).expect("cleanup no-confirm root");
}

#[test]
fn guarded_write_demo_rejects_non_removable_device() {
    let root = unique_temp_path("rv_guarded_write_non_removable");
    fs::create_dir_all(&root).expect("create test root");
    let device_file = root.join("device.bin");
    fs::write(&device_file, vec![0_u8; 64]).expect("initialize device file");

    let output = Command::new(rv_cli_bin())
        .args(["guarded-write-demo", "--device"])
        .arg(&device_file)
        .args([
            "--size-bytes",
            "64",
            "--offset",
            "1",
            "--data",
            "abc",
            "--dry-run",
        ])
        .output()
        .expect("run guarded-write-demo non-removable");

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).expect("stderr utf8");
    assert!(stderr.contains("guarded write failed"));
    assert!(stderr.contains("non-removable device"));

    fs::remove_dir_all(root).expect("cleanup non-removable root");
}

#[test]
fn guarded_write_demo_apply_writes_bytes() {
    let root = unique_temp_path("rv_guarded_write_apply");
    fs::create_dir_all(&root).expect("create test root");
    let device_file = root.join("device.bin");
    fs::write(&device_file, vec![0_u8; 64]).expect("initialize device file");

    let output = Command::new(rv_cli_bin())
        .args(["guarded-write-demo", "--device"])
        .arg(&device_file)
        .args([
            "--size-bytes",
            "64",
            "--removable",
            "--offset",
            "4",
            "--data",
            "xyz",
            "--apply",
            "--verify-before-write",
            "--confirm",
            "write",
        ])
        .output()
        .expect("run guarded-write-demo apply");

    assert!(output.status.success());

    let body = fs::read(&device_file).expect("read device file");
    assert_eq!(&body[4..7], b"xyz");

    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    assert!(stdout.contains("mode=Apply"));
    assert!(stdout.contains("applied=true"));

    fs::remove_dir_all(root).expect("cleanup apply root");
}
