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

#[test]
fn build_boot_menu_writes_grub_cfg_for_media_files() {
    let root = unique_root("rv_cli_boot_menu");
    let media_root = root.join("media");
    let output = root.join("usb/boot/grub/grub.cfg");

    fs::create_dir_all(media_root.join("nested")).expect("create media root");
    fs::write(media_root.join("ubuntu.iso"), b"iso").expect("write iso file");
    fs::write(media_root.join("archlinux.iso"), b"iso").expect("write arch iso file");
    fs::write(media_root.join("nested/alpine.img"), b"img").expect("write img file");
    fs::write(media_root.join("ignore.txt"), b"txt").expect("write ignored file");

    let out = Command::new(cli_bin())
        .arg("build-boot-menu")
        .arg("--media-root")
        .arg(&media_root)
        .arg("--output")
        .arg(&output)
        .output()
        .expect("run build-boot-menu");

    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("boot_menu_generated"));
    assert!(stdout.contains("entries=3"));

    let grub_cfg = fs::read_to_string(&output).expect("read generated grub.cfg");
    assert!(grub_cfg.contains("menuentry \"ubuntu.iso\""));
    assert!(grub_cfg.contains("set isofile=\"/ubuntu.iso\""));
    assert!(grub_cfg.contains("menuentry \"archlinux.iso\""));
    assert!(grub_cfg.contains("arch/boot/x86_64/vmlinuz-linux"));
    assert!(grub_cfg.contains("menuentry \"alpine.img\""));
    assert!(grub_cfg.contains("set imgfile=\"/nested/alpine.img\""));
    assert!(!grub_cfg.contains("ignore.txt"));

    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn build_boot_menu_missing_media_root_fails() {
    let root = unique_root("rv_cli_boot_menu_missing");
    let missing_media_root = root.join("missing");
    let output = root.join("grub.cfg");

    let out = Command::new(cli_bin())
        .arg("build-boot-menu")
        .arg("--media-root")
        .arg(&missing_media_root)
        .arg("--output")
        .arg(&output)
        .output()
        .expect("run build-boot-menu with missing root");

    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("scan path does not exist"));

    if root.exists() {
        fs::remove_dir_all(root).expect("cleanup");
    }
}

#[test]
fn build_boot_menu_uses_external_profile_config() {
    let root = unique_root("rv_cli_boot_menu_cfg");
    let media_root = root.join("media");
    let output = root.join("usb/boot/grub/grub.cfg");
    let config_path = root.join("boot-menu.json");

    fs::create_dir_all(&media_root).expect("create media root");
    fs::write(media_root.join("rescue.iso"), b"iso").expect("write iso file");

    let config = r#"{
    "timeout_seconds": 7,
    "default_entry": 0,
    "iso_profiles": [
        {
            "name": "rescue-profile",
            "filename_contains": ["rescue"],
            "lines": ["echo RESCUE_PROFILE_ACTIVE"]
        }
    ],
    "iso_fallback_lines": ["echo FALLBACK_PROFILE"],
    "img_lines": ["chainloader (loop)+1"],
    "wim_lines": ["echo WIM_NOT_IMPLEMENTED"]
}"#;
    fs::write(&config_path, config).expect("write config file");

    let out = Command::new(cli_bin())
        .arg("build-boot-menu")
        .arg("--media-root")
        .arg(&media_root)
        .arg("--output")
        .arg(&output)
        .arg("--profile-config")
        .arg(&config_path)
        .output()
        .expect("run build-boot-menu with profile config");

    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("profile_config="));
    assert!(stdout.contains("entries=1"));

    let grub_cfg = fs::read_to_string(&output).expect("read generated grub.cfg");
    assert!(grub_cfg.contains("set timeout=7"));
    assert!(grub_cfg.contains("RESCUE_PROFILE_ACTIVE"));
    assert!(!grub_cfg.contains("FALLBACK_PROFILE"));

    fs::remove_dir_all(root).expect("cleanup");
}
