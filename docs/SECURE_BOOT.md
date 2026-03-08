# Secure Boot Workflow

This document covers current Secure Boot expectations for rs-ventoy write workflows.

## Scope

- Current implementation is read-safe and write-guarded, but does not yet provide full signed boot chain management.
- Use this guide before and after any write operation that targets boot media.
- Commands in scope:
  - `write-boot-sector`
  - `write-disk`

## Pre-write Checks

1. Confirm firmware mode:
   - `cargo run -p rv-cli -- firmware-detect`
2. If running in UEFI mode with Secure Boot enabled, verify your payloads are signed and trusted by platform keys.
3. Validate target device safety:
   - `cargo run -p rv-cli -- validate-device --device /dev/sdX --target-size-bytes <bytes>`
4. Run a dry-run first:
   - `cargo run -p rv-cli -- write-disk --candidate /path/image.iso --device /dev/sdX --dry-run`

## Known Limitations

- No automatic key enrollment (`PK`, `KEK`, `db`, `dbx`) management.
- No signature generation or shim/grub signing pipeline in this repository yet.
- No direct `efibootmgr` mutation in current roadmap stage.
- Platform-specific Secure Boot failure diagnostics are still minimal.

## Workarounds

- Use signed bootloader/media artifacts produced by a trusted external signing process.
- Test bootability in QEMU/OVMF before touching physical devices.
- Keep backup metadata and original boot sector snapshots when using `write-boot-sector --apply`.
- Prefer dry-run and explicit confirmation steps for every write path.

## Post-write Verification

1. Re-check firmware visibility:
   - `cargo run -p rv-cli -- firmware-detect --json`
2. Validate medium structure and expected files.
3. Boot-test in VM when possible before hardware deployment.
4. Record firmware mode, media hash, and command arguments used for traceability.

## Recovery Procedures

If boot fails after write:

1. Restore prior boot sector from saved backup metadata if available.
2. Rebuild media and retry with dry-run first.
3. Disable Secure Boot temporarily only for diagnosis, then re-enable after remediation.
4. Capture firmware logs and exact command history for triage.

## Compatibility Expectations (Current)

- BIOS systems: generally less affected by Secure Boot constraints.
- UEFI systems without Secure Boot: expected to be easier to validate in current phase.
- UEFI systems with Secure Boot enabled: supported only when signed/trusted boot chain artifacts are supplied externally.

## Planned Improvements

- Automated Secure Boot compatibility checks before apply mode.
- Better diagnostics for signature/trust chain failures.
- Expanded documentation tied to compatibility matrix execution.
