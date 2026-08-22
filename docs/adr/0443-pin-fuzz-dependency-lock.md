# ADR 0443: Pin fuzz dependency resolution

## Status

Accepted.

## Context

Running the three local fuzz targets from clean commit `983f766` succeeded but modified
`fuzz/Cargo.lock`. The fuzz manifest's path dependencies had gained transitive dependencies while
the separate fuzz lock remained stale. `cargo fuzz` silently resolving and rewriting that lock means
a campaign can test a dependency graph different from the committed source and leave the checkout
dirty. The hosted workflow had the same gap.

## Decision

The regenerated `fuzz/Cargo.lock` is committed as the authoritative fuzz dependency graph. Before a
local or hosted campaign, pinned nightly Cargo must accept the fuzz manifest with `--locked` and
`--no-deps`. Local fuzz also sets Cargo offline mode and compares the lock digest before and after all
three targets. Hosted enforcement requires `git diff --exit-code -- fuzz/Cargo.lock` before accepting
campaign summaries. The hosted fuzz policy self-test requires both controls.

## Consequences

A stale or campaign-mutated fuzz lock now fails the fuzz gate instead of silently changing the tested
graph. The existing successful campaign that exposed the drift remains diagnostic only. A fresh
locked local campaign and the future hosted signed campaign are required after this change.
