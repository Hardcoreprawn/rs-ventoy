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
fn firmware_detect_reports_bios_when_root_missing() {
    let root = unique_temp_path("rv_firmware_detect_missing");

    let output = Command::new(rv_cli_bin())
        .args(["firmware-detect", "--firmware-root"])
        .arg(&root)
        .output()
        .expect("run firmware-detect with missing root");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    assert!(stdout.contains("firmware_mode=bios"));
}

#[test]
fn firmware_detect_json_reports_uefi_boot_entries() {
    let root = unique_temp_path("rv_firmware_detect_uefi");
    let efivars = root.join("efivars");
    fs::create_dir_all(&efivars).expect("create efivars dir");

    let guid = "8be4df61-93ca-11d2-aa0d-00e098032b8c";
    fs::write(efivars.join(format!("Boot0002-{guid}")), vec![0_u8; 32])
        .expect("write Boot0002");
    fs::write(efivars.join(format!("Boot0001-{guid}")), vec![0_u8; 16])
        .expect("write Boot0001");
    fs::write(efivars.join(format!("BootOrder-{guid}")), vec![0_u8; 8])
        .expect("write BootOrder");

    let output = Command::new(rv_cli_bin())
        .args(["firmware-detect", "--json", "--firmware-root"])
        .arg(&root)
        .output()
        .expect("run firmware-detect json");

    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    let value: Value = serde_json::from_str(&stdout).expect("parse firmware json");

    assert_eq!(value["mode"], "uefi");
    let entries = value["boot_entries"]
        .as_array()
        .expect("boot entries array");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0]["boot_number"], "0001");
    assert_eq!(entries[1]["boot_number"], "0002");

    fs::remove_dir_all(root).expect("cleanup firmware detect uefi root");
}
