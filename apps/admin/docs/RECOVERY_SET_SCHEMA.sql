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
