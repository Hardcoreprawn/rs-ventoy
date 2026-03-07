# Repository Safety & Branch Protection Setup

This document outlines the recommended branch protection configuration for the rs-ventoy repository.

## Configure Branch Protection for `main`

1. Go to **Settings** → **Branches**
2. Under "Branch protection rules", click **Add rule**
3. Enter branch name pattern: `main`
4. Configure the following:

### Required Status Checks

✅ Enable these required status checks (must pass before merge):
- `fmt` (Rustfmt)
- `clippy` (Linting)
- `test` (Test Suite - runs on multiple Rust versions)
- `coverage` (Code Coverage)
- `security-audit` (Security Audit)

### Code Review Requirements

✅ **Require a pull request before merging**
- Require 1 approval
- ✅ Require approval from code owners (.github/CODEOWNERS)
- ✅ Dismiss stale pull request approvals when new commits are pushed
- ✅ Require review from code owners

### Additional Protection

✅ **Require branches to be up to date before merging**
- This ensures PR branches include latest main branch code

✅ **Require conversation resolution before merging**
- All discussions must be resolved

✅ **Require status checks to pass before merging**
- Already covered above

✅ **Include administrators** (optional)
- If you want admins subject to same rules

### Enforcement

✅ **Allow force pushes** - Set to "Dismisses pull request reviews" or "Do not allow"
- Recommend: "Do not allow" for maximum safety

✅ **Allow deletions** - Disabled
- Prevents accidental branch deletion

## Additional Security Features

### Enable on Repository Level

1. **Settings** → **General**
   - ✅ "Require status checks to pass before merging"
   - ✅ "Require branches to be up to date before merging"

2. **Settings** → **Code security and analysis**
   - ✅ Enable "Dependabot version updates"
   - ✅ Enable "Dependabot security updates"
   - ✅ Enable "Secret scanning"

### Enable Discussions (for support)

1. Go to **Settings** → **Features**
   - ✅ Enable "Discussions"

This allows contributors to ask questions without opening issues.

## Local Developer Setup

Developers should follow [CONTRIBUTING.md](../CONTRIBUTING.md) to install pre-commit hooks locally, which mirror the remote requirements.

## Monitoring

Check these dashboards regularly:

1. **Actions** tab - Monitor CI/CD runs
2. **Security** → **Supply chain security** - Review dependency alerts
3. **Insights** → **Network** - Visualize commit history
