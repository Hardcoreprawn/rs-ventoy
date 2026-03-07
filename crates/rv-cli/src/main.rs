use clap::{Parser, Subcommand};
use rv_core::{
    baseline_parity_items, execute_plan_with_rollback_metadata, generate_grub_menu_for_root,
    generate_grub_menu_for_root_with_config, list_partitions, load_boot_menu_config,
    load_config_or_default, safe_write_bytes, scan_media, write_boot_sector, write_grub_menu,
    BootSectorType, BootSectorWriteRequest, DeviceType, GuardedWriteDevice, GuardedWriteRequest,
    MediaCandidate, MediaKind, PartitionTableKind, RewriteConfig, TransactionMode, TransactionOp,
    TransactionPlan,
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
    }

    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
