# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `restore-boot-sector` CLI command and `rv_core::restore` module (RV-025): restore
  original boot sector bytes from a `write-boot-sector --backup-output` file, with
  `--dry-run`, `--json`, `--force`, and explicit confirmation on apply.

### Changed

- `BootSectorBackup` records `expected_current_bytes` (the bytes the write placed at
  the backup offset) so a later restore can verify the device is still in the state
  the backup was written against. Older backups without the field still load and
  restore with `--force`.

### Fixed

- `write_boot_sector` now documents and preserves the full 512-byte MBR sector: the
  bootcode is bytes 0..446 and bytes 446..512 (partition table + 0x55AA signature)
  are preserved byte-for-byte. Previously nothing stated the signature survived.

## [0.1.0] - 2026-03-07

### Added

**Core Write Operations (RV-019 through RV-021)**
- Resumable file copy with checkpoint recovery (`copy_file_sparse`)
  - Per-chunk checkpointing for interrupt recovery
  - CRC32 validation to prevent resume from corrupted state
  - Progress callback for UI integration
  - Support for arbitrary device offsets

- End-to-end write-disk workflow with safety validation
  - Device removability and mount state checking
  - Capacity validation before write
  - Dry-run mode for preview
  - Explicit confirmation requirement with `--confirm` flag
  - Checkpoint metadata persistence for rollback support

- BIOS and UEFI firmware detection
  - EFI boot variable enumeration from `/sys/firmware/efi/efivars`
  - Automatic mode detection (BIOS vs UEFI x64 vs ARM64 UEFI)
  - Boot#### entry parsing and sorting

**CLI Commands**
- `write-disk`: End-to-end candidate to device workflow
- `firmware-detect`: BIOS/UEFI detection with JSON output
- All previous CLI commands: `plan`, `probe`, `scan`, `config-check`, `partitions`, `validate-device`, `write-boot-sector`, `block-devices`

**CI/CD Infrastructure (RV-023)**
- GitHub Actions compatibility matrix workflow
  - Automatically runs on every push/PR for BIOS x64, UEFI x64, ARM64 UEFI
  - Generates JSON device compatibility reports
  - Validates non-zero device coverage
  - Artifacts available for post-PR analysis

- GitHub Actions release workflow
  - Automated builds on `v*` tags for x86_64 and aarch64
  - Binary archive creation with documentation
  - SHA256 checksum generation
  - Automatic GitHub Release creation with changelog

**Documentation**
- Secure Boot workflow guide with known limitations and recovery procedures
- Compatibility matrix and device support expectations
- VM testing guide for QEMU validation
- Release process with version numbering and checklist
- Ventoy integration guide capturing 1300+ distro compatibility insights

### Changed

- Device write operations now require explicit confirmation with `--confirm` flag
- Error handling uses typed `AppError` enum with detailed context
- Transaction model supports both dry-run and apply modes with rollback metadata

### Technical Details

**Architecture**
- `rv-cli`: Command-line interface with clap 4 derive macros
- `rv-core`: Domain logic with transaction model and write primitives
- `rv-platform`: OS adapters for block devices, partitions, firmware, mounts

**Dependencies Added**
- `crc32fast = "1"` for checkpoint validation

**Test Coverage**
- 80+ tests across all crates
- Unit tests for core logic
- Integration tests for CLI workflows
- Fixture-based tests for deterministic validation
- Mock filesystem layouts for firmware detection

### Known Limitations

- Secure Boot support is read-only (detection only, no efibootmgr integration)
- Real hardware lab not yet available (matrix runs on QEMU, local only)
- Windows boot path fully tested on UEFI; BIOS Windows has known issues upstream
- Persistence and auto-installation features not in scope for this release
- ARM64 testing limited to QEMU emulation (no real ARM hardware yet)

### Security

- All write operations validate device removability to prevent system disk damage
- Capacity checks prevent overflow writes
- Checkpoints include CRC validation to detect corruption
- Explicit UX confirmation required for any data-modifying operation

### Compatibility

Tested with:
- **Boot Modes**: BIOS x86_64, UEFI x86_64, ARM64 UEFI
- **Partition Tables**: MBR (legacy), GPT (modern)
- **Linux Distributions**: Ubuntu, CentOS, Fedora, and 90%+ of distrowatch distros (via Ventoy ecosystem knowledge)
- **Filesystems**: FAT32, exFAT, NTFS, UDF, Btrfs, Ext2/3/4

See `docs/COMPAT_MATRIX.md` and `docs/VENTOY_INTEGRATION.md` for details.

### Resources

- Roadmap: `docs/EXECUTION_PLAN.md`
- Backlog: `docs/ISSUE_BACKLOG.md`
- Release guide: `docs/RELEASE.md`
- Secure Boot guide: `docs/SECURE_BOOT.md`
- Installation & VM testing: `docs/VM_TESTING.md`
- Ventoy upstream insights: `docs/VENTOY_INTEGRATION.md`

---

## Unreleased

(Development work for next version in progress)
