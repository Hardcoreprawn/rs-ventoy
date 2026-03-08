use serde_json::Value;
use std::fs;
use std::os::unix::fs::PermissionsExt;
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

fn write_executable_script(path: &PathBuf, body: &str) {
    fs::write(path, body).expect("write mock qemu script");
    let mut perms = fs::metadata(path)
        .expect("read script metadata")
        .permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).expect("set script executable");
}

#[test]
fn verify_boot_json_reports_success_with_markers() {
    let root = unique_temp_path("rv_verify_boot_success");
    fs::create_dir_all(&root).expect("create test root");

    let disk = root.join("disk.img");
    let qemu_mock = root.join("qemu-mock.sh");

    fs::write(&disk, vec![0_u8; 1024]).expect("write test disk");
    write_executable_script(
        &qemu_mock,
        "#!/usr/bin/env bash\necho 'SeaBIOS 1.16'\necho 'Booting from Hard Disk'\nexit 0\n",
    );

    let output = Command::new(rv_cli_bin())
        .args(["verify-boot", "--device"])
        .arg(&disk)
        .args(["--timeout-seconds", "2", "--json", "--qemu-binary"])
        .arg(&qemu_mock)
        .output()
        .expect("run verify-boot");

    assert!(
        output.status.success(),
        "verify-boot should succeed: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    let json: Value = serde_json::from_str(&stdout).expect("valid verify-boot json");

    assert_eq!(json["success"], Value::Bool(true));
    assert_eq!(json["marker_detected"], Value::Bool(true));
    assert_eq!(
        json["qemu_binary"],
        Value::String(qemu_mock.display().to_string())
    );

    let markers = json["markers_found"]
        .as_array()
        .expect("markers array")
        .iter()
        .filter_map(|value| value.as_str())
        .collect::<Vec<_>>();
    assert!(markers.contains(&"SeaBIOS"));

    fs::remove_dir_all(root).expect("cleanup verify-boot success root");
}

#[test]
fn verify_boot_fails_on_unexpected_qemu_exit() {
    let root = unique_temp_path("rv_verify_boot_fail");
    fs::create_dir_all(&root).expect("create test root");

    let disk = root.join("disk.img");
    let qemu_mock = root.join("qemu-mock-fail.sh");

    fs::write(&disk, vec![0_u8; 1024]).expect("write test disk");
    write_executable_script(
        &qemu_mock,
        "#!/usr/bin/env bash\necho 'qemu init failed' 1>&2\nexit 1\n",
    );

    let output = Command::new(rv_cli_bin())
        .args(["verify-boot", "--device"])
        .arg(&disk)
        .args(["--timeout-seconds", "2", "--qemu-binary"])
        .arg(&qemu_mock)
        .output()
        .expect("run verify-boot failure");

    assert!(!output.status.success(), "verify-boot should fail");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("boot verification failed"));

    fs::remove_dir_all(root).expect("cleanup verify-boot fail root");
}
