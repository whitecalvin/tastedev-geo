# ADR 0072: WFS provider and truthful capabilities contract

## Status

Accepted.

## Decision

- Global GeoServer contact metadata is imported with a dedicated bounded streaming XML reader.
  Only the eleven allowlisted contact fields beneath `contact` are retained; processing
  instructions, document types, entity declarations, excessive depth, node count, field size,
  and file size fail closed.
- WFS 2.0 capabilities publish the imported OWS `ServiceProvider`, bounded service keywords,
  operation parameters, operation-level constraints, and FES conformance constraints.
- Capabilities advertise only executable production operations. Transaction, locking,
  stored-query management, remote resolve, joins, temporal predicates, and other unavailable
  profiles remain explicitly false or absent even when the reference server advertises them.
- Missing or inaccessible vector resources are not copied from the reference capabilities into
  `FeatureTypeList`; publication continues to depend on the candidate catalog and datastore
  capability checks.

## Evidence and limits

- Catalog regression verifies nested contact import, predefined entity handling, bounds, and
  omission of invalid service metadata. WFS regressions verify escaping and the supported
  operation/filter structure.
- A fresh 14-request live capture retains status parity 14/14, base Content-Type parity 13/14,
  and semantic body parity 6/14. Both reference and candidate WFS documents now have the same
  five top-level sections, one `ServiceProvider`, and fourteen filter constraints.
- The reference exposes eleven WFS operations while the candidate exposes the three verified
  read operations. It also exposes nineteen feature types whose configured sources are not
  executable in the candidate environment. These remain release gaps, not approved equality.
- `resolve` and `CountDefault` are not advertised until their request behavior and service-setting
  propagation are implemented and differentially verified.
