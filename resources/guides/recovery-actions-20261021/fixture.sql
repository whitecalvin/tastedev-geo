-- Apply once, explicitly, to a database intended to support recoverable edits.
-- Runtime adapters never create this schema or discard receipts.
BEGIN;
CREATE SCHEMA tastegeo_edit;
CREATE TABLE tastegeo_edit.operations (
    key text PRIMARY KEY CHECK (key ~ '^[0-9a-f-]{36}$'),
    scope text NOT NULL CHECK (scope ~ '^[0-9a-f]{64}$'),
    digest text NOT NULL CHECK (digest ~ '^[0-9a-f]{64}$'),
    result text NOT NULL CHECK (octet_length(result) <= 1048576),
    created_at timestamptz NOT NULL DEFAULT current_timestamp
);
COMMIT;

CREATE SCHEMA edit_locks;
CREATE TABLE edit_locks.qa_tokens (token text PRIMARY KEY, owner text NOT NULL, duration_seconds bigint NOT NULL CHECK (duration_seconds > 0), expires_at timestamptz NOT NULL);
CREATE TABLE edit_locks.qa_features (type_name text NOT NULL, feature_id text NOT NULL, token text NOT NULL REFERENCES edit_locks.qa_tokens(token) ON DELETE CASCADE, owner text NOT NULL, expires_at timestamptz NOT NULL, PRIMARY KEY (type_name,feature_id));
CREATE TABLE edit_locks.qa_mutations (type_name text NOT NULL, feature_id text NOT NULL, permit_id text NOT NULL, expires_at timestamptz NOT NULL, PRIMARY KEY (type_name,feature_id));

-- Explicit operator migration. Never executed by the application.
-- Before a restore: stop all writers, generate a fresh UUID outside the backup,
-- configure Native TASTEGEO_EDIT_RECOVERY_GENERATION, restore data+receipts together,
-- then install this fence with that same fresh UUID before restarting writers.
BEGIN;
CREATE TABLE tastegeo_edit.recovery (
 singleton boolean PRIMARY KEY DEFAULT true CHECK(singleton),
 generation text NOT NULL CHECK(generation ~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$')
);
-- INSERT INTO tastegeo_edit.recovery(singleton,generation) VALUES(true,'OPERATOR-GENERATED-UUID');
-- Existing installation: UPDATE tastegeo_edit.recovery SET generation='FRESH-UUID' WHERE singleton;
COMMIT;

-- Least-privilege row-lock admission (substitute the actual application role):
-- GRANT SELECT, UPDATE(singleton) ON tastegeo_edit.recovery TO application_role;
-- Keep generation UPDATE under operator control.

INSERT INTO tastegeo_edit.recovery VALUES(true,'11111111-1111-4111-8111-111111111111');
-- Explicit operator migration, while all writers are stopped. No application DDL.
BEGIN;
ALTER TABLE tastegeo_edit.recovery ADD COLUMN phase text NOT NULL DEFAULT 'maintenance' CHECK(phase IN ('normal','maintenance','needs_verification','verified'));
ALTER TABLE tastegeo_edit.recovery ADD COLUMN revision text NOT NULL DEFAULT '00000000-0000-4000-8000-000000000001';
ALTER TABLE tastegeo_edit.recovery ADD CONSTRAINT recovery_revision_uuid CHECK(revision ~ '^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$');
CREATE TABLE tastegeo_edit.recovery_events (
 revision text PRIMARY KEY, actor text NOT NULL, action text NOT NULL,
 generation text NOT NULL, phase text NOT NULL, at timestamptz NOT NULL DEFAULT clock_timestamp()
);
INSERT INTO tastegeo_edit.recovery_events(revision,actor,action,generation,phase) SELECT revision,'operator','migration',generation,phase FROM tastegeo_edit.recovery;
COMMIT;
-- Initial state is closed. Rotate, match external configuration, verify, then resume.
-- Server DB role needs SELECT/UPDATE on recovery and INSERT on recovery_events.

-- Explicit operator migration. Stop all writers first; preserve existing data/results.
BEGIN;
ALTER TABLE tastegeo_edit.recovery ADD COLUMN manifest text;
ALTER TABLE tastegeo_edit.recovery ADD COLUMN manifest_digest text;
ALTER TABLE tastegeo_edit.recovery ADD COLUMN observed_manifest text;
ALTER TABLE tastegeo_edit.recovery ADD COLUMN check_result text;
UPDATE tastegeo_edit.recovery SET phase='maintenance', revision='00000000-0000-4000-8000-000000000002';
INSERT INTO tastegeo_edit.recovery_events(revision,actor,action,generation,phase)
 SELECT revision,'operator','consistency-migration',generation,phase FROM tastegeo_edit.recovery;
CREATE TABLE tastegeo_edit.recovery_spec(singleton boolean PRIMARY KEY CHECK(singleton), identity text NOT NULL);
-- Generate a fresh UUID once for this logical database; retain it across its restores.
INSERT INTO tastegeo_edit.recovery_spec VALUES(true,gen_random_uuid()::text);
CREATE TABLE tastegeo_edit.recovery_targets(schema_name text NOT NULL, table_name text NOT NULL, PRIMARY KEY(schema_name,table_name));
INSERT INTO tastegeo_edit.recovery_targets VALUES('tastegeo_edit','operations');
-- Fixed-purpose lock helper: SELECT-only receipt access cannot LOCK SHARE directly.
-- Only trusted operator-owned registry supplies identifiers; no caller SQL or arguments.
CREATE FUNCTION tastegeo_edit.lock_recovery_targets() RETURNS void LANGUAGE plpgsql SECURITY DEFINER SET search_path=pg_catalog AS $$
DECLARE target record;
BEGIN
 LOCK TABLE tastegeo_edit.recovery_spec, tastegeo_edit.recovery_targets IN SHARE MODE;
 FOR target IN SELECT schema_name,table_name FROM tastegeo_edit.recovery_targets ORDER BY schema_name COLLATE "C",table_name COLLATE "C" LIMIT 33 LOOP
  EXECUTE format('LOCK TABLE %I.%I IN SHARE MODE',target.schema_name,target.table_name);
 END LOOP;
END $$;
REVOKE ALL ON FUNCTION tastegeo_edit.lock_recovery_targets() FROM PUBLIC;
COMMIT;
-- Operator must register EVERY protected feature table before capture, e.g.:
-- INSERT INTO tastegeo_edit.recovery_targets VALUES('public','points');
-- App role: SELECT spec/targets, SELECT on registered tables/sequences,
-- existing feature DML, operations SELECT/INSERT, recovery SELECT/UPDATE,
-- recovery_events SELECT/INSERT; schema USAGE; sequence USAGE for inserts.
-- No DDL/ownership/superuser/BYPASSRLS/DELETE audit or manifest registration rights.
-- Explicitly GRANT EXECUTE ON FUNCTION tastegeo_edit.lock_recovery_targets() TO your_application_role;

-- Explicit operator migration while ALL writers are stopped. No runtime DDL.
-- Apply after the recovery maintenance and version3 consistency migrations.
BEGIN;
ALTER TABLE tastegeo_edit.recovery ADD COLUMN recovery_set text;
ALTER TABLE tastegeo_edit.recovery ADD COLUMN restore_confirmed boolean NOT NULL DEFAULT false;
UPDATE tastegeo_edit.recovery SET phase='maintenance', revision=gen_random_uuid()::text;
INSERT INTO tastegeo_edit.recovery_events(revision,actor,action,generation,phase)
 SELECT revision,'operator','recovery-set-migration',generation,phase FROM tastegeo_edit.recovery;
COMMIT;
-- Existing app SELECT/UPDATE grants suffice. No registration/DDL/audit DELETE rights.
-- TASTEGEO_EDIT_RECOVERY_SET_SHA256 must be set OUTSIDE restored DB/data_dir.

CREATE EXTENSION postgis; CREATE SCHEMA qa_publish; CREATE TABLE qa_publish.points(id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,name text NOT NULL,geom geometry(Point,4326) NOT NULL); INSERT INTO qa_publish.points(name,geom) VALUES('preserved',ST_SetSRID(ST_MakePoint(127,37),4326)); CREATE ROLE recovery_app LOGIN NOSUPERUSER NOCREATEDB NOCREATEROLE; GRANT CONNECT ON DATABASE wizard TO recovery_app; GRANT USAGE ON SCHEMA public,qa_publish,tastegeo_edit,edit_locks TO recovery_app; GRANT SELECT,INSERT,UPDATE,DELETE ON qa_publish.points TO recovery_app; GRANT USAGE,SELECT ON ALL SEQUENCES IN SCHEMA qa_publish TO recovery_app; GRANT SELECT,INSERT ON tastegeo_edit.operations,tastegeo_edit.recovery_events TO recovery_app; GRANT SELECT,UPDATE ON tastegeo_edit.recovery TO recovery_app; GRANT SELECT ON tastegeo_edit.recovery_spec,tastegeo_edit.recovery_targets TO recovery_app; GRANT EXECUTE ON FUNCTION tastegeo_edit.lock_recovery_targets() TO recovery_app; GRANT SELECT,INSERT,UPDATE,DELETE ON ALL TABLES IN SCHEMA edit_locks TO recovery_app; INSERT INTO tastegeo_edit.recovery_targets VALUES('qa_publish','points'); UPDATE tastegeo_edit.recovery SET phase='normal'; SELECT current_setting('data_directory'),postgis_version();
