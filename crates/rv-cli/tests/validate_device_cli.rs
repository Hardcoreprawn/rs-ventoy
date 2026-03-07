use serde_json::Value;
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
fn validate_device_json_reports_valid_for_removable_unmounted() {
    let root = unique_temp_path("rv_validate_device_ok");
    let sys_block = root.join("sys_block");
    let mounts = root.join("mounts");
    let sdc = sys_block.join("sdc");

    fs::create_dir_all(&sdc).expect("create sdc sys dir");
    fs::write(sdc.join("removable"), "1\n").expect("write removable");
    fs::write(sdc.join("size"), "8192\n").expect("write size");
    fs::write(&mounts, "").expect("write mounts");

    let output = Command::new(rv_cli_bin())
        .args([
            "validate-device",
            "--device",
            "/dev/sdc",
            "--target-size-bytes",
            "1048576",
            "--json",
            "--sys-block-root",
        ])
        .arg(&sys_block)
        .args(["--proc-mounts"])
        .arg(&mounts)
        .output()
        .expect("run validate-device json");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    let value: Value = serde_json::from_str(&stdout).expect("parse json");
    assert_eq!(value["is_valid"], true);
    assert_eq!(value["mounted"], false);
    assert_eq!(value["removable"], true);

    fs::remove_dir_all(root).expect("cleanup validate root");
}

#[test]
fn validate_device_text_reports_reasons_for_invalid_device() {
    let root = unique_temp_path("rv_validate_device_bad");
    let sys_block = root.join("sys_block");
    let mounts = root.join("mounts");
    let sdb = sys_block.join("sdb");

    fs::create_dir_all(&sdb).expect("create sdb sys dir");
    fs::write(sdb.join("removable"), "0\n").expect("write removable");
    fs::write(sdb.join("size"), "1024\n").expect("write size");
    fs::write(&mounts, "/dev/sdb1 /media/usb ext4 rw,relatime 0 0\n").expect("write mounts");

    let output = Command::new(rv_cli_bin())
        .args([
            "validate-device",
            "--device",
            "/dev/sdb",
            "--target-size-bytes",
            "1048576",
            "--sys-block-root",
        ])
        .arg(&sys_block)
        .args(["--proc-mounts"])
        .arg(&mounts)
        .output()
        .expect("run validate-device text");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    assert!(stdout.contains("valid=false"));
    assert!(stdout.contains("reason=device is not removable"));
    assert!(stdout.contains("reason=device has mounted filesystems"));
    assert!(stdout.contains("reason=device capacity too small"));

    fs::remove_dir_all(root).expect("cleanup validate bad root");
}
