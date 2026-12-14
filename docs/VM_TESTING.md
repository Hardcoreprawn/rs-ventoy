# VM Testing Guide

This guide explains how to test boot sector write operations against virtual machines using QEMU and disk images.

## Prerequisites

Install QEMU for your platform:

```bash
# Ubuntu/Debian
sudo apt install qemu-system-x86

# macOS
brew install qemu

# Check installation
qemu-system-x86_64 --version
```

## Scripted Local Checks

Use these scripts for fast iteration:

```bash
# Verify local tooling (cargo, qemu, dd, xxd, timeout)
./scripts/check-local-prereqs.sh

# End-to-end smoke test: create disk image, write boot sector, verify bytes, run QEMU briefly
./scripts/vm-smoke-test.sh --timeout 8

# Keep generated artifacts (disk image, backup.json, qemu.log)
./scripts/vm-smoke-test.sh --keep --timeout 8
```

The smoke script is intentionally short-lived and treats a timeout exit as a valid VM-liveness signal.

## Creating Test Disk Images

### Create a blank disk image

```bash
# Create a 32MB disk image
dd if=/dev/zero of=test-disk.img bs=1M count=32

# Create with specific size
truncate -s 32M test-disk.img
```

### Create a disk image with MBR partition table

```bash
# Use fdisk to create partition table
(echo o; echo n; echo p; echo 1; echo; echo; echo a; echo w) | fdisk test-disk.img

# Verify partition table
fdisk -l test-disk.img
```

### Create a GPT disk image

```bash
# Use gdisk to create GPT layout
sgdisk -n 1:2048:0 -t 1:8300 test-disk.img

# Verify GPT
gdisk -l test-disk.img
```

## Testing Boot Sector Operations

### 1. Create test bootloader

```bash
# Create a minimal MBR bootcode (446 bytes)
dd if=/dev/zero of=bootloader.bin bs=446 count=1

# Add boot signature (optional - write operations preserve this)
printf '\x55\xAA' | dd of=bootloader.bin bs=1 seek=510 conv=notrunc 2>/dev/null
```

### 2. Write bootloader to disk image (dry-run)

```bash
cargo run --bin rv-cli -- write-boot-sector \
  --device test-disk.img \
  --size-bytes 33554432 \
  --removable \
  --bootloader-file bootloader.bin \
  --sector-type mbr-bootcode \
  --dry-run
```

Expected output:
```
boot_sector_write path=test-disk.img sector_type=MbrBootcode mode=DryRun applied=false backup_created=false
```

### 3. Write bootloader to disk image (apply mode)

```bash
cargo run --bin rv-cli -- write-boot-sector \
  --device test-disk.img \
  --size-bytes 33554432 \
  --removable \
  --bootloader-file bootloader.bin \
  --sector-type mbr-bootcode \
  --apply \
  --confirm write-boot-sector \
  --backup-output backup.json
```

Expected output:
```
boot_sector_write path=test-disk.img sector_type=MbrBootcode mode=Apply applied=true backup_created=true
backup_file=backup.json
backup: device=test-disk.img sector_type=mbr_bootcode offset=0 original_bytes=446
```

### 4. Verify partition table was preserved

```bash
# List partitions after write
cargo run --bin rv-cli -- partitions --device test-disk.img

# Use fdisk to inspect
fdisk -l test-disk.img
```

### 5. Inspect boot sector bytes

```bash
# View first 512 bytes (entire boot sector)
xxd -l 512 test-disk.img

# View just bootcode (first 446 bytes)
xxd -l 446 test-disk.img

# View partition table (bytes 446-510)
xxd -s 446 -l 64 test-disk.img

# View boot signature (bytes 510-511)
xxd -s 510 -l 2 test-disk.img
```

## Boot Testing with QEMU

### Test BIOS boot (MBR)

```bash
# Boot disk image with BIOS firmware
qemu-system-x86_64 \
  -drive file=test-disk.img,format=raw \
  -boot c \
  -m 512M \
  -nographic

# With graphical output
qemu-system-x86_64 \
  -drive file=test-disk.img,format=raw \
  -boot c \
  -m 512M
```

### Test UEFI boot (GPT)

```bash
# Boot with OVMF UEFI firmware (requires OVMF package)
qemu-system-x86_64 \
  -drive file=test-disk.img,format=raw \
  -drive if=pflash,format=raw,readonly=on,file=/usr/share/OVMF/OVMF_CODE.fd \
  -m 512M \
  -nographic
```

### Expected Boot Behavior

- **Non-bootable image**: QEMU will show "No bootable device" (expected for minimal test images)
- **Valid bootloader**: You'll see bootloader output or error messages
- **Partition detection**: QEMU BIOS should detect disk geometry

## Rollback and Recovery Testing

### 1. Save backup before write

```bash
cargo run --bin rv-cli -- write-boot-sector \
  --device test-disk.img \
  --size-bytes 33554432 \
  --removable \
  --bootloader-file bootloader.bin \
  --sector-type mbr-bootcode \
  --apply \
  --confirm write-boot-sector \
  --backup-output backup.json
```

### 2. Inspect backup

```bash
cat backup.json | jq .
```

Example backup structure:
```json
{
  "device_path": "test-disk.img",
  "sector_type": "mbr_bootcode",
  "offset_bytes": 0,
  "original_bytes": [0, 0, 0, ...]
}
```

### 3. Restore from backup (automatic)

```bash
cargo run -p rv-cli -- restore-boot-sector \
  --device test-disk.img \
  --size-bytes 33554432 \
  --removable \
  --backup-file backup.json \
  --apply --confirm restore-boot-sector
```

`restore-boot-sector` is the supported replacement for the manual `jq | base64 -d | dd`
flow below. It verifies that the device still holds the bytes the backup overwrote
(`expected_current_bytes`) and refuses to write when it does not; pass `--force` to
restore anyway. It also rejects truncated, wrong-offset, and unknown-sector backups.
Use `--dry-run` to validate and `--json` for machine-readable output.

### 4. Restore from backup (manual, fallback)

```bash
# Extract original bytes (requires jq and base64)
jq -r '.original_bytes | @base64' backup.json | base64 -d > original-bootcode.bin

# Restore using dd
dd if=original-bootcode.bin of=test-disk.img bs=1 count=446 conv=notrunc
```

## Testing Against Real USB Devices

**⚠️ WARNING**: Writing to the wrong device can destroy data!

### Safe workflow for USB testing

1. **Identify USB device path**:
   ```bash
   cargo run --bin rv-cli -- block-devices
   # Look for removable=true
   ```

2. **Validate device is writable**:
   ```bash
   cargo run --bin rv-cli -- validate-device \
     --device /dev/sdX \
     --target-size-bytes 1073741824
   ```

3. **Use dry-run first**:
   ```bash
   sudo cargo run --bin rv-cli -- write-boot-sector \
     --device /dev/sdX \
     --size-bytes $(sudo blockdev --getsize64 /dev/sdX) \
     --removable \
     --bootloader-file bootloader.bin \
     --sector-type mbr-bootcode \
     --dry-run
   ```

4. **Apply with confirmation**:
   ```bash
   sudo cargo run --bin rv-cli -- write-boot-sector \
     --device /dev/sdX \
     --size-bytes $(sudo blockdev --getsize64 /dev/sdX) \
     --removable \
     --bootloader-file bootloader.bin \
     --sector-type mbr-bootcode \
     --apply \
     --confirm write-boot-sector \
     --backup-output /tmp/usb-backup.json
   ```

5. **Test boot**:
   - Reboot system and select USB in BIOS boot menu
   - Or test in QEMU: `qemu-system-x86_64 -hda /dev/sdX -m 512M`

## CI/CD Integration

For automated testing, use disk images in CI:

```bash
# GitHub Actions example
- name: Create test disk
  run: |
    dd if=/dev/zero of=test.img bs=1M count=32
    (echo o; echo n; echo p; echo 1; echo; echo; echo w) | fdisk test.img

- name: Test boot sector write
  run: |
    dd if=/dev/zero of=boot.bin bs=446 count=1
    cargo run --bin rv-cli -- write-boot-sector \
      --device test.img \
      --size-bytes 33554432 \
      --removable \
      --bootloader-file boot.bin \
      --sector-type mbr-bootcode \
      --apply \
      --confirm write-boot-sector \
      --backup-output backup.json

- name: Verify with QEMU
  run: |
    timeout 5 qemu-system-x86_64 -drive file=test.img,format=raw -boot c -m 128M -nographic || true
```

## Troubleshooting

### Permission denied on device

```bash
# Add user to disk group
sudo usermod -a -G disk $USER

# Or use sudo
sudo cargo run --bin rv-cli -- ...
```

### QEMU not booting

- Check BIOS boot order in QEMU `-boot` option
- Verify boot signature at bytes 510-511 (0x55AA)
- Use `-nographic` and check for boot messages

### Partition table corrupted

- Restore from backup using dd
- Use `fdisk` or `gdisk` to recreate partition table
- Always test with disk image copies first

## Best Practices

1. **Always test with disk images first** before touching real devices
2. **Use dry-run mode** to validate parameters
3. **Save backups** with `--backup-output` before applying writes
4. **Verify with multiple tools**: hexdump, fdisk, partition CLI commands
5. **Test boot behavior** with QEMU before physical hardware testing
6. **Keep original disk image snapshots** for regression testing

## Next Steps

- [ ] Add GRUB bootloader testing (stage1 → stage2 chain loading)
- [ ] Test Syslinux/ISOLINUX bootloaders
- [ ] Add hybrid ISO/USB bootloader testing
- [ ] Implement automated boot verification in CI
