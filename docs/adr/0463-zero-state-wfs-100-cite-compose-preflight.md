# ADR 0463: Zero-state WFS 1.0 CITE Compose preflight

## Status

Accepted for WFS 1.0 qualification preparation.

## Context

ADR 0462 requires the destructive official WFS 1.0 fixture to run only in a disposable Compose
project. A textual runbook alone did not prove that the resolved Compose model used the intended
services and fixture, stayed inside the pinned source tree, avoided occupied ports, or had no stale
project resources before an operator started it.

## Decision

- A read-only preflight resolves the pinned base and WFS 1.0 override files with an isolated project
  identity. It never invokes Compose `build`, `create`, `up`, `start`, `run`, `exec`, `down`, or volume
  removal.
- The resolved model must contain exactly `postgres`, `geoserver`, and `teamengine`. Every bind source
  must remain beneath the pinned CITE root, and the already validated destructive SQL fixture must be
  an exact bind source.
- Published ports must be valid, distinct, and available. Active TCP listeners are checked before an
  exclusive bind probe so Windows address-reuse behavior cannot hide a conflict.
- Containers, networks, and volumes carrying the isolated project label must all be absent. The
  workspace must retain at least the configured bounded disk headroom.
- Configuration output is captured only in memory. Paths, ports, credentials, URLs, connection
  strings, and environment values are not emitted. Only cardinalities and PASS/HOLD are reported.
- `SUPPLY-050` executes the failure-first policy self-test in the automated security matrix.

## Verification

The initial policy test failed because the preflight did not exist. Its first implementation then
reproduced two defects: a Windows loopback listener was missed by an `Any` bind probe, and an unset
PowerShell native exit-code variable made the source validator result ambiguous. Active-listener plus
exclusive-bind detection and an isolated `pwsh` validator process corrected both defects.

The policy test now rejects reserved project names, truncated service sets, and occupied ports. The
actual read-only preflight resolves exactly three services and six pinned bind sources, finds three
distinct available published ports, zero existing project containers/networks/volumes, and sufficient
disk headroom.

## Consequences

The operator has a deterministic zero-state gate before starting the disposable WFS 1.0 environment.
This is preparation evidence only: it does not deploy the fixture, execute destructive SQL, prove the
live ten-type fixture, run CITE, or promote release readiness from HOLD.
