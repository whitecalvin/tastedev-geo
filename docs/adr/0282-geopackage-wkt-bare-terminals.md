# ADR 0282: GeoPackage WKT bare terminals

## Status

Accepted for GeoPackage CRS definition activation.

## Context

ADR 0281 separated arguments correctly but initially treated any delimiter-free bytes as a bare
terminal. That admitted punctuation, mixed numeric text and non-finite spellings which are neither
WKT identifiers nor usable numeric values.

## Decision

- An unquoted terminal beginning with an ASCII letter or underscore is one ASCII alphanumeric or
  underscore identifier. A following punctuation character cannot silently become part of it.
- All other bare terminals must parse completely as a finite `f64`; signs, decimal notation and
  exponents remain supported.
- Reject case-insensitive `NaN`, `Inf` and `Infinity` even though their spelling resembles an
  identifier. Quoted text is unaffected.

## Verification

Focused cases reject punctuation terminals, mixed number/text, non-finite and overflowing numbers,
and hyphenated identifiers while accepting signed exponent notation and camel-case identifiers. The
GeoPackage suite passes 67 tests with one deployment fixture ignored; related Clippy and formatting
pass with warnings denied.

## Consequences

All syntactically accepted bare WKT arguments now have a bounded identifier or finite-number lexical
meaning. ID and legacy AUTHORITY productions are handled by ADR 0283. Other keyword-specific
terminal domains, productions and ordering remain HOLD work.
