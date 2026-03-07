# Architecture

## Design goals

- Stability first: deterministic behavior and conservative defaults.
- Performance second: optimize scan and startup paths once behavior is fixed.
- Clear boundaries: isolate platform risk behind adapters.

## Crate boundaries

- `rv-cli`: user-facing command orchestration and UX contract.
- `rv-core`: pure domain logic, parity model, policy, and validation.
- `rv-platform`: host OS and low-level integration points.

## Layering rules

1. `rv-cli` may depend on `rv-core` and `rv-platform`.
2. `rv-core` must not depend on `rv-platform`.
3. Boot/media-specific unsafe code must stay in `rv-platform` and be wrapped by safe interfaces.

## Reliability model

- Use typed state transitions for install/update lifecycle.
- Treat media mutation as explicit transactions with rollback metadata.
- Every boot-path behavior change requires parity test updates.

## Performance model

- Measure before optimizing.
- Maintain baseline metrics for:
  - startup time
  - ISO discovery time
  - config parse/load time
