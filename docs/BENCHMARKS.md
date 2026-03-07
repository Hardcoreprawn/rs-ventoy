# Benchmarks

Current benchmark harness focuses on read-only scan performance in `rv-core`.

## Run benchmark

```bash
cargo bench -p rv-core --bench scan_bench
```

## Current benchmark targets

- `scan_fixture_basic`: scans fixture tree at `crates/rv-core/tests/fixtures/scan/basic`

## Usage guidance

- Run benchmark before and after scan/path handling changes.
- Record deltas in PR descriptions for performance-impacting work.
- Treat major regressions in scan path as release blockers.
