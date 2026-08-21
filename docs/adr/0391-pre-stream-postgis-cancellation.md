# ADR 0391: Pre-stream PostGIS cancellation is explicit

## Status

Accepted on 2026-08-19; candidate verified, reference parity remains HOLD.

## Context

The PostGIS feature and join paths awaited `query_raw` before constructing the stream object whose
drop guard sends a PostgreSQL CancelRequest. A client disconnect while the initial query was still
blocked therefore dropped no cancellation guard. A lock-based live probe observed the backend query
remaining active after disconnect on both the reference and candidate.

## Decision

- Arm a transport-aware cancellation guard before awaiting the initial feature or join query.
- Race that query against the request cancellation token and send a CancelRequest on explicit
  cancellation.
- If the HTTP service future is dropped before a stream exists, have the guard asynchronously send
  the same CancelRequest from `Drop`.
- Verify the pre-stream cancellation with a real PostgreSQL sleeping view and with an external
  lock-wait observer that changes no schema or fixture data.

## Consequences

The candidate now removes the observed lock-wait query before the lock is released and recovers for
a follow-up request. The configured reference still leaves its backend query waiting until lock
release, so DIFF-016 remains HOLD rather than weakening the cancellation contract or calling the
shared former failure parity.

The 2026-08-19 reference restart and repeat probe produced the same result. The reference runtime is
Jetty 12.1.10. GeoTools 36 exposes `JDBCCallbackFactory`/`JDBCReaderCallback`, including
`beforeQuery(Statement)`, and resolves a factory through the datastore parameter or
`gt2.jdbc.callback`. That SPI can register or time-bound a statement, but it does not itself observe
an HTTP peer disconnect while the synchronous servlet thread is blocked in JDBC. Exact reference
parity therefore requires test-instance instrumentation that binds the Jetty request/connection
lifecycle to the active JDBC statement and calls `Statement.cancel()` when that connection fails.
A fixed query timeout alone is not accepted as disconnect parity.

The verification extension is compiled against the deployed reference's GeoServer 3.0.0 and
GeoTools 35.0 APIs. It binds a Jetty connection listener during OWS dispatch, tracks at most 64
active statements per connection, cancels them on connection close, and leaves JDBC work outside
an OWS request untouched. Four unit tests cover close cancellation, normal release, registration
after close, and the non-OWS no-op boundary. JAR structure plus reversible install/audit/rollback
deployment fixtures pass. The extension and startup property are installed on the reference host,
but the live parity decision remains HOLD until that JVM is restarted and DIFF-016 passes.

The first instrumented restart failed before the reference query reached PostgreSQL. The bounded
public exception category identified the pinned-Jetty reflection boundary: the Spring request
wrapper's web-application class loader correctly hides container implementation packages. The
extension now obtains the actual ServletContext implementation's container class loader through
the Servlet API and performs the Jetty reflection there, without weakening Jetty hidden-class
policy. A hash-checked managed upgrade replaced only the extension JAR; the corrected live decision
remains HOLD until the reference JVM loads that replacement and the lock-wait probe is repeated.

The corrected extension was subsequently loaded by a normal reference JVM restart. The final live
probe observed lock wait, transport-disconnect cancellation, and follow-up recovery on both the
reference and candidate twice consecutively. `DIFF-016` is therefore an `automated-live` case with
four externally issued probe requests; the broader differential gate remains HOLD only for its
separately tracked pending cases.
