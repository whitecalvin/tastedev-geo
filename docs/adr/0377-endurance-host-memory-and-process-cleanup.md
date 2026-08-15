# ADR 0377: Endurance evidence binds host memory and exact process cleanup

## Context

A zero-error revision 4 run stopped after a candidate WCS transport failure because redirected
candidate output was not consumed and could apply pipe backpressure. After bounded output draining
was added, another run stopped on a transient reference WCS response while the Windows host had
less than 1 GiB of free physical memory and the reference JVM had an approximately 8 GiB maximum
heap. A following 600-second qualification passed, but that does not establish 24-hour stability.
An earlier instrumentation candidate was also found listening after its parent had exited.

## Decision

Add an explicit `MinimumFreeMemoryMiB` contract to the Windows endurance runner. Measure free
physical memory before any existing evidence is removed and refuse to start below the configured
minimum. Record the configured threshold and start/current/minimum observations in every atomic
checkpoint. If a checkpoint observation falls below the threshold, write only incomplete state and
fail closed. Resume requires the same threshold and valid preserved memory evidence.

Release-intent runs use a minimum of 4096 MiB; short instrumentation may use the default zero while
remaining `release_evidence: false`. Drain candidate stdout and stderr asynchronously without
retaining content. Cleanup uses the owned process object to kill its process tree, waits for exit,
refreshes the observed state, and rejects a remaining listener. Instrumentation asserts listener
absence after success, transient-error, and forced-outage paths.

## Consequences

Low-memory hosts can no longer destroy an existing checkpoint or start a run that cannot satisfy
the declared resource condition. Checkpoints contain only numeric memory observations and no host,
path, endpoint, payload, command line, or credential. This gate does not repair reference-server
memory configuration and does not make a short qualification release evidence. Operators must
still provide a stable reference JVM and a fresh uninterrupted 86,400-second completed summary.
