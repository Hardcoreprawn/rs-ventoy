use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("platform probe failed")]
    PlatformProbe {
        #[source]
        source: anyhow::Error,
    },
    #[error("scan path does not exist: {path}")]
    ScanPathNotFound { path: PathBuf },
    #[error("scan failed for path: {path}: {source}")]
    ScanFailed {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to serialize scan output as JSON")]
    SerializeScanJson {
        #[source]
        source: serde_json::Error,
    },
    #[error("config validation failed")]
    Config {
        #[source]
        source: rv_core::ConfigError,
    },
    #[error("transaction failed")]
    Transaction {
        #[source]
        source: rv_core::TransactionError,
    },
    #[error("guarded write failed: {source}")]
    GuardedWrite {
        #[source]
        source: rv_core::TransactionError,
    },
    #[error("partition discovery failed")]
    Partitions {
        #[source]
        source: rv_core::PartitionError,
    },
    #[error("writable device validation failed")]
    ValidateDevice {
        #[source]
        source: rv_platform::WritableDeviceValidationError,
    },
    #[error("block device discovery failed")]
    BlockDevices {
        #[source]
        source: std::io::Error,
    },
    #[error("firmware detection failed")]
    FirmwareDetection {
        #[source]
        source: rv_platform::FirmwareDetectionError,
    },
    #[error("boot verification failed")]
    BootVerification {
        #[source]
        source: rv_platform::BootVerificationError,
    },
    #[error("boot menu generation failed")]
    BootMenuGenerate {
        #[source]
        source: std::io::Error,
    },
    #[error("boot menu config load failed")]
    BootMenuConfig {
        #[source]
        source: rv_core::BootMenuConfigError,
    },
    #[error("boot menu write failed: {path}")]
    BootMenuWrite {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("explicit confirmation required for {action}; expected {expected}")]
    ConfirmationRequired {
        action: &'static str,
        expected: &'static str,
    },
    #[error("boot sector write failed: {message}")]
    WriteBootSector { message: String },
    #[error("restore failed: {source}")]
    Restore {
        #[source]
        source: rv_core::RestoreError,
    },
    #[error("write-disk permission denied by safety policy for {device}: {reasons}")]
    WriteDiskInvalidDevice { device: PathBuf, reasons: String },
}
