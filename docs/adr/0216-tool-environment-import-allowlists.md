# ADR 0216: Tool environment import allowlists

## Status

Accepted.

## Context

Several PowerShell entry points read the project `.env` file before starting Cargo or an owned
candidate process. Four scripts used a generic uppercase-name parser and could therefore import
unrelated tokens, endpoints, credentials, or path settings even though each workflow needed only
two or three named variables. Redacting command output does not remove the unnecessary authority
granted to the child process.

## Decision

- Every generic `.env` importer has an exact, local allowlist checked before reading or assigning
  the parsed value.
- Candidate capture and catalog diagnostics may import only `GEOSERVER_DATA_DIR` and
  `POSTGIS_URL`.
- The data-dir rehearsal may import only `GEOSERVER_DATA_DIR` and `POSTGIS_URL`.
- The slow-client differential rehearsal may additionally import `REFERENCE_URL`.
- `tools/test-env-import-policy.ps1` inventories all scripts that combine a generic uppercase
  parser with process-environment assignment. It fails if an importer is added, removed, or its
  ordered allowlist changes without an explicit policy review.
- The policy check reads source text only. It never reads `.env` and never serializes an
  environment value.

## Verification

- The policy gate covers four generic importers and reports only the importer count and PASS.
- All changed PowerShell files pass parser validation.
- Catalog diagnostics completed against the configured data directory while emitting only bounded
  catalog and issue-code counts.
- The data-dir rehearsal completed all four isolated cases with the restricted two-variable
  allowlist.
- The policy gate is part of `tools/test-phase0.ps1`, so the code-only Phase 0 gate fails on future
  generic-import drift.

## Consequences

The tools retain the operating-system environment inherited by PowerShell and by
`ProcessStartInfo`; this decision constrains project `.env` ingestion rather than attempting to
reconstruct a portable minimal OS environment. Workflows that genuinely need another project
setting must change the explicit policy and its regression together.
