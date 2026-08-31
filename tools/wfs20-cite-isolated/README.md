# Isolated WFS 2.0 CITE fixture

This Dockerfile is a Rust-tooling-owned replacement for the upstream WFS 2.0 CITE image definition.
It adds the missing `unzip` dependency, runs Tomcat as an unprivileged user, and leaves the shared
GeoServer source unchanged. Combine the upstream `build/cite/compose.yml` and
`build/cite/wfs20/compose.override.yml` with `compose.build.override.yml`, setting
`TASTEGEO_WFS20_ISOLATED_DOCKERFILE` to the absolute Dockerfile path.

Use a unique Compose project and fresh named volumes for every attempt. The isolated PostGIS URL,
copied candidate data directory, and `GEOSERVER_RS_FEATURE_HISTORY_PATH` must be attempt-local. Do
not substitute the shared GeoServer, PostGIS, or data directory when the engine is unavailable.

For a live attempt, also include `compose.attempt.override.yml` and assign fresh absolute paths to
`TASTEGEO_WFS20_DATA_DIR`, `TASTEGEO_WFS20_LOG_DIR`, `TASTEGEO_WFS20_CACHE_DIR`,
`TASTEGEO_WFS20_RESULT_DIR`, `TASTEGEO_WFS20_INIT_SCRIPT`, and
`TASTEGEO_WFS20_APPLICABILITY_SCRIPT`. The applicability script must resolve to the tracked
`03-full-applicability.sql`; it adds attempt-local temporal and nil fixtures after the base sf0
dataset is initialized. Run `prepare-wfs20-full-applicability-data-dir.ps1 -Apply` exactly once
against the freshly copied attempt-local data directory before startup. Assign preflighted unused ports to
`TASTEGEO_WFS20_GEOSERVER_PORT`, `TASTEGEO_WFS20_TEAMENGINE_PORT`, and
`TASTEGEO_WFS20_POSTGIS_PORT`. The history document remains outside `data_dir` and is supplied to
the native candidate through `GEOSERVER_RS_FEATURE_HISTORY_PATH`; it is not mounted into the
reference GeoServer container.

Create the complete zero-state boundary with
`initialize-wfs20-cite-attempt-runtime.ps1 -AttemptNumber <N> -Apply` before copying the pristine
data directory or injecting the runner harness. The initializer rejects an existing attempt and
creates the candidate and fixture boundaries plus all six required runtime directories. It writes
the empty history only at `official-wfs20/history/feature-history.json` and records a bound
`runtime-preparation-state.json`. Do not construct or repair this directory tree manually.

Start the attempt-local PostGIS service through
`start-wfs20-cite-attempt-postgis.ps1 -AttemptNumber <N> -Apply`. The launcher reserves three
loopback ports in the non-ephemeral `20000-39999` range, confines every published service to
`127.0.0.1`, and does not admit the fixture until Docker runtime inspection, host TCP connectivity
and PostgreSQL readiness all pass. A successful `docker compose up` without a populated runtime
port binding is a failed fixture and must not proceed to authenticated preflight or an official
suite.

Before the first authenticated readiness probe, run
`test-ogc-cite-authenticated-candidate-preflight.ps1` once with `-ApplyLockMigration`. The switch
requires an absent attempt lock schema, creates the schema, three durable lock tables and indexes
in one transaction as the attempt database user, and verifies the three-table plus cascading
foreign-key contract. Subsequent profile preflights omit the switch and only verify the existing
attempt-local binding. A shared or previously initialized schema is rejected.

The fixed official profile remains WFS 2.0.0. Its ETS contains one test that is hard-gated to WFS
2.0.2 (`LockFeatureTests#lockFeatureWithLockIdAndQuery`). Consequently the full-applicability
fixture can close 24 of attempt 17's 25 skips, but the maximum valid fixed-profile cardinality is
182 pass / 0 fail / 1 version-gated skip. Do not relabel that last skip or silently change the
protocol version to claim 183/183.
