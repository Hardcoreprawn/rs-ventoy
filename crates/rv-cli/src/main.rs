use clap::{Parser, Subcommand};
use rv_core::{
    baseline_parity_items, copy_file_sparse, execute_plan_with_rollback_metadata,
    generate_grub_menu_for_root, generate_grub_menu_for_root_with_config, list_partitions,
    load_backup, load_boot_menu_config, load_config_or_default, restore_from_backup,
    safe_write_bytes, scan_media, write_boot_sector, write_grub_menu, BackupRestoreOutcome,
    BackupRestoreRequest, BootSectorType, BootSectorWriteRequest, DeviceType, GuardedWriteDevice,
    GuardedWriteRequest, MediaCandidate, MediaKind, PartitionTableKind, RewriteConfig,
    TransactionMode, TransactionOp, TransactionPlan,
};
use serde::Serialize;
use std::path::{Path, PathBuf};

mod error;
use error::AppError;

#[derive(Debug, Parser)]
#[command(name = "rv")]
#[command(about = "rs-ventoy CLI scaffold", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Clone, clap::ValueEnum)]
enum BootSectorTypeArg {
    #[value(name = "mbr-bootcode")]
    MbrBootcode,
    #[value(name = "gpt-protective-mbr")]
    GptProtectiveMbr,
}

#[derive(Debug, Subcommand)]
enum Commands {
    Plan,
    Probe,
    FirmwareDetect {
        #[arg(long, default_value_t = false)]
        json: bool,
        #[arg(long, hide = true, default_value = "/sys/firmware/efi")]
        firmware_root: PathBuf,
    },
    VerifyBoot {
        #[arg(long)]
        device: PathBuf,
        #[arg(long, default_value_t = 8)]
        timeout_seconds: u64,
        #[arg(long, default_value_t = false)]
        json: bool,
        #[arg(long, hide = true, default_value = "qemu-system-x86_64")]
        qemu_binary: String,
    },
    BlockDevices {
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    Partitions {
        #[arg(long)]
        device: PathBuf,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    ValidateDevice {
        #[arg(long)]
        device: PathBuf,
        #[arg(long)]
        target_size_bytes: u64,
        #[arg(long, default_value_t = false)]
        json: bool,
        #[arg(long, hide = true, default_value = "/sys/block")]
        sys_block_root: PathBuf,
        #[arg(long, hide = true, default_value = "/proc/mounts")]
        proc_mounts: PathBuf,
    },
    ConfigCheck {
        #[arg(long, default_value = "rv-config.json")]
        path: PathBuf,
    },
    Scan {
        #[arg(long, default_value = ".")]
        path: PathBuf,
        #[arg(long, default_value_t = false)]
        json: bool,
    },
    BuildBootMenu {
        #[arg(long, default_value = ".")]
        media_root: PathBuf,
        #[arg(long)]
        output: PathBuf,
        #[arg(long)]
        profile_config: Option<PathBuf>,
    },
    TxnDemo {
        #[arg(long)]
        root: PathBuf,
        #[arg(long, default_value_t = true, conflicts_with = "apply")]
        dry_run: bool,
        #[arg(long, default_value_t = false)]
        apply: bool,
        #[arg(long)]
        confirm: Option<String>,
    },
    GuardedWriteDemo {
        #[arg(long)]
        device: PathBuf,
        #[arg(long)]
        size_bytes: u64,
        #[arg(long, default_value_t = false)]
        removable: bool,
        #[arg(long, default_value_t = 0)]
        offset: u64,
        #[arg(long, default_value = "rv")]
        data: String,
        #[arg(long, default_value_t = true, conflicts_with = "apply")]
        dry_run: bool,
        #[arg(long, default_value_t = false)]
        apply: bool,
        #[arg(long, default_value_t = false)]
        verify_before_write: bool,
        #[arg(long)]
        confirm: Option<String>,
    },
    /// Write boot sector bytes with safety checks.
    /// See docs/SECURE_BOOT.md for Secure Boot compatibility notes and recovery steps.
    WriteBootSector {
        #[arg(long)]
        device: PathBuf,
        #[arg(long)]
        size_bytes: u64,
        #[arg(long, default_value_t = false)]
        removable: bool,
        #[arg(long)]
        bootloader_file: PathBuf,
        #[arg(long, value_enum, default_value = "mbr-bootcode")]
        sector_type: BootSectorTypeArg,
        #[arg(long, default_value_t = true)]
        backup_original: bool,
        #[arg(long, default_value_t = true, conflicts_with = "apply")]
        dry_run: bool,
        #[arg(long, default_value_t = false)]
        apply: bool,
        #[arg(long)]
        confirm: Option<String>,
        #[arg(long, hide = true)]
        backup_output: Option<PathBuf>,
    },
    /// Restore the original boot sector bytes from a backup written by `write-boot-sector`.
    /// Requires `--force` when the device no longer matches the bytes the backup overwrote.
    RestoreBootSector {
        #[arg(long)]
        device: PathBuf,
        #[arg(long)]
        size_bytes: u64,
        #[arg(long, default_value_t = false)]
        removable: bool,
        #[arg(long)]
        backup_file: PathBuf,
        #[arg(long, default_value_t = false)]
        json: bool,
        #[arg(long, default_value_t = false)]
        force: bool,
        #[arg(long, default_value_t = true, conflicts_with = "apply")]
        dry_run: bool,
        #[arg(long, default_value_t = false)]
        apply: bool,
        #[arg(long)]
        confirm: Option<String>,
    },
    /// Copy a candidate image to a target device using guarded workflow checks.
    /// See docs/SECURE_BOOT.md for Secure Boot verification and recovery guidance.
    WriteDisk {
        #[arg(long)]
        candidate: PathBuf,
        #[arg(long)]
        device: PathBuf,
        #[arg(long, default_value_t = 0)]
        device_offset: u64,
        #[arg(long, default_value_t = 1024 * 1024)]
        chunk_size: usize,
        #[arg(long)]
        rollback_metadata: Option<PathBuf>,
        #[arg(long, default_value_t = true, conflicts_with = "apply")]
        dry_run: bool,
        #[arg(long, default_value_t = false)]
        apply: bool,
        #[arg(long)]
        confirm: Option<String>,
        #[arg(long, hide = true, default_value = "/sys/block")]
        sys_block_root: PathBuf,
        #[arg(long, hide = true, default_value = "/proc/mounts")]
        proc_mounts: PathBuf,
    },
}

#[derive(Debug, Serialize)]
struct ScanJsonItem {
    kind: String,
    size_bytes: u64,
    path: String,
}

#[derive(Debug, Serialize)]
struct ScanJsonOutput {
    scan_root: String,
    candidates: Vec<ScanJsonItem>,
}

#[derive(Debug, Serialize)]
struct BlockDeviceJsonItem {
    name: String,
    path: String,
    removable: bool,
    size_bytes: u64,
}

#[derive(Debug, Serialize)]
struct PartitionJsonItem {
    index: u32,
    start_lba: u64,
    end_lba: u64,
    size_bytes: u64,
    partition_type: String,
    bootable: bool,
    flags: Vec<String>,
    name: Option<String>,
    table_kind: String,
}

#[derive(Debug, Serialize)]
struct DeviceValidationJson {
    device: String,
    block_device: String,
    removable: bool,
    size_bytes: u64,
    target_size_bytes: u64,
    mounted: bool,
    mount_points: Vec<String>,
    is_valid: bool,
    reasons: Vec<String>,
}

#[derive(Debug, Serialize)]
struct FirmwareBootEntryJson {
    variable: String,
    boot_number: String,
    guid: String,
    path: String,
    data_size_bytes: u64,
}

#[derive(Debug, Serialize)]
struct FirmwareDetectJson {
    mode: String,
    efivars_path: Option<String>,
    boot_entries: Vec<FirmwareBootEntryJson>,
}

#[derive(Debug, Serialize)]
struct BootVerifyJson {
    device: String,
    qemu_binary: String,
    timeout_seconds: u64,
    command: Vec<String>,
    exit_code: Option<i32>,
    timed_out: bool,
    marker_detected: bool,
    markers_found: Vec<String>,
    log_path: Option<String>,
    log_excerpt: String,
    success: bool,
}

fn media_kind_label(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Iso => "iso",
        MediaKind::Img => "img",
        MediaKind::Wim => "wim",
        MediaKind::Unknown => "unknown",
    }
}

fn partition_table_kind_label(kind: PartitionTableKind) -> &'static str {
    match kind {
        PartitionTableKind::Mbr => "mbr",
        PartitionTableKind::Gpt => "gpt",
    }
}

fn print_scan_text(path: &Path, results: &[MediaCandidate]) {
    println!("scan_root={} candidates={}", path.display(), results.len());
    for candidate in results {
        println!(
            "- kind={} size_bytes={} path={}",
            media_kind_label(candidate.kind),
            candidate.size_bytes,
            candidate.path.display()
        );
    }
}

fn print_scan_json(path: &Path, results: &[MediaCandidate]) -> Result<(), AppError> {
    let output = ScanJsonOutput {
        scan_root: path.display().to_string(),
        candidates: results
            .iter()
            .map(|item| ScanJsonItem {
                kind: media_kind_label(item.kind).to_string(),
                size_bytes: item.size_bytes,
                path: item.path.display().to_string(),
            })
            .collect(),
    };

    let serialized = serde_json::to_string_pretty(&output)
        .map_err(|source| AppError::SerializeScanJson { source })?;
    println!("{serialized}");
    Ok(())
}

fn run() -> Result<(), AppError> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Plan => {
            let cfg = RewriteConfig::default();
            println!(
                "stable_mode={} scan_timeout_ms={} max_parallel_scans={}",
                cfg.stable_mode, cfg.scan_timeout_ms, cfg.max_parallel_scans
            );
            for item in baseline_parity_items() {
                println!("- [{:?}] {}", item.status, item.capability);
            }
        }
        Commands::Probe => {
            let probe =
                rv_platform::probe().map_err(|source| AppError::PlatformProbe { source })?;
            println!("os={} arch={}", probe.os, probe.arch);
        }
        Commands::FirmwareDetect {
            json,
            firmware_root,
        } => {
            let detected = rv_platform::detect_efi_firmware_from_root(&firmware_root)
                .map_err(|source| AppError::FirmwareDetection { source })?;

            if json {
                let payload = match detected {
                    rv_platform::FirmwareVars::EfiVars {
                        efivars_path,
                        boot_entries,
                    } => FirmwareDetectJson {
                        mode: "uefi".to_string(),
                        efivars_path: Some(efivars_path.display().to_string()),
                        boot_entries: boot_entries
                            .into_iter()
                            .map(|entry| FirmwareBootEntryJson {
                                variable: entry.variable,
                                boot_number: entry.boot_number,
                                guid: entry.guid,
                                path: entry.path.display().to_string(),
                                data_size_bytes: entry.data_size_bytes,
                            })
                            .collect(),
                    },
                    rv_platform::FirmwareVars::BiosVars => FirmwareDetectJson {
                        mode: "bios".to_string(),
                        efivars_path: None,
                        boot_entries: Vec::new(),
                    },
                };
                let serialized = serde_json::to_string_pretty(&payload)
                    .map_err(|source| AppError::SerializeScanJson { source })?;
                println!("{serialized}");
            } else {
                match detected {
                    rv_platform::FirmwareVars::EfiVars {
                        efivars_path,
                        boot_entries,
                    } => {
                        println!(
                            "firmware_mode=uefi efivars_path={} boot_entries={}",
                            efivars_path.display(),
                            boot_entries.len()
                        );
                        for entry in boot_entries {
                            println!(
                                "- variable={} boot_number={} guid={} size_bytes={} path={}",
                                entry.variable,
                                entry.boot_number,
                                entry.guid,
                                entry.data_size_bytes,
                                entry.path.display()
                            );
                        }
                    }
                    rv_platform::FirmwareVars::BiosVars => {
                        println!("firmware_mode=bios boot_entries=0");
                    }
                }
            }
        }
        Commands::VerifyBoot {
            device,
            timeout_seconds,
            json,
            qemu_binary,
        } => {
            let result = rv_platform::verify_boot_device(&device, &qemu_binary, timeout_seconds)
                .map_err(|source| AppError::BootVerification { source })?;
            let markers_joined = result.markers_found.join(",");

            if json {
                let payload = BootVerifyJson {
                    device: result.device.display().to_string(),
                    qemu_binary: result.qemu_binary,
                    timeout_seconds: result.timeout_seconds,
                    command: result.command,
                    exit_code: result.exit_code,
                    timed_out: result.timed_out,
                    marker_detected: result.marker_detected,
                    markers_found: result.markers_found.clone(),
                    log_path: result.log_path.map(|p| p.display().to_string()),
                    log_excerpt: result.log_excerpt,
                    success: result.success,
                };
                let serialized = serde_json::to_string_pretty(&payload)
                    .map_err(|source| AppError::SerializeScanJson { source })?;
                println!("{serialized}");
            } else {
                println!(
                    "boot_verify device={} success={} timed_out={} marker_detected={} exit_code={} qemu={} timeout_seconds={}",
                    result.device.display(),
                    result.success,
                    result.timed_out,
                    result.marker_detected,
                    result
                        .exit_code
                        .map(|code| code.to_string())
                        .unwrap_or_else(|| "none".to_string()),
                    result.qemu_binary,
                    result.timeout_seconds
                );
                if !result.markers_found.is_empty() {
                    println!("markers={}", result.markers_found.join(","));
                }
                if !result.log_excerpt.trim().is_empty() {
                    println!("log_excerpt={}", result.log_excerpt.replace('\n', " | "));
                }
            }

            if !result.success {
                return Err(AppError::WriteBootSector {
                    message: format!(
                        "boot verification failed for {} (exit_code={:?}, markers_found={})",
                        result.device.display(),
                        result.exit_code,
                        markers_joined
                    ),
                });
            }
        }
        Commands::BlockDevices { json } => {
            let devices = rv_platform::list_block_devices()
                .map_err(|source| AppError::BlockDevices { source })?;

            if json {
                let payload: Vec<BlockDeviceJsonItem> = devices
                    .iter()
                    .map(|device| BlockDeviceJsonItem {
                        name: device.name.clone(),
                        path: device.path.display().to_string(),
                        removable: device.removable,
                        size_bytes: device.size_bytes,
                    })
                    .collect();
                let serialized = serde_json::to_string_pretty(&payload)
                    .map_err(|source| AppError::SerializeScanJson { source })?;
                println!("{serialized}");
            } else {
                println!("devices={}", devices.len());
                for device in devices {
                    println!(
                        "- name={} path={} removable={} size_bytes={}",
                        device.name,
                        device.path.display(),
                        device.removable,
                        device.size_bytes
                    );
                }
            }
        }
        Commands::Partitions { device, json } => {
            let partitions =
                list_partitions(&device).map_err(|source| AppError::Partitions { source })?;

            if json {
                let payload: Vec<PartitionJsonItem> = partitions
                    .iter()
                    .map(|partition| PartitionJsonItem {
                        index: partition.index,
                        start_lba: partition.start_lba,
                        end_lba: partition.end_lba,
                        size_bytes: partition.size_bytes,
                        partition_type: partition.partition_type.clone(),
                        bootable: partition.bootable,
                        flags: partition.flags.clone(),
                        name: partition.name.clone(),
                        table_kind: partition_table_kind_label(partition.table_kind).to_string(),
                    })
                    .collect();
                let serialized = serde_json::to_string_pretty(&payload)
                    .map_err(|source| AppError::SerializeScanJson { source })?;
                println!("{serialized}");
            } else {
                println!(
                    "device={} partitions={}",
                    device.display(),
                    partitions.len()
                );
                for partition in partitions {
                    println!(
                        "- index={} type={} table={} start_lba={} end_lba={} size_bytes={} bootable={} name={}",
                        partition.index,
                        partition.partition_type,
                        partition_table_kind_label(partition.table_kind),
                        partition.start_lba,
                        partition.end_lba,
                        partition.size_bytes,
                        partition.bootable,
                        partition.name.unwrap_or_else(|| "none".to_string())
                    );
                }
            }
        }
        Commands::ValidateDevice {
            device,
            target_size_bytes,
            json,
            sys_block_root,
            proc_mounts,
        } => {
            let result = rv_platform::validate_writable_device_from_roots(
                &device,
                target_size_bytes,
                &sys_block_root,
                &proc_mounts,
            )
            .map_err(|source| AppError::ValidateDevice { source })?;

            if json {
                let payload = DeviceValidationJson {
                    device: result.device.display().to_string(),
                    block_device: result.block_device,
                    removable: result.removable,
                    size_bytes: result.size_bytes,
                    target_size_bytes: result.target_size_bytes,
                    mounted: result.mounted,
                    mount_points: result.mount_points,
                    is_valid: result.is_valid,
                    reasons: result.reasons,
                };
                let serialized = serde_json::to_string_pretty(&payload)
                    .map_err(|source| AppError::SerializeScanJson { source })?;
                println!("{serialized}");
            } else {
                println!(
                    "device={} block_device={} valid={} removable={} mounted={} size_bytes={} target_size_bytes={}",
                    result.device.display(),
                    result.block_device,
                    result.is_valid,
                    result.removable,
                    result.mounted,
                    result.size_bytes,
                    result.target_size_bytes
                );
                if !result.mount_points.is_empty() {
                    println!("mount_points={}", result.mount_points.join(","));
                }
                for reason in result.reasons {
                    println!("- reason={reason}");
                }
            }
        }
        Commands::ConfigCheck { path } => {
            let cfg =
                load_config_or_default(&path).map_err(|source| AppError::Config { source })?;
            println!(
                "config_path={} stable_mode={} scan_timeout_ms={} max_parallel_scans={}",
                path.display(),
                cfg.stable_mode,
                cfg.scan_timeout_ms,
                cfg.max_parallel_scans
            );
        }
        Commands::Scan { path, json } => {
            if !path.exists() {
                return Err(AppError::ScanPathNotFound { path });
            }

            let results = scan_media(&path).map_err(|source| AppError::ScanFailed {
                path: path.clone(),
                source,
            })?;

            if json {
                print_scan_json(&path, &results)?;
            } else {
                print_scan_text(&path, &results);
            }
        }
        Commands::BuildBootMenu {
            media_root,
            output,
            profile_config,
        } => {
            if !media_root.exists() {
                return Err(AppError::ScanPathNotFound { path: media_root });
            }

            let resolved_profile_config = profile_config.clone().or_else(|| {
                let default_path = PathBuf::from("config/boot-menu-profiles.json");
                if default_path.exists() {
                    Some(default_path)
                } else {
                    None
                }
            });

            let menu = if let Some(config_path) = resolved_profile_config.as_ref() {
                let config = load_boot_menu_config(config_path)
                    .map_err(|source| AppError::BootMenuConfig { source })?;
                generate_grub_menu_for_root_with_config(&media_root, &config)
                    .map_err(|source| AppError::BootMenuGenerate { source })?
            } else {
                generate_grub_menu_for_root(&media_root)
                    .map_err(|source| AppError::BootMenuGenerate { source })?
            };

            write_grub_menu(&output, &menu).map_err(|source| AppError::BootMenuWrite {
                path: output.clone(),
                source,
            })?;

            let candidates = scan_media(&media_root).map_err(|source| AppError::ScanFailed {
                path: media_root.clone(),
                source,
            })?;

            println!(
                "boot_menu_generated media_root={} output={} entries={} profile_config={}",
                media_root.display(),
                output.display(),
                candidates.len(),
                resolved_profile_config
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "default".to_string())
            );
        }
        Commands::TxnDemo {
            root,
            dry_run: _,
            apply,
            confirm,
        } => {
            if apply && confirm.as_deref() != Some("apply") {
                return Err(AppError::ConfirmationRequired {
                    action: "txn-demo apply",
                    expected: "--confirm apply",
                });
            }

            let mode = if apply {
                TransactionMode::Apply
            } else {
                TransactionMode::DryRun
            };

            let state_dir = root.join("rv-state");
            let state_file = state_dir.join("state.json");
            let rollback_file = state_dir.join("rollback.json");
            let plan = TransactionPlan {
                name: "txn-demo".to_string(),
                operations: vec![
                    TransactionOp::CreateDir {
                        path: state_dir.clone(),
                    },
                    TransactionOp::WriteFile {
                        path: state_file,
                        content: br#"{"phase":"foundation","status":"ok"}"#.to_vec(),
                    },
                ],
            };

            let records = execute_plan_with_rollback_metadata(
                &plan,
                mode,
                Some(rollback_file.as_path()),
                None,
            )
            .map_err(|source| AppError::Transaction { source })?;

            println!(
                "transaction={} mode={:?} operations={} rollback_metadata={}",
                plan.name,
                mode,
                records.len(),
                rollback_file.display()
            );
            for record in records {
                println!(
                    "- op={} path={} applied={} rollback_hint={}",
                    record.operation,
                    record.path.display(),
                    record.applied,
                    record.rollback_hint.unwrap_or_else(|| "none".to_string())
                );
            }
        }
        Commands::GuardedWriteDemo {
            device,
            size_bytes,
            removable,
            offset,
            data,
            dry_run: _,
            apply,
            verify_before_write,
            confirm,
        } => {
            if apply && confirm.as_deref() != Some("write") {
                return Err(AppError::ConfirmationRequired {
                    action: "guarded-write-demo apply",
                    expected: "--confirm write",
                });
            }

            let mode = if apply {
                TransactionMode::Apply
            } else {
                TransactionMode::DryRun
            };

            let request = GuardedWriteRequest {
                device: GuardedWriteDevice {
                    path: device.clone(),
                    removable,
                    size_bytes,
                    device_type: DeviceType::Block,
                },
                offset_bytes: offset,
                bytes: data.into_bytes(),
                verify_before_write,
                require_confirmation: apply,
                confirmed: confirm.as_deref() == Some("write"),
                mode,
            };

            let record =
                safe_write_bytes(&request).map_err(|source| AppError::GuardedWrite { source })?;

            println!(
                "guarded_write path={} mode={:?} applied={} offset={} bytes={} verify_before_write={}",
                device.display(),
                mode,
                record.applied,
                offset,
                request.bytes.len(),
                verify_before_write
            );
        }
        Commands::WriteBootSector {
            device,
            size_bytes,
            removable,
            bootloader_file,
            sector_type,
            backup_original,
            dry_run: _,
            apply,
            confirm,
            backup_output,
        } => {
            if apply && confirm.as_deref() != Some("write-boot-sector") {
                return Err(AppError::ConfirmationRequired {
                    action: "write-boot-sector apply",
                    expected: "--confirm write-boot-sector",
                });
            }

            let mode = if apply {
                TransactionMode::Apply
            } else {
                TransactionMode::DryRun
            };

            let bootloader_bytes =
                std::fs::read(&bootloader_file).map_err(|_| AppError::WriteBootSector {
                    message: format!(
                        "failed to read bootloader file: {}",
                        bootloader_file.display()
                    ),
                })?;

            let sector_type_enum = match sector_type {
                BootSectorTypeArg::MbrBootcode => BootSectorType::MbrBootcode,
                BootSectorTypeArg::GptProtectiveMbr => BootSectorType::GptProtectiveMbr,
            };

            let request = BootSectorWriteRequest {
                device: GuardedWriteDevice {
                    path: device.clone(),
                    removable,
                    size_bytes,
                    device_type: DeviceType::Block,
                },
                bootloader_bytes,
                sector_type: sector_type_enum,
                backup_original: backup_original && apply,
                require_confirmation: apply,
                confirmed: confirm.as_deref() == Some("write-boot-sector"),
                mode,
            };

            let (record, backup) =
                write_boot_sector(&request).map_err(|source| AppError::Transaction { source })?;

            println!(
                "boot_sector_write path={} sector_type={:?} mode={:?} applied={} backup_created={}",
                device.display(),
                request.sector_type,
                mode,
                record.applied,
                backup.is_some()
            );

            if let Some(backup_data) = backup {
                if let Some(backup_path) = backup_output {
                    let serialized = serde_json::to_vec_pretty(&backup_data).map_err(|_| {
                        AppError::WriteBootSector {
                            message: "failed to serialize backup data".to_string(),
                        }
                    })?;
                    std::fs::write(&backup_path, serialized).map_err(|_| {
                        AppError::WriteBootSector {
                            message: format!(
                                "failed to write backup file: {}",
                                backup_path.display()
                            ),
                        }
                    })?;
                    println!("backup_file={}", backup_path.display());
                }
                println!(
                    "backup: device={} sector_type={} offset={} original_bytes={}",
                    backup_data.device_path,
                    backup_data.sector_type,
                    backup_data.offset_bytes,
                    backup_data.original_bytes.len()
                );
            }
        }
        Commands::RestoreBootSector {
            device,
            size_bytes,
            removable,
            backup_file,
            json,
            force,
            dry_run: _,
            apply,
            confirm,
        } => {
            if apply && confirm.as_deref() != Some("restore-boot-sector") {
                return Err(AppError::ConfirmationRequired {
                    action: "restore-boot-sector apply",
                    expected: "--confirm restore-boot-sector",
                });
            }

            let mode = if apply {
                TransactionMode::Apply
            } else {
                TransactionMode::DryRun
            };

            let backup =
                load_backup(&backup_file).map_err(|source| AppError::Restore { source })?;

            let request = BackupRestoreRequest {
                backup,
                device: GuardedWriteDevice {
                    path: device.clone(),
                    removable,
                    size_bytes,
                    device_type: DeviceType::Block,
                },
                force,
                require_confirmation: apply,
                confirmed: confirm.as_deref() == Some("restore-boot-sector"),
                mode,
            };

            let outcome: BackupRestoreOutcome =
                restore_from_backup(&request).map_err(|source| AppError::Restore { source })?;

            if json {
                let serialized = serde_json::to_string_pretty(&outcome)
                    .map_err(|source| AppError::SerializeScanJson { source })?;
                println!("{serialized}");
            } else {
                println!(
                    "backup_restore device={} sector_type={} offset={} restored_bytes={} mode={:?} applied={} forced={}",
                    outcome.device_path,
                    outcome.sector_type,
                    outcome.offset_bytes,
                    outcome.restored_bytes,
                    mode,
                    outcome.applied,
                    outcome.forced
                );
            }
        }
        Commands::WriteDisk {
            candidate,
            device,
            device_offset,
            chunk_size,
            rollback_metadata,
            dry_run: _,
            apply,
            confirm,
            sys_block_root,
            proc_mounts,
        } => {
            if !candidate.exists() {
                return Err(AppError::ScanPathNotFound { path: candidate });
            }

            if apply && confirm.as_deref() != Some("write") {
                return Err(AppError::ConfirmationRequired {
                    action: "write-disk apply",
                    expected: "--confirm write",
                });
            }

            let source_size = std::fs::metadata(&candidate)
                .map_err(|source| AppError::ScanFailed {
                    path: candidate.clone(),
                    source,
                })?
                .len();

            let validation = rv_platform::validate_writable_device_from_roots(
                &device,
                source_size,
                &sys_block_root,
                &proc_mounts,
            )
            .map_err(|source| AppError::ValidateDevice { source })?;

            if !validation.is_valid {
                return Err(AppError::WriteDiskInvalidDevice {
                    device,
                    reasons: validation.reasons.join(", "),
                });
            }

            let mode = if apply {
                TransactionMode::Apply
            } else {
                TransactionMode::DryRun
            };

            let guarded_device = GuardedWriteDevice {
                path: validation.device.clone(),
                removable: validation.removable,
                size_bytes: validation.size_bytes,
                device_type: DeviceType::Block,
            };

            let mut final_progress = 0_u64;
            let record = copy_file_sparse(
                &candidate,
                device_offset,
                &guarded_device,
                chunk_size,
                rollback_metadata.as_deref(),
                mode,
                |copied, _total| {
                    final_progress = copied;
                    true
                },
            )
            .map_err(|source| AppError::Transaction { source })?;

            println!(
                "workflow=write-disk candidate={} device={} mode={:?} applied={} source_size_bytes={} copied_bytes={} offset={} chunk_size={} checkpoint={}",
                candidate.display(),
                validation.device.display(),
                mode,
                record.applied,
                source_size,
                final_progress,
                device_offset,
                chunk_size,
                rollback_metadata
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "none".to_string())
            );
        }
    }

    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
