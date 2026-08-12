# ADR 0207: GeoPackage attribute type and range integrity

## Status

Accepted as partial core-profile compatibility.

## Context

GeoPackage requirement 5 restricts core column declarations to a fixed type set and
defines BOOLEAN as integer 0 or 1, bounded integer subtypes, and FLOAT as a 32-bit IEEE
range stored in SQLite REAL. Affinity substring matching accepted declarations such as
`PAINT`, `VARCHAR`, and `CLOB`; decoding also normalized every nonzero BOOLEAN to true
and did not enforce subtype ranges.

## Decision

- Accept only BOOLEAN, TINYINT, SMALLINT, MEDIUMINT, INT, INTEGER, FLOAT, DOUBLE, REAL,
  TEXT, BLOB, DATE, and DATETIME in the core feature profile.
- Accept only positive decimal `TEXT(n)` and `BLOB(n)` parameter syntax; their
  informational maxima do not replace the stricter core scalar and row byte ceilings.
- Preserve values beyond an informational `n` without truncation or rejection when they
  remain within the independent scalar and aggregate row budgets.
- Preserve a per-table, per-attribute raw-value constraint alongside the public schema.
- Before owned conversion, require BOOLEAN integers 0 or 1, TINYINT/SMALLINT/MEDIUMINT
  values within their signed widths, and FLOAT SQLite REAL values that round-trip
  bit-for-bit through finite IEEE-754 binary32. Do not silently round a binary64 value
  into the declared FLOAT domain.
- Return the existing stable non-disclosing backend error for corrupt row storage.
- Do not map extension-declared attribute types through SQLite affinity. The extension mechanism
  rejects reader-affecting declarations on published content unless an explicit reader codec is
  implemented; a custom declared type remains invalid even if its extension row is syntactically
  valid or incorrectly labeled `write-only`.

## Consequences

Invalid declarations fail during activation and invalid subtype values cannot be
silently coerced or published through OGC serializers. Tests cover the complete core
declaration allowlist, malformed/extension declarations, BOOLEAN 2, TINYINT 128, FLOAT
overflow, non-representable in-range values, binary32 normal/subnormal/signed-zero
boundaries, values longer than declared informational TEXT/BLOB lengths without
truncation, custom-type registrations without a supported reader, cross-store behavior, and
catalog-to-WFS. The core profile now has a verified fail-closed boundary for extension-declared
types; adding an actual extension codec and deployment-owned containers remain follow-up
compatibility work.
