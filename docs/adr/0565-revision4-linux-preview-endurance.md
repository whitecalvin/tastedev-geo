# ADR 0565: Accept the Revision 4 Linux preview endurance result

## Status

Accepted on 2026-09-08 for source revision
`bcc16f250544236ac8d7a84e46e843674f7e8fad`.

## Context

The earlier Windows Revision 4 attempt stopped at 17,880 seconds because its host-memory gate
failed. It had no completion summary and remains preserved failure evidence. A separate Ubuntu
x86_64 preview host subsequently started one new zero-state attempt. That process was monitored
without restart, resume, checkpoint splicing or duplicate execution.

## Decision

Accept Attempt 2 as the completed Revision 4 Linux preview endurance result because all fixed
admission and completion checks pass:

- requested and completed duration are both 86,400 seconds;
- one candidate process served 306,396 paired requests;
- WMS, WFS, WMTS and WCS each completed 76,599 pairs;
- reference and candidate error counts are both zero;
- candidate readiness and the host-memory requirement remained preserved;
- source, candidate binary, bounded qualification, boot identity and final checkpoint/summary
  bindings pass;
- the remote verifier and an independently downloaded 19-file transfer bundle both pass digest
  verification; and
- persisted text contains no configured secret value or credentialed connection URI.

The structured result is
`docs/evidence/revision4-linux-preview-bcc16f2-attempt2.json`. The complete local transfer bundle is
kept outside Git under `.qualification-evidence/` and is explicitly marked
`release_evidence=false`.

## Consequences

The Revision 4 functional/endurance execution gate is complete for the Linux preview profile. The
previous incomplete checkpoint is not reused or relabeled. This decision does not turn preview
evidence into signed release evidence and does not authorize signing, GitHub workflows, production
deployment, distributed qualification, an independent FFI audit or final release acceptance.
