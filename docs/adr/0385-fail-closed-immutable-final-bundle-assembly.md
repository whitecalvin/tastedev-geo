# ADR 0385: Fail-closed immutable final bundle assembly

## Status

Accepted.

## Context

The final acceptance gate already validates exact artifact bytes, structured signature results, and
the complete directory inventory. Before this decision, an operator still had to hand-author the
schema 3 input and copy more than sixty logical artifacts into that directory. A typo, stale
component fragment, cross-bound signature result, path alias, or source mutation could therefore
produce a package that was difficult to audit even though the final gate would eventually reject
it.

An assembly step must not become a second acceptance authority. It can prepare immutable input, but
only `final-acceptance-gate` may make the release decision and materialize a passing report.

## Decision

Add `assemble-final-acceptance-bundle` to `compat-tests`.

The assembler consumes a bounded schema 1 manifest, a non-symlink source root, exactly nine required
component fragments, and the exact logical artifact set. It:

- parses the acceptance binding, release policy, release evidence, and component fragments with
  deny-unknown-fields schemas;
- requires every component fragment to identify one distinct required component and to report
  `pass`;
- derives the complete logical ID and digest set instead of trusting a caller-provided final set;
- copies each source through a bounded open handle, hashes it during the copy, rereads it, and rejects
  mutation or digest drift;
- assigns deterministic portable paths under a newly created `artifacts` directory;
- reparses copied common artifacts and every structured signature-verification result, including the
  shared binding, policy, and raw-evidence digests;
- requires the embedded final evaluator to reach `pass` before and after copying, while withholding
  any release PASS marker until the independent final gate runs;
- removes the newly created output tree on any failure; and
- writes canonical schema 4 `final-bundle.json` beside, not inside, the exact artifact root. ADR
  0387 additionally requires the materialized component policy and all standardized reports.

Source paths are relative, portable ASCII paths with bounded depth. Symlink components, aliases,
duplicate IDs, missing or extra artifacts, existing output, and source/output overlap are rejected.
The output message is `READY_FOR_FINAL_VERIFICATION`, never a release `PASS`.

## Consequences

Final package layout is deterministic and no longer depends on ad hoc copy commands. Shared bytes
used by several logical IDs still require separate declared source paths and become separate output
files. The final gate remains mandatory and independently repeats byte, structured document,
directory inventory, aggregate decision, and PASS-only report checks.

The assembler cannot create missing external evidence, signatures, trust roots, or production
observations. A successful local assembler self-test is implementation evidence only.
