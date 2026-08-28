# ADR 0504: Keep native data migration separate from volatile runtime roots

## Status

Accepted for the native first-release profile.

## Context

An active reference GeoServer can keep its log open and continuously change runtime cache files
inside the configured data directory. Treating those bytes as application configuration makes an
online read-only migration non-deterministic and can expose configured paths in raw I/O errors.
TasteGeo already defines cache, log, temporary, and durable state as separate native mounts or
directories.

## Decision

The local native migration rehearsal excludes only the top-level `logs`, `cache`, `temp`, and `tmp`
runtime roots. It reads all included files through shared-read handles, copies into an isolated
temporary target, creates a separate backup, restores and rolls back into two new roots, and checks
the same ordered tree digest at every step. It starts the source-bound candidate against both roots
and requires readiness plus a safe WMS Capabilities read. A before/after source snapshot must match.

The output is create-new below `target`, records no path or connection value, and remains
`release_evidence=false`. Any failure exposes only a bounded stage classification. Release evidence
still requires an approved migration plan, storage/retention policy, independent backup location,
operator-observed RTO/RPO, and the exact frozen candidate identity.

## Consequences

Volatile log and cache content is recreated and is not a backup subject. Configuration, styles,
workspaces, stores, layers, fixtures, and other non-volatile data remain inside the integrity tree.
An unexpected link, reparse point, count/size excess, changed source snapshot, digest mismatch,
startup failure, or unsafe read fails the rehearsal without modifying the source.
