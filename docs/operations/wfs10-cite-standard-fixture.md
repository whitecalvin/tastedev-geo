# WFS 1.0 standard CITE fixture deployment

## Purpose

The official WFS 1.0 suite requires these exact published types:

- `cdf:Other`, `cdf:Fifteen`, `cdf:Seven`, `cdf:Nulls`
- `cgf:Points`, `cgf:Lines`, `cgf:Polygons`, `cgf:MPoints`, `cgf:MLines`, `cgf:MPolygons`

The pinned GeoServer source already contains the authoritative WFS 1.0 CITE data directory, schemas
and PostGIS SQL. Do not recreate the records manually or substitute deployment feature types.

## Destructive boundary

The official SQL drops and recreates fourteen fixture tables. Never execute it against the configured
shared PostGIS database, and never overlay the fixture on the current reference `data_dir`. Use a
dedicated disposable PostGIS database, a separate GeoServer instance and a separate data directory.
No credential, URL or connection string belongs in a checked-in file or captured fixture.

## Source validation

From the TasteGeo project root:

```powershell
pwsh -NoProfile -File tools/test-wfs10-cite-standard-fixture.ps1 -SourceOnly
```

The gate must report ten fixture types, fourteen SQL tables, the destructive boundary and PASS. It
reads the source location and target version from `.env` but does not print either value.

## Isolated GeoServer preparation

Use the CITE Compose project supplied by the pinned GeoServer source. Keep a unique Compose project
name so cleanup cannot target unrelated containers or volumes.

Before building or starting anything, run the read-only zero-state preflight from the TasteGeo root:

```powershell
pwsh -NoProfile -File tools/test-wfs10-cite-compose-preflight.ps1
```

It must report exactly three services, zero port conflicts, zero existing project containers,
networks and volumes, sufficient disk headroom, and `WFS10_CITE_COMPOSE_PREFLIGHT_GATE=PASS`. The
preflight resolves configuration but never builds, creates, starts, stops, or removes a Compose
resource. A HOLD or failure prohibits deployment until the conflict is removed.

On Windows, the mounted PostgreSQL init script must be BOM-free LF shell text. The preflight checks
this exact byte contract and rejects CRLF before Apply. Do not bypass the check or weaken the container
entrypoint. A failed Apply is not resumable; preserve its execution record and volumes for diagnosis.

After diagnosis, validate the exact failed-volume cleanup without deleting anything:

```powershell
pwsh -NoProfile -File tools/remove-wfs10-cite-failed-volumes.ps1 `
  -AttemptNumber <failed-attempt-number>
```

The required default result is two unused failed volumes and HOLD with zero volume delta. Only a
separate operator approval may add `-Apply`. The tool refuses successful or mismatched execution
records, nonzero containers/networks, label or cardinality drift, in-use volumes, prune, force, and
all non-volume mutations. The requested attempt number must match both evidence records. Attempt 1
uses the original unsuffixed record names; later attempts and their cleanup evidence use the same
numeric suffix and cannot be spliced across attempts.

An approved cleanup or launcher Apply is single-use. Preserve its create-new attempt/result records.
If Docker Desktop stops, restarts, updates settings, or loses its engine during Apply, classify the
attempt as infrastructure failure, preserve the resulting volumes, and do not retry automatically.
Wait until Docker Desktop is stable, obtain a new explicit approval, validate the exact retained
volume set, clean it once, and rerun zero-state preflight before any new launcher Apply.

On a Compose start failure, the launcher emits exactly one bounded class marker: port conflict,
engine transport loss, service not ready, or generic Compose start failure. It never emits or stores
raw Compose output. Preserve the marker with the attempt/result evidence; use platform logs only for
read-only corroboration and redact endpoint, host, credential, connection and filesystem values.

The project launcher is also non-mutating by default:

```powershell
pwsh -NoProfile -File tools/start-wfs10-cite-isolated.ps1
```

That command must return `WFS10_CITE_ISOLATED_START_GATE=HOLD`, report that explicit Apply is required,
and leave the project at zero state. After a separate operator approval, use the same launcher with
`-AttemptNumber <next-attempt-number> -Apply`. Apply mode uses only local images, forbids build and
pull, starts exactly PostgreSQL and GeoServer, waits for health, and retains fixture volumes if
bounded failure cleanup is necessary. The launcher owns create-new attempt/result evidence for that
number; do not wrap it with a second evidence writer or translate the approval into a hand-written
Compose command.

1. Confirm the zero-state preflight PASS, then open the source `build/cite` directory in a separate
   shell.
2. Review its checked-in `.env`, `compose.yml` and `wfs10/compose.override.yml` for the local port and
   image build inputs. Do not copy their fixture credentials into TasteGeo files.
3. Build the WFS 1.0 GeoServer image using the source Makefile target for `suite=wfs10`.
4. Start only the WFS 1.0 project under a unique project name, for example:

   ```powershell
   docker compose -p tastegeo-wfs10-cite -f compose.yml -f wfs10/compose.override.yml up -d postgres geoserver
   ```

5. Wait for the isolated server readiness check. Do not point any production traffic at this instance.
6. Set the task-local reference URL and authorization variables to the isolated instance. Set the
   candidate task-local data-directory variable to its isolated `citewfs-1.0` directory. Do not edit
   the normal project `.env` until the operator has verified that the values are isolated.

If the source image build requires a WAR, build or supply the exact `TARGET_VERSION` artifact through
the source Makefile contract. Do not use a different GeoServer version.

## Live qualification

Create a separate task-local environment file containing the isolated reference endpoint and its
distinct reader/admin authorization values. Do not reuse or edit the normal project `.env`. After the
isolated server is healthy, run the binding gate:

For a Rust candidate run, bind `POSTGIS_URL` to the dedicated fixture database declared identically by
the `cdf` and `cgf` datastore documents, not the container image's default database. Use an explicit
loopback transport policy. Bind `GEOSERVER_DATA_DIR` to the authoritative `citewfs-1.0` source
directory. Create a new task env file for every changed binding; never overwrite an env file already
used by a qualification attempt, and never print or record its values.

```powershell
pwsh -NoProfile -File tools/test-wfs10-cite-isolated-live-readiness.ps1 `
  -EnvFile <isolated-task-env-file>
```

The gate verifies that exactly PostgreSQL and GeoServer are running, the task endpoint matches the
isolated project's published GeoServer port and differs from the normal reference, identities are
distinct, anonymous administrator access is denied, isolated administrator access succeeds, and the
fixture is present 10/missing 0. Use the exact `Anonymous` reader sentinel when the standard fixture
is intentionally public; the validator then omits the Authorization header. It prints no endpoint,
port, authorization value, or environment-file content.

The verified attempt 3 checkpoint passed with exactly two running services, all ten fixture types,
zero missing and the administrator boundary intact. Keep that isolated deployment frozen until its
official suite evidence is collected; do not reinterpret readiness as an official CITE PASS.

The underlying diagnostic remains available after the isolated server is ready:

```powershell
pwsh -NoProfile -File tools/test-wfs10-cite-standard-fixture.ps1 -LiveReference
```

The required result is present 10, missing 0 and PASS. Freeze the isolated database, GeoServer
configuration and data directory after this check. A HOLD result means the seven-suite runner must not
be started.

Then build one clean TasteGeo release candidate, record its full source commit and SHA-256, and run the
single-candidate orchestrator using new output storage:

```powershell
pwsh -NoProfile -File rust/tools/run-ogc-cite-candidate-set.ps1 `
  -ExpectedSourceCommit <40-hex-source-commit> `
  -CandidateBinary <candidate-binary> `
  -ExpectedCandidateBinaryDigest <sha256-prefixed-digest> `
  -SourcePreparationDirectory <prepared-pinned-runner-source> `
  -OutputDirectory <new-empty-evidence-directory> `
  -EnvFile <isolated-task-env-file>
```

Do not resume a partial result. Preserve its non-resumable failure checkpoint, correct the cause and
start a new zero-state output directory.

## Cleanup and rollback

After evidence collection, stop only the uniquely named Compose project. Verify the resolved project
name before removing its disposable volumes:

```powershell
docker compose -p tastegeo-wfs10-cite -f compose.yml -f wfs10/compose.override.yml down
```

Volume deletion is optional and destructive; perform it only after evidence retention and an explicit
operator decision. Restore the normal task-local environment variables afterward. The existing
reference GeoServer, shared PostGIS database and original data directory remain unchanged throughout.
