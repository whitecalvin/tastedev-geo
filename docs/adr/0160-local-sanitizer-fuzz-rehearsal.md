# ADR 0160: Local sanitizer fuzz rehearsal is reproducible but not hosted evidence

## Context

The fuzz package existed but the geometry target still referenced private parser modules, so the
nightly fuzz build could not compile. On Windows the successfully linked target also required the
LLVM ASan dynamic runtime to be present on the child process path. Ad-hoc runs wrote growing corpus
state inside the workspace and could leak raw compiler paths into logs.

## Decision

Use the geometry crate's public `from_wkb` and `from_wkt` API. Provide a bounded local runner that
requires an installed nightly toolchain, cargo-fuzz, and Windows x86-64 ASan runtime; selects the
nightly Cargo and rustc only in the child environment; runs all declared targets for 1–3,600
seconds; discards raw output; and stores corpus and artifacts under an exact validated temporary
root that is removed on every exit path.

## Consequences

Geometry parsing, GeoTIFF opening, and the combined CQL/Filter XML/SLD parser surface can now be
rehearsed under libFuzzer/ASan without stale private API references or persistent workspace corpus
growth. The original targets passed 30-second local runs and all three targets pass a 5-second
preflight. This is not scheduled hosted coverage, does not establish a campaign duration or coverage
threshold, and therefore does not advance `FUZZ-002` from `hosted-pending`.

The scheduled workflow runs all three targets independently even when one fails, parses but does not
retain raw runtime logs, writes bounded machine-readable target/duration/RSS/exit/final-coverage/
executed-unit summaries, preserves summaries plus crash artifacts for 30 days on every exit path,
and then fails unless exactly three zero-exit summaries with positive coverage and unit counts exist.
This makes a future hosted run auditable but is not evidence until such a run and artifact are
actually available and reviewed.
