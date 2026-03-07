# Roadmap

## Phase 0: Foundation (now)

- Workspace scaffold and CI baseline
- Architecture and parity checklist
- Issue/PR triage taxonomy

## Phase 1: Read-only parity

- Implement media/ISO discovery model in `rv-core`
- Add read-only adapter implementations in `rv-platform`
- Build CLI inspection commands with deterministic output

Exit criteria:
- Reproducible output across test fixtures
- No unsafe blocks in core crate

## Phase 2: Controlled write paths

- Introduce transactional write API with dry-run mode
- Add rollback metadata and failure recovery tests
- Gate writes behind feature flags and explicit confirmations

Exit criteria:
- Integration tests validate rollback on injected failures

## Phase 3: Boot path parity

- Incremental BIOS/UEFI path support
- Secure Boot compatibility story and docs
- Broader hardware/VM matrix

Exit criteria:
- Parity checklist at >= 80% done for target matrix

## Phase 4: Hardening and release

- Benchmarking and regression budgets
- Documentation, migration, and release process
- Candidate release with strict compatibility notes
