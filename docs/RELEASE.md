# Release Process

This document describes how to release new versions of rs-ventoy.

## Version Numbering

rs-ventoy uses semantic versioning: `MAJOR.MINOR.PATCH`

- **MAJOR**: Incompatible API changes or significant features
- **MINOR**: New features added in a backward-compatible manner
- **PATCH**: Backward-compatible bug fixes

Example: `0.1.0`, `0.1.1`, `1.0.0`

## Release Checklist

Before creating a release, ensure:

1. **All tests pass locally**
   ```bash
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo test --workspace
   ./scripts/run-matrix.sh
   ```

2. **Compatibility matrix passes** (RV-023)
   - All boot modes tested (BIOS x64, UEFI x64, ARM64)
   - Device coverage validated
   - CI artifacts reviewed

3. **Documentation is up-to-date**
   - CHANGELOG.md reflects all changes
   - docs/COMPAT_MATRIX.md updated with tested platforms
   - docs/SECURE_BOOT.md includes any new limitations
   - README.md points to new release

4. **Roadmap is synchronized**
   - Completed items marked in docs/ISSUE_BACKLOG.md
   - docs/EXECUTION_PLAN.md reflects current milestone

## Creating a Release

### Step 1: Update VERSION and CHANGELOG

Update the version in `Cargo.toml`:
```toml
[workspace]
version = "0.1.0"
```

Create or update `CHANGELOG.md`:
```markdown
# Changelog

## [0.1.0] - 2026-03-07

### Added
- RV-019: Resumable file copy with checkpoint recovery
- RV-020: End-to-end write-disk workflow
- RV-021: BIOS/UEFI firmware detection
- RV-022: Secure Boot workflow documentation
- RV-023: GitHub Actions compatibility matrix CI

### Changed
- Device validation now enforces UX confirmation

### Fixed
- CRC validation prevents resume from corrupted checkpoints
```

### Step 2: Commit and Tag

```bash
# Commit version and changelog updates
git add Cargo.toml CHANGELOG.md docs/
git commit -m "chore: bump version to 0.1.0 and update changelog"

# Create release tag
git tag -a v0.1.0 -m "Release v0.1.0: Foundation write operations and CI matrix

- RV-019 through RV-023 complete
- Safe write primitives with device validation
- Compatibility matrix on BIOS/UEFI/ARM64
- Ready for boot verification integration"

# Push commits and tag
git push origin main
git push origin v0.1.0
```

### Step 3: GitHub Actions Workflow Runs

Once the tag is pushed, GitHub Actions will:

1. **Create GitHub Release**
   - Extract version from tag
   - Generate changelog from commits since last tag
   - Create release with compatibility notes

2. **Build Binaries**
   - Build x86_64-linux binary (`cross` for ARM)
   - Build aarch64-linux binary
   - Create archives with docs
   - Generate SHA256 checksums

3. **Publish Artifacts**
   - Upload `.tar.gz` archives to release
   - Upload `.sha256` checksum files
   - Archive documentation

4. **Release Summary**
   - Summary posted to GitHub Actions
   - Links provided to releases page

## Verifying a Release

### Download and Verify Binary

```bash
# Download the binary archive
wget https://github.com/ventoy/Ventoy/releases/download/v0.1.0/rs-ventoy-0.1.0-x86_64-unknown-linux-gnu.tar.gz

# Verify checksum
wget https://github.com/ventoy/Ventoy/releases/download/v0.1.0/rs-ventoy-0.1.0-x86_64-unknown-linux-gnu.tar.gz.sha256
sha256sum -c rs-ventoy-0.1.0-x86_64-unknown-linux-gnu.tar.gz.sha256

# Extract and test
tar xzf rs-ventoy-0.1.0-x86_64-unknown-linux-gnu.tar.gz
cd rs-ventoy-0.1.0
./bin/rv-cli probe
./bin/rv-cli scan --path .
```

### Test on Target Machine

Device types to test before general release:

1. **USB Flash Drives**
   - Different manufacturers (SanDisk, Kingston, Verbatim)
   - Different sizes (8GB, 16GB, 32GB)
   
2. **Boot Modes**
   - Legacy BIOS machine
   - UEFI x64 machine
   - UEFI ARM64 machine (Raspberry Pi 5+, M-series Mac)

3. **Edge Cases**
   - Write-protected USB
   - Nearly full disk
   - Network-mounted paths

## Post-Release

### Announce the Release

1. Update docs site (www.ventoy.net)
2. Post on forums (forums.ventoy.net)
3. Create discussion on GitHub

### Track Issues

Monitor GitHub Issues for regression reports:

```bash
# Check new issues filed regarding this release
gh issue list --label "v0.1.0" --state open
```

### Plan Next Release

1. Review closed issues and PRs
2. Triage feature requests
3. Update docs/EXECUTION_PLAN.md with next milestone
4. Create PR for next development cycle

## Breaking Changes

If a release includes breaking changes:

1. **Document in CHANGELOG.md**
   ```markdown
   ### BREAKING CHANGES
   - write-disk no longer accepts --device-offset with checksumming
   ```

2. **Update MIGRATION.md**
   - Provide upgrade path
   - Show before/after examples

3. **Bump MAJOR version**

## Emergency Hotfix

If a critical bug is found in a released version:

```bash
# Create hotfix branch from tag
git checkout -b hotfix/0.1.1 v0.1.0

# Fix the bug and test
git commit -m "fix: critical issue in X"

# Create hotfix tag
git tag -a v0.1.1 -m "Hotfix: critical issue in X"
git push origin hotfix/0.1.1
git push origin v0.1.1

# Merge back to main
git checkout main
git merge hotfix/0.1.1
```

## CI/CD Status

Release workflow status and detailed build logs available at:
- [GitHub Actions Workflows](https://github.com/ventoy/Ventoy/actions/workflows/release.yml)
- [Release Artifacts](https://github.com/ventoy/Ventoy/releases)
