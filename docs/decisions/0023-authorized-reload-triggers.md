# ADR 0023: Authorized reload triggers

## Status

Accepted for the read-only core profile.

## Decision

- `POST /admin/reload` is a dedicated administrative operation and is not parsed as OWS. It requires an authenticated principal with an exact `ADMIN/*/reload` write grant.
- Reader and administrator bearer credentials are distinct, bounded, zeroizing secrets. Duplicate credentials are rejected and authentication compares a supplied token against every configured credential without including values in diagnostics.
- The executable enables the administrator grant only when the separate administrator environment secret is configured; setting it without a valid reader credential fails startup rather than weakening policy.
- All reload trigger outcomes emit bounded audit events. Authentication and authorization failures never invoke the trigger, and reload errors return a stable non-disclosing response.
- `DataDirReloadTrigger` serializes concurrent builds and delegates publication to the existing build-before-swap reload path.
- Optional polling is explicitly enabled by `GEOSERVER_RS_WATCH_DATA_DIR=true`. It compares bounded deterministic content analyses, waits for a stable debounce window, and performs at most one reload for one observed state. Invalid builds preserve the active snapshot and are retried only after a later filesystem change.

## Consequences

Operators can request or opt into automatic reload without exposing a public unauthenticated mutation path. Polling hashes bounded source files and therefore trades I/O for portability and deterministic change detection; native filesystem notification, distributed leader election, credential rotation and durable audit export remain follow-up work.
