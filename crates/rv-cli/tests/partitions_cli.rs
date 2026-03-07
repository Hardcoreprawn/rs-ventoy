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

fn fixture_mbr_image() -> Vec<u8> {
    let mut bytes = vec![0_u8; 1024];
    bytes[510] = 0x55;
    bytes[511] = 0xAA;
    bytes[446] = 0x80;
    bytes[446 + 4] = 0x83;
    bytes[446 + 8..446 + 12].copy_from_slice(&2048_u32.to_le_bytes());
    bytes[446 + 12..446 + 16].copy_from_slice(&2048_u32.to_le_bytes());
    bytes
}

#[test]
fn partitions_json_returns_partition_array() {
    let root = unique_temp_path("rv_partitions_cli");
    fs::create_dir_all(&root).expect("create test root");
    let image = root.join("disk.img");
    fs::write(&image, fixture_mbr_image()).expect("write image");

    let output = Command::new(rv_cli_bin())
        .args(["partitions", "--device"])
        .arg(&image)
        .arg("--json")
        .output()
        .expect("run partitions json command");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    let value: Value = serde_json::from_str(&stdout).expect("parse partition json");
    assert!(value.is_array());
    assert_eq!(value.as_array().expect("partition array length").len(), 1);

    let first = &value.as_array().expect("partition array")[0];
    assert_eq!(first["table_kind"], "mbr");
    assert_eq!(first["partition_type"], "mbr:0x83");

    fs::remove_dir_all(root).expect("cleanup test root");
}

#[test]
fn partitions_command_reports_invalid_layout() {
    let root = unique_temp_path("rv_partitions_cli_invalid");
    fs::create_dir_all(&root).expect("create test root");
    let image = root.join("disk.img");
    fs::write(&image, vec![0_u8; 1024]).expect("write invalid image");

    let output = Command::new(rv_cli_bin())
        .args(["partitions", "--device"])
        .arg(&image)
        .output()
        .expect("run partitions command on invalid layout");

    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).expect("stderr utf8");
    assert!(stderr.contains("partition discovery failed"));

    fs::remove_dir_all(root).expect("cleanup invalid test root");
}
