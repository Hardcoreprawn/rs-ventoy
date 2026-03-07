#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
KEEP_ARTIFACTS=0
TIMEOUT_SECONDS=8

while [[ $# -gt 0 ]]; do
    case "$1" in
        --keep)
            KEEP_ARTIFACTS=1
            shift
            ;;
        --timeout)
            TIMEOUT_SECONDS="$2"
            shift 2
            ;;
        *)
            echo "unknown arg: $1"
            echo "usage: $0 [--keep] [--timeout <seconds>]"
            exit 2
            ;;
    esac
done

"$ROOT_DIR/scripts/check-local-prereqs.sh"

WORK_DIR="$(mktemp -d /tmp/rv-vm-smoke.XXXXXX)"
DISK_IMAGE="$WORK_DIR/disk.img"
BOOTLOADER="$WORK_DIR/bootloader.bin"
BACKUP_JSON="$WORK_DIR/backup.json"
QEMU_LOG="$WORK_DIR/qemu.log"

cleanup() {
    if [[ "$KEEP_ARTIFACTS" -eq 0 ]]; then
        rm -rf "$WORK_DIR"
    else
        echo "[info] keeping artifacts: $WORK_DIR"
    fi
}
trap cleanup EXIT

echo "[step] creating 1MiB disk image"
dd if=/dev/zero of="$DISK_IMAGE" bs=1M count=1 status=none
printf '\x55\xAA' | dd of="$DISK_IMAGE" bs=1 seek=510 conv=notrunc status=none
printf '\x80\x00\x02\x00\x83\xff\xff\xff\x00\x08\x00\x00\x00\x04\x00\x00' | \
    dd of="$DISK_IMAGE" bs=1 seek=446 conv=notrunc status=none

echo "[step] creating minimal 446-byte bootloader"
dd if=/dev/zero of="$BOOTLOADER" bs=446 count=1 status=none
printf '\xEB\x3C\x90' | dd of="$BOOTLOADER" bs=1 conv=notrunc status=none

cd "$ROOT_DIR"

echo "[step] write-boot-sector dry-run"
cargo run --quiet -p rv-cli -- write-boot-sector \
  --device "$DISK_IMAGE" \
  --size-bytes 1048576 \
  --removable \
  --bootloader-file "$BOOTLOADER" \
  --sector-type mbr-bootcode \
  --dry-run

echo "[step] write-boot-sector apply"
cargo run --quiet -p rv-cli -- write-boot-sector \
  --device "$DISK_IMAGE" \
  --size-bytes 1048576 \
  --removable \
  --bootloader-file "$BOOTLOADER" \
  --sector-type mbr-bootcode \
  --apply \
  --confirm write-boot-sector \
  --backup-output "$BACKUP_JSON"

echo "[step] verifying post-write invariants"
SIG_HEX="$(xxd -p -s 510 -l 2 "$DISK_IMAGE")"
PTE_HEX="$(xxd -p -s 446 -l 1 "$DISK_IMAGE")"
BOOT0_HEX="$(xxd -p -s 0 -l 3 "$DISK_IMAGE")"

if [[ "$SIG_HEX" != "55aa" ]]; then
    echo "[fail] boot signature mismatch at bytes 510-511: $SIG_HEX"
    exit 1
fi
if [[ "$PTE_HEX" != "80" ]]; then
    echo "[fail] partition entry byte at 446 changed unexpectedly: $PTE_HEX"
    exit 1
fi
if [[ "$BOOT0_HEX" != "eb3c90" ]]; then
    echo "[fail] bootloader bytes at offset 0 mismatch: $BOOT0_HEX"
    exit 1
fi
if [[ ! -s "$BACKUP_JSON" ]]; then
    echo "[fail] backup file missing or empty: $BACKUP_JSON"
    exit 1
fi

echo "[step] running qemu smoke boot (${TIMEOUT_SECONDS}s timeout)"
set +e
timeout "$TIMEOUT_SECONDS" qemu-system-x86_64 \
  -drive file="$DISK_IMAGE",format=raw \
  -boot c \
  -m 128M \
  -nographic >"$QEMU_LOG" 2>&1
qemu_rc=$?
set -e

if [[ $qemu_rc -ne 0 && $qemu_rc -ne 124 ]]; then
    echo "[fail] qemu exited unexpectedly with code $qemu_rc"
    tail -n 40 "$QEMU_LOG" || true
    exit 1
fi

if [[ $qemu_rc -eq 124 ]]; then
    echo "[pass] qemu stayed alive until timeout (expected for smoke test)"
fi

if grep -Eqi "SeaBIOS|iPXE|Booting from|No bootable device|Boot failed" "$QEMU_LOG"; then
    echo "[pass] qemu reached firmware/boot path"
else
    if [[ ! -s "$QEMU_LOG" ]]; then
        echo "[info] qemu log is empty on this host; treating timeout/exit as smoke-test signal"
    else
        echo "[warn] qemu log did not contain expected boot markers"
        tail -n 40 "$QEMU_LOG" || true
    fi
fi

echo "[pass] vm smoke test completed"
echo "[info] qemu log: $QEMU_LOG"
echo "[info] backup: $BACKUP_JSON"