# ADR 0512: Expand optional OGC profiles only through executable bounded contracts

## Status

Accepted on 2026-08-28 for implementation and local verification. Official CITE requalification
remains pending.

## Context

The native seven-suite run passed its active applicability policy but reported conditional skips for
WFS 2.0 and WMTS 1.0. Turning those skips into passes requires real advertised behavior, fixtures and
datastore capabilities; changing the evidence totals or advertising unsupported operations would be
incorrect.

## Decision

- WMTS GetCapabilities now performs bounded version, AcceptVersions, AcceptFormats, Sections and
  UpdateSequence processing. Capabilities include Themes and WellKnownScaleSet metadata. Optional
  sample dimensions are modeled, advertised, validated, included in cache identity and forwarded to
  the WMS render request only when a layer explicitly supplies them.
- WFS capabilities derive spatial, temporal and join claims from the active store capabilities.
- WFS managed stored queries use an in-process, 256-definition registry. Create and Drop are write
  authorization operations. The immutable standard GetFeatureById query cannot be replaced or
  removed.
- Managed definitions accept only the standard WFS query-expression language and two bounded
  templates: one parameterized feature type, or one fixed feature type and property with a
  parameterized PropertyIsLike predicate. Arbitrary languages and executable expression extensions
  fail closed.
- Stored-query invocation expands to the ordinary typed GetFeature planner before resource-level
  authorization. This preserves catalog canonicalization, datastore limits, streaming and
  cancellation rather than creating a second execution path.
- A transactional WFS handler owns a bounded feature-version manager. It stores complete immutable
  snapshots, implements version=1 and previousRid transaction results, transitions members through
  valid/superseded/retired, and executes FIRST/LAST/PREVIOUS/NEXT/ALL navigation. Capabilities claim
  feature versioning and version navigation only while that executable manager is attached.
- The manager defaults to process-local storage, while an explicitly configured bounded file backend
  retains the same history across restart and every supported handler rebuild path.

## Verification

The WFS, WMTS and server unit suites pass, including an HTTP Create, invoke, list, drop and rejected
post-drop stored-query lifecycle, plus the CITE-active feature insert, update, replace, retire and
version-navigation lifecycle. Format checks and clippy with warnings denied pass for the affected
crates.

## Consequences

This increment reduces implementation gaps but does not itself prove zero official skips. WMTS
dimension data now has an explicit bounded isolated data-dir fixture source. Transaction and lock
advertisement still depends on a transactional datastore and explicit durable lock backend. Spatial
and temporal CITE groups depend on matching fixture schemas and values. The WFS 2.0 suite also owns
conditional Basic-profile branches, and its WFS 2.0.0 locking suite contains a version-conditioned
branch; those cannot be represented as product passes without satisfying the suite prerequisites.
