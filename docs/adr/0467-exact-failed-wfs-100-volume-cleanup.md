# ADR 0467: Exact failed WFS 1.0 volume cleanup

## Status

Accepted as a precondition for a separately approved retry.

## Context

The first isolated Apply failed and intentionally retained two volumes. A broad Compose `down -v`,
volume prune, force removal, or hand-copied names could delete unrelated data or erase evidence that
does not belong to the failed attempt.

## Decision

- Cleanup requires the create-new attempt and result records to prove exactly one nonzero Apply result
  for the isolated project with valid chronology.
- Cleanup requires an explicit attempt index. Attempt 1 uses legacy unsuffixed evidence; later
  attempts use an exact numeric suffix. Cross-index records are rejected, cleanup attempt/result use
  the same suffix, and future records require project binding on both sides. The historical attempt 2
  schema without project fields is accepted only for attempt 2.
- Future attempt/result evidence is written by the launcher itself. Cleanup self-tests accept its
  project-bound attempt 3 schema and reject the same records when both project bindings are absent.
- The current Compose model must declare exactly two logical volumes. Actual volumes are discovered
  only by exact project label, must have exactly the same two logical labels, and must have no
  referencing container.
- Containers and networks for the project must already be zero. Cleanup cannot mutate either.
- Default invocation reports the exact cardinality and HOLD without deletion. Only explicit `-Apply`
  creates cleanup attempt/result records and invokes one non-forced `docker volume rm` command over
  the complete verified set.
- Static policy permits only Docker `ps`, `network ls`, `compose config`, `volume ls/inspect`, and the
  single exact volume removal. Prune, force, and every other mutation are rejected.
- `SUPPLY-053` executes the policy self-test in the automated security matrix.

## Verification

Failure-first rejected the missing cleanup tool. Static-policy development then reproduced and fixed
an over-broad rule that mistook read-only `network ls` for mutation. Self-tests reject a successful
Apply result, a cross-index or unbound future record, truncated logical volume set, and omitted Apply
approval. Actual attempt 2 validation finds two exact unused failed volumes, exits HOLD, and leaves
volume delta zero.

## Consequences

No attempt 2 volume was deleted by this change. A new operator approval is still required for exact
cleanup and one fresh zero-state Apply. The failed attempt remains preserved and live readiness stays
HOLD.
