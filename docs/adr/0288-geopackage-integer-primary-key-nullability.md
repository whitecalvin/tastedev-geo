# ADR 0288: GeoPackage integer primary-key nullability compatibility

## Status

Accepted for read-only GeoPackage activation.

## Context

SQLite reports the implicit nullability of an `INTEGER PRIMARY KEY` differently from an explicit
`INTEGER NOT NULL PRIMARY KEY` through `PRAGMA table_info`. GeoPackage declares `srs_id` as a
non-null integer primary key, while both forms have the same rowid-alias non-null semantics. Requiring
one pragma flag representation rejected a standards-shaped deployment container before any data was
read.

## Decision

- Treat an integer primary-key column as semantically non-null when SQLite reports either implicit
  primary-key nullability or an explicit `NOT NULL` declaration.
- Keep exact nullability checks for every non-primary-key core metadata column.
- Preserve all existing exact type, primary-key ordinal, default, unique and foreign-key checks.

## Verification

The core metadata drift regression accepts an explicitly non-null integer primary key while retaining
the malformed-column rejection cases. The configured deployment-owned GeoPackage passes every
read-only activation stage, and its SHA-256 is unchanged before and after the test.

## Consequences

The adapter accepts both SQLite spellings of the same integer rowid primary-key constraint without
weakening any other core metadata contract. The available deployment GeoPackage fixture is now
verified rather than ignored evidence; broader deployment inventories remain environment-specific.
