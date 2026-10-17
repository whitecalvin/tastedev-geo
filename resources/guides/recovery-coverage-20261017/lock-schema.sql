CREATE SCHEMA edit_locks;
CREATE TABLE edit_locks.qa_tokens (token text PRIMARY KEY, owner text NOT NULL, duration_seconds bigint NOT NULL CHECK (duration_seconds > 0), expires_at timestamptz NOT NULL);
CREATE TABLE edit_locks.qa_features (type_name text NOT NULL, feature_id text NOT NULL, token text NOT NULL REFERENCES edit_locks.qa_tokens(token) ON DELETE CASCADE, owner text NOT NULL, expires_at timestamptz NOT NULL, PRIMARY KEY (type_name,feature_id));
CREATE TABLE edit_locks.qa_mutations (type_name text NOT NULL, feature_id text NOT NULL, permit_id text NOT NULL, expires_at timestamptz NOT NULL, PRIMARY KEY (type_name,feature_id));
