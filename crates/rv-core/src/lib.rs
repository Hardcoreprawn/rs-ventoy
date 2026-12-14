pub mod boot_menu;
pub mod config;
pub mod parity;
pub mod partition;
pub mod restore;
pub mod scan;
pub mod transaction;

pub use boot_menu::{
    build_grub_menu, build_grub_menu_with_config, default_boot_menu_config,
    generate_grub_menu_for_root, generate_grub_menu_for_root_with_config, load_boot_menu_config,
    select_iso_profile_name, validate_boot_menu_config, write_grub_menu, BootMenuConfig,
    BootMenuConfigError, BootMenuEntry, IsoProfileConfig,
};
pub use config::{load_config_or_default, ConfigError, RewriteConfig};
pub use parity::{baseline_parity_items, ParityItem, ParityStatus};
pub use partition::{
    list_partitions, parse_partitions, Partition, PartitionError, PartitionTableKind,
};
pub use restore::{
    load_backup, restore_from_backup, save_backup, BackupRestoreOutcome, BackupRestoreRequest,
    RestoreError,
};
pub use scan::{scan_media, MediaCandidate, MediaKind};
pub use transaction::{
    copy_file_sparse, execute_plan, execute_plan_with_rollback_metadata, safe_write_bytes,
    write_boot_sector, BootSectorBackup, BootSectorType, BootSectorWriteRequest, DeviceType,
    FileCopyCheckpoint, GuardedWriteDevice, GuardedWriteRequest, RollbackMetadata,
    TransactionError, TransactionMode, TransactionOp, TransactionPlan, TransactionRecord,
};
