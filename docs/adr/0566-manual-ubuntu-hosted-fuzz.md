# ADR 0566: Run hosted fuzz manually on the isolated Ubuntu host

## Status

Accepted on 2026-09-08.

## Context

The exact-source GitHub Actions job could not start because account billing policy blocked the job
before any step ran. GitHub Actions is not a functional requirement of the fuzz targets. The
release requirement is an independently hosted, source- and lock-bound campaign with bounded
resources, positive coverage and execution counts, no crash artifacts, and independently verified
results.

## Decision

Use a new Ubuntu x86_64 attempt directory for source revision
`bcc16f250544236ac8d7a84e46e843674f7e8fad`. The current repository HEAD differs from that revision
only in documentation and evidence files; no workspace or fuzz build input changed. Bind the
campaign to a SHA-256-verified `git archive`, the committed `fuzz/Cargo.lock`, pinned
`nightly-2026-08-01`, `cargo-fuzz 0.13.2`, and three 120-second campaigns with a 2,048 MiB RSS limit.

Run `geometry_parsers`, `geotiff_open`, and `service_parsers` exactly once in the attempt. Preserve
per-target logs and summaries, reject any nonzero exit, zero coverage, zero executed units, lock
mutation, or crash artifact, and download a bounded evidence archive for independent local digest
verification. Do not invoke GitHub Actions or sign the result during this work unit.

## Result

All three campaigns passed. They observed 1,837, 1,108, and 4,147 coverage edges and executed
11,453,688, 768,931, and 1,726,735 units respectively. Crash artifacts and configured sensitive
value matches were both zero. The downloaded bundle and every manifest member passed SHA-256
verification and the repository's unsigned hosted-fuzz verifier.

The result is `pass_unsigned` and remains `release_evidence=false`. It closes the hosted execution
portion of `FUZZ-002`, but independent signing and final acceptance binding remain deferred.

## Consequences

The successful campaign must not be rerun merely to replace GitHub Actions. The preserved bundle
may be signed at the final signing stage. Any source, fuzz lock, toolchain, target, duration, or
resource-policy change invalidates this campaign and requires a new explicitly identified attempt.
