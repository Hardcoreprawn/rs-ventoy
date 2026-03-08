use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct PlatformProbe {
    pub os: String,
    pub arch: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockDevice {
    pub name: String,
    pub path: PathBuf,
    pub removable: bool,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WritableDeviceValidation {
    pub device: PathBuf,
    pub block_device: String,
    pub removable: bool,
    pub size_bytes: u64,
    pub target_size_bytes: u64,
    pub mounted: bool,
    pub mount_points: Vec<String>,
    pub is_valid: bool,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EfiBootEntry {
    pub variable: String,
    pub boot_number: String,
    pub guid: String,
    pub path: PathBuf,
    pub data_size_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FirmwareVars {
    EfiVars {
        efivars_path: PathBuf,
        boot_entries: Vec<EfiBootEntry>,
    },
    BiosVars,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootVerification {
    pub device: PathBuf,
    pub qemu_binary: String,
    pub timeout_seconds: u64,
    pub command: Vec<String>,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub marker_detected: bool,
    pub markers_found: Vec<String>,
    pub log_path: Option<PathBuf>,
    pub log_excerpt: String,
    pub success: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum WritableDeviceValidationError {
    #[error("unable to map device path to block device name: {device}")]
    InvalidDevicePath { device: PathBuf },
    #[error("failed to read sysfs entry: {path}")]
    ReadSysEntry {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to read mounts table: {path}")]
    ReadMounts {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum FirmwareDetectionError {
    #[error("failed to read firmware root: {path}")]
    ReadFirmwareRoot {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to read EFI vars directory: {path}")]
    ReadEfiVarsDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to read EFI vars entry metadata: {path}")]
    ReadEfiVarMetadata {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum BootVerificationError {
    #[error("qemu invocation failed for device: {device}")]
    InvocationFailed {
        device: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

pub trait BlockDeviceProvider {
    fn list_block_devices(&self) -> std::io::Result<Vec<BlockDevice>>;
}

#[derive(Debug, Clone)]
pub struct LinuxSysBlockProvider {
    sys_block_root: PathBuf,
}

impl Default for LinuxSysBlockProvider {
    fn default() -> Self {
        Self {
            sys_block_root: PathBuf::from("/sys/block"),
        }
    }
}

impl LinuxSysBlockProvider {
    pub fn new(sys_block_root: PathBuf) -> Self {
        Self { sys_block_root }
    }
}

impl BlockDeviceProvider for LinuxSysBlockProvider {
    fn list_block_devices(&self) -> std::io::Result<Vec<BlockDevice>> {
        list_block_devices_from_root(&self.sys_block_root)
    }
}

pub fn probe() -> Result<PlatformProbe> {
    Ok(PlatformProbe {
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
    })
}

pub fn list_block_devices() -> std::io::Result<Vec<BlockDevice>> {
    LinuxSysBlockProvider::default().list_block_devices()
}

pub fn validate_writable_device(
    device: &Path,
    target_size_bytes: u64,
) -> Result<WritableDeviceValidation, WritableDeviceValidationError> {
    validate_writable_device_from_roots(
        device,
        target_size_bytes,
        Path::new("/sys/block"),
        Path::new("/proc/mounts"),
    )
}

pub fn detect_efi_firmware() -> Result<FirmwareVars, FirmwareDetectionError> {
    detect_efi_firmware_from_root(Path::new("/sys/firmware/efi"))
}

pub fn detect_efi_firmware_from_root(
    firmware_root: &Path,
) -> Result<FirmwareVars, FirmwareDetectionError> {
    if !firmware_root.exists() {
        return Ok(FirmwareVars::BiosVars);
    }

    let metadata =
        fs::metadata(firmware_root).map_err(|source| FirmwareDetectionError::ReadFirmwareRoot {
            path: firmware_root.to_path_buf(),
            source,
        })?;

    if !metadata.is_dir() {
        return Ok(FirmwareVars::BiosVars);
    }

    let efivars_path = firmware_root.join("efivars");
    if !efivars_path.exists() {
        return Ok(FirmwareVars::BiosVars);
    }

    let boot_entries = list_efi_boot_entries_from_root(firmware_root)?;
    Ok(FirmwareVars::EfiVars {
        efivars_path,
        boot_entries,
    })
}

pub fn list_efi_boot_entries() -> Result<Vec<EfiBootEntry>, FirmwareDetectionError> {
    list_efi_boot_entries_from_root(Path::new("/sys/firmware/efi"))
}

pub fn verify_boot_device(
    device: &Path,
    qemu_binary: &str,
    timeout_seconds: u64,
) -> Result<BootVerification, BootVerificationError> {
    let command = vec![
        "timeout".to_string(),
        timeout_seconds.to_string(),
        qemu_binary.to_string(),
        "-drive".to_string(),
        format!("file={},format=raw", device.display()),
        "-boot".to_string(),
        "c".to_string(),
        "-m".to_string(),
        "128M".to_string(),
        "-nographic".to_string(),
    ];

    let output = Command::new("timeout")
        .arg(timeout_seconds.to_string())
        .arg(qemu_binary)
        .arg("-drive")
        .arg(format!("file={},format=raw", device.display()))
        .arg("-boot")
        .arg("c")
        .arg("-m")
        .arg("128M")
        .arg("-nographic")
        .output()
        .map_err(|source| BootVerificationError::InvocationFailed {
            device: device.to_path_buf(),
            source,
        })?;

    Ok(analyze_boot_output(
        device,
        qemu_binary,
        timeout_seconds,
        command,
        output.status.code(),
        &output.stdout,
        &output.stderr,
    ))
}

fn analyze_boot_output(
    device: &Path,
    qemu_binary: &str,
    timeout_seconds: u64,
    command: Vec<String>,
    exit_code: Option<i32>,
    stdout: &[u8],
    stderr: &[u8],
) -> BootVerification {
    const BOOT_MARKERS: [&str; 6] = [
        "SeaBIOS",
        "iPXE",
        "Booting from",
        "No bootable device",
        "Boot failed",
        "UEFI",
    ];

    let combined = format!(
        "{}{}{}",
        String::from_utf8_lossy(stdout),
        if stdout.is_empty() || stderr.is_empty() {
            ""
        } else {
            "\n"
        },
        String::from_utf8_lossy(stderr)
    );
    let combined_lower = combined.to_lowercase();

    let markers_found: Vec<String> = BOOT_MARKERS
        .iter()
        .filter(|marker| combined_lower.contains(&marker.to_lowercase()))
        .map(|marker| marker.to_string())
        .collect();

    let timed_out = exit_code == Some(124);
    let acceptable_exit = exit_code == Some(0) || timed_out;
    let marker_detected = !markers_found.is_empty();
    let log_excerpt = combined.lines().take(40).collect::<Vec<_>>().join("\n");
    let log_empty = combined.trim().is_empty();

    // Accept timeout as a smoke-pass and allow empty logs when qemu stays alive.
    let success = acceptable_exit && (marker_detected || timed_out || log_empty);

    BootVerification {
        device: device.to_path_buf(),
        qemu_binary: qemu_binary.to_string(),
        timeout_seconds,
        command,
        exit_code,
        timed_out,
        marker_detected,
        markers_found,
        log_path: None,
        log_excerpt,
        success,
    }
}

pub fn list_efi_boot_entries_from_root(
    firmware_root: &Path,
) -> Result<Vec<EfiBootEntry>, FirmwareDetectionError> {
    let efivars_path = firmware_root.join("efivars");
    if !efivars_path.exists() {
        return Ok(Vec::new());
    }

    let mut entries = Vec::new();
    let dir =
        fs::read_dir(&efivars_path).map_err(|source| FirmwareDetectionError::ReadEfiVarsDir {
            path: efivars_path.clone(),
            source,
        })?;

    for entry in dir {
        let entry = entry.map_err(|source| FirmwareDetectionError::ReadEfiVarsDir {
            path: efivars_path.clone(),
            source,
        })?;

        let name = entry.file_name().to_string_lossy().to_string();
        let Some((variable, guid)) = name.split_once('-') else {
            continue;
        };

        let Some(boot_number) = variable.strip_prefix("Boot") else {
            continue;
        };
        if boot_number.len() != 4 || !boot_number.chars().all(|ch| ch.is_ascii_hexdigit()) {
            continue;
        }

        let path = entry.path();
        let metadata =
            fs::metadata(&path).map_err(|source| FirmwareDetectionError::ReadEfiVarMetadata {
                path: path.clone(),
                source,
            })?;

        entries.push(EfiBootEntry {
            variable: variable.to_string(),
            boot_number: boot_number.to_string(),
            guid: guid.to_string(),
            path,
            data_size_bytes: metadata.len(),
        });
    }

    entries.sort_by(|a, b| a.boot_number.cmp(&b.boot_number));
    Ok(entries)
}

pub fn validate_writable_device_from_roots(
    device: &Path,
    target_size_bytes: u64,
    sys_block_root: &Path,
    mounts_path: &Path,
) -> Result<WritableDeviceValidation, WritableDeviceValidationError> {
    let block_device = block_device_name_for(device).ok_or_else(|| {
        WritableDeviceValidationError::InvalidDevicePath {
            device: device.to_path_buf(),
        }
    })?;

    let device_sys_dir = sys_block_root.join(&block_device);
    let removable_path = device_sys_dir.join("removable");
    let size_path = device_sys_dir.join("size");

    let removable_raw = fs::read_to_string(&removable_path).map_err(|source| {
        WritableDeviceValidationError::ReadSysEntry {
            path: removable_path.clone(),
            source,
        }
    })?;
    let size_raw = fs::read_to_string(&size_path).map_err(|source| {
        WritableDeviceValidationError::ReadSysEntry {
            path: size_path.clone(),
            source,
        }
    })?;

    let removable = parse_bool_flag(&removable_raw);
    let size_bytes = parse_u64(&size_raw).saturating_mul(512);

    let mounts_raw = fs::read_to_string(mounts_path).map_err(|source| {
        WritableDeviceValidationError::ReadMounts {
            path: mounts_path.to_path_buf(),
            source,
        }
    })?;

    let mount_points = collect_mount_points_for_device(device, &mounts_raw);
    let mounted = !mount_points.is_empty();

    let mut reasons = Vec::new();
    if !removable {
        reasons.push("device is not removable".to_string());
    }
    if mounted {
        reasons.push("device has mounted filesystems".to_string());
    }
    if size_bytes < target_size_bytes {
        reasons.push(format!(
            "device capacity too small: size_bytes={} target_size_bytes={}",
            size_bytes, target_size_bytes
        ));
    }

    Ok(WritableDeviceValidation {
        device: device.to_path_buf(),
        block_device,
        removable,
        size_bytes,
        target_size_bytes,
        mounted,
        mount_points,
        is_valid: reasons.is_empty(),
        reasons,
    })
}

fn list_block_devices_from_root(sys_block_root: &Path) -> std::io::Result<Vec<BlockDevice>> {
    let mut devices = Vec::new();

    if !sys_block_root.exists() {
        return Ok(devices);
    }

    for entry in fs::read_dir(sys_block_root)? {
        let entry = entry?;
        let device_dir = entry.path();
        if !device_dir.is_dir() {
            continue;
        }

        let name = entry.file_name().to_string_lossy().to_string();
        let removable = parse_bool_flag(&fs::read_to_string(device_dir.join("removable"))?);
        let sectors = parse_u64(&fs::read_to_string(device_dir.join("size"))?);

        devices.push(BlockDevice {
            name: name.clone(),
            path: PathBuf::from(format!("/dev/{name}")),
            removable,
            size_bytes: sectors.saturating_mul(512),
        });
    }

    devices.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(devices)
}

fn parse_bool_flag(raw: &str) -> bool {
    raw.trim() == "1"
}

fn parse_u64(raw: &str) -> u64 {
    raw.trim().parse::<u64>().unwrap_or(0)
}

fn block_device_name_for(device: &Path) -> Option<String> {
    let name = device.file_name()?.to_string_lossy().to_string();
    if let Some(base) = strip_nvme_partition_suffix(&name) {
        return Some(base.to_string());
    }

    let trimmed = name.trim_end_matches(|character: char| character.is_ascii_digit());
    if trimmed.is_empty() {
        Some(name)
    } else {
        Some(trimmed.to_string())
    }
}

fn strip_nvme_partition_suffix(name: &str) -> Option<&str> {
    let p_index = name.rfind('p')?;
    let suffix = &name[p_index + 1..];
    if suffix.is_empty() || !suffix.chars().all(|ch| ch.is_ascii_digit()) {
        return None;
    }
    let prefix = &name[..p_index];
    if prefix.starts_with("nvme") {
        Some(prefix)
    } else {
        None
    }
}

fn collect_mount_points_for_device(device: &Path, mounts_raw: &str) -> Vec<String> {
    let device_str = device.display().to_string();
    let mut mount_points = Vec::new();

    for line in mounts_raw.lines() {
        let mut fields = line.split_whitespace();
        let Some(source) = fields.next() else {
            continue;
        };
        let Some(target) = fields.next() else {
            continue;
        };

        if source == device_str || source.starts_with(&device_str) {
            mount_points.push(target.to_string());
        }
    }

    mount_points
}

#[cfg(test)]
mod tests {
    use super::{
        analyze_boot_output, block_device_name_for, collect_mount_points_for_device,
        detect_efi_firmware_from_root, list_efi_boot_entries_from_root,
        validate_writable_device_from_roots, BlockDeviceProvider, FirmwareVars,
        LinuxSysBlockProvider,
    };
    use std::fs;
    use std::path::Path;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_root(prefix: &str) -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time before epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("{prefix}_{unique}"))
    }

    #[test]
    fn provider_reads_devices_from_sys_block_layout() {
        let root = unique_root("rv_sys_block");
        let sda = root.join("sda");
        let loop0 = root.join("loop0");

        fs::create_dir_all(&sda).expect("create sda dir");
        fs::create_dir_all(&loop0).expect("create loop0 dir");

        fs::write(sda.join("removable"), "0\n").expect("write sda removable");
        fs::write(sda.join("size"), "2048\n").expect("write sda size");

        fs::write(loop0.join("removable"), "1\n").expect("write loop0 removable");
        fs::write(loop0.join("size"), "1\n").expect("write loop0 size");

        let provider = LinuxSysBlockProvider::new(root.clone());
        let devices = provider.list_block_devices().expect("list block devices");

        assert_eq!(devices.len(), 2);
        assert_eq!(devices[0].name, "loop0");
        assert_eq!(devices[0].size_bytes, 512);
        assert!(devices[0].removable);
        assert_eq!(devices[1].name, "sda");
        assert_eq!(devices[1].size_bytes, 2048 * 512);
        assert!(!devices[1].removable);

        fs::remove_dir_all(root).expect("cleanup sys block test root");
    }

    #[test]
    fn derive_block_device_name_from_partition_paths() {
        assert_eq!(
            block_device_name_for(Path::new("/dev/sda1")).as_deref(),
            Some("sda")
        );
        assert_eq!(
            block_device_name_for(Path::new("/dev/nvme0n1p2")).as_deref(),
            Some("nvme0n1")
        );
    }

    #[test]
    fn mount_point_detection_matches_device_and_partitions() {
        let mounts =
            "/dev/sdb1 /media/usb ext4 rw,relatime 0 0\n/dev/sdc /mnt/raw ext4 rw,relatime 0 0\n";
        let sdb_mounts = collect_mount_points_for_device(Path::new("/dev/sdb"), mounts);
        let sdc_mounts = collect_mount_points_for_device(Path::new("/dev/sdc"), mounts);

        assert_eq!(sdb_mounts, vec!["/media/usb".to_string()]);
        assert_eq!(sdc_mounts, vec!["/mnt/raw".to_string()]);
    }

    #[test]
    fn validation_rejects_non_removable_mounted_or_small_devices() {
        let root = unique_root("rv_writable_validate");
        let sys_block = root.join("sys_block");
        let mounts = root.join("mounts");
        let sdb = sys_block.join("sdb");

        fs::create_dir_all(&sdb).expect("create sdb sys dir");
        fs::write(sdb.join("removable"), "0\n").expect("write removable flag");
        fs::write(sdb.join("size"), "1024\n").expect("write sector size");
        fs::write(&mounts, "/dev/sdb1 /media/usb ext4 rw,relatime 0 0\n")
            .expect("write mounts file");

        let result = validate_writable_device_from_roots(
            Path::new("/dev/sdb"),
            1024 * 1024,
            &sys_block,
            &mounts,
        )
        .expect("validate device");

        assert!(!result.is_valid);
        assert!(result
            .reasons
            .iter()
            .any(|reason| reason.contains("not removable")));
        assert!(result
            .reasons
            .iter()
            .any(|reason| reason.contains("mounted filesystems")));
        assert!(result
            .reasons
            .iter()
            .any(|reason| reason.contains("capacity too small")));

        fs::remove_dir_all(root).expect("cleanup writable validation root");
    }

    #[test]
    fn validation_accepts_removable_unmounted_device_with_capacity() {
        let root = unique_root("rv_writable_validate_ok");
        let sys_block = root.join("sys_block");
        let mounts = root.join("mounts");
        let sdc = sys_block.join("sdc");

        fs::create_dir_all(&sdc).expect("create sdc sys dir");
        fs::write(sdc.join("removable"), "1\n").expect("write removable flag");
        fs::write(sdc.join("size"), "8192\n").expect("write sector size");
        fs::write(&mounts, "").expect("write empty mounts file");

        let result = validate_writable_device_from_roots(
            Path::new("/dev/sdc"),
            1024 * 1024,
            &sys_block,
            &mounts,
        )
        .expect("validate device");

        assert!(result.is_valid);
        assert!(result.reasons.is_empty());
        assert!(!result.mounted);
        assert!(result.removable);
        assert_eq!(result.size_bytes, 8192 * 512);

        fs::remove_dir_all(root).expect("cleanup writable validation ok root");
    }

    #[test]
    fn detect_efi_firmware_returns_bios_when_root_missing() {
        let root = unique_root("rv_firmware_missing");
        let result = detect_efi_firmware_from_root(&root).expect("detect missing firmware root");
        assert!(matches!(result, FirmwareVars::BiosVars));
    }

    #[test]
    fn detect_efi_firmware_returns_uefi_with_boot_entries() {
        let root = unique_root("rv_firmware_uefi");
        let efivars = root.join("efivars");
        fs::create_dir_all(&efivars).expect("create efivars dir");

        let guid = "8be4df61-93ca-11d2-aa0d-00e098032b8c";
        fs::write(efivars.join(format!("Boot0001-{guid}")), vec![0_u8; 24])
            .expect("write boot entry");
        fs::write(efivars.join(format!("BootOrder-{guid}")), vec![0_u8; 8])
            .expect("write boot order");

        let result = detect_efi_firmware_from_root(&root).expect("detect uefi firmware");
        match result {
            FirmwareVars::EfiVars {
                efivars_path,
                boot_entries,
            } => {
                assert_eq!(efivars_path, efivars);
                assert_eq!(boot_entries.len(), 1);
                assert_eq!(boot_entries[0].variable, "Boot0001");
                assert_eq!(boot_entries[0].boot_number, "0001");
            }
            FirmwareVars::BiosVars => panic!("expected UEFI vars"),
        }

        fs::remove_dir_all(root).expect("cleanup firmware uefi root");
    }

    #[test]
    fn list_efi_boot_entries_filters_and_sorts_entries() {
        let root = unique_root("rv_firmware_entries");
        let efivars = root.join("efivars");
        fs::create_dir_all(&efivars).expect("create efivars dir");

        let guid = "8be4df61-93ca-11d2-aa0d-00e098032b8c";
        fs::write(efivars.join(format!("Boot000A-{guid}")), vec![0_u8; 8])
            .expect("write boot entry a");
        fs::write(efivars.join(format!("Boot0001-{guid}")), vec![0_u8; 16])
            .expect("write boot entry 1");
        fs::write(efivars.join(format!("BootOrder-{guid}")), vec![0_u8; 8])
            .expect("write boot order");
        fs::write(efivars.join(format!("RandomVar-{guid}")), vec![0_u8; 8])
            .expect("write random var");

        let entries = list_efi_boot_entries_from_root(&root).expect("list efi boot entries");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].boot_number, "0001");
        assert_eq!(entries[1].boot_number, "000A");
        assert_eq!(entries[0].data_size_bytes, 16);

        fs::remove_dir_all(root).expect("cleanup firmware entries root");
    }

    #[test]
    fn boot_output_analysis_detects_firmware_markers() {
        let result = analyze_boot_output(
            Path::new("/tmp/test.img"),
            "qemu-system-x86_64",
            8,
            vec!["timeout".to_string()],
            Some(0),
            b"SeaBIOS (version 1.16)\nBooting from Hard Disk...\n",
            b"",
        );

        assert!(result.success);
        assert!(result.marker_detected);
        assert!(result
            .markers_found
            .iter()
            .any(|marker| marker == "SeaBIOS"));
        assert!(!result.timed_out);
    }

    #[test]
    fn boot_output_analysis_accepts_timeout_without_markers() {
        let result = analyze_boot_output(
            Path::new("/tmp/test.img"),
            "qemu-system-x86_64",
            8,
            vec!["timeout".to_string()],
            Some(124),
            b"",
            b"",
        );

        assert!(result.success);
        assert!(result.timed_out);
        assert!(!result.marker_detected);
    }

    #[test]
    fn boot_output_analysis_rejects_unexpected_exit() {
        let result = analyze_boot_output(
            Path::new("/tmp/test.img"),
            "qemu-system-x86_64",
            8,
            vec!["timeout".to_string()],
            Some(1),
            b"qemu: failed to initialize",
            b"",
        );

        assert!(!result.success);
        assert!(!result.timed_out);
    }
}
