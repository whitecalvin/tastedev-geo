# ADR 0281: GeoPackage bounded WKT element syntax

## Status

Accepted for GeoPackage CRS definition activation.

## Context

The previous WKT guard checked an allowed root, quoted root name, balanced brackets, byte size and
depth. It could still accept empty arguments, repeated or trailing separators, missing separators,
empty nested elements and whitespace-joined bare tokens, especially for CRS codes outside the
built-in semantic profile.

## Decision

- Parse the complete trimmed document as one element and require full input consumption.
- Bound input to 64 KiB and recursive element nesting to 64 levels as before.
- Require an ASCII keyword, matching square or round delimiters and at least one argument per
  element. Arguments may be quoted strings with doubled-quote escaping, nested elements or one
  delimiter-free bare token.
- Require exactly one comma between arguments. Reject empty, repeated or trailing arguments,
  missing commas, mixed closing delimiters, semicolons and whitespace-joined bare tokens.
- Retain the explicit root keyword allowlist and quoted root-name requirement.
- This is a common syntactic envelope, not a claim that every WKT1/WKT2 keyword-specific production,
  ordering rule and arity is implemented.

## Verification

Focused parser regressions cover each rejected delimiter/argument shape, depth and byte bombs,
control characters and trailing statements while accepting square/round syntax and doubled-quote
escaping. The full GeoPackage suite passes 67 tests with the deployment fixture explicitly ignored;
related all-target/all-feature Clippy passes with warnings denied and formatting is clean.

## Consequences

Malformed balanced text can no longer pass activation solely because its CRS is outside the built-in
semantic profile. Bare terminal lexical validation is refined by ADR 0282. ADR 0292 aligns nested
element keyword characters with this parser so standard numeric and underscore names are not
misclassified. Remaining keyword productions and ordering, custom or undefined transformations and
live reference differential remain HOLD work.
