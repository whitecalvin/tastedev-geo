# ADR 0201: GeoPackage schema metadata uniqueness

## Status

Accepted as partial core-profile compatibility.

## Context

SQLite reports `notnull=0` for an `INTEGER PRIMARY KEY` alias even though feature
identifier values cannot be null. The adapter therefore advertised a nullable public
identifier. It also allowed duplicate joined feature geometry metadata to overwrite
the same in-memory map entry silently.

## Decision

- Derive attribute nullability from both the PRAGMA not-null flag and primary-key
  position; every primary-key attribute is non-null in the public schema.
- Reject a second metadata row for an already discovered feature table with
  `InvalidSchema` instead of applying last-row-wins behavior.
- Perform duplicate rejection before publishing any schema or opening a query stream.
- Keep the existing single declared `INTEGER` primary-key requirement and geometry
  metadata validation independent.

## Consequences

DescribeFeatureType and internal schema consumers receive a non-null identifier
contract, and malformed duplicate metadata cannot select an arbitrary geometry
declaration. Tests cover public identifier type/nullability, duplicate activation
rejection, and the catalog-to-WFS vertical. Broader core-table constraint validation
and deployment-owned containers remain pending.
