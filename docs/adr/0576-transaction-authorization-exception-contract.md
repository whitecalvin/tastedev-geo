# ADR 0576: Preserve the WFS transaction exception contract during authorization

## Status

Accepted locally after the Attempt 44 authenticated-preflight failure.

## Context

Attempt 44 successfully materialized and verified the combined fourteen-table WFS 1.0 PostGIS
profile, but stopped before every official suite. The WFS 2.0 authenticated preflight submitted an
invalid insert through the same stale `REQUEST=GetCapabilities` URL shape used by TEAM Engine and
expected HTTP 400 with `InvalidValue`.

Transaction type names are resolved once before authorization so policy decisions can include every
affected feature type. That resolver used the generic WFS exception mapper. It therefore converted
an unknown transaction type to `InvalidParameterValue` before the transaction handler could apply
the transaction-specific `InvalidValue` contract.

## Decision

- Use the transaction exception mapper for transaction resource-name resolution.
- Treat an invalid transaction `TYPENAMES` value as `InvalidValue`, matching the downstream parser
  and fixed authenticated-preflight contract.
- Cover the exact XML POST shape, including the stale GetCapabilities query, with an HTTP regression
  test that requires status 400 and `InvalidValue`.
- Persist a bounded HTTP observation before future preflight assertions: status, response byte count,
  response SHA-256 and a validated exception code only. Never persist the response body.
- Keep Attempt 44 immutable and non-resumable. A rebuilt source-bound candidate and zero-state
  Attempt 45 require separate authorization.

This changes application source and invalidates reuse of the exact-v0.1.3 binary for a later attempt.
It does not authorize another candidate build or official suite execution.
