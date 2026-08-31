# ADR 0530: WFS 2.0.2 attempt 18 root-cause remediation

## Status

Implemented and locally verified. Attempt 19 has not been built, created or executed.

## Context

Attempt 18 preserved two independent failures. Nullable application features contained
`xsi:nil="true"`, but the namespace declaration existed only on the surrounding feature
collection. TEAM Engine detaches those features, so the fragment lost the `xsi` binding. The
runner also enabled the candidate's WFS 2.0.2 profile while constructing the official runner input
URL from the pinned WFS 2.0 suite contract's `VERSION=2.0.0`, which selected the wrong ETS
applicability branch.

## Decision

The GML feature serializer declares `xmlns:xsi` directly on each application feature that emits
at least one nillable null property. A regression test extracts the application feature start tag
and requires that local binding together with the explicit nil property.

The official runner now resolves one effective target protocol version. With the WFS 2.0.2 switch,
it accepts only the candidate `ets-wfs20` route whose pinned base contract is exactly 2.0.0, then
materializes `VERSION=2.0.2`. Any suite, target or base-version drift is rejected before execution.
The sanitized manifest records `target_protocol_version`, and the execution-profile contract
records the fail-closed binding.

## Verification

- Focused nullable-feature regression: pass.
- WFS 2.0.2 contract and runner self/static verification: pass.
- PowerShell parser verification for the modified runner and verifier: pass.
- `cargo fmt --all -- --check` and `git diff --check`: pass.
- Workspace all-target/all-feature Clippy with warnings denied: pass.
- Workspace all-feature tests and standalone doc tests: pass.

No optimized candidate, fixture, Docker container, volume or official suite was created or run.
GitHub workflows, signing and revision 4 were not run. A new zero-state attempt 19 requires a
separate exactly-once approval.
