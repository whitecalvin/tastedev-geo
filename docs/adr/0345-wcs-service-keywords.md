# ADR 0345: Bounded WCS service keywords

## Status

Accepted.

## Context

The configured WCS service file contains repeated keyword strings and the reference publishes them in one OWS Keywords container. The generic service leaf importer only retained direct singleton elements, so the candidate omitted this metadata.

## Decision

- Add bounded service keywords to imported metadata and parse only `keywords/string` descendants.
- Reuse the safe XML input, depth, fragment and entity rules; accept at most 64 non-empty values.
- Validate every keyword before serialization and publish one OWS Keywords container before ServiceType.
- Keep values in the catalog snapshot only; diagnostics and evidence expose counts, never keyword text.

## Evidence

- Catalog tests 16 pass with one environment integration ignored; WCS tests 8 and both doc suites pass.
- Formatting and catalog/WCS/server all-target/all-feature Clippy with warnings denied pass.
- A rebuilt candidate preserves status and media type 15/15. Reference and candidate both contain one WCS Keywords container with four Keyword children.

## Consequences

Configured WCS descriptive keywords now survive read-only data-directory import. Full WCS Capabilities parity remains HOLD because version/profile, coverage summary and service-extension structures still differ.
