# Issue and PR Triage Process

## Labels

- `kind:bug`
- `kind:stability`
- `kind:performance`
- `kind:parity`
- `kind:refactor`
- `state:needs-repro`
- `state:blocked`
- `state:ready`
- `priority:p0`
- `priority:p1`
- `priority:p2`

## Triage flow

1. Confirm reproducibility and environment details.
2. Classify as parity-gap, rewrite blocker, or legacy-only issue.
3. Assign priority by user impact + data-loss risk.
4. Convert accepted issues into milestone-linked tasks.

## PR handling

- Require green CI and checklist completion.
- Require explicit note on parity impact.
- Reject broad mixed-scope PRs; request split by concern.

## Weekly cadence

- 1 stability triage session
- 1 parity checkpoint update
- 1 dependency/security review
