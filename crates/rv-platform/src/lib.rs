use anyhow::Result;
use std::fs;
use std::path::{Path, PathBuf};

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
        block_device_name_for, collect_mount_points_for_device,
        validate_writable_device_from_roots, BlockDeviceProvider, LinuxSysBlockProvider,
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
}
