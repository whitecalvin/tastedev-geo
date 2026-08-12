# ADR 0227: Service parser coverage fuzz target

## Status

Accepted.

## Context

The declared security strategy names CQL, OGC Filter XML, SLD/SE, WKT/WKB/GeoJSON, and image
decoders as parser fuzz surfaces. Coverage-guided targets existed only for the geometry codecs and
GeoTIFF container. CQL, Filter XML, and SLD had deterministic corpora but no libFuzzer campaign.

## Decision

- Add one `service_parsers` fuzz target that submits the same bounded byte input to common KVP,
  WFS/WCS XML request contexts, Filter XML and SLD parsers and, when UTF-8, to CQL.
- Fix the target input ceiling at 64 KiB and use explicit token, node, depth, literal, element, and
  text limits below or equal to the public parser defaults.
- Keep the target free of environment, filesystem, network, catalog, or secret inputs.
- Run the target in the local ASan preflight and as an independent scheduled hosted campaign.
- Expand the hosted evidence verifier and final workflow gate to require exactly three successful
  target summaries with positive coverage and executed-unit counts and no crash artifacts.

## Verification

- All three libFuzzer/ASan targets pass a five-second local campaign with isolated temporary
  corpus/artifact roots and cleanup.
- The hosted-evidence self-test accepts the exact three-target set and rejects tampering.
- Scheduled hosted duration and retained artifact review remain required before `FUZZ-002` or the
  release security gate can pass.

## Consequences

The core request and service parser surface now has coverage-guided execution in addition to deterministic
corpora. This does not replace hosted campaign evidence, crash triage, distributed runtime
controls, or final Linux/OCI native linkage review.
