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
