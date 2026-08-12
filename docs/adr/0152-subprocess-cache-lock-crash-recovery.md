# ADR 0152: Cache mutation locks recover after process termination

## Context

Independent file descriptions exercised advisory exclusion, but did not prove that an OS process
terminating while it owned the mutation lock releases that lock and allows another process to
recover the cache root.

## Decision

The tile-cache test executable can enter a test-only child mode selected by a dedicated environment
variable. The child opens the validated empty lock file, acquires the exclusive OS lock, creates a
fixed empty readiness marker, and parks without releasing the guard. The parent suppresses child
output, removes the marker, verifies that a second cache open remains blocked, forcibly terminates
only its owned child, and requires cache open, tile publication, and checksum-verified lookup to
complete within a bounded timeout.

An RAII child owner kills and waits for the child on every parent exit path. The temporary root is
OS-managed and the test never serializes or prints its path, cache key, payload, digest, endpoint,
or credential.

## Consequences

The supported local filesystem releases the advisory lock on process death without a stale owner
token or manual repair. This evidence covers one killed cache-lock holder and immediate recovery;
it does not establish semantics for non-cooperating writers, remote/network filesystems,
cross-host partitions, or distributed cache consensus.
