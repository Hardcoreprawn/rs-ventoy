# Compatibility Matrix

This matrix defines target environments for the first practical release slice.

## Host Environment Matrix

| Host OS | Arch | Status | Notes |
|---|---|---|---|
| Linux | x86_64 | Active | Primary development and validation path |
| Linux | aarch64 | Planned | Validate scan/probe determinism |
| Windows | x86_64 | Planned | Validate host adapter behavior |

## Boot Path Matrix (target)

| Capability | Priority | Status | Notes |
|---|---|---|---|
| UEFI basic boot path | P0 | Planned | Required for first broad usability |
| BIOS basic boot path | P1 | Planned | Follow after UEFI baseline |
| Secure Boot compatibility | P2 | Planned | Documented constraints required |

## Filesystem and Media Matrix

| Scenario | Priority | Status | Notes |
|---|---|---|---|
| ISO discovery in nested directories | P0 | In progress | Implemented in current scan command |
| IMG discovery in nested directories | P0 | In progress | Implemented in current scan command |
| WIM discovery in nested directories | P1 | In progress | Implemented in current scan command |
| Unsupported extensions ignored | P0 | In progress | Covered by classification tests |

## Execution cadence

- Run the matrix script on each PR touching CLI/core/platform behavior.
- Capture output logs as CI artifacts once toolchain-enabled CI jobs are active.
- Treat regressions in deterministic output as release blockers.

## Usage signal cadence

- Collect Steam Hardware Survey and DistroWatch signals weekly via `.github/workflows/usage-signals.yml`.
- Track snapshots in `data/usage-signals/latest.json` and `data/usage-signals/history/*.json`.
- Use `config/iso-watchlist.json` to define which distro families stay in active ISO testing.
- Promote or demote ISO families in nightly/weekly test lanes based on observed movement trends.
