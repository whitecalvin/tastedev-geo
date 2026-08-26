# ADR 0499: Remaining boundary and anonymous differentials are standalone

## Context

DIFF-007, DIFF-008, and DIFF-010 still delegated to a generic implementation-required runner even
though their fixed request corpora and prior reference semantics were documented. This prevented
the declared 17-case matrix from having complete executable source closure.

## Decision

Use one shared bounded runner with explicit manifests for the nine cross-service errors, five
anonymous authorization decisions, and seven resource boundaries. Error cases require exact status,
base media type, and OGC exception semantics. The two negative WFS paging cases require normal XML
semantics because GeoServer ignores those negative values. Anonymous observations omit the
Authorization header entirely and start the isolated candidate in its explicit anonymous-read-only
profile; management REST remains denied with HTTP 401.

The source-closure gate validates all manifests, markers, cardinalities, and mutation-sensitive
self-tests. Release-evidence mode additionally requires a clean Git source and a pinned candidate
binary digest.

## Evidence

Clean source revision `435e07ff5e7f71ba6ee00dbb6caa47095eba055b` passed DIFF-007 9/9,
DIFF-008 5/5, and DIFF-010 7/7 against the current reference with digest admission enabled.

## Consequences

All declared cases now have standalone live implementations. This does not itself prove the
aggregate 76-request matrix or create signed differential component evidence; both remain separate
release gates.
