# ADR 0493: Distributed template tests preserve verified runtime intake closure

## Status

Accepted on 2026-08-27.

## Context

The full `compat-tests` library gate scans production release binaries and requires exactly one
runtime use of the shared bounded evidence reader. A later unit test read the checked-in distributed
operator template through `fs::read`, causing the source-closure regression to fail even though the
runtime path remained correct.

## Decision

Embed the immutable checked-in template in that unit test with `include_bytes!`. Keep the production
runtime path on its single bounded, stable regular-file intake. Do not weaken the source scanner or
allow direct runtime reads.

## Consequences

The unit test remains deterministic and the complete 81-test library gate again proves that every
production release path uses the shared verified intake. No runtime behavior or evidence policy is
changed.
