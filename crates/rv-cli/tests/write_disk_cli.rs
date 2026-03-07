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
fn write_disk_dry_run_full_workflow_succeeds() {
    let root = unique_temp_path("rv_write_disk_dry_run");
    let sys_block = root.join("sys_block");
    let mounts = root.join("mounts");
    let sdz = sys_block.join("sdz");
    let candidate = root.join("image.iso");
    let checkpoint = root.join("rv-state/copy-checkpoint.json");

    fs::create_dir_all(&sdz).expect("create sdz sys dir");
    fs::write(sdz.join("removable"), "1\n").expect("write removable");

    let source_bytes = 3 * 1024 * 1024;
    fs::write(&candidate, vec![0xAB; source_bytes]).expect("write candidate image");

    let sectors = ((source_bytes + 4096) / 512).to_string();
    fs::write(sdz.join("size"), format!("{sectors}\n")).expect("write size");
    fs::write(&mounts, "").expect("write mounts");

    let output = Command::new(rv_cli_bin())
        .args(["write-disk", "--candidate"])
        .arg(&candidate)
        .args([
            "--device",
            "/dev/sdz",
            "--dry-run",
            "--chunk-size",
            "1048576",
        ])
        .args(["--rollback-metadata"])
        .arg(&checkpoint)
        .args(["--sys-block-root"])
        .arg(&sys_block)
        .args(["--proc-mounts"])
        .arg(&mounts)
        .output()
        .expect("run write-disk dry-run");

    assert!(output.status.success());

    let stdout = String::from_utf8(output.stdout).expect("stdout utf8");
    assert!(stdout.contains("workflow=write-disk"));
    assert!(stdout.contains("mode=DryRun"));
    assert!(stdout.contains("applied=false"));
    assert!(stdout.contains("copied_bytes=3145728"));

    fs::remove_dir_all(root).expect("cleanup write-disk dry-run root");
}

#[test]
fn write_disk_rejects_non_removable_device() {
    let root = unique_temp_path("rv_write_disk_non_removable");
    let sys_block = root.join("sys_block");
    let mounts = root.join("mounts");
    let sda = sys_block.join("sda");
    let candidate = root.join("image.iso");

    fs::create_dir_all(&sda).expect("create sda sys dir");
    fs::write(sda.join("removable"), "0\n").expect("write removable");
    fs::write(sda.join("size"), "16384\n").expect("write size");
    fs::write(&mounts, "").expect("write mounts");
    fs::write(&candidate, vec![0x11; 1024 * 1024]).expect("write candidate image");

    let output = Command::new(rv_cli_bin())
        .args(["write-disk", "--candidate"])
        .arg(&candidate)
        .args(["--device", "/dev/sda", "--dry-run"])
        .args(["--sys-block-root"])
        .arg(&sys_block)
        .args(["--proc-mounts"])
        .arg(&mounts)
        .output()
        .expect("run write-disk non-removable");

    assert!(!output.status.success());

    let stderr = String::from_utf8(output.stderr).expect("stderr utf8");
    assert!(stderr.contains("permission denied by safety policy"));
    assert!(stderr.contains("device is not removable"));

    fs::remove_dir_all(root).expect("cleanup write-disk non-removable root");
}
