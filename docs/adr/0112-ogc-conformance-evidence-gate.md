# ADR 0112: OGC conformance evidence is fail-closed

## Context

The core profile has unit, contract, fixture, image, numeric, and live differential tests for
WMS, WFS, WMTS, and WCS. Those tests are necessary regression evidence, but they are not an
external standards-suite result and must not be reported as OGC conformance certification.

## Decision

Maintain `docs/ogc-conformance-matrix.json` as the machine-readable boundary between automated
internal coverage and external suite evidence. The verifier requires OWS and every declared core
service, executes each internal test with exact one-test cardinality, and requires an explicit
external-evidence row for WMS, WFS, WMTS, and WCS.

The normal verifier reports `HOLD` while external evidence is pending. Release-evidence mode exits
non-zero in that state. Removing a service, running zero tests, or relabeling an unsupported status
also fails closed.

## Consequences

CI detects regression in the executable internal contracts without claiming certification.
Release readiness remains HOLD until the declared version and operation profiles have complete
OGC CITE (or an approved equivalent) reports and any differences are reviewed. The current WCS
declaration remains 1.0.0; a 2.0.x claim requires a separate version-specific matrix and suite.
