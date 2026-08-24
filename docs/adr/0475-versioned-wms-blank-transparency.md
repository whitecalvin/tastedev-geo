# ADR 0475: Versioned WMS BLANK transparency

## Context

The exact `f76fde8` candidate retained 17/17 reference differential parity but its fresh official
WMS 1.1 suite stopped at 84 pass, one direct failure and three inherited failures. The failing
mandatory assertion requires a PNG `application/vnd.ogc.se_blank` response to contain transparent
pixels when WMS 1.1.1 requests `TRANSPARENT=TRUE`. The configured WMS 1.3 reference fixture instead
returns an opaque background for its `BLANK` profile.

## Decision

Honor transparent PNG alpha for WMS 1.1.1 vendor BLANK exceptions only. Preserve the configured
GeoServer-compatible opaque WMS 1.3 BLANK response. Keep image dimensions, background channels,
format negotiation and all existing resource/output ceilings unchanged.

## Verification

The versioned unit regression passes. The WMS 1.3 differential fixture remains pixel-identical with
changed fraction zero, mean absolute error zero and SSIM 1.0. A new standalone official WMS 1.1
diagnostic passes 88/88 with zero direct or inherited failures. Workspace formatting, all-target
all-feature Clippy with warnings denied, unit tests and documentation tests pass.

## Consequences

The failed `f76fde8` seven-suite checkpoint remains non-resumable and release-ineligible. The
standalone WMS result is diagnostic and cannot be spliced into a release candidate set. A new clean
commit, regular release binary and fresh complete candidate-set run are required. Hosted/signing,
distributed production evidence, operator-manual endurance and final acceptance remain HOLD.
