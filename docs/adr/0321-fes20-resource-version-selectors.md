# ADR 0321: FES 2.0 ResourceId version selectors

## Status

Accepted for a non-versioned resource backend.

## Context

FES 2.0 `ResourceIdType` requires `rid` and permits `previousRid`, `version`, `startDate`, and
`endDate`. The standard says a referencing implementation without resource versioning ignores these
selectors and applies the predicate to the single available version. The parser previously required
exactly one attribute, rejecting schema-valid requests before they could reach that behavior.

## Decision

- Continue requiring the bounded safe `rid` used by the core feature profile.
- Accept an optional bounded safe `previousRid`.
- Accept `version` only as FIRST, LAST, PREVIOUS, NEXT, ALL, a positive integer, or a valid date-time.
- Accept `startDate` and `endDate` only together, without `version`, as valid nondecreasing
  date-times. Reject unknown attributes and invalid combinations.
- Validate and then ignore the optional selectors because current stores expose one resource
  version. Preserve `rid` as the shared identity expression and query predicate.

## Verification

Filter tests cover token, integer, date-range, missing-pair, reversed, conflicting, zero, unknown,
and malformed selector cases. A WFS 2.0 standard `FILTER` KVP test proves that a ResourceId carrying
`previousRid` and `version=LAST` plans to the same bounded identity expression. Focused tests and
all-target/all-feature Clippy pass with warnings denied.

## Consequences

Schema-valid version selectors no longer cause false rejection on the non-versioned core profile.
They do not enable historic-resource storage or navigation; future version-aware stores must extend
the internal identity model instead of relying on the current deliberate ignore behavior.
