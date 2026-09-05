# ADR 0072: Authenticated role differential contract

## Status

Accepted as an execution contract; live evidence remains HOLD.

## Decision

The reference capture accepts either a bounded raw bearer token variable or a bounded complete
Basic/Bearer authorization value variable, never both. Candidate capture has explicit reader and
administrator modes backed only by the two allowlisted differential token variables. Authenticated
mode disables anonymous reads. Reader mode configures the read token; administrator mode configures
both distinct read and administrator tokens because the production dual-token authenticator requires
the complete role pair, while requests use only the selected role credential. The administrator
principal carries both `administrator` and `reader`, matching the additive administrative identity
expected by the role-policy differential.

The live gate captures the same five read-only WMS, WFS, WMTS, WCS and REST requests for distinct
reader and administrator identities on both servers. It compares ordered request identity, exact
status and normalized Content-Type, applies the core Capabilities structural comparator to all eight
OGC documents, then scans textual evidence for all four credentials. Captures continue to remove
authorization and session headers and redact configured secrets.

## Consequences

No credential value is accepted on a command line, written to a fixture, or emitted in the result.
The four variable names are reported when absent. This runner does not prove DIFF-015 until an
operator configures corresponding identities on the reference server and a live run passes.
The current contract requires ten authorization decisions and eight Capabilities structural
comparisons. The earlier six-request PASS remains historical evidence and does not satisfy this
expanded clean-source release contract; see ADR 0439.
