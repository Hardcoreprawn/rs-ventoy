# Parity Checklist

Track behavior parity against the reference project and supported target matrix.

## Core capability

- [ ] ISO discovery and categorization
- [ ] Persistent config read/write parity
- [ ] Plugin/config compatibility baseline

## Boot paths

- [ ] UEFI path basic boot
- [ ] BIOS path basic boot
- [ ] Fallback behavior when path fails

## Safety and recovery

- [ ] Dry-run for mutating operations
- [ ] Transaction log + rollback
- [ ] Fault-injection recovery tests

## Compatibility matrix

- [ ] Linux host path validation
- [ ] Windows host path validation (planned)
- [ ] Representative filesystem/media scenarios
