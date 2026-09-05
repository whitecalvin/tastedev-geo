# ADR 0020: Atomic OWS handler reload

## Status

Accepted for the read-only core profile.

## Decision

- Requests execute against an `Arc` snapshot acquired from `ReloadableOwsHandler`; the read lock is released before awaiting protocol or datastore work.
- Reload performs the complete read-only import, catalog validation, store assembly, active-catalog pruning and WFS schema discovery before acquiring the publication write lock.
- Only a fully constructed composite handler is swapped into the active slot. Import, validation, secret, backend or schema failures leave the previous handler and generation unchanged.
- Each successful publication increments a monotonic generation counter. Bootstrap issues are returned with the new generation as a reload report and never embedded in request responses.
- A poisoned synchronization lock is recovered with its contained snapshot because handler construction occurs outside the critical section and publication is a single assignment.

## Consequences

Concurrent requests see either the complete previous snapshot or the complete replacement, never partially updated catalog/store state. Long-running requests retain their original handler safely. Automatic file watching, debounce, administrative reload authorization and backend connection draining remain operational follow-up work.
