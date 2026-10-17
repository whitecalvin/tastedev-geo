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
