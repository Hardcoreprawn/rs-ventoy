# Contributing to rs-ventoy

Thank you for your interest in contributing to rs-ventoy! This document provides guidelines and setup instructions for contributors.

## Development Setup

### Prerequisites

- **Rust 1.70+**: Install from [rustup.rs](https://rustup.rs/)
- **qemu-system-x86_64**: For VM testing (optional but recommended)
  ```bash
  # Ubuntu/Debian
  sudo apt install qemu-system-x86

  # macOS
  brew install qemu
  ```

### Local Development Environment

1. **Clone the repository**
   ```bash
   git clone https://github.com/yourusername/rs-ventoy.git
   cd rs-ventoy
   ```

2. **Install pre-commit hooks**
   ```bash
   pip install pre-commit
   pre-commit install
   ```

   This ensures code quality checks run automatically before each commit.

3. **Run the full test suite**
   ```bash
   cargo test --workspace
   ```

4. **Run quality gates**
   ```bash
   ./scripts/run-matrix.sh
   ```

## Code Quality Standards

All code must pass these checks before merging:

- **Format**: `cargo fmt --all --check`
- **Linting**: `cargo clippy --workspace --all-targets -- -D warnings`
- **Tests**: `cargo test --workspace`
- **Security**: Audited via `cargo audit`

These checks run automatically in CI. You can validate locally before pushing:

```bash
cargo fmt --all
cargo clippy --all-targets
cargo test --workspace
```

## Pre-commit Hooks

Pre-commit hooks run automatically before commits if installed. To manually run them:

```bash
pre-commit run --all-files
```

To bypass (not recommended):

```bash
git commit --no-verify
```

## Testing

### Unit & Integration Tests

```bash
# Run all tests
cargo test --workspace

# Run specific crate tests
cargo test -p rv-core
cargo test -p rv-cli

# Run with output
cargo test --workspace -- --nocapture
```

### VM Testing

For full integration testing with QEMU:

```bash
# Check prerequisites
./scripts/check-local-prereqs.sh

# Run smoke test
./scripts/vm-smoke-test.sh
```

### Media Sandbox Testing

Test boot menu generation with simulated media:

```bash
./scripts/prepare-media-sandbox.sh --placeholders --media-root /tmp/test-media
```

## Branch Protection Rules

The `main` branch is protected with the following rules:

1. **Require pull request reviews**: At least 1 approval required
2. **Require status checks to pass**:
   - fmt (Rustfmt check)
   - clippy (Linting)
   - test (on stable and beta Rust)
   - coverage (code coverage)
   - security-audit
3. **Require branches to be up to date**: Before merging, PR must be rebased
4. **Require code reviews from code owners**: See [CODEOWNERS](.github/CODEOWNERS)
5. **Dismiss stale pull request approvals**: When new commits are pushed

## Making Changes

1. **Create a feature branch**
   ```bash
   git checkout -b feat/your-feature-name
   ```

2. **Make your changes** with clear commit messages:
   ```bash
   git commit -m "feat: add ISO content probing

   - Detect distro profiles by filesystem inspection
   - Mount ISO read-only to check boot structure
   - Fallback to filename matching if probe fails

   Closes #42"
   ```

3. **Push and open a PR**
   ```bash
   git push origin feat/your-feature-name
   ```

4. **All checks must pass** before merging. Squash commits if needed to keep history clean.

## Architecture

See [ARCHITECTURE.md](docs/ARCHITECTURE.md) for detailed system design and crate structure.

## Reporting Issues

Use the issue tracker with:
- Clear title describing the problem
- Steps to reproduce (if applicable)
- Expected vs actual behavior
- Environment details (OS, Rust version, etc.)

## Performance Considerations

- Use `cargo bench` before and after performance-critical changes
- See [BENCHMARKS.md](docs/BENCHMARKS.md) for baseline metrics

## Questions?

Open an issue or discussion for questions. We're here to help!
