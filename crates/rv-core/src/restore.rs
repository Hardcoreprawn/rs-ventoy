//! Safe restore from a saved boot sector backup (RV-025).
//!
//! A restore is never implicit. The caller names the backup file and the target
//! device; `apply` needs confirmation and a passing correlation check. Before any
//! byte is written, the backup is validated and the device content at the same
//! offset is compared against `expected_current_bytes`, the bytes the producer
//! wrote there. When they differ the restore stops unless `force` is set.
//!
//! Backups written before `expected_current_bytes` existed carry `None`; the
//! restore refuses them unless `force` is set, because it cannot prove the
//! device is untouched.

use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::transaction::{BootSectorBackup, DeviceType, GuardedWriteDevice, TransactionMode};

/// The byte length each sector type restores, or `None` when the backup names
/// a sector type this build does not know.
fn expected_sector_len(sector_type: &str) -> Option<usize> {
    match sector_type {
        "mbr_bootcode" => Some(446),
        "gpt_protective_mbr" => Some(512),
        _ => None,
    }
}

/// What the caller asks to restore: the backup file it trusts and the device
/// it is restoring. `mode` is the only control of side effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupRestoreRequest {
    pub backup: BootSectorBackup,
    pub device: GuardedWriteDevice,
    pub force: bool,
    pub require_confirmation: bool,
    pub confirmed: bool,
    pub mode: TransactionMode,
}

/// What the restore did, or would have done in dry-run mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupRestoreOutcome {
    pub device_path: String,
    pub sector_type: String,
    pub offset_bytes: u64,
    pub restored_bytes: usize,
    pub applied: bool,
    pub forced: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum RestoreError {
    #[error("restore requires explicit confirmation")]
    MissingConfirmation,
    #[error(
        "restore rejected: device content at the backup offset does not match the backup; pass --force to restore anyway ({path})"
    )]
    CorrelationMismatch { path: PathBuf },
    #[error(
        "restore rejected: backup has no expected_current_bytes to compare; pass --force to restore anyway ({path})"
    )]
    UnverifiedBackup { path: PathBuf },
    #[error(
        "backup offset {offset_bytes} does not match the device sector layout (offset must be 0)"
    )]
    InvalidBackupOffset { offset_bytes: u64 },
    #[error("backup is not a valid restore source: {reason}")]
    InvalidBackup { reason: String },
    #[error("restore rejected non-removable device: {path}")]
    NonRemovableDevice { path: PathBuf },
    #[error("unsupported device type for restore: {path}")]
    UnsupportedDeviceType { path: PathBuf },
    #[error(
        "restore bytes exceed device capacity (path={path} offset={offset_bytes} write_len={write_len} device_size={device_size_bytes})"
    )]
    InsufficientCapacity {
        path: PathBuf,
        offset_bytes: u64,
        write_len: usize,
        device_size_bytes: u64,
    },
    #[error("failed to open restore target: {path}")]
    OpenTarget {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to read device for restore check: {path}")]
    ReadDevice {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to seek restore target: {path}")]
    SeekTarget {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to write restore bytes: {path}")]
    WriteTarget {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to read back restored bytes: {path}")]
    VerifyReadBack {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("restore verification mismatch: {path}")]
    VerifyMismatch { path: PathBuf },
    #[error("failed to read backup file: {path}")]
    ReadBackupFile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse backup file: {path}")]
    ParseBackupFile {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("failed to write backup file: {path}")]
    WriteBackupFile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

impl RestoreError {
    /// Stable machine-readable tag for the CLI error line and JSON output.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        match self {
            Self::MissingConfirmation => "confirmation_required",
            Self::CorrelationMismatch { .. } => "correlation_mismatch",
            Self::UnverifiedBackup { .. } => "unverified_backup",
            Self::InvalidBackupOffset { .. } => "invalid_backup_offset",
            Self::InvalidBackup { .. } => "invalid_backup",
            Self::NonRemovableDevice { .. } => "non_removable_device",
            Self::UnsupportedDeviceType { .. } => "unsupported_device_type",
            Self::InsufficientCapacity { .. } => "insufficient_capacity",
            Self::OpenTarget { .. } => "open_target",
            Self::ReadDevice { .. } => "read_device",
            Self::SeekTarget { .. } => "seek_target",
            Self::WriteTarget { .. } => "write_target",
            Self::VerifyReadBack { .. } => "verify_read_back",
            Self::VerifyMismatch { .. } => "verify_mismatch",
            Self::ReadBackupFile { .. } => "read_backup_file",
            Self::ParseBackupFile { .. } => "parse_backup_file",
            Self::WriteBackupFile { .. } => "write_backup_file",
        }
    }
}

fn validate_backup(backup: &BootSectorBackup) -> Result<usize, RestoreError> {
    let Some(expected_len) = expected_sector_len(&backup.sector_type) else {
        return Err(RestoreError::InvalidBackup {
            reason: format!("unknown sector_type {:?}", backup.sector_type),
        });
    };

    if backup.offset_bytes != 0 {
        return Err(RestoreError::InvalidBackupOffset {
            offset_bytes: backup.offset_bytes,
        });
    }

    if backup.original_bytes.len() != expected_len {
        return Err(RestoreError::InvalidBackup {
            reason: format!(
                "sector_type {:?} needs {expected_len} original bytes, got {}",
                backup.sector_type,
                backup.original_bytes.len()
            ),
        });
    }

    if let Some(expected) = backup.expected_current_bytes.as_ref() {
        if expected.len() != expected_len {
            return Err(RestoreError::InvalidBackup {
                reason: format!(
                    "expected_current_bytes for {:?} must be {expected_len} bytes, got {}",
                    backup.sector_type,
                    expected.len()
                ),
            });
        }
    }

    Ok(expected_len)
}

/// Restore the bytes recorded in `backup` back to the device.
///
/// Checks, in order: confirmation, device type, device removability, backup
/// sanity, device capacity, and the device's current bytes at the backup
/// offset. Only an `Apply` request writes.
pub fn restore_from_backup(
    request: &BackupRestoreRequest,
) -> Result<BackupRestoreOutcome, RestoreError> {
    if request.require_confirmation && !request.confirmed {
        return Err(RestoreError::MissingConfirmation);
    }

    if request.device.device_type != DeviceType::Block {
        return Err(RestoreError::UnsupportedDeviceType {
            path: request.device.path.clone(),
        });
    }

    if !request.device.removable {
        return Err(RestoreError::NonRemovableDevice {
            path: request.device.path.clone(),
        });
    }

    let expected_len = validate_backup(&request.backup)?;
    let write_len = expected_len as u64;

    let end_offset = request
        .backup
        .offset_bytes
        .checked_add(write_len)
        .filter(|end| *end <= request.device.size_bytes)
        .ok_or_else(|| RestoreError::InsufficientCapacity {
            path: request.device.path.clone(),
            offset_bytes: request.backup.offset_bytes,
            write_len: expected_len,
            device_size_bytes: request.device.size_bytes,
        })?;
    let _ = end_offset;

    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(request.mode == TransactionMode::Apply)
        .open(&request.device.path)
        .map_err(|source| RestoreError::OpenTarget {
            path: request.device.path.clone(),
            source,
        })?;

    file.seek(SeekFrom::Start(request.backup.offset_bytes))
        .map_err(|source| RestoreError::SeekTarget {
            path: request.device.path.clone(),
            source,
        })?;

    let mut current = vec![0_u8; expected_len];
    file.read_exact(&mut current)
        .map_err(|source| RestoreError::ReadDevice {
            path: request.device.path.clone(),
            source,
        })?;

    // Correlation: prove this device still holds what the backup was written
    // over. Where the backup cannot prove that, only --force restores.
    let forced = match request.backup.expected_current_bytes.as_deref() {
        Some(expected) if expected == current.as_slice() => false,
        Some(_) if request.force => true,
        Some(_) => {
            return Err(RestoreError::CorrelationMismatch {
                path: request.device.path.clone(),
            })
        }
        None if request.force => true,
        None => {
            return Err(RestoreError::UnverifiedBackup {
                path: request.device.path.clone(),
            })
        }
    };

    if request.mode == TransactionMode::Apply {
        file.seek(SeekFrom::Start(request.backup.offset_bytes))
            .map_err(|source| RestoreError::SeekTarget {
                path: request.device.path.clone(),
                source,
            })?;
        file.write_all(&request.backup.original_bytes)
            .map_err(|source| RestoreError::WriteTarget {
                path: request.device.path.clone(),
                source,
            })?;

        file.seek(SeekFrom::Start(request.backup.offset_bytes))
            .map_err(|source| RestoreError::SeekTarget {
                path: request.device.path.clone(),
                source,
            })?;
        let mut readback = vec![0_u8; expected_len];
        file.read_exact(&mut readback)
            .map_err(|source| RestoreError::VerifyReadBack {
                path: request.device.path.clone(),
                source,
            })?;
        if readback != request.backup.original_bytes {
            return Err(RestoreError::VerifyMismatch {
                path: request.device.path.clone(),
            });
        }
    }

    Ok(BackupRestoreOutcome {
        device_path: request.device.path.display().to_string(),
        sector_type: request.backup.sector_type.clone(),
        offset_bytes: request.backup.offset_bytes,
        restored_bytes: expected_len,
        applied: request.mode == TransactionMode::Apply,
        forced,
    })
}

/// Read a backup file produced by `write-boot-sector --backup-output`.
pub fn load_backup(path: &Path) -> Result<BootSectorBackup, RestoreError> {
    let content = fs::read(path).map_err(|source| RestoreError::ReadBackupFile {
        path: path.to_path_buf(),
        source,
    })?;
    serde_json::from_slice(&content).map_err(|source| RestoreError::ParseBackupFile {
        path: path.to_path_buf(),
        source,
    })
}

/// Persist a backup file; the mirror of [`load_backup`].
pub fn save_backup(path: &Path, backup: &BootSectorBackup) -> Result<(), RestoreError> {
    let serialized =
        serde_json::to_vec_pretty(backup).map_err(|source| RestoreError::ParseBackupFile {
            path: path.to_path_buf(),
            source,
        })?;
    fs::write(path, serialized).map_err(|source| RestoreError::WriteBackupFile {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        load_backup, restore_from_backup, save_backup, BackupRestoreOutcome, BackupRestoreRequest,
        RestoreError,
    };
    use crate::transaction::{
        write_boot_sector, BootSectorBackup, BootSectorType, BootSectorWriteRequest, DeviceType,
        GuardedWriteDevice, TransactionMode,
    };
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::{SystemTime, UNIX_EPOCH};

    const DISK_SIZE: usize = 1_048_576;

    fn unique_root(prefix: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time before epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("{prefix}_{unique}"))
    }

    fn disk_device(path: &Path, size_bytes: u64) -> GuardedWriteDevice {
        GuardedWriteDevice {
            path: path.to_path_buf(),
            removable: true,
            size_bytes,
            device_type: DeviceType::Block,
        }
    }

    /// Build a disk image with a valid MBR, run a real boot-sector write so the
    /// backup is the one the production path produces, and return that backup.
    /// The image's original bootcode is `0x33` repeated; the write replaces it.
    fn write_bootcode(device: &Path, bootcode: &[u8]) -> BootSectorBackup {
        let root = device.parent().expect("device parent");
        fs::create_dir_all(root).expect("create test root");

        let mut image = vec![0_u8; DISK_SIZE];
        image[0..446].fill(0x33);
        image[446] = 0x80; // bootable partition entry
        image[510] = 0x55;
        image[511] = 0xAA;
        fs::write(device, &image).expect("initialize disk image");

        let request = BootSectorWriteRequest {
            device: disk_device(device, DISK_SIZE as u64),
            bootloader_bytes: bootcode.to_vec(),
            sector_type: BootSectorType::MbrBootcode,
            backup_original: true,
            require_confirmation: true,
            confirmed: true,
            mode: TransactionMode::Apply,
        };

        let (_record, backup) = write_boot_sector(&request).expect("write boot sector");
        backup.expect("backup must be created")
    }

    const ORIGINAL_BOOTCODE: [u8; 446] = [0x33_u8; 446];

    fn request(
        backup: BootSectorBackup,
        device: &Path,
        mode: TransactionMode,
        force: bool,
    ) -> BackupRestoreRequest {
        BackupRestoreRequest {
            backup,
            device: disk_device(device, DISK_SIZE as u64),
            force,
            require_confirmation: true,
            confirmed: true,
            mode,
        }
    }

    #[test]
    fn restore_round_trips_original_bytes() {
        let root = unique_root("rv_restore_roundtrip");
        let device = root.join("disk.img");
        let original = ORIGINAL_BOOTCODE.to_vec();

        // Write something else over the original bootcode; the backup records
        // the original, and `expected_current_bytes` records what was written.
        let written = vec![0xEB_u8; 446];
        let backup = write_bootcode(&device, &written);
        assert_eq!(backup.original_bytes, original);
        assert_eq!(
            backup.expected_current_bytes.as_deref(),
            Some(written.as_slice())
        );

        let outcome = restore_from_backup(&request(backup, &device, TransactionMode::Apply, false))
            .expect("restore should succeed");

        assert!(outcome.applied);
        assert!(!outcome.forced);
        assert_eq!(outcome.restored_bytes, 446);

        let after = fs::read(&device).expect("read device after restore");
        assert_eq!(&after[..446], &original[..]);
        assert_eq!(after[446], 0x80, "partition table must be untouched");
        assert_eq!(after[510], 0x55, "boot signature must be preserved");
        assert_eq!(after[511], 0xAA, "boot signature must be preserved");

        fs::remove_dir_all(root).expect("cleanup test root");
    }

    #[test]
    fn restore_requires_confirmation() {
        let root = unique_root("rv_restore_confirm");
        let device = root.join("disk.img");
        let backup = write_bootcode(&device, &vec![0x22_u8; 446]);

        let mut req = request(backup, &device, TransactionMode::DryRun, true);
        req.confirmed = false;
        let error = restore_from_backup(&req).expect_err("unconfirmed restore must fail");

        assert!(matches!(error, RestoreError::MissingConfirmation));
        assert_eq!(error.kind(), "confirmation_required");

        fs::remove_dir_all(root).expect("cleanup test root");
    }

    #[test]
    fn restore_rejects_non_removable_device() {
        let root = unique_root("rv_restore_nonremovable");
        let device = root.join("disk.img");
        let backup = write_bootcode(&device, &vec![0x22_u8; 446]);

        let mut req = request(backup, &device, TransactionMode::DryRun, true);
        req.device.removable = false;
        let error = restore_from_backup(&req).expect_err("non-removable device must be rejected");

        assert!(matches!(error, RestoreError::NonRemovableDevice { .. }));

        fs::remove_dir_all(root).expect("cleanup test root");
    }

    #[test]
    fn restore_stops_on_content_mismatch_without_force() {
        let root = unique_root("rv_restore_mismatch");
        let device = root.join("disk.img");
        let backup = write_bootcode(&device, &vec![0x22_u8; 446]);

        // Something else wrote to the boot sector after the backup.
        let mut altered = fs::read(&device).expect("read device");
        altered[0] = 0xAA;
        fs::write(&device, &altered).expect("alter device");

        let error = restore_from_backup(&request(backup, &device, TransactionMode::Apply, false))
            .expect_err("restore without force must reject mismatch");

        assert!(matches!(error, RestoreError::CorrelationMismatch { .. }));
        assert_eq!(error.kind(), "correlation_mismatch");

        let after = fs::read(&device).expect("read device after rejected restore");
        assert_eq!(&after[..446], &altered[..446], "device must be unchanged");

        fs::remove_dir_all(root).expect("cleanup test root");
    }

    #[test]
    fn restore_with_force_overwrites_mismatched_device() {
        let root = unique_root("rv_restore_force");
        let device = root.join("disk.img");
        let backup = write_bootcode(&device, &vec![0x22_u8; 446]);

        let mut altered = fs::read(&device).expect("read device");
        altered[0] = 0xAA;
        fs::write(&device, &altered).expect("alter device");

        let outcome = restore_from_backup(&request(backup, &device, TransactionMode::Apply, true))
            .expect("forced restore should succeed");

        assert!(outcome.applied);
        assert!(outcome.forced);

        let after = fs::read(&device).expect("read device after forced restore");
        assert_eq!(&after[..446], &ORIGINAL_BOOTCODE[..]);

        fs::remove_dir_all(root).expect("cleanup test root");
    }

    #[test]
    fn restore_rejects_legacy_backup_without_correlation_without_force() {
        let root = unique_root("rv_restore_unverified");
        let device = root.join("disk.img");
        let mut backup = write_bootcode(&device, &vec![0x22_u8; 446]);
        backup.expected_current_bytes = None;

        let error = restore_from_backup(&request(
            backup.clone(),
            &device,
            TransactionMode::DryRun,
            false,
        ))
        .expect_err("legacy backup must be refused without force");
        assert!(matches!(error, RestoreError::UnverifiedBackup { .. }));

        let ok = restore_from_backup(&request(backup, &device, TransactionMode::DryRun, true))
            .expect("forced dry-run should pass");
        assert!(!ok.applied);
        assert!(ok.forced);

        fs::remove_dir_all(root).expect("cleanup test root");
    }

    #[test]
    fn restore_dry_run_does_not_write() {
        let root = unique_root("rv_restore_dry");
        let device = root.join("disk.img");
        let backup = write_bootcode(&device, &vec![0x22_u8; 446]);
        let before = fs::read(&device).expect("read device before dry-run");

        let outcome =
            restore_from_backup(&request(backup, &device, TransactionMode::DryRun, false))
                .expect("dry-run restore should pass");

        assert!(!outcome.applied);
        assert!(!outcome.forced);

        let after = fs::read(&device).expect("read device after dry-run");
        assert_eq!(after, before, "dry-run must not touch the device");

        fs::remove_dir_all(root).expect("cleanup test root");
    }

    #[test]
    fn restore_rejects_wrong_offset_and_truncated_backup() {
        let root = unique_root("rv_restore_bad_backup");
        let device = root.join("disk.img");
        let backup = write_bootcode(&device, &vec![0x22_u8; 446]);

        let bad_offset = BootSectorBackup {
            offset_bytes: 512,
            ..backup.clone()
        };
        let error =
            restore_from_backup(&request(bad_offset, &device, TransactionMode::DryRun, true))
                .expect_err("offset other than 0 must be rejected");
        assert!(matches!(error, RestoreError::InvalidBackupOffset { .. }));

        let mut truncated = backup;
        truncated.original_bytes.truncate(100);
        let error =
            restore_from_backup(&request(truncated, &device, TransactionMode::DryRun, true))
                .expect_err("truncated backup must be rejected");
        assert!(matches!(error, RestoreError::InvalidBackup { .. }));

        fs::remove_dir_all(root).expect("cleanup test root");
    }

    #[test]
    fn restore_rejects_unknown_sector_type() {
        let root = unique_root("rv_restore_unknown_sector");
        let device = root.join("disk.img");
        let backup = write_bootcode(&device, &vec![0x22_u8; 446]);

        let unknown = BootSectorBackup {
            sector_type: "gpt_backup_header".to_string(),
            ..backup
        };
        let error = restore_from_backup(&request(unknown, &device, TransactionMode::DryRun, true))
            .expect_err("unknown sector type must be rejected");
        assert!(matches!(error, RestoreError::InvalidBackup { .. }));

        fs::remove_dir_all(root).expect("cleanup test root");
    }

    #[test]
    fn restore_rejects_device_smaller_than_backup() {
        let root = unique_root("rv_restore_small_device");
        let device = root.join("disk.img");
        let backup = write_bootcode(&device, &vec![0x22_u8; 446]);

        let mut req = request(backup, &device, TransactionMode::DryRun, true);
        req.device.size_bytes = 100;
        let error = restore_from_backup(&req).expect_err("small device must be rejected");
        assert!(matches!(error, RestoreError::InsufficientCapacity { .. }));

        fs::remove_dir_all(root).expect("cleanup test root");
    }

    #[test]
    fn backup_file_round_trips_through_json() {
        let root = unique_root("rv_restore_file");
        fs::create_dir_all(&root).expect("create root");
        let path = root.join("backup.json");

        let backup = BootSectorBackup {
            device_path: "/dev/mockusb0".to_string(),
            sector_type: "mbr_bootcode".to_string(),
            offset_bytes: 0,
            original_bytes: vec![0x22_u8; 446],
            expected_current_bytes: Some(vec![0xEB_u8; 446]),
        };

        save_backup(&path, &backup).expect("save backup");
        let loaded = load_backup(&path).expect("load backup");
        assert_eq!(loaded, backup);

        fs::remove_dir_all(root).expect("cleanup test root");
    }

    #[test]
    fn outcome_serializes_with_stable_field_names() {
        let outcome = BackupRestoreOutcome {
            device_path: "/dev/mockusb0".to_string(),
            sector_type: "mbr_bootcode".to_string(),
            offset_bytes: 0,
            restored_bytes: 446,
            applied: true,
            forced: false,
        };
        let json = serde_json::to_string(&outcome).expect("serialize outcome");
        assert!(json.contains("\"restored_bytes\":446"));
        assert!(json.contains("\"applied\":true"));
    }
}
