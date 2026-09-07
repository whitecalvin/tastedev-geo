# ADR 0567: Disable GitHub Actions

## Status

Accepted on 2026-09-08.

## Context

GitHub-hosted jobs incur account cost and are no longer an approved execution environment for
TasteGeo. Functional, fuzz, native staging and endurance evidence can be produced on
operator-controlled Windows and Ubuntu machines. Retaining workflow YAML would allow a push,
pull request, schedule or manual dispatch to start billable automation again.

## Decision

Disable Actions at the GitHub repository-permission boundary, remove every YAML file from
`.github/workflows`, and add a repository guard that fails whenever workflow YAML is reintroduced.
Pushing a branch or opening a pull request must have no GitHub Actions side effect.

Convert active policy tests from workflow-shape assertions to local/manual runner contracts:

- hosted fuzz validates the pinned local contract and downloaded evidence;
- container and build provenance validate repository scripts and native package policy;
- hosted build trace and component writers retain local self-tests;
- distributed evidence retains its bounded aggregation self-test without requiring a workflow;
- the security matrix enforces the zero-workflow policy.

Historical ADRs and evidence that mention earlier GitHub runs remain immutable audit history. They
do not authorize or reactivate Actions. GitHub-dependent signer utilities are dormant and must be
replaced by an independently hosted signing contract before the final signing stage.

## Consequences

GitHub Actions can no longer run or create cost from repository events. GitHub remains usable for
source hosting, branches, commits and pull requests. All future automated gates require an explicit
local or independently hosted invocation, and their artifacts must be transferred and verified by
digest. Existing signed evidence retains only its original historical identity.
