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

CREATE EXTENSION postgis; CREATE SCHEMA qa_publish; CREATE TABLE qa_publish.points (id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,name text NOT NULL,geom geometry(Point,4326) NOT NULL); INSERT INTO qa_publish.points(name,geom) VALUES ('preserved',ST_SetSRID(ST_MakePoint(127,37),4326)); SELECT current_database(),current_setting('data_directory'),postgis_version();