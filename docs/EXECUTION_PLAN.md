# Execution Plan

This plan is optimized for stability and consistency first, then speed.

## Milestone 1: Working MVP CLI (current)

Objective: produce a usable CLI with deterministic output and clear boundaries.

Scope:
- Host probe command
- Read-only media scan command
- Parity plan output

Definition of done:
- CLI can run `plan`, `probe`, and `scan` workflows
- Scan output is stable and sorted
- Basic tests exist for scan classification

Progress:
- Completed: `plan`, `probe`, `scan --path`, `scan --json`
- Completed: initial scan classification and deterministic ordering tests
- Completed: fixture-based parity test coverage for scan behavior
- Completed: typed CLI error taxonomy for probe/scan/json serialization boundaries
- Completed: `config-check` command and safe config load/validate defaults
- Completed: scan benchmark harness with criterion (`scan_bench`)
- Completed: CLI acceptance tests for missing path and permission-denied scan failures
- Completed: JSON schema/content snapshot-style integration test for scan output
- Completed: transaction execution foundation with dry-run/apply modes (`txn-demo`)
- Completed: rollback metadata persistence and injected-failure transaction tests
- Completed: Linux block-device adapter interfaces and CLI discovery command
- Completed: explicit write confirmation UX for transaction apply mode (`--confirm apply`)
- Completed: guarded write primitives (`safe_write_bytes`) with confirmation/capacity/device-type enforcement and CLI demo coverage
- Completed: GPT/MBR partition table discovery with typed partition model and CLI inspection command (`partitions`)
- Completed: writable device validation (`validate_writable_device`) with removable/mount/capacity checks and CLI command (`validate-device`)
- Completed: resumable sparse file copy primitive (`copy_file_sparse`) with per-chunk checkpoint metadata and CRC32 resume validation

## Milestone 2: Read-only parity foundation

Objective: model media/config behavior and parity states safely in `rv-core`.

Scope:
- Config file load/validate model
- Enhanced scan metadata model (size, timestamps, categorization)
- Fixture-driven parity tests

Definition of done:
- Known fixture sets produce expected deterministic output
- No platform-specific code leaks into `rv-core`

## Milestone 3: Controlled write operations

Objective: introduce mutating operations safely with guarded primitives and rollback support.

Scope:
- Dry-run mode for every mutating action (✓ complete)
- Transaction metadata + rollback behavior (✓ complete)
- Failure-injection tests (✓ complete)
- **Next: compatibility matrix automation and boot verification**
  - Safe bytes write to arbitrary device offset with capacity checks
  - USB/removable device validation and rejection of system drives
  - Boot sector write operations (MBR/VBR/GPT rewrite)
  - File copy with resume checkpoints and CRC validation
  - End-to-end candidate selection → device validation → dry-run → apply workflow

Definition of done:
- Rollback test suite passes (✓)
- Write actions are explicitly confirmed and traceable (✓)
- **New: write primitives suite passes with 20+ tests**
- **New: safe_write_bytes prevents writes to non-removable devices**
- **New: copy_file_sparse resumes after interruption with checkpoint + CRC validation**
- **New: end-to-end workflow acceptance test succeeds**

Progress note:
- End-to-end write workflow shipped as `write-disk` with device validation, dry-run/apply safety confirmation, and checkpoint-aware copy execution.
- Read-only firmware detection shipped with `detect_efi_firmware`/`list_efi_boot_entries` and CLI surface for BIOS vs UEFI inspection.
- Boot verification shipped as `verify_boot_device` plus `rv verify-boot` command with QEMU smoke checks, timeout-safe pass criteria, and JSON reporting.
- Secure Boot workflow documentation shipped in `docs/SECURE_BOOT.md` and linked from write command help text.
- Compatibility matrix CI pipeline shipped as GitHub Actions workflow with BIOS/UEFI/ARM64 matrix, JSON reporting, and device coverage validation.

Ready for Milestone 4: Boot-path compatibility, including RV-024 (boot verification) and RV-025 (rollback/restore).

Estimated effort: 5-7 PRs (RV-015 through RV-020)

## Milestone 4: Boot-path compatibility

Objective: reach practical parity for targeted environments with firmware/bootloader awareness.

Scope:
- **Partition table discovery** (MBR/GPT enumeration and parsing)
- **Writable device validation** (mounted check, removable flag, capacity)
- **UEFI/BIOS detection** (read /sys/firmware/efi for EFI boot state)
- **Bootloader verification** (post-write boot sequencing check via QEMU)
- **Documentation** (Secure Boot workflows, recovery procedures)
- Compatibility matrix execution and reporting
- Regression benchmark checks

Definition of done:
- Target matrix coverage reached for first release slice (BIOS x64, UEFI x64, ARM variants)
- Known limitations documented and reproducible
- Parity checklist at >= 80% for supported platforms

Estimated effort: 5-8 PRs (RV-021 through RV-025)

## Milestone 5: Production readiness and release

Objective: harden for real-world use, establish support and update processes.

Scope:
- Full CI/CD on GitHub Actions (VM matrix, real hardware lab placeholder)
- Error logging and structured observability
- User documentation and quickstart guides
- Release process and version management
- Rollback/restore workflows for end users

Definition of done:
- First candidate release (0.1.0) with strict compatibility notes
- CI matrix runs on every PR/push with artifact reporting
- Recovery procedures documented and tested

