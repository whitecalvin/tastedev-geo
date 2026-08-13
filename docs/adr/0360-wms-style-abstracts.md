# ADR 0360: WMS style abstracts

## Status

Accepted.

## Context

Configured SLD documents may contain a direct `UserStyle/Abstract`. The live reference publishes that text for each catalog-backed WMS style instance and also publishes a deterministic abstract for synthetic layer-group styles. Internal XML whitespace is observable and must not be collapsed.

## Decision

- Import at most one direct `UserStyle/Abstract` from each bounded SLD document.
- Limit the decoded value to 8,192 bytes, reject DTD/entity declarations and non-whitespace control characters, trim only outer whitespace, and preserve internal whitespace exactly.
- Publish the imported value between the WMS style title and legend metadata.
- Publish a synthetic group style abstract as `Default style for {public-group-name} layer`.
- Keep title and abstract parsing limits independent and retain the existing fail-closed catalog snapshot behavior.

## Evidence

- Catalog tests: 16 passed and one environment-dependent test remained ignored.
- WMS tests: 26 passed; catalog, WMS, and server documentation tests passed.
- Workspace formatting and catalog/WMS/server all-target, all-feature Clippy with warnings denied passed.
- A fresh configured candidate capture completed all 15 fixtures. Reference and candidate each contain 41 style abstracts, and all 50 shared style instances match both abstract presence and exact text.
- An initial control-character policy rejected legal XML whitespace and prevented startup. A subsequent whitespace-collapsing implementation matched presence for 46/50 and exact text for 44/50. Both were rejected before the final outer-trim-only policy.

## Consequences

WMS style abstracts now preserve the reference's observable SLD whitespace while remaining bounded and fail-closed. No abstract is invented for catalog styles whose source omits it.
