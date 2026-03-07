#!/usr/bin/env bash
# Quick demo of boot sector write operations with disk image testing

set -euo pipefail

echo "=== Boot Sector Write Demo ==="
echo ""

# Create temporary directory
DEMO_DIR=$(mktemp -d /tmp/rv-boot-demo.XXXXXX)
trap 'rm -rf "$DEMO_DIR"' EXIT

echo "1. Creating test disk image (1MB)..."
dd if=/dev/zero of="$DEMO_DIR/disk.img" bs=1M count=1 status=none
# Add MBR signature
printf '\x55\xAA' | dd of="$DEMO_DIR/disk.img" bs=1 seek=510 conv=notrunc status=none
# Add partition table entry
printf '\x80\x00\x02\x00\x83\xff\xff\xff\x00\x08\x00\x00\x00\x04\x00\x00' | \
    dd of="$DEMO_DIR/disk.img" bs=1 seek=446 conv=notrunc status=none
echo "   Created: $DEMO_DIR/disk.img"

echo ""
echo "2. Creating minimal bootloader (446 bytes MBR bootcode)..."
dd if=/dev/zero of="$DEMO_DIR/bootloader.bin" bs=446 count=1 status=none
# Add jump instruction (typical bootloader start)
printf '\xEB\x3C\x90' | dd of="$DEMO_DIR/bootloader.bin" bs=1 conv=notrunc status=none
echo "   Created: $DEMO_DIR/bootloader.bin"

echo ""
echo "3. Inspecting disk before write..."
echo "   First 512 bytes (boot sector):"
xxd -l 512 "$DEMO_DIR/disk.img" | head -5

echo ""
echo "4. Running write-boot-sector in DRY-RUN mode..."
cargo run --quiet --bin rv-cli -- write-boot-sector \
    --device "$DEMO_DIR/disk.img" \
    --size-bytes 1048576 \
    --removable \
    --bootloader-file "$DEMO_DIR/bootloader.bin" \
    --sector-type mbr-bootcode \
    --dry-run

echo ""
echo "5. Applying write with backup..."
cargo run --quiet --bin rv-cli -- write-boot-sector \
    --device "$DEMO_DIR/disk.img" \
    --size-bytes 1048576 \
    --removable \
    --bootloader-file "$DEMO_DIR/bootloader.bin" \
    --sector-type mbr-bootcode \
    --apply \
    --confirm write-boot-sector \
    --backup-output "$DEMO_DIR/backup.json"

echo ""
echo "6. Inspecting disk after write..."
echo "   First 16 bytes (bootloader code):"
xxd -l 16 "$DEMO_DIR/disk.img"
echo "   Bytes 446-462 (partition table):"
xxd -s 446 -l 16 "$DEMO_DIR/disk.img"
echo "   Bytes 510-511 (boot signature):"
xxd -s 510 -l 2 "$DEMO_DIR/disk.img"

echo ""
echo "7. Backup contents:"
cat "$DEMO_DIR/backup.json" | jq -C '.' 2>/dev/null || cat "$DEMO_DIR/backup.json"

echo ""
echo "8. Verifying partition table preserved:"
cargo run --quiet --bin rv-cli -- partitions --device "$DEMO_DIR/disk.img"

echo ""
echo "=== Demo Complete ==="
echo "Disk image: $DEMO_DIR/disk.img"
echo "To test with QEMU: qemu-system-x86_64 -drive file=$DEMO_DIR/disk.img,format=raw -m 128M"
echo "Cleanup: rm -rf $DEMO_DIR"
