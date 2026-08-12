# ADR 0075: WMS service metadata contract

## Status

Accepted.

## Decision

- WMS capabilities publish the bounded imported service title/abstract and global contact through
  the WMS `Service` model, independently of the OWS provider representation used by WFS.
- The core WMS keyword profile is `MAP`, `WMS`, `GEOSERVER`. All values are XML escaped.
- Contact person/organization, position, postal address, voice, facsimile, and email follow the
  WMS 1.3 element order. `Fees` and `AccessConstraints` are explicitly `NONE`.
- Missing global contact omits `ContactInformation`; no synthetic personal or organization values
  are invented.

## Evidence and limits

- Unit regressions cover XML escaping and the keyword/contact/fees/access structure.
- Fresh live reference and candidate capabilities have the same eight ordered `Service` children,
  one contact block, and three keywords. Whole-document equality remains false because executable
  catalog layers, supported formats/CRS profiles, vendor extensions, and other capability sections
  still differ.
