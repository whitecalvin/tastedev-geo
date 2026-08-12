# ADR 0117: Streaming deadlines cancel backends independently of socket polling

## Context

The request timeout middleware bounds handler execution, and dropping a polled WFS response body
drops its bounded datastore stream. Under socket backpressure, however, Hyper may stop polling the
body. A deadline stored only inside that body is then not polled either, so a disconnected or very
slow client can retain a backend query until the transport notices the connection state.

## Decision

Attach the WFS query cancellation token to the service response. The HTTP stream adapter starts an
independent bounded timer that cancels this token at the configured total request deadline. Body
drop also cancels the token and aborts the timer; normal completion drops the adapter and performs
the same idempotent cleanup. The stream-local deadline remains responsible for emitting a typed
timeout when the body is actively polled.

Verify the boundary through both a direct pending-stream regression and a real TCP client that
reads an initial response then stops consuming and disconnects. The TCP test must observe backend
cancellation within the configured deadline even when socket backpressure prevents another body
poll.

## Consequences

WFS streaming backend work is bounded by request time independently of client read progress.
PostGIS receives the same cancellation token and can issue protocol cancellation. This evidence
proves candidate resource containment; it does not prove identical reference-server timing or
complete the cross-server cancellation/slow-client differential gate.
