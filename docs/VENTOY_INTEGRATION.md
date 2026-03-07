# Ventoy Integration & Compatibility Guide

This document captures lessons learned from the upstream Ventoy project to help rs-ventoy avoid known issues and incorporate proven patterns.

## Reference

- **Upstream Project**: https://github.com/ventoy/Ventoy
- **Latest Release**: v1.1.10 (as of March 2026)
- **Issue Count**: 818 open, 2312 closed
- **Supported**: 1300+ ISO files, 90%+ distros from distrowatch

## Known Boot Path Issues to Watch

### 1. Distribution-Specific Boot Failures

Some distros have incompatible boot paths that require special handling:

| Distro | Issue | Workaround |
|--------|-------|-----------|
| FreeBSD 13.2+, 14.x | Boot fails with certain kernels | Use memdisk mode, provide patches |
| Rocky Linux 8.10 | ISO boot fails silently | May require ei.cfg override |
| Vanilla Dpup variants | Hook script issues | Check vtFindFlag pipeline execution |
| Windows 11 (certain builds) | ei.cfg doesn't trigger edition selection | Alternative deployment method needed |
| ChromeOS / Brunch images | Unsupported boot format | Convert .bin to .img if supported |

**rs-ventoy Strategy**: 
- Document incompatible distros in COMPAT_MATRIX.md
- Start with most common distributions (Ubuntu, CentOS, Fedora)
- Incrementally add support as reported via GitHub Issues
- Don't try to support everything immediately

### 2. Firmware Boot Mode Mismatches

Different machine types have different default boot modes:

```
BIOS machines (legacy)
├─ x86_64 only
├─ MBR partition table
└─ 16-bit bootloader

UEFI machines (modern)
├─ x86_64 UEFI
├─ IA32 UEFI (32-bit UEFI on 64-bit CPU)
├─ ARM64 UEFI (Raspberry Pi 5+, cloud ARM instances)
└─ GPT partition table + EFI System Partition (ESP)

Special Cases
├─ Apple Silicon Macs (ARM64 with specific firmware)
├─ Cloud instances (often ARM64 in regions)
└─ Some ThinkPads (UEFI with legacy fallback issues)
```

**rs-ventoy Strategy**:
- RV-021 correctly implements `detect_efi_firmware()` to branch logic
- Matrix tests all three paths: BIOS x64, UEFI x64, ARM64 UEFI
- Document mode detection in SECURE_BOOT.md (already done)
- Each write operation validates target mode matches image expectations

### 3. Window Boot Issues (High Priority)

Windows boots are the most problematic in upstream:

**Common Problems**:
1. **ei.cfg not detected**: Windows 11 24H2, 25H2 builds ignore ei.cfg
2. **Edition selection fails**: User can't select Home/Pro after boot
3. **VHD boot initialization**: VHD(x) files boot but initialization hangs
4. **ARM64 Windows**: YOGA (ARM64 device) boots but can't find boot files

**Workarounds from Ventoy**:
- Provide Windows auto-install plugins (not in scope for rs-ventoy MVP)
- Memdisk approach for legacy Windows (XP, 7)
- Store ei.cfg in specific locations, not standard locations
- For VHD: prevalidate file size and initialization state

**rs-ventoy Approach**:
- Document Windows limitations in SECURE_BOOT.md
- RV-024 should test Windows boot for ARM and x64
- Consider RV-025 (rollback support) for Windows failed boot recovery
- Defer auto-install to post-MVP milestone

## Key Features from Upstream to Avoid Missing

### 1. Partition Table Support (MBR vs GPT)

Ventoy supports both:
- **MBR**: Legacy, 2TB limit, 4 primary partitions
- **GPT**: Modern, unlimited size, no limit on partitions

rs-ventoy coverage:
- ✓ RV-016: Partition table discovery (GPT primary, MBR fallback)
- ✓ RV-018: Boot sector writes support MBR bootcode and GPT protective MBR
- Roadmap: Ensure tests cover both paths

### 2. Filesystem Compatibility

Ventoy supports for main partition:
- FAT32 (most compatible, 4GB file limit)
- exFAT (proprietary, better for large files)
- NTFS (Windows-native, limited Linux support)
- UDF (optical media format, cross-platform)
- XFS, Btrfs, Ext2/3/4 (Linux filesystems)

**rs-ventoy Approach**:
- MVP: Assume FAT32 or exFAT (safe defaults)
- Post-MVP: Add filesystem validation before write
- Consider: Different ISO boot methods per filesystem

### 3. Security-Sensitive Features

Ventoy supports:
- Secure Boot (documented, complex to validate)
- UEFI/BIOS mixed environments
- Write-protected USB (read-only mode)
- Password protection plugin

**rs-ventoy Status**:
- ✓ RV-022: SECURE_BOOT.md documents workflow and limitations
- Planned: RV-024 boot verification should include Secure Boot checks
- Post-MVP: Plugin framework for password protection

### 4. Device Support Complexity

Upstream has highly fragmented device support matrix:

Issues frequently seen:
- USB becoming read-only (device firmware issue)
- Device recognition varies by Linux kernel version
- Some devices show as non-removable incorrectly
- SD cards, NVMe drives have special quirks

**rs-ventoy Approach** (RV-025 should consider):
- Document detected devices
- Track device-specific workarounds in issues
- Provide fallback when device detection fails
- Add device-specific tests when issues reported

## CI/CD Lessons from Upstream

Ventoy's workflow:
- Manual testing on real hardware (130+ machines)
- Script-based local validation
- Community-reported device compatibility ("Image Report" issues)
- GitHub Issues for bug tracking, organized by severity

**rs-ventoy Alignment**:
- ✓ RV-023: Automated matrix on BIOS/UEFI/ARM64
- ✓ Local run-matrix.sh script
- Planned: Real hardware lab (mentioned in RV-023, deferred)
- Roadmap: Community reported compatibility in GitHub Discussions

## Platform Adapter Expectations

Based on Ventoy's codebase (84.6% C, 5.4% Shell):

### Key Adapter Functions Needed

1. **Block Device Discovery** (rs-ventoy RV-011 ✓)
   - Enumerate /sys/block/sd*
   - Filter: removable flag, size, mounted state
   - Avoid: system disks (heuristic or explicit check)

2. **Partition Table Reading** (rs-ventoy RV-016 ✓)
   - MBR at offset 0 (512 bytes)
   - GPT at offset 1 (34 sectors worth)
   - Validate checksums

3. **Boot Sector Writing** (rs-ventoy RV-018 ✓)
   - MBR bootcode (446 bytes at offset 0)
   - GPT protective MBR (512 bytes at offset 0)
   - Backup original before write

4. **Firmware Detection** (rs-ventoy RV-021 ✓)
   - Check /sys/firmware/efi (UEFI) vs absent (BIOS)
   - Read Boot#### from /sys/firmware/efi/efivars
   - Handle permission issues gracefully

5. **Mount Point Validation** (rs-ventoy RV-017 ✓)
   - Parse /proc/mounts
   - Reject write if device mounted
   - Check for active filesystem use

### Error Handling Patterns

From Ventoy's C codebase, critical error classes:

1. **Permission Errors**
   - Common: /dev/sdX requires root sometimes
   - Handled: Fall back gracefully, suggest sudo

2. **Device State Errors**
   - Common: Device hot-unplugged during operation
   - Handled: RV-019 checkpoint recovery prevents corruption

3. **Firmware Errors**
   - Common: UEFI vars inaccessible in VM without EFI support
   - Handled: RV-021 returns BiosVars when efivars missing

4. **Filesystem Errors**
   - Common: No space on device, corrupted MBR
   - Handled: RV-025 rollback should recover from corruption

## Release Strategy from Ventoy

Upstream release cadence:
- Quarterly major releases (v1.0.x → v1.1.x)
- Many smaller bug-fix releases
- Long-term support for older versions
- Community can patch and rebuild locally

**rs-ventoy Release Plan** (docs/RELEASE.md):
- Start with 0.1.0 (MVP with foundations)
- Increment MINOR for each feature milestone (0.2.0 for RV-024, 0.3.0 for RV-025)
- PATCH for critical fixes
- Consider LTS when 1.0.0 shipped

## Testing Recommendations

From Ventoy's 1300+ tested ISOs:

### Priority Testing Sequence

1. **Common Linux Distros** (80% of user base)
   - Ubuntu 20.04, 22.04, 24.04 (both BIOS and UEFI)
   - CentOS/RHEL 8, 9
   - Fedora latest
   - Debian stable

2. **Windows Variants** (15% of users, highest complaint ratio)
   - Windows 10 (common still)
   - Windows 11 (latest, most issues)
   - WinPE (diagnostics, pre-boot environment)

3. **Specialty/Edge Cases** (5% of users)
   - FreeBSD, TrueNAS
   - ChromeOS, Android-x86
   - Exotic: Arch, NixOS, Gentoo

4. **Boot Mode Variants** (high priority)
   - Same distro on BIOS vs UEFI
   - ARM64 boot on non-x86

### Known Test Failures to Expect

- Some old ISOs (pre-2015) may not boot at all
- Distros with custom bootloaders may fail
- ISOs signed for specific hardware might reject
- Live persistence features may not work across all distros

## Documentation Patterns

Ventoy maintains comprehensive docs at ventoy.net:

1. **Start/Install Guide**: Clear prerequisites and step-by-step
2. **Troubleshooting FAQ**: Common problems and workarounds
3. **Plugin Documentation**: Each plugin has dedicated guide
4. **Secure Boot Guide**: Detailed workflow with screenshots
5. **Disk Layout Docs**: MBR vs GPT explained for users

**rs-ventoy Docs Roadmap**:
- ✓ Quick start in README
- ✓ SECURE_BOOT.md with workflow
- Planned: FAQ with common issues  
- Planned: Migration guide from Ventoy to rs-ventoy CLI
- Planned: Plugin/extension guide (post-MVP)

## Conclusion

Ventoy's success comes from:
1. **Pragmatic Scope**: Support most common cases first
2. **Community Testing**: Leverage users for edge cases
3. **Backward Compatibility**: Existing configs keep working
4. **Clear Documentation**: No guessing how features work

**rs-ventoy MVP Approach**:
- ✓ Foundations (write ops, validation, firmware detection)
- ✓ Automated CI matrix
- ✓ Clear documentation of limitations
- → Next: Expand boot mode coverage (RV-024/025)
- → Then: Real hardware lab feedback loop
