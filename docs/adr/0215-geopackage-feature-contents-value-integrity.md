# ADR 0215: GeoPackage feature contents value integrity

## Status

Accepted as partial core-profile compatibility.

## Context

Feature discovery selected only the metadata values needed to construct a schema. It
did not read `gpkg_contents.last_change`, and a mixed-case value such as `Features`
could be ignored as non-feature content when another valid feature table allowed the
container to activate. GeoPackage Requirements 15 and 18 require the common DATETIME
lexical form and the lowercase `features` content type.

## Decision

- Reject any case-insensitive spelling of `features` that is not exactly lowercase
  before metadata reference checks.
- Select each feature contents row's `last_change` during bounded discovery and
  require the exact core `YYYY-MM-DDTHH:MM:SS.SSSZ` form and valid calendar/time
  fields using the existing GeoPackage-specific temporal validator.
- Classify either defect as activation `InvalidSchema`, before public catalog or
  feature publication.
- Keep contents bounding boxes informational, as the core standard does not require
  exactness or minimality; decoded feature geometry remains authoritative for query
  filtering.

## Consequences

Malformed feature content type casing and timestamp values can no longer disappear
from or enter the published catalog. Actual container regressions cover the formerly
accepted UTC-offset timestamp and mixed-case feature type. Extension-defined content
types, non-feature contents data rules, and deployment-owned containers remain
partial.
