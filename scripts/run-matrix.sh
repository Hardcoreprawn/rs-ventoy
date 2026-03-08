#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

cd "$ROOT_DIR"

echo "[matrix] running format check"
cargo fmt --all --check

echo "[matrix] running clippy"
cargo clippy --workspace --all-targets -- -D warnings

echo "[matrix] running tests"
cargo test --workspace

echo "[matrix] running probe"
cargo run -p rv-cli -- probe

echo "[matrix] running block-devices text output"
cargo run -p rv-cli -- block-devices

echo "[matrix] running block-devices json output"
cargo run -p rv-cli -- block-devices --json

PARTITIONS_FIXTURE="/tmp/rv-matrix-partitions.img"
dd if=/dev/zero of="$PARTITIONS_FIXTURE" bs=1k count=2 status=none
printf '\x80\x00\x02\x00\x83\xff\xff\xff\x00\x08\x00\x00\x00\x08\x00\x00' | dd of="$PARTITIONS_FIXTURE" bs=1 seek=446 conv=notrunc status=none
printf '\x55\xaa' | dd of="$PARTITIONS_FIXTURE" bs=1 seek=510 conv=notrunc status=none

echo "[matrix] running partitions text output"
cargo run -p rv-cli -- partitions --device "$PARTITIONS_FIXTURE"

echo "[matrix] running partitions json output"
cargo run -p rv-cli -- partitions --device "$PARTITIONS_FIXTURE" --json

echo "[matrix] running validate-device output"
cargo run -p rv-cli -- validate-device --device /dev/sda --target-size-bytes 1024

echo "[matrix] running config-check default path"
cargo run -p rv-cli -- config-check --path rv-config.json

echo "[matrix] running scan text output"
cargo run -p rv-cli -- scan --path .

echo "[matrix] running scan json output"
cargo run -p rv-cli -- scan --path . --json

TMP_ROOT="$(mktemp -d /tmp/rv-matrix.XXXXXX)"
trap 'rm -rf "$TMP_ROOT"; rm -f "$PARTITIONS_FIXTURE"' EXIT


echo "[matrix] running transaction dry-run"
cargo run -p rv-cli -- txn-demo --root "$TMP_ROOT/dry" --dry-run

echo "[matrix] running transaction apply"
cargo run -p rv-cli -- txn-demo --root "$TMP_ROOT/apply" --apply --confirm apply

BOOT_SECTOR_DISK="$TMP_ROOT/boot-disk.img"
BOOT_SECTOR_BOOTLOADER="$TMP_ROOT/bootloader.bin"
dd if=/dev/zero of="$BOOT_SECTOR_DISK" bs=1M count=1 status=none
printf '\x55\xaa' | dd of="$BOOT_SECTOR_DISK" bs=1 seek=510 conv=notrunc status=none
dd if=/dev/zero of="$BOOT_SECTOR_BOOTLOADER" bs=446 count=1 status=none
printf '\xEB\x3C\x90' | dd of="$BOOT_SECTOR_BOOTLOADER" bs=1 conv=notrunc status=none

echo "[matrix] running write-boot-sector dry-run"
cargo run -p rv-cli -- write-boot-sector \
  --device "$BOOT_SECTOR_DISK" \
  --size-bytes 1048576 \
  --removable \
  --bootloader-file "$BOOT_SECTOR_BOOTLOADER" \
  --sector-type mbr-bootcode \
  --dry-run

echo "[matrix] running write-boot-sector apply"
cargo run -p rv-cli -- write-boot-sector \
  --device "$BOOT_SECTOR_DISK" \
  --size-bytes 1048576 \
  --removable \
  --bootloader-file "$BOOT_SECTOR_BOOTLOADER" \
  --sector-type mbr-bootcode \
  --apply \
  --confirm write-boot-sector \
  --backup-output "$TMP_ROOT/boot-backup.json"

if command -v qemu-system-x86_64 >/dev/null 2>&1; then
  echo "[matrix] running verify-boot with qemu"
  cargo run -p rv-cli -- verify-boot \
    --device "$BOOT_SECTOR_DISK" \
    --timeout-seconds 8 \
    --json
else
  echo "[matrix] qemu-system-x86_64 not available; skipping verify-boot"
fi

echo "[matrix] completed"
