use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crc32fast::Hasher;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransactionOp {
    CreateDir { path: PathBuf },
    WriteFile { path: PathBuf, content: Vec<u8> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootSectorType {
    /// Master Boot Record (first 446 bytes of sector 0)
    MbrBootcode,
    /// GPT protective MBR (sector 0) - preserves partition table
    GptProtectiveMbr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootSectorWriteRequest {
    pub device: GuardedWriteDevice,
    pub bootloader_bytes: Vec<u8>,
    pub sector_type: BootSectorType,
    pub backup_original: bool,
    pub require_confirmation: bool,
    pub confirmed: bool,
    pub mode: TransactionMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BootSectorBackup {
    pub device_path: String,
    pub sector_type: String,
    pub offset_bytes: u64,
    pub original_bytes: Vec<u8>,
    /// Bytes that were written over the same offset, so a later restore can
    /// tell whether the device still holds what this backup was expected to
    /// overwrite. Absent in old backups; restore needs `--force` then.
    #[serde(default)]
    pub expected_current_bytes: Option<Vec<u8>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransactionMode {
    DryRun,
    Apply,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceType {
    Block,
    RegularFile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardedWriteDevice {
    pub path: PathBuf,
    pub removable: bool,
    pub size_bytes: u64,
    pub device_type: DeviceType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardedWriteRequest {
    pub device: GuardedWriteDevice,
    pub offset_bytes: u64,
    pub bytes: Vec<u8>,
    pub verify_before_write: bool,
    pub require_confirmation: bool,
    pub confirmed: bool,
    pub mode: TransactionMode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileCopyCheckpoint {
    pub source_path: String,
    pub device_path: String,
    pub device_offset_bytes: u64,
    pub total_bytes: u64,
    pub copied_bytes: u64,
    pub crc32: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionPlan {
    pub name: String,
    pub operations: Vec<TransactionOp>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionRecord {
    pub operation: String,
    pub path: PathBuf,
    pub applied: bool,
    pub rollback_hint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollbackMetadata {
    pub plan_name: String,
    pub mode: String,
    pub records: Vec<TransactionRecord>,
    pub failed_operation_index: Option<usize>,
    pub error: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum TransactionError {
    #[error("failed to create directory: {path}")]
    CreateDir {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to write file: {path}")]
    WriteFile {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to serialize rollback metadata: {path}")]
    SerializeRollbackMetadata {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("failed to write rollback metadata: {path}")]
    WriteRollbackMetadata {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("injected transaction failure at operation index {operation_index}")]
    InjectedFailure { operation_index: usize },
    #[error("guarded write requires explicit confirmation")]
    MissingConfirmation,
    #[error("guarded write rejected non-removable device: {path}")]
    NonRemovableDevice { path: PathBuf },
    #[error("unsupported device type for guarded write: {path}")]
    UnsupportedDeviceType { path: PathBuf },
    #[error(
        "insufficient device capacity for guarded write: path={path} offset={offset_bytes} write_len={write_len} device_size={device_size_bytes}"
    )]
    InsufficientCapacity {
        path: PathBuf,
        offset_bytes: u64,
        write_len: usize,
        device_size_bytes: u64,
    },
    #[error("failed to open guarded write target: {path}")]
    OpenGuardedWriteTarget {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to seek guarded write target: {path}")]
    SeekGuardedWriteTarget {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to write guarded bytes: {path}")]
    WriteGuardedBytes {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to read back guarded bytes for verification: {path}")]
    VerifyReadBack {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("guarded write verification mismatch: {path}")]
    VerifyMismatch { path: PathBuf },
    #[error("boot sector write requires explicit confirmation")]
    BootSectorMissingConfirmation,
    #[error("invalid bootloader size for {sector_type}: expected={expected} actual={actual}")]
    InvalidBootloaderSize {
        sector_type: String,
        expected: usize,
        actual: usize,
    },
    #[error("failed to read original boot sector for backup: {path}")]
    ReadOriginalBootSector {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to write boot sector: {path}")]
    WriteBootSector {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("copy_file_sparse requires chunk_size > 0")]
    InvalidChunkSize,
    #[error("failed to read source metadata for copy: {path}")]
    CopySourceMetadata {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to open source file for copy: {path}")]
    OpenCopySource {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to seek source file for copy: {path}")]
    SeekCopySource {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to read source file for copy: {path}")]
    ReadCopySource {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to open copy target: {path}")]
    OpenCopyTarget {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to seek copy target: {path}")]
    SeekCopyTarget {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to write copy target: {path}")]
    WriteCopyTarget {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse copy checkpoint metadata: {path}")]
    ParseCopyCheckpoint {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
    #[error("failed to write copy checkpoint metadata: {path}")]
    WriteCopyCheckpoint {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("copy checkpoint does not match current request: {path}")]
    CopyCheckpointMismatch { path: PathBuf },
    #[error("copy checkpoint CRC mismatch for resume validation: {path}")]
    CopyCheckpointCrcMismatch { path: PathBuf },
    #[error("copy interrupted after {copied_bytes} bytes")]
    CopyInterrupted { copied_bytes: u64 },
}

pub fn copy_file_sparse<F>(
    source: &Path,
    device_offset: u64,
    device: &GuardedWriteDevice,
    chunk_size: usize,
    rollback_metadata_path: Option<&Path>,
    mode: TransactionMode,
    mut progress_fn: F,
) -> Result<TransactionRecord, TransactionError>
where
    F: FnMut(u64, u64) -> bool,
{
    if chunk_size == 0 {
        return Err(TransactionError::InvalidChunkSize);
    }

    if device.device_type != DeviceType::Block {
        return Err(TransactionError::UnsupportedDeviceType {
            path: device.path.clone(),
        });
    }

    if !device.removable {
        return Err(TransactionError::NonRemovableDevice {
            path: device.path.clone(),
        });
    }

    let source_size = fs::metadata(source)
        .map_err(|source_err| TransactionError::CopySourceMetadata {
            path: source.to_path_buf(),
            source: source_err,
        })?
        .len();

    let Some(copy_end) = device_offset.checked_add(source_size) else {
        return Err(TransactionError::InsufficientCapacity {
            path: device.path.clone(),
            offset_bytes: device_offset,
            write_len: source_size as usize,
            device_size_bytes: device.size_bytes,
        });
    };

    if copy_end > device.size_bytes {
        return Err(TransactionError::InsufficientCapacity {
            path: device.path.clone(),
            offset_bytes: device_offset,
            write_len: source_size as usize,
            device_size_bytes: device.size_bytes,
        });
    }

    if mode == TransactionMode::DryRun {
        let _ = progress_fn(source_size, source_size);
        return Ok(TransactionRecord {
            operation: "copy_file_sparse".to_string(),
            path: device.path.clone(),
            applied: false,
            rollback_hint: rollback_metadata_path
                .map(|p| format!("resume metadata at {}", p.display())),
        });
    }

    let mut source_file = fs::OpenOptions::new()
        .read(true)
        .open(source)
        .map_err(|source_err| TransactionError::OpenCopySource {
            path: source.to_path_buf(),
            source: source_err,
        })?;

    let mut target_file = fs::OpenOptions::new()
        .write(true)
        .open(&device.path)
        .map_err(|source_err| TransactionError::OpenCopyTarget {
            path: device.path.clone(),
            source: source_err,
        })?;

    let checkpoint = load_copy_checkpoint(rollback_metadata_path)?;
    let mut copied_bytes = 0_u64;
    let mut hasher = Hasher::new();

    if let (Some(path), Some(saved)) = (rollback_metadata_path, checkpoint.as_ref()) {
        if saved.source_path != source.display().to_string()
            || saved.device_path != device.path.display().to_string()
            || saved.device_offset_bytes != device_offset
            || saved.total_bytes != source_size
        {
            return Err(TransactionError::CopyCheckpointMismatch {
                path: path.to_path_buf(),
            });
        }

        copied_bytes = saved.copied_bytes;
        let resume_crc = crc32_for_prefix(&mut source_file, source, copied_bytes)?;
        if resume_crc != saved.crc32 {
            return Err(TransactionError::CopyCheckpointCrcMismatch {
                path: path.to_path_buf(),
            });
        }
        source_file.seek(SeekFrom::Start(0)).map_err(|source_err| {
            TransactionError::SeekCopySource {
                path: source.to_path_buf(),
                source: source_err,
            }
        })?;
        replay_crc_prefix(&mut source_file, source, copied_bytes, &mut hasher)?;
    }

    source_file
        .seek(SeekFrom::Start(copied_bytes))
        .map_err(|source_err| TransactionError::SeekCopySource {
            path: source.to_path_buf(),
            source: source_err,
        })?;

    while copied_bytes < source_size {
        let remaining = (source_size - copied_bytes) as usize;
        let mut chunk = vec![0_u8; remaining.min(chunk_size)];
        source_file.read_exact(&mut chunk).map_err(|source_err| {
            TransactionError::ReadCopySource {
                path: source.to_path_buf(),
                source: source_err,
            }
        })?;

        let write_offset = device_offset + copied_bytes;
        target_file
            .seek(SeekFrom::Start(write_offset))
            .map_err(|source_err| TransactionError::SeekCopyTarget {
                path: device.path.clone(),
                source: source_err,
            })?;
        target_file
            .write_all(&chunk)
            .map_err(|source_err| TransactionError::WriteCopyTarget {
                path: device.path.clone(),
                source: source_err,
            })?;

        copied_bytes += chunk.len() as u64;
        hasher.update(&chunk);

        persist_copy_checkpoint(
            rollback_metadata_path,
            &FileCopyCheckpoint {
                source_path: source.display().to_string(),
                device_path: device.path.display().to_string(),
                device_offset_bytes: device_offset,
                total_bytes: source_size,
                copied_bytes,
                crc32: hasher.clone().finalize(),
            },
        )?;

        if !progress_fn(copied_bytes, source_size) {
            return Err(TransactionError::CopyInterrupted { copied_bytes });
        }
    }

    Ok(TransactionRecord {
        operation: "copy_file_sparse".to_string(),
        path: device.path.clone(),
        applied: true,
        rollback_hint: rollback_metadata_path.map(|p| {
            format!(
                "resume metadata at {} (copied_bytes={})",
                p.display(),
                copied_bytes
            )
        }),
    })
}

fn replay_crc_prefix(
    source_file: &mut fs::File,
    source: &Path,
    mut prefix_len: u64,
    hasher: &mut Hasher,
) -> Result<(), TransactionError> {
    source_file.seek(SeekFrom::Start(0)).map_err(|source_err| {
        TransactionError::SeekCopySource {
            path: source.to_path_buf(),
            source: source_err,
        }
    })?;

    let mut buf = vec![0_u8; 1024 * 1024];
    while prefix_len > 0 {
        let read_len = (prefix_len as usize).min(buf.len());
        source_file
            .read_exact(&mut buf[..read_len])
            .map_err(|source_err| TransactionError::ReadCopySource {
                path: source.to_path_buf(),
                source: source_err,
            })?;
        hasher.update(&buf[..read_len]);
        prefix_len -= read_len as u64;
    }

    Ok(())
}

fn crc32_for_prefix(
    source_file: &mut fs::File,
    source: &Path,
    prefix_len: u64,
) -> Result<u32, TransactionError> {
    let mut hasher = Hasher::new();
    replay_crc_prefix(source_file, source, prefix_len, &mut hasher)?;
    Ok(hasher.finalize())
}

fn load_copy_checkpoint(
    rollback_metadata_path: Option<&Path>,
) -> Result<Option<FileCopyCheckpoint>, TransactionError> {
    let Some(path) = rollback_metadata_path else {
        return Ok(None);
    };

    if !path.exists() {
        return Ok(None);
    }

    let content = fs::read(path).map_err(|source| TransactionError::WriteCopyCheckpoint {
        path: path.to_path_buf(),
        source,
    })?;
    let checkpoint = serde_json::from_slice::<FileCopyCheckpoint>(&content).map_err(|source| {
        TransactionError::ParseCopyCheckpoint {
            path: path.to_path_buf(),
            source,
        }
    })?;
    Ok(Some(checkpoint))
}

fn persist_copy_checkpoint(
    rollback_metadata_path: Option<&Path>,
    checkpoint: &FileCopyCheckpoint,
) -> Result<(), TransactionError> {
    let Some(path) = rollback_metadata_path else {
        return Ok(());
    };

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| TransactionError::WriteCopyCheckpoint {
            path: path.to_path_buf(),
            source,
        })?;
    }

    let payload = serde_json::to_vec_pretty(checkpoint).map_err(|source| {
        TransactionError::ParseCopyCheckpoint {
            path: path.to_path_buf(),
            source,
        }
    })?;

    fs::write(path, payload).map_err(|source| TransactionError::WriteCopyCheckpoint {
        path: path.to_path_buf(),
        source,
    })
}

pub fn safe_write_bytes(
    request: &GuardedWriteRequest,
) -> Result<TransactionRecord, TransactionError> {
    if request.require_confirmation && !request.confirmed {
        return Err(TransactionError::MissingConfirmation);
    }

    if request.device.device_type != DeviceType::Block {
        return Err(TransactionError::UnsupportedDeviceType {
            path: request.device.path.clone(),
        });
    }

    if !request.device.removable {
        return Err(TransactionError::NonRemovableDevice {
            path: request.device.path.clone(),
        });
    }

    let write_len = request.bytes.len() as u64;
    let Some(end_offset) = request.offset_bytes.checked_add(write_len) else {
        return Err(TransactionError::InsufficientCapacity {
            path: request.device.path.clone(),
            offset_bytes: request.offset_bytes,
            write_len: request.bytes.len(),
            device_size_bytes: request.device.size_bytes,
        });
    };

    if end_offset > request.device.size_bytes {
        return Err(TransactionError::InsufficientCapacity {
            path: request.device.path.clone(),
            offset_bytes: request.offset_bytes,
            write_len: request.bytes.len(),
            device_size_bytes: request.device.size_bytes,
        });
    }

    if request.mode == TransactionMode::Apply {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .read(request.verify_before_write)
            .open(&request.device.path)
            .map_err(|source| TransactionError::OpenGuardedWriteTarget {
                path: request.device.path.clone(),
                source,
            })?;

        file.seek(SeekFrom::Start(request.offset_bytes))
            .map_err(|source| TransactionError::SeekGuardedWriteTarget {
                path: request.device.path.clone(),
                source,
            })?;

        file.write_all(&request.bytes)
            .map_err(|source| TransactionError::WriteGuardedBytes {
                path: request.device.path.clone(),
                source,
            })?;

        if request.verify_before_write {
            file.seek(SeekFrom::Start(request.offset_bytes))
                .map_err(|source| TransactionError::SeekGuardedWriteTarget {
                    path: request.device.path.clone(),
                    source,
                })?;

            let mut verify_buf = vec![0_u8; request.bytes.len()];
            file.read_exact(&mut verify_buf).map_err(|source| {
                TransactionError::VerifyReadBack {
                    path: request.device.path.clone(),
                    source,
                }
            })?;

            if verify_buf != request.bytes {
                return Err(TransactionError::VerifyMismatch {
                    path: request.device.path.clone(),
                });
            }
        }
    }

    Ok(TransactionRecord {
        operation: "safe_write_bytes".to_string(),
        path: request.device.path.clone(),
        applied: request.mode == TransactionMode::Apply,
        rollback_hint: Some("restore previous bytes from backup snapshot".to_string()),
    })
}

/// Write boot sector data (MBR bootcode or GPT protective MBR) to a device.
///
/// This function handles:
/// - MBR bootcode: writes first 446 bytes, preserving partition table (bytes 446-512)
/// - GPT protective MBR: writes full 512 bytes
///
/// Safety checks:
/// - Validates device is removable and block device
/// - Requires explicit confirmation
/// - Backs up original boot sector if requested
/// - Validates bootloader size matches sector type
pub fn write_boot_sector(
    request: &BootSectorWriteRequest,
) -> Result<(TransactionRecord, Option<BootSectorBackup>), TransactionError> {
    if request.require_confirmation && !request.confirmed {
        return Err(TransactionError::BootSectorMissingConfirmation);
    }

    if request.device.device_type != DeviceType::Block {
        return Err(TransactionError::UnsupportedDeviceType {
            path: request.device.path.clone(),
        });
    }

    if !request.device.removable {
        return Err(TransactionError::NonRemovableDevice {
            path: request.device.path.clone(),
        });
    }

    // Validate bootloader size based on sector type
    // The MBR bootcode write is 446 bytes at offset 0, but the sector is 512
    // bytes: bytes 446..510 are the partition table and 510..512 hold the
    // 0x55AA boot signature. Everything outside the bootcode is preserved
    // byte-for-byte, including the signature.
    let (expected_size, write_offset, sector_label) = match request.sector_type {
        BootSectorType::MbrBootcode => (446, 0_u64, "mbr_bootcode"),
        BootSectorType::GptProtectiveMbr => (512, 0_u64, "gpt_protective_mbr"),
    };

    if request.bootloader_bytes.len() != expected_size {
        return Err(TransactionError::InvalidBootloaderSize {
            sector_type: sector_label.to_string(),
            expected: expected_size,
            actual: request.bootloader_bytes.len(),
        });
    }

    let backup = if request.backup_original && request.mode == TransactionMode::Apply {
        let mut file = fs::OpenOptions::new()
            .read(true)
            .open(&request.device.path)
            .map_err(|source| TransactionError::ReadOriginalBootSector {
                path: request.device.path.clone(),
                source,
            })?;

        file.seek(SeekFrom::Start(write_offset)).map_err(|source| {
            TransactionError::ReadOriginalBootSector {
                path: request.device.path.clone(),
                source,
            }
        })?;

        let mut original_bytes = vec![0_u8; expected_size];
        file.read_exact(&mut original_bytes).map_err(|source| {
            TransactionError::ReadOriginalBootSector {
                path: request.device.path.clone(),
                source,
            }
        })?;

        Some(BootSectorBackup {
            device_path: request.device.path.display().to_string(),
            sector_type: sector_label.to_string(),
            offset_bytes: write_offset,
            original_bytes,
            expected_current_bytes: Some(request.bootloader_bytes.clone()),
        })
    } else {
        None
    };

    if request.mode == TransactionMode::Apply {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .open(&request.device.path)
            .map_err(|source| TransactionError::WriteBootSector {
                path: request.device.path.clone(),
                source,
            })?;

        file.seek(SeekFrom::Start(write_offset)).map_err(|source| {
            TransactionError::WriteBootSector {
                path: request.device.path.clone(),
                source,
            }
        })?;

        file.write_all(&request.bootloader_bytes)
            .map_err(|source| TransactionError::WriteBootSector {
                path: request.device.path.clone(),
                source,
            })?;

        // For the GPT protective MBR the bootcode covers the whole sector.
        // For the MBR bootcode the 66 bytes after it (partition table +
        // signature) must stay intact; they were never written here.
    }

    let record = TransactionRecord {
        operation: format!("write_boot_sector_{}", sector_label),
        path: request.device.path.clone(),
        applied: request.mode == TransactionMode::Apply,
        rollback_hint: backup
            .as_ref()
            .map(|_| format!("restore original {} bytes from backup", expected_size)),
    };

    Ok((record, backup))
}

pub fn execute_plan(
    plan: &TransactionPlan,
    mode: TransactionMode,
) -> Result<Vec<TransactionRecord>, TransactionError> {
    execute_plan_with_rollback_metadata(plan, mode, None, None)
}

pub fn execute_plan_with_rollback_metadata(
    plan: &TransactionPlan,
    mode: TransactionMode,
    rollback_metadata_path: Option<&Path>,
    fail_at_operation: Option<usize>,
) -> Result<Vec<TransactionRecord>, TransactionError> {
    let mut records = Vec::with_capacity(plan.operations.len());

    for (operation_index, op) in plan.operations.iter().enumerate() {
        if fail_at_operation == Some(operation_index) {
            let error = TransactionError::InjectedFailure { operation_index };
            persist_rollback_metadata(
                rollback_metadata_path,
                plan,
                mode,
                &records,
                Some(operation_index),
                Some(error.to_string()),
            )?;
            return Err(error);
        }

        let record = match op {
            TransactionOp::CreateDir { path } => {
                if mode == TransactionMode::Apply {
                    fs::create_dir_all(path).map_err(|source| TransactionError::CreateDir {
                        path: path.clone(),
                        source,
                    })?;
                }

                TransactionRecord {
                    operation: "create_dir".to_string(),
                    path: path.clone(),
                    applied: mode == TransactionMode::Apply,
                    rollback_hint: Some("remove created directory if safe".to_string()),
                }
            }
            TransactionOp::WriteFile { path, content } => {
                if mode == TransactionMode::Apply {
                    if let Some(parent) = path.parent() {
                        fs::create_dir_all(parent).map_err(|source| {
                            TransactionError::CreateDir {
                                path: parent.to_path_buf(),
                                source,
                            }
                        })?;
                    }

                    fs::write(path, content).map_err(|source| TransactionError::WriteFile {
                        path: path.clone(),
                        source,
                    })?;
                }

                TransactionRecord {
                    operation: "write_file".to_string(),
                    path: path.clone(),
                    applied: mode == TransactionMode::Apply,
                    rollback_hint: Some(
                        "restore previous file content if backup exists".to_string(),
                    ),
                }
            }
        };

        records.push(record);
    }

    persist_rollback_metadata(rollback_metadata_path, plan, mode, &records, None, None)?;

    Ok(records)
}

fn persist_rollback_metadata(
    rollback_metadata_path: Option<&Path>,
    plan: &TransactionPlan,
    mode: TransactionMode,
    records: &[TransactionRecord],
    failed_operation_index: Option<usize>,
    error: Option<String>,
) -> Result<(), TransactionError> {
    let Some(path) = rollback_metadata_path else {
        return Ok(());
    };

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| TransactionError::WriteRollbackMetadata {
            path: parent.to_path_buf(),
            source,
        })?;
    }

    let metadata = RollbackMetadata {
        plan_name: plan.name.clone(),
        mode: transaction_mode_label(mode).to_string(),
        records: records.to_vec(),
        failed_operation_index,
        error,
    };

    let serialized = serde_json::to_vec_pretty(&metadata).map_err(|source| {
        TransactionError::SerializeRollbackMetadata {
            path: path.to_path_buf(),
            source,
        }
    })?;

    fs::write(path, serialized).map_err(|source| TransactionError::WriteRollbackMetadata {
        path: path.to_path_buf(),
        source,
    })?;

    Ok(())
}

fn transaction_mode_label(mode: TransactionMode) -> &'static str {
    match mode {
        TransactionMode::DryRun => "dry-run",
        TransactionMode::Apply => "apply",
    }
}

#[cfg(test)]
mod tests {
    use super::{
        copy_file_sparse, execute_plan, execute_plan_with_rollback_metadata, safe_write_bytes,
        write_boot_sector, BootSectorType, BootSectorWriteRequest, DeviceType, FileCopyCheckpoint,
        GuardedWriteDevice, GuardedWriteRequest, TransactionError, TransactionMode, TransactionOp,
        TransactionPlan,
    };
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_root(prefix: &str) -> std::path::PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time before epoch")
            .as_nanos();
        std::env::temp_dir().join(format!("{prefix}_{unique}"))
    }

    #[test]
    fn dry_run_does_not_create_files() {
        let root = unique_root("rv_txn_dry");
        let output_file = root.join("out/state.json");

        let plan = TransactionPlan {
            name: "dry-run-test".to_string(),
            operations: vec![
                TransactionOp::CreateDir {
                    path: root.join("out"),
                },
                TransactionOp::WriteFile {
                    path: output_file.clone(),
                    content: br#"{"ok":true}"#.to_vec(),
                },
            ],
        };

        let records = execute_plan(&plan, TransactionMode::DryRun).expect("execute dry-run plan");

        assert_eq!(records.len(), 2);
        assert!(!records[0].applied);
        assert!(!records[1].applied);
        assert!(!output_file.exists());
    }

    #[test]
    fn apply_creates_files() {
        let root = unique_root("rv_txn_apply");
        let output_file = root.join("out/state.json");

        let plan = TransactionPlan {
            name: "apply-test".to_string(),
            operations: vec![TransactionOp::WriteFile {
                path: output_file.clone(),
                content: br#"{"ok":true}"#.to_vec(),
            }],
        };

        let records = execute_plan(&plan, TransactionMode::Apply).expect("execute apply plan");

        assert_eq!(records.len(), 1);
        assert!(records[0].applied);
        assert!(output_file.exists());

        let body = fs::read_to_string(&output_file).expect("read written file");
        assert_eq!(body, "{\"ok\":true}");

        fs::remove_dir_all(root).expect("cleanup apply test directory");
    }

    #[test]
    fn rollback_metadata_written_on_success() {
        let root = unique_root("rv_txn_metadata_success");
        let output_file = root.join("out/state.json");
        let rollback_file = root.join("out/rollback.json");

        let plan = TransactionPlan {
            name: "metadata-success".to_string(),
            operations: vec![TransactionOp::WriteFile {
                path: output_file,
                content: br#"{"ok":true}"#.to_vec(),
            }],
        };

        execute_plan_with_rollback_metadata(
            &plan,
            TransactionMode::Apply,
            Some(rollback_file.as_path()),
            None,
        )
        .expect("execute plan with rollback metadata");

        let body = fs::read_to_string(&rollback_file).expect("read rollback metadata");
        assert!(body.contains("\"plan_name\": \"metadata-success\""));
        assert!(body.contains("\"failed_operation_index\": null"));
        assert!(body.contains("\"error\": null"));

        fs::remove_dir_all(root).expect("cleanup metadata success directory");
    }

    #[test]
    fn injected_failure_writes_partial_rollback_metadata() {
        let root = unique_root("rv_txn_metadata_failure");
        let rollback_file = root.join("out/rollback.json");

        let plan = TransactionPlan {
            name: "metadata-failure".to_string(),
            operations: vec![
                TransactionOp::CreateDir {
                    path: root.join("out"),
                },
                TransactionOp::WriteFile {
                    path: root.join("out/state.json"),
                    content: br#"{"ok":true}"#.to_vec(),
                },
            ],
        };

        let error = execute_plan_with_rollback_metadata(
            &plan,
            TransactionMode::Apply,
            Some(rollback_file.as_path()),
            Some(1),
        )
        .expect_err("expect injected failure");

        assert!(matches!(
            error,
            TransactionError::InjectedFailure { operation_index: 1 }
        ));

        let body = fs::read_to_string(&rollback_file).expect("read rollback metadata after fail");
        assert!(body.contains("\"failed_operation_index\": 1"));
        assert!(body.contains("\"injected transaction failure at operation index 1\""));
        assert!(body.contains("\"operation\": \"create_dir\""));
        assert!(!root.join("out/state.json").exists());

        fs::remove_dir_all(root).expect("cleanup metadata failure directory");
    }

    #[test]
    fn guarded_write_dry_run_succeeds_for_removable_block_device() {
        let request = GuardedWriteRequest {
            device: GuardedWriteDevice {
                path: PathBuf::from("/dev/mockusb0"),
                removable: true,
                size_bytes: 4096,
                device_type: DeviceType::Block,
            },
            offset_bytes: 512,
            bytes: vec![1, 2, 3, 4],
            verify_before_write: true,
            require_confirmation: true,
            confirmed: true,
            mode: TransactionMode::DryRun,
        };

        let record = safe_write_bytes(&request).expect("guarded dry-run should succeed");
        assert_eq!(record.operation, "safe_write_bytes");
        assert!(!record.applied);
    }

    #[test]
    fn guarded_write_rejects_non_removable_device() {
        let request = GuardedWriteRequest {
            device: GuardedWriteDevice {
                path: PathBuf::from("/dev/sda"),
                removable: false,
                size_bytes: 8192,
                device_type: DeviceType::Block,
            },
            offset_bytes: 0,
            bytes: vec![1],
            verify_before_write: false,
            require_confirmation: true,
            confirmed: true,
            mode: TransactionMode::DryRun,
        };

        let error = safe_write_bytes(&request).expect_err("should reject non-removable device");
        assert!(matches!(error, TransactionError::NonRemovableDevice { .. }));
    }

    #[test]
    fn guarded_write_rejects_unsupported_device_type() {
        let request = GuardedWriteRequest {
            device: GuardedWriteDevice {
                path: PathBuf::from("/tmp/device.img"),
                removable: true,
                size_bytes: 8192,
                device_type: DeviceType::RegularFile,
            },
            offset_bytes: 0,
            bytes: vec![1],
            verify_before_write: false,
            require_confirmation: true,
            confirmed: true,
            mode: TransactionMode::DryRun,
        };

        let error = safe_write_bytes(&request).expect_err("should reject unsupported device type");
        assert!(matches!(
            error,
            TransactionError::UnsupportedDeviceType { .. }
        ));
    }

    #[test]
    fn guarded_write_rejects_when_capacity_is_insufficient() {
        let request = GuardedWriteRequest {
            device: GuardedWriteDevice {
                path: PathBuf::from("/dev/mockusb1"),
                removable: true,
                size_bytes: 4,
                device_type: DeviceType::Block,
            },
            offset_bytes: 3,
            bytes: vec![1, 2],
            verify_before_write: false,
            require_confirmation: true,
            confirmed: true,
            mode: TransactionMode::DryRun,
        };

        let error = safe_write_bytes(&request).expect_err("should reject insufficient capacity");
        assert!(matches!(
            error,
            TransactionError::InsufficientCapacity { .. }
        ));
    }

    #[test]
    fn guarded_write_requires_confirmation() {
        let request = GuardedWriteRequest {
            device: GuardedWriteDevice {
                path: PathBuf::from("/dev/mockusb2"),
                removable: true,
                size_bytes: 4096,
                device_type: DeviceType::Block,
            },
            offset_bytes: 0,
            bytes: vec![9],
            verify_before_write: false,
            require_confirmation: true,
            confirmed: false,
            mode: TransactionMode::DryRun,
        };

        let error = safe_write_bytes(&request).expect_err("should require confirmation");
        assert!(matches!(error, TransactionError::MissingConfirmation));
    }

    #[test]
    fn guarded_write_apply_writes_and_verifies_bytes() {
        let root = unique_root("rv_guarded_write_apply");
        fs::create_dir_all(&root).expect("create guarded write test root");
        let device_path = root.join("device.bin");
        fs::write(&device_path, vec![0_u8; 64]).expect("initialize device file");

        let request = GuardedWriteRequest {
            device: GuardedWriteDevice {
                path: device_path.clone(),
                removable: true,
                size_bytes: 64,
                device_type: DeviceType::Block,
            },
            offset_bytes: 16,
            bytes: vec![7, 8, 9],
            verify_before_write: true,
            require_confirmation: true,
            confirmed: true,
            mode: TransactionMode::Apply,
        };

        let record = safe_write_bytes(&request).expect("apply guarded write should succeed");
        assert!(record.applied);

        let body = fs::read(&device_path).expect("read device file after write");
        assert_eq!(&body[16..19], &[7, 8, 9]);

        fs::remove_dir_all(root).expect("cleanup guarded write apply directory");
    }

    #[test]
    fn boot_sector_write_requires_confirmation() {
        let request = BootSectorWriteRequest {
            device: GuardedWriteDevice {
                path: PathBuf::from("/dev/mockusb0"),
                removable: true,
                size_bytes: 1048576,
                device_type: DeviceType::Block,
            },
            bootloader_bytes: vec![0xEB; 446], // MBR bootcode size
            sector_type: BootSectorType::MbrBootcode,
            backup_original: true,
            require_confirmation: true,
            confirmed: false,
            mode: TransactionMode::DryRun,
        };

        let error =
            write_boot_sector(&request).expect_err("should require confirmation for boot sector");
        assert!(matches!(
            error,
            TransactionError::BootSectorMissingConfirmation
        ));
    }

    #[test]
    fn boot_sector_write_rejects_invalid_bootloader_size() {
        let request = BootSectorWriteRequest {
            device: GuardedWriteDevice {
                path: PathBuf::from("/dev/mockusb1"),
                removable: true,
                size_bytes: 1048576,
                device_type: DeviceType::Block,
            },
            bootloader_bytes: vec![0xEB; 512], // Wrong size for MBR bootcode (should be 446)
            sector_type: BootSectorType::MbrBootcode,
            backup_original: false,
            require_confirmation: true,
            confirmed: true,
            mode: TransactionMode::DryRun,
        };

        let error = write_boot_sector(&request).expect_err("should reject invalid bootloader size");
        assert!(matches!(
            error,
            TransactionError::InvalidBootloaderSize { .. }
        ));
    }

    #[test]
    fn boot_sector_write_dry_run_succeeds() {
        let request = BootSectorWriteRequest {
            device: GuardedWriteDevice {
                path: PathBuf::from("/dev/mockusb2"),
                removable: true,
                size_bytes: 1048576,
                device_type: DeviceType::Block,
            },
            bootloader_bytes: vec![0xEB; 446],
            sector_type: BootSectorType::MbrBootcode,
            backup_original: true,
            require_confirmation: true,
            confirmed: true,
            mode: TransactionMode::DryRun,
        };

        let (record, backup) =
            write_boot_sector(&request).expect("dry-run boot sector write should succeed");
        assert_eq!(record.operation, "write_boot_sector_mbr_bootcode");
        assert!(!record.applied);
        assert!(backup.is_none()); // Dry-run doesn't create backups
    }

    #[test]
    fn boot_sector_write_apply_writes_mbr_bootcode() {
        let root = unique_root("rv_boot_sector_mbr");
        fs::create_dir_all(&root).expect("create boot sector test root");
        let device_path = root.join("disk.img");

        // Create a 1MB disk image with valid MBR signature
        let mut disk_image = vec![0_u8; 1048576];
        // Add boot signature at bytes 510-511
        disk_image[510] = 0x55;
        disk_image[511] = 0xAA;
        // Add fake partition table at byte 446
        disk_image[446] = 0x80; // Bootable flag
        fs::write(&device_path, disk_image).expect("initialize disk image");

        let bootloader_bytes = vec![0xEB; 446]; // Standard MBR bootcode size

        let request = BootSectorWriteRequest {
            device: GuardedWriteDevice {
                path: device_path.clone(),
                removable: true,
                size_bytes: 1048576,
                device_type: DeviceType::Block,
            },
            bootloader_bytes: bootloader_bytes.clone(),
            sector_type: BootSectorType::MbrBootcode,
            backup_original: true,
            require_confirmation: true,
            confirmed: true,
            mode: TransactionMode::Apply,
        };

        let (record, backup) =
            write_boot_sector(&request).expect("apply boot sector write should succeed");
        assert!(record.applied);
        assert!(backup.is_some());

        let backup = backup.unwrap();
        assert_eq!(backup.sector_type, "mbr_bootcode");
        assert_eq!(backup.offset_bytes, 0);
        assert_eq!(backup.original_bytes.len(), 446);
        assert_eq!(backup.original_bytes[0], 0); // Original first byte was 0

        // Verify bootloader was written
        let disk_contents = fs::read(&device_path).expect("read disk image after write");
        assert_eq!(&disk_contents[0..446], &bootloader_bytes[..]);
        // Verify partition table was preserved (byte 446)
        assert_eq!(disk_contents[446], 0x80);
        // Verify boot signature was preserved
        assert_eq!(disk_contents[510], 0x55);
        assert_eq!(disk_contents[511], 0xAA);

        fs::remove_dir_all(root).expect("cleanup boot sector test directory");
    }

    #[test]
    fn boot_sector_write_apply_writes_gpt_protective_mbr() {
        let root = unique_root("rv_boot_sector_gpt");
        fs::create_dir_all(&root).expect("create GPT boot sector test root");
        let device_path = root.join("disk.img");

        // Create a 1MB disk image
        let disk_image = vec![0_u8; 1048576];
        fs::write(&device_path, disk_image).expect("initialize disk image");

        // Full 512-byte protective MBR (bootcode + partition table + signature)
        let mut protective_mbr = vec![0_u8; 512];
        protective_mbr[0] = 0xEB; // Boot jump instruction
        protective_mbr[1] = 0x5A;
        // Protective MBR partition entry at offset 446
        protective_mbr[446] = 0x00; // Not bootable
        protective_mbr[447] = 0x00; // Start head
        protective_mbr[450] = 0xEE; // Partition type (GPT protective)
                                    // Boot signature
        protective_mbr[510] = 0x55;
        protective_mbr[511] = 0xAA;

        let request = BootSectorWriteRequest {
            device: GuardedWriteDevice {
                path: device_path.clone(),
                removable: true,
                size_bytes: 1048576,
                device_type: DeviceType::Block,
            },
            bootloader_bytes: protective_mbr.clone(),
            sector_type: BootSectorType::GptProtectiveMbr,
            backup_original: true,
            require_confirmation: true,
            confirmed: true,
            mode: TransactionMode::Apply,
        };

        let (record, backup) =
            write_boot_sector(&request).expect("apply GPT protective MBR write should succeed");
        assert!(record.applied);
        assert!(backup.is_some());

        let backup = backup.unwrap();
        assert_eq!(backup.sector_type, "gpt_protective_mbr");
        assert_eq!(backup.original_bytes.len(), 512);

        // Verify full sector was written
        let disk_contents = fs::read(&device_path).expect("read disk image after write");
        assert_eq!(&disk_contents[0..512], &protective_mbr[..]);
        assert_eq!(disk_contents[0], 0xEB);
        assert_eq!(disk_contents[450], 0xEE); // GPT protective type
        assert_eq!(disk_contents[510], 0x55);
        assert_eq!(disk_contents[511], 0xAA);

        fs::remove_dir_all(root).expect("cleanup GPT boot sector test directory");
    }

    #[test]
    fn copy_file_sparse_apply_succeeds_for_large_file() {
        let root = unique_root("rv_copy_sparse_success");
        fs::create_dir_all(&root).expect("create copy sparse root");

        let source_path = root.join("source.iso");
        let mut source = vec![0_u8; 12 * 1024 * 1024];
        for (idx, byte) in source.iter_mut().enumerate() {
            *byte = (idx % 251) as u8;
        }
        fs::write(&source_path, &source).expect("write source file");

        let device_path = root.join("device.bin");
        fs::write(&device_path, vec![0_u8; source.len() + 4096]).expect("write device file");
        let checkpoint_path = root.join("rv-state/copy-checkpoint.json");

        let record = copy_file_sparse(
            &source_path,
            2048,
            &GuardedWriteDevice {
                path: device_path.clone(),
                removable: true,
                size_bytes: (source.len() + 4096) as u64,
                device_type: DeviceType::Block,
            },
            1024 * 1024,
            Some(checkpoint_path.as_path()),
            TransactionMode::Apply,
            |_, _| true,
        )
        .expect("copy sparse apply should succeed");

        assert!(record.applied);

        let device = fs::read(&device_path).expect("read device contents");
        assert_eq!(&device[2048..(2048 + source.len())], &source[..]);

        let checkpoint = fs::read_to_string(&checkpoint_path).expect("read checkpoint file");
        let parsed: FileCopyCheckpoint =
            serde_json::from_str(&checkpoint).expect("parse checkpoint json");
        assert_eq!(parsed.copied_bytes, source.len() as u64);

        fs::remove_dir_all(root).expect("cleanup copy sparse success directory");
    }

    #[test]
    fn copy_file_sparse_resume_after_interrupt() {
        let root = unique_root("rv_copy_sparse_resume");
        fs::create_dir_all(&root).expect("create copy sparse resume root");

        let source_path = root.join("source.iso");
        let mut source = vec![0_u8; 10 * 1024 * 1024];
        for (idx, byte) in source.iter_mut().enumerate() {
            *byte = (idx % 199) as u8;
        }
        fs::write(&source_path, &source).expect("write source file");

        let device_path = root.join("device.bin");
        fs::write(&device_path, vec![0_u8; source.len() + 8192]).expect("write device file");
        let checkpoint_path = root.join("rv-state/copy-checkpoint.json");

        let interrupt = copy_file_sparse(
            &source_path,
            4096,
            &GuardedWriteDevice {
                path: device_path.clone(),
                removable: true,
                size_bytes: (source.len() + 8192) as u64,
                device_type: DeviceType::Block,
            },
            1024 * 1024,
            Some(checkpoint_path.as_path()),
            TransactionMode::Apply,
            |copied, _| copied < (4 * 1024 * 1024),
        )
        .expect_err("first run should interrupt");

        assert!(matches!(
            interrupt,
            TransactionError::CopyInterrupted { .. }
        ));

        let resumed = copy_file_sparse(
            &source_path,
            4096,
            &GuardedWriteDevice {
                path: device_path.clone(),
                removable: true,
                size_bytes: (source.len() + 8192) as u64,
                device_type: DeviceType::Block,
            },
            1024 * 1024,
            Some(checkpoint_path.as_path()),
            TransactionMode::Apply,
            |_, _| true,
        )
        .expect("resume should complete copy");

        assert!(resumed.applied);

        let device = fs::read(&device_path).expect("read resumed device contents");
        assert_eq!(&device[4096..(4096 + source.len())], &source[..]);

        fs::remove_dir_all(root).expect("cleanup copy sparse resume directory");
    }

    #[test]
    fn copy_file_sparse_rejects_resume_with_crc_mismatch() {
        let root = unique_root("rv_copy_sparse_crc_mismatch");
        fs::create_dir_all(&root).expect("create copy sparse crc root");

        let source_path = root.join("source.iso");
        let mut source = vec![0_u8; 6 * 1024 * 1024];
        for (idx, byte) in source.iter_mut().enumerate() {
            *byte = (idx % 137) as u8;
        }
        fs::write(&source_path, &source).expect("write source file");

        let device_path = root.join("device.bin");
        fs::write(&device_path, vec![0_u8; source.len() + 4096]).expect("write device file");
        let checkpoint_path = root.join("rv-state/copy-checkpoint.json");

        let _ = copy_file_sparse(
            &source_path,
            1024,
            &GuardedWriteDevice {
                path: device_path.clone(),
                removable: true,
                size_bytes: (source.len() + 4096) as u64,
                device_type: DeviceType::Block,
            },
            1024 * 1024,
            Some(checkpoint_path.as_path()),
            TransactionMode::Apply,
            |copied, _| copied < (2 * 1024 * 1024),
        );

        let checkpoint_body = fs::read_to_string(&checkpoint_path).expect("read checkpoint");
        let mut checkpoint: FileCopyCheckpoint =
            serde_json::from_str(&checkpoint_body).expect("parse checkpoint");
        checkpoint.crc32 = checkpoint.crc32.wrapping_add(1);
        fs::write(
            &checkpoint_path,
            serde_json::to_vec_pretty(&checkpoint).expect("serialize tampered checkpoint"),
        )
        .expect("write tampered checkpoint");

        let error = copy_file_sparse(
            &source_path,
            1024,
            &GuardedWriteDevice {
                path: device_path,
                removable: true,
                size_bytes: (source.len() + 4096) as u64,
                device_type: DeviceType::Block,
            },
            1024 * 1024,
            Some(checkpoint_path.as_path()),
            TransactionMode::Apply,
            |_, _| true,
        )
        .expect_err("resume should fail with crc mismatch");

        assert!(matches!(
            error,
            TransactionError::CopyCheckpointCrcMismatch { .. }
        ));

        fs::remove_dir_all(root).expect("cleanup copy sparse crc directory");
    }

    #[test]
    fn boot_sector_write_rejects_non_removable_device() {
        let request = BootSectorWriteRequest {
            device: GuardedWriteDevice {
                path: PathBuf::from("/dev/sda"),
                removable: false,
                size_bytes: 1048576,
                device_type: DeviceType::Block,
            },
            bootloader_bytes: vec![0xEB; 446],
            sector_type: BootSectorType::MbrBootcode,
            backup_original: false,
            require_confirmation: true,
            confirmed: true,
            mode: TransactionMode::DryRun,
        };

        let error = write_boot_sector(&request)
            .expect_err("should reject non-removable device for boot sector write");
        assert!(matches!(error, TransactionError::NonRemovableDevice { .. }));
    }
}
