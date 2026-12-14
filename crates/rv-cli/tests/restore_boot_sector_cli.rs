use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn unique_root(prefix: &str) -> PathBuf {
    let unique = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time before epoch")
        .as_nanos();
    std::env::temp_dir().join(format!("{prefix}_{unique}"))
}

fn cli_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_rv-cli"))
}

const DISK_SIZE: usize = 1_048_576;

fn write_disk_with_mbr(path: &std::path::Path) {
    let mut disk = vec![0_u8; DISK_SIZE];
    disk[0..446].fill(0x33); // original bootcode
    disk[446] = 0x80; // bootable partition entry
    disk[450] = 0x83; // Linux partition type
    disk[510] = 0x55;
    disk[511] = 0xAA;
    fs::write(path, disk).expect("write test disk image");
}

fn write_mbr_bootloader(path: &std::path::Path) {
    let bootloader = vec![0x90_u8; 446];
    fs::write(path, bootloader).expect("write bootloader file");
}

struct WriteOutcome {
    stdout: String,
    stderr: String,
    status: std::process::ExitStatus,
}

fn run_write_boot_sector(
    root: &std::path::Path,
    disk: &std::path::Path,
    bootloader: &std::path::Path,
) -> WriteOutcome {
    let backup = root.join("backup.json");
    let output = Command::new(cli_bin())
        .arg("write-boot-sector")
        .arg("--device")
        .arg(disk)
        .arg("--size-bytes")
        .arg(DISK_SIZE.to_string())
        .arg("--removable")
        .arg("--bootloader-file")
        .arg(bootloader)
        .arg("--sector-type")
        .arg("mbr-bootcode")
        .arg("--apply")
        .arg("--confirm")
        .arg("write-boot-sector")
        .arg("--backup-output")
        .arg(&backup)
        .output()
        .expect("run write-boot-sector");

    WriteOutcome {
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        status: output.status,
    }
}

fn run_restore(
    root: &std::path::Path,
    disk: &std::path::Path,
    extra: &[&str],
) -> std::process::Output {
    let backup = root.join("backup.json");
    Command::new(cli_bin())
        .arg("restore-boot-sector")
        .arg("--device")
        .arg(disk)
        .arg("--size-bytes")
        .arg(DISK_SIZE.to_string())
        .arg("--removable")
        .arg("--backup-file")
        .arg(&backup)
        .args(extra)
        .output()
        .expect("run restore-boot-sector")
}

#[test]
fn restore_boot_sector_round_trips_through_the_cli() {
    let root = unique_root("rv_cli_restore_ok");
    fs::create_dir_all(&root).expect("create root");
    let disk = root.join("disk.img");
    let bootloader = root.join("bootloader.bin");
    write_disk_with_mbr(&disk);
    write_mbr_bootloader(&bootloader);

    let write = run_write_boot_sector(&root, &disk, &bootloader);
    assert!(
        write.status.success(),
        "write-boot-sector failed: {} {}",
        write.stdout,
        write.stderr
    );

    let after_write = fs::read(&disk).expect("read disk after write");
    assert_eq!(&after_write[..446], &vec![0x90_u8; 446][..]);
    assert_eq!(after_write[446], 0x80);
    assert_eq!(after_write[510], 0x55);
    assert_eq!(after_write[511], 0xAA);

    // Dry-run first: nothing changes.
    let dry = run_restore(&root, &disk, &["--dry-run"]);
    assert!(
        dry.status.success(),
        "dry-run restore failed: {} {}",
        String::from_utf8_lossy(&dry.stdout),
        String::from_utf8_lossy(&dry.stderr)
    );
    let dry_stdout = String::from_utf8_lossy(&dry.stdout).into_owned();
    assert!(dry_stdout.contains("applied=false"), "stdout: {dry_stdout}");
    assert!(
        dry_stdout.contains("restored_bytes=446"),
        "stdout: {dry_stdout}"
    );
    let after_dry = fs::read(&disk).expect("read disk after dry-run");
    assert_eq!(after_dry, after_write, "dry-run must not modify the disk");

    let apply = run_restore(
        &root,
        &disk,
        &["--apply", "--confirm", "restore-boot-sector"],
    );
    assert!(
        apply.status.success(),
        "apply restore failed: {} {}",
        String::from_utf8_lossy(&apply.stdout),
        String::from_utf8_lossy(&apply.stderr)
    );
    let apply_stdout = String::from_utf8_lossy(&apply.stdout).into_owned();
    assert!(
        apply_stdout.contains("applied=true"),
        "stdout: {apply_stdout}"
    );
    assert!(
        apply_stdout.contains("forced=false"),
        "stdout: {apply_stdout}"
    );

    let restored = fs::read(&disk).expect("read disk after restore");
    assert_eq!(&restored[..446], &vec![0x33_u8; 446][..]);
    assert_eq!(restored[446], 0x80, "partition table must survive");
    assert_eq!(restored[510], 0x55, "boot signature must survive");
    assert_eq!(restored[511], 0xAA, "boot signature must survive");

    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn restore_boot_sector_requires_confirm_on_apply() {
    let root = unique_root("rv_cli_restore_confirm");
    fs::create_dir_all(&root).expect("create root");
    let disk = root.join("disk.img");
    let bootloader = root.join("bootloader.bin");
    write_disk_with_mbr(&disk);
    write_mbr_bootloader(&bootloader);
    let write = run_write_boot_sector(&root, &disk, &bootloader);
    assert!(write.status.success(), "write failed: {}", write.stderr);

    let before = fs::read(&disk).expect("read disk");
    let output = run_restore(&root, &disk, &["--apply"]);
    assert!(!output.status.success(), "apply without confirm must fail");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("--confirm restore-boot-sector"),
        "stderr: {stderr}"
    );

    let after = fs::read(&disk).expect("read disk");
    assert_eq!(before, after, "rejected restore must not modify the disk");

    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn restore_boot_sector_refuses_mismatch_without_force_then_accepts_with_force() {
    let root = unique_root("rv_cli_restore_mismatch");
    fs::create_dir_all(&root).expect("create root");
    let disk = root.join("disk.img");
    let bootloader = root.join("bootloader.bin");
    write_disk_with_mbr(&disk);
    write_mbr_bootloader(&bootloader);
    let write = run_write_boot_sector(&root, &disk, &bootloader);
    assert!(write.status.success(), "write failed: {}", write.stderr);

    // Alter the boot sector so the device no longer matches the backup.
    let mut altered = fs::read(&disk).expect("read disk");
    altered[0] = 0xAA;
    fs::write(&disk, &altered).expect("alter disk");

    let refused = run_restore(
        &root,
        &disk,
        &["--apply", "--confirm", "restore-boot-sector"],
    );
    assert!(
        !refused.status.success(),
        "mismatch without --force must fail"
    );
    let stderr = String::from_utf8_lossy(&refused.stderr).into_owned();
    assert!(
        stderr.contains("does not match the backup") && stderr.contains("--force"),
        "stderr must explain the mismatch and name --force: {stderr}"
    );
    let still_altered = fs::read(&disk).expect("read disk after refusal");
    assert_eq!(&still_altered[..446], &altered[..446]);

    let forced = run_restore(
        &root,
        &disk,
        &["--apply", "--confirm", "restore-boot-sector", "--force"],
    );
    assert!(
        forced.status.success(),
        "forced restore failed: {}",
        String::from_utf8_lossy(&forced.stderr)
    );
    let stdout = String::from_utf8_lossy(&forced.stdout).into_owned();
    assert!(stdout.contains("forced=true"), "stdout: {stdout}");
    assert!(stdout.contains("applied=true"), "stdout: {stdout}");
    let restored = fs::read(&disk).expect("read disk after forced restore");
    assert_eq!(&restored[..446], &vec![0x33_u8; 446][..]);

    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn restore_boot_sector_json_reports_stable_fields() {
    let root = unique_root("rv_cli_restore_json");
    fs::create_dir_all(&root).expect("create root");
    let disk = root.join("disk.img");
    let bootloader = root.join("bootloader.bin");
    write_disk_with_mbr(&disk);
    write_mbr_bootloader(&bootloader);
    let write = run_write_boot_sector(&root, &disk, &bootloader);
    assert!(write.status.success(), "write failed: {}", write.stderr);

    let output = run_restore(&root, &disk, &["--json", "--dry-run"]);
    assert!(
        output.status.success(),
        "json dry-run failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("parse json output");
    assert_eq!(parsed["sector_type"], "mbr_bootcode");
    assert_eq!(parsed["offset_bytes"], 0);
    assert_eq!(parsed["restored_bytes"], 446);
    assert_eq!(parsed["applied"], false);
    assert_eq!(parsed["forced"], false);

    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn restore_boot_sector_rejects_missing_backup_file() {
    let root = unique_root("rv_cli_restore_missing");
    fs::create_dir_all(&root).expect("create root");
    let disk = root.join("disk.img");
    write_disk_with_mbr(&disk);

    let output = run_restore(&root, &disk, &["--dry-run"]);
    assert!(!output.status.success(), "missing backup must fail");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("failed to read backup file"),
        "stderr: {stderr}"
    );

    fs::remove_dir_all(root).expect("cleanup");
}
