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
