# ADR 0341: Truthful WFS GetFeature capability aliases

## Status

Accepted.

## Context

The WFS planner already accepts the GML 3.2 media-type alias and passive `resolve=none`, but WFS 2.0 Capabilities omitted both. The fresh reference advertises the same GML alias and a resolve parameter containing `none` and unsupported `local`.

## Decision

Advertise `application/gml+xml; version=3.2` and `resolve=none` for GetFeature. Do not advertise `resolve=local`, active depth/timeout resolution, or output aliases that the planner rejects.

## Evidence

- All 64 WFS unit tests and doc tests pass.
- WFS all-target/all-feature Clippy passes with warnings denied and formatting passes.
- A rebuilt live candidate preserves status and media type 15/15. Its GetFeature operation now has the same three parameter names as the reference and grows from 21 to 25 descendants; the reference has 32 because it advertises additional unsupported formats and active resolve.

## Consequences

Capabilities now describes two previously hidden executable contracts without overstating support. Full WFS document parity remains HOLD.
