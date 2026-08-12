# ADR 0103: Deterministic GeoTIFF decoder fuzz

## Status

Accepted as always-on malformed raster regression evidence.

## Context

The GeoTIFF boundary had explicit resource limits and a forged-dimension regression, but arbitrary
malformed TIFF metadata and payload mutations did not exercise both native open and decode paths in
the normal workspace test gate.

## Decision

- Derive 1,024 deterministic cases from a valid georeferenced RGB seed using truncation, single-bit
  changes, and bounded multi-byte mutation.
- Execute store open under panic capture with a 1 MiB decoded-source policy.
- For mutations that remain structurally valid, independently recompute decoded allocation and run
  an actual bounded 1×1 raster query/decode under asynchronous panic capture.
- Accept either a stable store error or a limit-conforming result; never accept a panic or decoded
  allocation above policy.
- Keep the corpus deterministic and in the default test suite so every CI run executes it.

## Evidence

All 1,024 open paths and every structurally valid decode path terminate without panic or limit
bypass. The targeted test completes in bounded time and store-geotiff all-target clippy passes with
warnings denied.

## Consequences

Malformed TIFF regressions are continuously exercised without requiring a separate fuzz runner.
Coverage-guided long-running fuzzing, codec-specific seed corpora, sanitizer builds, and memory
telemetry remain additional Phase 7 security evidence, so the overall security gate remains HOLD.
