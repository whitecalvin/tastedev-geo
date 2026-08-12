# ADR 0104: Geometry parser and coverage-guided fuzzing

## Status

Accepted as configuration and deterministic local evidence; hosted coverage campaigns pending.

## Context

Filter and style parsers had deterministic arbitrary-input tests, while geometry inputs and native
raster metadata needed equivalent always-on and coverage-guided evidence. libFuzzer officially
requires nightly Rust on a supported Unix-like host, which differs from the current Windows GNU
development environment.

## Decision

- Feed 4,096 deterministic bounded inputs to WKT/EWKT, GeoJSON, and WKB/EWKB parsers in the normal
  geometry test suite and reject any panic.
- Maintain an independent fuzz workspace with geometry parser and bounded GeoTIFF-open targets.
- Run each target for 120 seconds with a 2 GiB RSS ceiling on scheduled/manual Ubuntu CI using
  nightly-2026-08-01 and cargo-fuzz 0.13.2.
- Keep stable workspace quality gates independent from nightly fuzz tooling.
- Treat CI configuration as HOLD until a hosted campaign succeeds; any crash becomes a minimized
  always-on regression.

## Evidence

The 4,096-case geometry regression passes in bounded time. The fuzz workspace resolves to a locked
dependency graph; local native compilation reaches the upstream libfuzzer-sys Windows shim and
fails at its documented unsupported platform boundary. No hosted campaign result exists yet.

## Consequences

Geometry parser fuzzing now runs on every normal test invocation, and deeper coverage-guided parser
and TIFF metadata exploration is reproducible on the supported CI host. Codec-specific seed
corpora, sanitizer campaign history, and hosted artifacts remain required before the security gate
can pass.
