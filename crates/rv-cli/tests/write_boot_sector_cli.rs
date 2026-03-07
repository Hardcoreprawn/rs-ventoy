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

/// Create a minimal bootable disk image with MBR signature
fn create_test_disk_image(path: &std::path::Path, size_bytes: usize) {
    let mut disk = vec![0_u8; size_bytes];
    // Add MBR boot signature
    disk[510] = 0x55;
    disk[511] = 0xAA;
    // Add a simple partition table entry at byte 446 (first partition entry)
    disk[446] = 0x80; // Bootable flag
    disk[447] = 0x00; // Start head
    disk[448] = 0x02; // Start sector
    disk[449] = 0x00; // Start cylinder
    disk[450] = 0x83; // Partition type (Linux)

    fs::write(path, disk).expect("create test disk image");
}

/// Create a minimal bootloader file (MBR bootcode: 446 bytes)
fn create_mbr_bootloader(path: &std::path::Path) {
    let mut bootloader = vec![0x90_u8; 446]; // NOP sled
                                             // Add a jump instruction at start (typical for bootloaders)
    bootloader[0] = 0xEB; // JMP short
    bootloader[1] = 0x3C; // Jump offset
    bootloader[2] = 0x90; // NOP

    fs::write(path, bootloader).expect("create bootloader file");
}

/// Create a GPT protective MBR (full 512 bytes)
fn create_gpt_protective_mbr(path: &std::path::Path) {
    let mut protective_mbr = vec![0_u8; 512];
    // Boot jump
    protective_mbr[0] = 0xEB;
    protective_mbr[1] = 0x63;
    protective_mbr[2] = 0x90;

    // Protective MBR partition entry at offset 446
    protective_mbr[446] = 0x00; // Not bootable
    protective_mbr[447] = 0x00; // Start head
    protective_mbr[448] = 0x02; // Start sector
    protective_mbr[449] = 0x00; // Start cylinder
    protective_mbr[450] = 0xEE; // GPT protective partition type

    // Boot signature
    protective_mbr[510] = 0x55;
    protective_mbr[511] = 0xAA;

    fs::write(path, protective_mbr).expect("create GPT protective MBR");
}

#[test]
fn write_boot_sector_dry_run_reports_not_applied() {
    let root = unique_root("rv_cli_boot_sector_dry");
    fs::create_dir_all(&root).expect("create test root");

    let disk_image = root.join("disk.img");
    let bootloader = root.join("bootloader.bin");

    create_test_disk_image(&disk_image, 1048576);
    create_mbr_bootloader(&bootloader);

    let output = Command::new(cli_bin())
        .arg("write-boot-sector")
        .arg("--device")
        .arg(&disk_image)
        .arg("--size-bytes")
        .arg("1048576")
        .arg("--removable")
        .arg("--bootloader-file")
        .arg(&bootloader)
        .arg("--sector-type")
        .arg("mbr-bootcode")
        .arg("--dry-run")
        .output()
        .expect("execute write-boot-sector dry-run");

    assert!(output.status.success(), "dry-run should succeed");

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("mode=DryRun"),
        "should indicate dry-run mode"
    );
    assert!(stdout.contains("applied=false"), "should not be applied");
    assert!(
        stdout.contains("backup_created=false"),
        "should not create backup in dry-run"
    );

    // Verify disk was not modified (partition table byte should still be 0x80)
    let disk_contents = fs::read(&disk_image).expect("read disk after dry-run");
    assert_eq!(
        disk_contents[446], 0x80,
        "disk should not be modified in dry-run"
    );

    fs::remove_dir_all(root).expect("cleanup test directory");
}

#[test]
fn write_boot_sector_apply_writes_and_preserves_partition_table() {
    let root = unique_root("rv_cli_boot_sector_apply");
    fs::create_dir_all(&root).expect("create test root");

    let disk_image = root.join("disk.img");
    let bootloader = root.join("bootloader.bin");
    let backup_file = root.join("backup.json");

    create_test_disk_image(&disk_image, 1048576);
    create_mbr_bootloader(&bootloader);

    let output = Command::new(cli_bin())
        .arg("write-boot-sector")
        .arg("--device")
        .arg(&disk_image)
        .arg("--size-bytes")
        .arg("1048576")
        .arg("--removable")
        .arg("--bootloader-file")
        .arg(&bootloader)
        .arg("--sector-type")
        .arg("mbr-bootcode")
        .arg("--apply")
        .arg("--confirm")
        .arg("write-boot-sector")
        .arg("--backup-output")
        .arg(&backup_file)
        .output()
        .expect("execute write-boot-sector apply");

    assert!(
        output.status.success(),
        "apply should succeed with confirmation"
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("mode=Apply"), "should indicate apply mode");
    assert!(stdout.contains("applied=true"), "should be applied");
    assert!(
        stdout.contains("backup_created=true"),
        "should create backup"
    );
    assert!(
        stdout.contains("backup_file="),
        "should report backup file path"
    );

    // Verify bootloader was written (first 446 bytes)
    let disk_contents = fs::read(&disk_image).expect("read disk after apply");
    assert_eq!(disk_contents[0], 0xEB, "bootloader should be written");
    assert_eq!(disk_contents[1], 0x3C, "bootloader jump offset preserved");

    // Verify partition table was preserved (bytes 446+)
    assert_eq!(
        disk_contents[446], 0x80,
        "partition table bootable flag preserved"
    );
    assert_eq!(disk_contents[450], 0x83, "partition type preserved");

    // Verify boot signature was preserved
    assert_eq!(disk_contents[510], 0x55, "boot signature byte 1 preserved");
    assert_eq!(disk_contents[511], 0xAA, "boot signature byte 2 preserved");

    // Verify backup was created
    assert!(backup_file.exists(), "backup file should be created");
    let backup_json = fs::read_to_string(&backup_file).expect("read backup file");
    assert!(
        backup_json.contains("\"sector_type\": \"mbr_bootcode\""),
        "backup should contain sector type"
    );
    assert!(
        backup_json.contains("\"offset_bytes\": 0"),
        "backup should contain offset"
    );
    assert!(
        backup_json.contains("\"original_bytes\""),
        "backup should contain original bytes"
    );

    fs::remove_dir_all(root).expect("cleanup test directory");
}

#[test]
fn write_boot_sector_gpt_protective_mbr_writes_full_sector() {
    let root = unique_root("rv_cli_boot_sector_gpt");
    fs::create_dir_all(&root).expect("create test root");

    let disk_image = root.join("disk.img");
    let protective_mbr = root.join("protective.mbr");

    create_test_disk_image(&disk_image, 1048576);
    create_gpt_protective_mbr(&protective_mbr);

    let output = Command::new(cli_bin())
        .arg("write-boot-sector")
        .arg("--device")
        .arg(&disk_image)
        .arg("--size-bytes")
        .arg("1048576")
        .arg("--removable")
        .arg("--bootloader-file")
        .arg(&protective_mbr)
        .arg("--sector-type")
        .arg("gpt-protective-mbr")
        .arg("--apply")
        .arg("--confirm")
        .arg("write-boot-sector")
        .output()
        .expect("execute write-boot-sector with GPT protective MBR");

    assert!(
        output.status.success(),
        "GPT protective MBR write should succeed"
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("applied=true"), "should be applied");

    // Verify full 512 bytes were written
    let disk_contents = fs::read(&disk_image).expect("read disk after GPT write");
    assert_eq!(
        disk_contents[0], 0xEB,
        "GPT protective MBR boot jump written"
    );
    assert_eq!(
        disk_contents[450], 0xEE,
        "GPT protective partition type written"
    );
    assert_eq!(disk_contents[510], 0x55, "boot signature preserved");
    assert_eq!(disk_contents[511], 0xAA, "boot signature preserved");

    fs::remove_dir_all(root).expect("cleanup test directory");
}

#[test]
fn write_boot_sector_apply_requires_confirmation() {
    let root = unique_root("rv_cli_boot_sector_confirm");
    fs::create_dir_all(&root).expect("create test root");

    let disk_image = root.join("disk.img");
    let bootloader = root.join("bootloader.bin");

    create_test_disk_image(&disk_image, 1048576);
    create_mbr_bootloader(&bootloader);

    let output = Command::new(cli_bin())
        .arg("write-boot-sector")
        .arg("--device")
        .arg(&disk_image)
        .arg("--size-bytes")
        .arg("1048576")
        .arg("--removable")
        .arg("--bootloader-file")
        .arg(&bootloader)
        .arg("--sector-type")
        .arg("mbr-bootcode")
        .arg("--apply")
        // Missing --confirm flag
        .output()
        .expect("execute write-boot-sector without confirmation");

    assert!(
        !output.status.success(),
        "apply without confirmation should fail"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("confirmation required"),
        "should require confirmation"
    );

    fs::remove_dir_all(root).expect("cleanup test directory");
}

#[test]
fn write_boot_sector_rejects_invalid_bootloader_size() {
    let root = unique_root("rv_cli_boot_sector_invalid_size");
    fs::create_dir_all(&root).expect("create test root");

    let disk_image = root.join("disk.img");
    let invalid_bootloader = root.join("invalid.bin");

    create_test_disk_image(&disk_image, 1048576);

    // Create bootloader with wrong size (512 bytes instead of 446 for MBR bootcode)
    fs::write(&invalid_bootloader, vec![0_u8; 512]).expect("create invalid bootloader");

    let output = Command::new(cli_bin())
        .arg("write-boot-sector")
        .arg("--device")
        .arg(&disk_image)
        .arg("--size-bytes")
        .arg("1048576")
        .arg("--removable")
        .arg("--bootloader-file")
        .arg(&invalid_bootloader)
        .arg("--sector-type")
        .arg("mbr-bootcode")
        .arg("--dry-run")
        .output()
        .expect("execute write-boot-sector with invalid size");

    assert!(
        !output.status.success(),
        "should reject invalid bootloader size"
    );

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("transaction failed") || stderr.contains("failed"),
        "should report error"
    );

    fs::remove_dir_all(root).expect("cleanup test directory");
}
