# rs-ventoy

A Rust-first rewrite strategy inspired by Ventoy, focused on speed, stability, and predictable behavior.

## Current status

Foundation phase:
- Rust workspace and crate boundaries
- Roadmap, backlog, and architecture docs
- CI baseline for formatting, linting, and tests
- MVP CLI commands: `plan`, `probe`, `firmware-detect`, `block-devices`, `partitions`, `validate-device`, `config-check`, `scan`, `scan --json`, `write-boot-sector`, `write-disk`
- Boot verification command: `verify-boot` with QEMU smoke checks and JSON reporting
- Guarded write primitives with safety checks (removable device, capacity validation, explicit confirmation)
- Boot sector write operations (MBR bootcode, GPT protective MBR) with backup/rollback support
- Backup restore command: `restore-boot-sector` with `--force`, correlation check, and JSON reporting
- Matrix script and full local quality gates passing
- VM testing guide for QEMU validation

## Goals

1. Stable and consistent behavior across supported environments.
2. Strong safety guarantees through Rust ownership and typed boundaries.
3. Measurable performance targets for startup and scan operations.

## Workspace

- `crates/rv-cli`: command-line interface
- `crates/rv-core`: core domain logic and rewrite-safe abstractions
- `crates/rv-platform`: OS/platform adapters (disk, filesystem, low-level calls)

## Quick start

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run -p rv-cli -- plan
cargo run -p rv-cli -- probe
cargo run -p rv-cli -- firmware-detect
cargo run -p rv-cli -- firmware-detect --json
cargo run -p rv-cli -- verify-boot --device /tmp/disk.img --timeout-seconds 8
cargo run -p rv-cli -- verify-boot --device /tmp/disk.img --timeout-seconds 8 --json
cargo run -p rv-cli -- block-devices
cargo run -p rv-cli -- block-devices --json
cargo run -p rv-cli -- partitions --device /tmp/disk.img
cargo run -p rv-cli -- partitions --device /tmp/disk.img --json
cargo run -p rv-cli -- validate-device --device /dev/sdb --target-size-bytes 1073741824
cargo run -p rv-cli -- validate-device --device /dev/sdb --target-size-bytes 1073741824 --json
cargo run -p rv-cli -- config-check --path rv-config.json
cargo run -p rv-cli -- scan --path .
cargo run -p rv-cli -- scan --path . --json
./scripts/prepare-media-sandbox.sh --placeholders --media-root /tmp/rv-media-dev --profile-config config/boot-menu-profiles.json
cargo run -p rv-cli -- build-boot-menu --media-root /tmp/media --output /tmp/usb/boot/grub/grub.cfg --profile-config config/boot-menu-profiles.json
cargo run -p rv-cli -- txn-demo --root /tmp/rv-demo --dry-run
cargo run -p rv-cli -- txn-demo --root /tmp/rv-demo --apply --confirm apply
cargo run -p rv-cli -- write-boot-sector --device /tmp/disk.img --size-bytes 1048576 --removable --bootloader-file bootloader.bin --sector-type mbr-bootcode --dry-run
cargo run -p rv-cli -- write-boot-sector --device /tmp/disk.img --size-bytes 1048576 --removable --bootloader-file bootloader.bin --sector-type mbr-bootcode --apply --confirm write-boot-sector --backup-output backup.json
cargo run -p rv-cli -- restore-boot-sector --device /tmp/disk.img --size-bytes 1048576 --removable --backup-file backup.json --dry-run
cargo run -p rv-cli -- restore-boot-sector --device /tmp/disk.img --size-bytes 1048576 --removable --backup-file backup.json --apply --confirm restore-boot-sector
cargo run -p rv-cli -- write-disk --candidate /tmp/media.iso --device /dev/sdb --dry-run
cargo run -p rv-cli -- write-disk --candidate /tmp/media.iso --device /dev/sdb --apply --confirm write --rollback-metadata /tmp/rv-state/copy-checkpoint.json
```

`txn-demo` writes rollback metadata to `rv-state/rollback.json` for both dry-run and apply modes.
`txn-demo --apply` requires explicit confirmation via `--confirm apply`.
`partitions` reads MBR/GPT partition entries from the provided device/image path.
`validate-device` reports whether a target device is writable (removable, unmounted, and large enough).
`prepare-media-sandbox.sh` stages either real source ISO/IMG/WIM files or lightweight placeholders and generates a dynamic `grub.cfg` for local iteration.
`build-boot-menu` scans a media directory and generates a dynamic `grub.cfg` with entries for ISO/IMG/WIM payloads.
Boot profile matching/templates are configuration-driven in `config/boot-menu-profiles.json` so new ISO families can be added without code changes.
If `--profile-config` is omitted, `build-boot-menu` automatically uses `config/boot-menu-profiles.json` when that file exists.
`write-boot-sector` writes MBR bootcode (446 bytes) or GPT protective MBR (512 bytes) to a device with safety checks and backup creation. Use `--dry-run` to validate before applying.
`restore-boot-sector` restores the original bytes from a `write-boot-sector --backup-output` file. It refuses to write when the device no longer holds the bytes the backup overwrote unless `--force` is given, and supports `--dry-run` and `--json`.
`write-disk` performs end-to-end candidate-to-device workflow: validates device safety, runs dry-run/apply copy with explicit confirmation, and can persist resume checkpoints via `--rollback-metadata`.
`firmware-detect` reports BIOS vs UEFI mode and lists EFI Boot#### variables from `/sys/firmware/efi/efivars` when present.
`verify-boot` runs a QEMU-based smoke check against a disk image/device and reports boot marker detection in text or JSON.

## VM Testing

See `docs/VM_TESTING.md` for instructions on testing boot sector writes with QEMU and disk images.
See `docs/SECURE_BOOT.md` for Secure Boot workflow, limitations, and recovery guidance.

Quick local loop:
- `./scripts/check-local-prereqs.sh`
- `./scripts/vm-smoke-test.sh --timeout 8`
- `./scripts/vm-smoke-test.sh --keep --timeout 8` (keeps disk image/log artifacts for inspection)

## Releases

Official releases available at [GitHub Releases](https://github.com/ventoy/Ventoy/releases).

For release process and version numbering, see `docs/RELEASE.md`.

Releases include:
- Pre-built binaries for x86_64 and ARM64
- SHA256 checksums for verification
- Compatibility matrix results
- Full documentation

## Planning and backlog

- Execution milestones: `docs/EXECUTION_PLAN.md`
- Actionable issues list: `docs/ISSUE_BACKLOG.md`
- Compatibility matrix: `docs/COMPAT_MATRIX.md`
- Matrix runner: `scripts/run-matrix.sh`
- ISO usage signal collector: `scripts/update-usage-signals.sh`
- ISO priority watchlist: `config/iso-watchlist.json`
- Weekly usage signal workflow: `.github/workflows/usage-signals.yml`
- Benchmarks: `docs/BENCHMARKS.md`
- Release process: `docs/RELEASE.md`
- Ventoy integration guide: `docs/VENTOY_INTEGRATION.md`

## Principles

- Behavior parity before feature expansion.
- Incremental replacement over big-bang rewrite.
- Compatibility matrix and regression tests as release gates.
