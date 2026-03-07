# Quality Gates

## Required for merge

- `cargo fmt --all --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo test --workspace`

## Stability gates

- All mutating operations must support dry-run mode.
- New write paths require rollback tests.
- Public APIs require explicit error type coverage.

## Performance gates

- No unmeasured optimization claims.
- Add/update benchmark notes when changing scan/startup logic.
- Avoid allocations in hot loops unless justified.

## Release gates

- Parity checklist reviewed and updated.
- Known limitations documented.
- Compatibility matrix validated for targeted release scope.
