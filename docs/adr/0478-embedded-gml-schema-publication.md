# ADR 0478: Publish bounded embedded GML schemas without redirects

## Status

Accepted, with WFS 2.0 qualification still on hold.

## Context

The exact `d55ff80` candidate passed the 17-case differential matrix and the
three PostGIS parity cases. Its fresh seven-suite qualification set passed WMS
1.1 and WMS 1.3, but WFS 1.0 stopped at 278 passes, 10 direct failures and two
inherited failures. All leaf failures were `DescribeFeatureType` validation
failures. The advertised same-origin GML schema locations returned HTTP 307 to
public schema hosts; TEAM Engine did not follow those redirects and attempted
to parse an empty response body as XSD.

## Decision

TasteGeo embeds the baseline GeoServer GML 2.1.2, GML 3.1.1, GML 3.2.1 and
XLink schema documents and serves them directly below `/schemas/`. The build
script generates an exact path-to-bytes table and fails closed unless the
schema set contains exactly 66 XSD files. Symlinks, empty files, files larger
than 256 KiB, an aggregate larger than 2 MiB, DTD declarations and entity
declarations are rejected. Unknown or traversal-shaped paths return 404. The
route performs no redirect and no outbound fetch.

## Verification

- The failure-first route test observed HTTP 307 where HTTP 200 was required.
- Focused route tests now prove HTTP 200 XML for all three GML roots,
  representative nested imports and XLink, and HTTP 404 for traversal input.
- An isolated four-request live capture passed 4/4 for WFS 1.0
  `DescribeFeatureType` and its transitive schema documents.
- The embedded GML 2.1.2 schema compiled offline with `xmllint` against a
  minimal `gml:geometryProperty` instance.
- Fresh standalone TEAM Engine diagnostics passed WFS 1.0 at 290/290 and WFS
  1.1 at 99/99.
- Workspace formatting, all-target/all-feature Clippy with warnings denied,
  unit tests and documentation tests passed.

WFS 2.0 remains at 278 applicable passes, 12 direct failures and 522 official
optional-profile skips. Ten failures are comparison requests returning HTTP
400, one is an exception-code mismatch for invalid `boundedBy`, and one is a
paging response without `next`.

## Consequences

The failed `d55ff80` qualification directory is preserved and cannot be
resumed, spliced or promoted as release evidence. A new complete seven-suite
set may be started only after the WFS 2.0 failures are fixed and a new exact
source commit, release binary and environment identity have passed the focused
and differential gates.
