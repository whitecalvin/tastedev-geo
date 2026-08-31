# ADR 0514: CITE writes cross a secret-free authenticated forwarding boundary

## Status

Accepted on 2026-08-28 for isolated local qualification. The first WFS 2.0 and WMTS observations
failed and remain diagnostic evidence, not release evidence.

## Context

The console runner previously started every native candidate with anonymous read-only access and
discarded the feature-history, PostGIS lock and writable state bindings. That was suitable for the
historical mandatory read profile but could neither execute nor honestly observe WFS-T, locking,
stored-query management or feature-version tests. Putting a bearer token in the advertised service
URL, TEAM Engine form, command line or report would expose a credential.

## Decision

- Put an `HttpListener` forwarder on a random loopback port and keep the candidate on a different
  random loopback port. Only loopback clients are accepted.
- Pass a generated administrator bearer credential to the forwarder and candidate only through
  their child-process environments. Remove any inbound Authorization header and inject the owned
  credential upstream. Never materialize it in the target URL, TEAM Engine input or evidence.
- Reject non-loopback upstreams, user information, unsafe paths and hop-by-hop headers. Bound request
  bodies to 64 MiB and disable redirects and cookies.
- Start the candidate with an attempt-local feature-history file, tile-cache directory, state file,
  validated lock schema/prefix and PostGIS connection. Record only SHA-256 bindings for the candidate,
  history and PostGIS identity.
- Require a separate preflight to prove anonymous rejection, authenticated WFS capabilities,
  PostGIS hits, all three lock tables, valid durable history and, for WMTS, the configured sample
  dimension. The preflight must not mutate history or the candidate binary.
- Preserve the first official result regardless of verdict. A failed suite is never retried
  automatically and cannot update applicability policy or component evidence.

## Verification and first observation

- The forwarder and console runner self-tests pass, including unsafe-upstream rejection, archive
  rejection, result accounting, sanitization and process-environment precedence.
- Independent WFS 2.0 and WMTS attempt-local fixtures passed authenticated forwarding and
  lock/history/PostGIS preflight. The WMTS fixture also exposed the sample dimension.
- The same immutable native candidate digest was used for both official executions and remained
  unchanged afterward. Evidence scans found no materialized bearer Authorization value or PostGIS
  connection string. Both history documents remained unchanged.
- WFS 2.0 ran exactly once: 183 total, 114 passed, 34 failed and 35 skipped. Failures cluster in
  capability constraints, non-specific spatial BBOX, transaction replace/insert/update/delete,
  locking, managed stored queries and feature-version execution. Temporal and join profiles remain
  skipped.
- WMTS ran exactly once: 62 total, 30 passed, 15 failed, 9 inherited failures and 8 skipped.
  Failures include capabilities schema/order and case handling, Sections responses, UpdateSequence,
  AcceptFormats error media, LegendURL, well-known scale-set CRS and image tile decoding.

## Consequences

The authenticated runner boundary is now source-closed and reusable, but neither observation is a
PASS. The checked-in applicability policy and component evidence remain unchanged. The preserved
manifests and sanitized reports are the mandatory diagnostic inputs for subsequent implementation;
new official execution requires a separate explicit authorization after fixes and fresh zero-state
fixtures.
