# ADR 0380: Environment administrator read-role inheritance

## Status

Accepted — 2026-08-18

## Context

The authenticated differential candidate probe reproduced a policy gap: the environment
administrator credential could use administrator REST routes but received authorization denials for
all OGC read services. The dual-token authenticator assigned only `administrator`, while OGC grants
are intentionally attached to `reader`. A GeoServer administrator identity is expected to retain
ordinary authenticated read access as well as administrative access.

## Decision

Assign both closed roles, `administrator` and `reader`, to the environment administrator bearer
credential. Keep the reader credential restricted to `reader`; keep the two credentials distinct
and leave the existing resource/action grants unchanged. A pure regression verifies the exact role
set and WMS/WFS/WMTS/WCS read decisions.

## Consequences

Administrator access is additive rather than a separate account that loses OGC reads. This does not
grant write access to ordinary readers and does not broaden any REST resource/action grant. Live
reference parity remains HOLD until corresponding external identities are configured.
