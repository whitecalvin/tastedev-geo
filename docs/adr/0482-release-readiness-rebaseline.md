# ADR 0482: Rebaseline release readiness from current evidence

## Context

The current source contains extensive executable gates but lacked the root implementation plan,
implementation status, and release-readiness documents required by the operating objective. The
operator environment file and four earlier project-control documents were also absent. A preserved
revision 4 checkpoint was incomplete after the host-memory requirement failed.

## Decision

Create the three release tracking documents from directly inspected evidence. Mark every external or
long-running gate without current-source PASS evidence as HOLD or PARTIAL. Preserve the failed
revision 4 checkpoint and prohibit checkpoint splicing or automatic restart. Do not reconstruct the
missing operator-owned project-control documents from assumptions and do not materialize environment
values in the new documents.

## Consequences

The repository again has an explicit dependency-ordered plan and auditable readiness table. These
documents do not promote any gate, replace external evidence, authorize a GitHub workflow dispatch,
or constitute final acceptance.
