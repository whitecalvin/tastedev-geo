# ADR 0536: WFS 2.0.2 attempt 21 temporal and spatial-join remediation

## Status

Implemented and locally verified. Attempt 22 has not been created or executed.

## Context

Attempt 21 preserved 11 HTTP 400 failures: ten FES temporal predicates against the CITE
`dateProperty`, and one spatial join over `PrimitiveGeoFeature/surfaceProperty` and
`PrimitiveGeoFeature/curveProperty`. The temporal operand supplied by ETS is a GML date-time even
though the selected datastore property is PostgreSQL `date`. The join request may use different
QName prefixes for the same namespace identity in `typeNames` and `ValueReference`.

The previous filter lowering treated a validated GML temporal position as an untyped string. The
datastore correctly rejected a date-time string for a date property. The join planner validated
namespace identities but calculated duplicate sources and implicit aliases from the raw QName
spellings, so namespace-equivalent prefixes could fail before execution.

## Decision

- GML temporal positions carry a distinct parsed-AST marker until schema-aware lowering. This does
  not weaken ordinary XML or CQL string comparison.
- A date-time temporal operand targeting `DataType::Date` is converted to its UTC calendar date.
  Offset-equivalent instants therefore lower to the same date. A date operand targeting
  `DataType::DateTime` is interpreted as UTC midnight. Date/date and date-time/date-time operands
  retain their respective normalized scalar domains.
- Implicit join aliases are derived from canonical published type identities after namespace
  validation. Source QName matching uses the validated local type name, while property QName
  prefixes are removed only after their namespace has been validated.
- Duplicate references to one published feature type use `_join0`, `_join1`, and so on. The
  PostGIS plan retains distinct quoted aliases even when both sources resolve to one relation.

## Verification

Regression coverage now proves:

- UTC and offset GML instants and periods lower against date properties without changing the
  general string-literal type boundary;
- a date operand against a date-time property becomes deterministic UTC midnight;
- namespace-equivalent but lexically different type/property prefixes form one valid self-join;
- the CITE surface/curve self-join becomes a parameter-free, quoted `ST_Intersects` plan over two
  aliases of the same PostGIS relation.

`cargo fmt --all -- --check`, workspace all-target/all-feature Clippy with warnings denied,
workspace all-feature tests, standalone workspace documentation tests, and `git diff --check`
pass. WFS applicability/profile, ETS patch, PostGIS initializer, and redacted preflight diagnostic
static checks pass. The profile verifier continues to report the preserved historical attempt 18
failure; it is not a failure of this remediation.

No candidate build, attempt 22 directory, fixture, container, official suite, GitHub workflow,
signing, or revision 4 action occurred. Official zero-error closure remains unproven until a
separately approved attempt 22.
