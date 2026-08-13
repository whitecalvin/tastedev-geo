# ADR 0342: WFS runtime CountDefault

## Status

Accepted.

## Context

The reference WFS GetFeature operation publishes `CountDefault`. The candidate enforces an effective runtime `max_features` limit but did not expose it, leaving clients unable to discover the default ceiling.

## Decision

Pass the handler's effective feature limit into WFS 2.0 Capabilities and emit it once as the GetFeature `CountDefault` constraint. Preserve the existing public serialization function by delegating to a new limit-aware function with no advertised count when a runtime does not supply one.

## Evidence

- All 65 WFS unit tests and doc tests pass, including an exact single-constraint regression.
- Server compilation, formatting and WFS/server all-target/all-feature Clippy with warnings denied pass.
- A rebuilt live candidate preserves status and media type 15/15 and contains GetFeature `CountDefault`; its numeric value is intentionally omitted from logs.

## Consequences

The advertised default and enforced runtime ceiling cannot drift in the production handler. Full WFS Capabilities parity remains HOLD because other operation, feature inventory and filter capability differences remain.
