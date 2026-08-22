# ADR 0435: Release evidence directory durability

- Status: accepted
- Date: 2026-08-22

## Context

Release-gate reports and final bundle artifacts synced file contents but did not sync the directory
entries that made newly created files and directories reachable. A successful return or READY line
therefore did not prove those entries would survive a crash. Failure cleanup likewise removed a
new file without durably flushing that deletion.

## Decision

After a verified create-new report has been reread and matched to its created OS file identity,
flush its direct parent directory and recheck the identity. When failure cleanup removes the
identity-owned file, flush the parent directory on a best-effort basis. Open directories directly
on Unix and use a backup-semantics directory handle on Windows.

Before final bundle READY, enumerate a bounded link-free directory tree, flush directories from the
deepest leaves through the output root, and then flush the output root's parent. Register successful
report persistence, cleanup persistence, and complete bundle-tree persistence as `SUPPLY-038`
through `SUPPLY-040`, with actual platform directory-handle execution registered as `SUPPLY-041`.

## Consequences

Successful Rust release reports and assembled bundles now include directory-entry durability in
their persistence boundary. A platform that cannot flush the required directory handle fails
closed instead of claiming success. These controls do not synthesize a PASS decision, signature,
production observation, or final acceptance evidence.
