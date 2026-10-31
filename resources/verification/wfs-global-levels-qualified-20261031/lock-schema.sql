SET ROLE wfs_app;
CREATE TABLE native.policy_tokens(token text PRIMARY KEY,owner text NOT NULL,duration_seconds bigint NOT NULL CHECK(duration_seconds>0),expires_at timestamptz NOT NULL);
CREATE TABLE native.policy_features(type_name text NOT NULL,feature_id text NOT NULL,token text NOT NULL REFERENCES native.policy_tokens(token) ON DELETE CASCADE,owner text NOT NULL,expires_at timestamptz NOT NULL,PRIMARY KEY(type_name,feature_id));
CREATE TABLE native.policy_mutations(type_name text NOT NULL,feature_id text NOT NULL,permit_id text NOT NULL,expires_at timestamptz NOT NULL,PRIMARY KEY(type_name,feature_id));
