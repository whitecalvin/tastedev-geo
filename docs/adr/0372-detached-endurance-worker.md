# ADR 0372: Long endurance runs use a detached output-free worker

## Context

A revision 3 run reached 540 seconds and 1,012 zero-error pairs but stopped when its supervising
tool shell was terminated. It shared redirected output handles with the supervisor, so it did not
provide an independent 24-hour process lifetime. The incomplete checkpoint is useful diagnostic
state but cannot be release evidence.

## Decision

Start long runs through a dedicated PowerShell worker launched with shell execution, a hidden
window, and no redirected parent handles. The worker invokes the existing bounded endurance runner
and discards its console streams; the atomic non-secret checkpoint and final summary remain the
only evidence outputs. Keep all duration, pacing, startup, consecutive-reference-failure, sample,
cache, and cleanup policies in the existing runner.

Verify the lifecycle with a complete 10-second detached run: the launcher must return while the
worker remains active, the run must write a completed revision 3 summary with zero errors, and the
worker must then exit. Only after this rehearsal may the same launcher start the 86,400-second run.

## Consequences

Ending a monitoring command no longer ends the endurance worker. A detached process still does not
survive host reboot, user-session termination, or external process cleanup and is not distributed
or hosted evidence. Operators monitor only bounded checkpoint fields; they do not retain URLs,
response bodies, exception text, environment values, paths, or credentials.

The managed development sandbox performs external descendant cleanup: a detached 86,400-second
worker was removed after 300 seconds and 504 zero-error pairs despite surviving its launcher. That
checkpoint is incomplete evidence. In this environment the run must remain attached to a yielded
tool execution cell; the detached launcher remains the operator path for a normal host or service
account where process lifetime is explicitly managed.
