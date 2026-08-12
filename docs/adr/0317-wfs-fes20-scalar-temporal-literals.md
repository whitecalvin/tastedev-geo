# ADR 0317: WFS FES 2.0 scalar temporal literals

## Status

Accepted for the WFS 2.0 scalar Date and DateTime filter profile.

## Context

The shared filter layer already validated date and date-time comparison literals and supported
property-to-property Before, After and TEquals joins. It did not accept the GML temporal literals
defined by FES 2.0, so WFS could not implement or advertise the mandatory During operator of the
Minimum Temporal Filter conformance class.

## Decision

- Accept a ValueReference followed by a bounded GML TimeInstant for Before, After and TEquals.
- Accept a ValueReference followed by a bounded GML TimePeriod for During. Lower it to strict
  greater-than-begin and less-than-end comparisons, preserving the separate Begins and Ends
  relations rather than silently including period boundaries.
- For scalar instant properties, map Before a TimePeriod to its begin and After a TimePeriod to its
  end. Do not claim period-valued feature-property support.
- Require TimePeriod begin and end wrappers containing one TimeInstant each. Both positions must be
  the same Date or DateTime kind, valid ISO/RFC 3339 values, and strictly ordered on the normalized
  timeline.
- Reject indeterminate positions, mixed temporal kinds, reversed or zero-length periods,
  literal-first operands, During between properties, and unsupported temporal relationships.
- Advertise TimeInstant and TimePeriod plus During, Before, After and TEquals in WFS 2.0
  Temporal_Capabilities. Mark both minimum and additional temporal filter conformance true because
  During and three additional operators are executable for the declared scalar profile.

## Verification

Filter tests exercise true and false Date/DateTime results, timezone normalization, strict period
boundaries, period Before semantics and malformed or unsupported shapes. The same test proves that a
During predicate becomes two separately bound PostGIS parameters without literal SQL interpolation.
WFS tests preserve the During AST through XML POST and verify the matching capabilities declaration.
An authenticated server test sends the same XML POST through HTTP dispatch, the WFS planner and a
real shared predicate evaluator, then verifies that bounded GeoJSON contains only the inside row and
excludes outside and boundary rows. The focused server test and its all-target/all-feature Clippy
check pass with warnings denied. The external WFS adapter also validates the lowered Date period
against its discovered schema, serializes both strict comparisons into FES 2.0, and URL-encodes the
filter without exposing raw XML markup in the request URL.

## Consequences

WFS 2.0 clients can discover and execute the FES minimum temporal profile against scalar temporal
columns through both SQL and file-backed stores. Period-valued feature properties, literal-first
operands, Begins/BegunBy, Ends/EndedBy, Meets/MetBy, TContains, TOverlaps/OverlappedBy and
AnyInteracts remain explicitly unsupported and unadvertised.
