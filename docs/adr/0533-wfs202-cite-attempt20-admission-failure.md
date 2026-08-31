# ADR 0533: WFS 2.0.2 attempt 20 authenticated admission failure

## Status

Attempt 20 stopped at authenticated preflight. The official WFS suite was not executed and the
attempt was not retried.

## Admission and build

The attempt began with no attempt directory, official output, Compose container, volume or network.
The existing digest-bound ETS 1.43 v3 artifact and absolute-path runner contract passed read-only
verification. A 187-file native source snapshot was fixed and the optimized candidate was built
exactly once. Its source and binary binding passed.

The attempt-local PostGIS fixture was then started exactly once with a fresh Compose project and
volume. Database readiness passed, and neither shared PostGIS nor the shared data directory was
used.

## Failure

The authenticated preflight was invoked exactly once. The candidate process exited before its
readiness endpoint became available, so forwarding, WFS 2.0.2 readiness and the remaining admission
checks could not be accepted. The official runner marker and official output directory are absent;
therefore the official WFS 2.0 suite execution count is zero and no cardinality is claimed.

The current preflight process captures child stdout and stderr asynchronously but does not persist
those streams when readiness fails. Consequently the preserved evidence proves the early process
exit but is insufficient to identify the candidate's startup error. A future attempt requires a
fail-closed diagnostic change that persists redacted child output and exit code before any new
exactly-once execution is authorized.

## Preservation

The attempt directory, optimized binary, source binding, fixture, running PostGIS container, volume,
preflight marker and logs are preserved. The feature-history file remains at zero state and the
candidate binary digest still matches its build binding. No automatic rerun, harness injection,
official suite, applicability/component evidence update, GitHub workflow, signing or revision 4
action occurred.
