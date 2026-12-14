# Issue Backlog

This backlog acts as the initial issue set before formal GitHub issue import.

## P0 (must do first)

- [x] RV-001: Implement deterministic read-only media scan command (`scan`) with sorted output
- [x] RV-002: Add scan classification tests (ISO/IMG/WIM and unsupported extensions)
- [x] RV-003: Add stable machine-readable output option (`--json`) for scan command
- [x] RV-004: Define error taxonomy for CLI and core boundaries

## P1 (next)

- [x] RV-005: Add config file load/validate with safe defaults
- [x] RV-006: Add fixture-based parity tests for scan behavior
- [x] RV-007: Add compatibility matrix doc and execution script
- [x] RV-008: Add benchmark harness for startup and scan paths
- [x] RV-013: Add path-not-found and permission-denied error acceptance tests for CLI scan
- [x] RV-014: Add JSON output schema snapshot tests for scan command

## P2 (follow-up)

- [x] RV-009: Introduce transaction model for mutating operations (dry-run first)
- [x] RV-010: Add rollback metadata and failure-injection tests
- [x] RV-011: Add Linux-specific adapter interfaces for block device discovery
- [x] RV-012: Design UX for explicit user confirmation before writes

## P3 (write operations & guarded primitives)

- [x] RV-015: Implement guarded block device write primitives (verify device, check capacity, enforce --confirm)
  - Acceptance: safe_write_bytes(device, offset, bytes, verify_before_write) succeeds for removable USB, rejects non-removable
  - Error cases: insufficient capacity, unsupported device type, missing confirmation flags
  - Tests: 5+ unit tests with mock block device, 1+ integration test with real device simulation
  
- [x] RV-016: Add partition table discovery and parsing (GPT/MBR enumeration)
  - Acceptance: list_partitions(device) returns Vec<Partition> with size, type, flags
  - Support: GPT (primary implementation), MBR (fallback/detection)
  - Tests: 4+ unit tests for table parsing, fixture-based partition layout tests
  
- [x] RV-017: Add writable device validation (removable, no mounted filesystems)
  - Acceptance: validate_writable_device(device) confirms not mounted, is removable, has capacity >= target_size
  - Platform adapter: check `/proc/mounts`, `/sys/block/{device}/removable`, `/sys/block/{device}/size`
  - Tests: 3+ unit tests for mount detection, 1+ integration test with mock /proc/mounts
  
- [x] RV-018: Implement boot sector write operations (MBR/VBR/GPT rewrite)
  - Acceptance: write_boot_sector(device, bootloader_bytes, mode=DryRun|Apply) with rollback support
  - Scope: MBR primary bootcode (446 bytes), GPT protective MBR (512 bytes), backup creation
  - Tests: 6+ unit tests (dry-run, apply, confirmation, size validation, non-removable rejection), 5 CLI integration tests
  - CLI: write-boot-sector command with --sector-type (mbr-bootcode|gpt-protective-mbr), --backup-output for rollback
  - Docs: VM_TESTING.md guide for QEMU validation and disk image testing
  
- [x] RV-019: Add file copy with resume and error recovery (for large ISO → device writes)
  - Acceptance: copy_file_sparse(source, device_offset, device, chunk_size, progress_fn) resumes on SIGTERM
  - Checkpointing: write resume marker to rollback metadata after each chunk
  - Tests: success path with 10MB+ file, interrupt/resume simulation, CRC32 validation on resume
  
- [x] RV-020: Design end-to-end candidate selection and write workflow
  - Flow: list candidates (scan) → select candidate (prompt or arg) → validate device safety → dry-run write plan → confirm → apply
  - UX: `write-disk --candidate <path> --device <path> [--device-offset <bytes>] [--chunk-size <bytes>]` with `--dry-run` and `--confirm write`
  - Tests: acceptance test for full workflow dry-run, permission-denied on non-removable device
  
- [x] RV-021: Add UEFI boot path support and detection logic
  - Acceptance: detect_efi_firmware() → EfiVars | BiosVars, list_efi_boot_entries() for manipulation
  - Adapter: parse `/sys/firmware/efi/efivars/` for EFI variable listing
  - Scope: read-only initially (no efibootmgr calls yet), detection and logging only
  - Tests: mock /sys/firmware/efi structure, EFI var parsing tests
  
- [x] RV-022: Document Secure Boot and compatibility expectations
  - Acceptance: docs/SECURE_BOOT.md explains workflow, limitations, workarounds
  - Content: pre-write checks (Secure Boot status), post-write verification, recovery procedures
  - Tests: 0 (documentation), but linked from --help text for write command

## P4 (ecosystem & compatibility)

- [x] RV-023: Add real hardware compatibility matrix execution (CI pipeline)
  - Acceptance: GitHub Actions workflow runs matrix on push, reports device compatibility table
  - Scope: qemu VMs (UEFI x64, BIOS x64, ARM), real device lab (when available)
  - Tests: matrix execution produces JSON artifact, CI validates non-zero device counts
  
- [x] RV-024: Add bootload verification (check boot sequence after write)
  - Acceptance: `verify_boot_device(device)` checks boot priority and performs QEMU smoke simulation with timeout handling
  - Scope: QEMU only (safe), real hardware manual testing only
  - Tests: mock boot-output analysis tests in `rv-platform` plus CLI integration tests with mock QEMU invocation and JSON boot status output
  
- [x] RV-025: Implement safe downgrade/restore from backup
  - Acceptance: rollback metadata used to restore original device state (partition table, bootloader)
  - Scope: restore from saved rollback.json, with --force protection
  - Tests: full rollback scenario from backup, partial rollback with corruption detection
  - Delivered: `restore_from_backup` in `rv-core::restore` and the `restore-boot-sector` CLI command. The backup records `expected_current_bytes` (what the write put there), so a restore first proves the device still holds that; a mismatch or a legacy backup without that field requires `--force`. Truncated, wrong-offset, and unknown-sector backups are rejected as corrupted. Tests cover full restore, mirrored restore + partition table survival, mismatch refusal, forced restore, dry-run, corruption cases, and JSON output.

## PR Intake Rules

- Require a single concern per PR.
- Require parity impact note.
- Require tests for behavior changes.
- Reject mixed refactor + feature PRs.
