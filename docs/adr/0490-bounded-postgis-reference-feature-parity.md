# ADR 0490: PostGIS reference feature parity is bounded and digest-bound

## Context

The differential component writer required per-feature-type status, base media type, and matched
count observations, but its standalone runner was an explicit unimplemented guard after the former
external tools tree disappeared. Basic SQL connectivity and reference-only schema/hits probes could
not establish that the TasteGeo candidate read the same published PostGIS relation.

## Decision

Run one isolated authenticated candidate against the operator-owned data directory and PostGIS
secret reference. For each allowlisted fixture feature type, issue the same bounded WFS 2.0 hits
request to the reference and candidate. Disable redirects, cap every body at eight MiB, parse only
bounded `numberMatched` or legacy `numberOfFeatures` values, and compare exact HTTP status, base media
type, and known matched count. Emit only sequential indexes and those non-secret result dimensions.
Release-evidence mode additionally requires a clean Git source and an explicitly verified candidate
binary digest. Candidate output, response bodies, endpoints, authorization values, tokens, and the
database connection string are never materialized in evidence.

## Consequences

The live diagnostic and clean digest-bound replay for the published fixture pass all three parity
dimensions. This supplies the feature-parity input expected by the differential component writer, but does not satisfy backend
cancellation, timeout, recovery, the remaining matrix cases, signature verification, or final
release acceptance.
